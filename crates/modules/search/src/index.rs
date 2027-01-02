//! Keeps what can be found ready to be searched: the names of the records, and the values of
//! the fields that the company chose.
//!
//! What someone writes is there as soon as it is saved: [`after`] does it again for the records
//! that just changed, in the same transaction. What a change of the settings asks for is done
//! little by little by [`work`]: the search goes on meanwhile, and says that it may miss some.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crm_kernel::masks::mask_sql;
use crm_kernel::records::RecordType;
use crm_kernel::views::Kind;
use crm_kernel::{Error, Result, TenantTx, events};
use crm_schemas::{Sought, Table, sought};
use sha2::{Digest, Sha256};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

/// To change when what is kept of the same settings does.
const VERSION: u32 = 1;

/// How many records are done at once.
const CHUNK: i64 = 500;

/// What the database locks while someone notes what they changed: nobody begins to index a type
/// of record meanwhile, that would miss it.
const LOOKING: &str = "hashtextextended('search.looking', 0)";
/// The same for all the records at once.
const RECORDS: &str = "hashtextextended('search.records', 0)";

/// The last version of the settings that was applied from a file.
const APPLIED: &str =
    "COALESCE((SELECT max(id) FROM kernel.events WHERE kind = 'settings.applied'), 0)";

const IS_ANY: &str = "(EXISTS (SELECT FROM schemas.searchable_fields)
    OR EXISTS (SELECT FROM schemas.fields WHERE searchable)
    OR EXISTS (SELECT FROM search.indexed))";

/// How the values of a field are found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// By what they are.
    Plain(&'static str),
    /// By what they lead to.
    Code,
    /// By someone who has the whole of one.
    Whole(usize),
}

impl Way {
    pub fn of(sought: &Sought) -> Self {
        match (&sought.kind, sought.masked) {
            (_, Some(shown)) => Self::Whole(shown),
            (Kind::Date, None) => Self::Plain("date"),
            (Kind::Number, None) => Self::Plain("number"),
            (Kind::Text | Kind::Url, None) => Self::Plain("text"),
            _ => Self::Code,
        }
    }
}

/// What a masked value is found by. The same as in [`insert`].
pub fn whole(typed: &str) -> String {
    let compact: String = typed.split_whitespace().collect();
    hex::encode(Sha256::digest(compact.to_lowercase()))
}

/// A type of record that is searched, or that one of them leads to.
struct Unit {
    record: RecordType,
    fields: Vec<Sought>,
}

impl Unit {
    /// Of all that says what is there.
    fn signature(&self) -> String {
        let object = self.record.object;
        let mut all = format!("{VERSION} {} {:?}", object.table, object.title);
        for one in &self.fields {
            all.push_str(&format!("\n{} {:?} {}", one.key, Way::of(one), one.values));
        }
        hex::encode(Sha256::digest(all))
    }

    /// Full names of the tables where a change is a change of these records, with the column
    /// that leads to them.
    fn tables(&self) -> BTreeSet<(&'static str, &'static str)> {
        let fields = self.fields.iter().map(|one| (one.table, one.owner));
        fields.chain([(self.record.object.table, "id")]).collect()
    }

    /// Does all of it again for these records, that nobody else changes meanwhile.
    async fn write(&self, tx: &mut TenantTx, ids: &[Uuid]) -> Result<()> {
        let object = self.record.object;
        sqlx::query(
            "WITH names AS (DELETE FROM search.names WHERE record_id = ANY ($1))
             DELETE FROM search.entries WHERE record_id = ANY ($1)",
        )
        .bind(ids)
        .execute(tx.conn())
        .await?;
        // Names only come from the code, or are in [a-z0-9_].
        let active: Vec<Uuid> = sqlx::query_as::<_, (Uuid, bool)>(AssertSqlSafe(format!(
            "INSERT INTO search.names (record_id, object, name, plain, pieces, archived)
             SELECT n.id, $2, n.name, p.plain, search.pieces(p.plain), n.archived
             FROM (SELECT id, concat_ws(' ', {}) AS name, archived_at IS NOT NULL AS archived
                   FROM {} WHERE id = ANY ($1)) n
                 CROSS JOIN LATERAL (SELECT schemas.plain_label(n.name) AS plain) p
             RETURNING record_id, archived",
            object.title.join(", "),
            object.table,
        )))
        .bind(ids)
        .bind(object.name)
        .fetch_all(tx.conn())
        .await?
        .into_iter()
        .filter_map(|(id, archived)| (!archived).then_some(id))
        .collect();
        if active.is_empty() {
            return Ok(());
        }
        for one in &self.fields {
            sqlx::query(AssertSqlSafe(insert(one)))
                .bind(&active)
                .bind(object.name)
                .bind(&one.key)
                .execute(tx.conn())
                .await?;
        }
        Ok(())
    }
}

/// Adds the values of a field for the records $1, of the type $2.
fn insert(one: &Sought) -> String {
    let (told, plain, code) = match Way::of(one) {
        Way::Plain(kind) => ("v.value".to_owned(), Some(kind), "NULL"),
        Way::Code => ("NULL".to_owned(), None, "v.value"),
        Way::Whole(shown) => (
            mask_sql("v.value", shown),
            None,
            "encode(sha256(convert_to(lower(regexp_replace(v.value, '\\s', '', 'g')), 'UTF8')),
                    'hex')",
        ),
    };
    let plain = plain.map_or("NULL::text".to_owned(), |kind| {
        format!("search.plain(v.value, '{kind}')")
    });
    format!(
        "INSERT INTO search.entries (object, record_id, source, value, plain, pieces, code)
         SELECT $2, v.id, $3, {told}, p.plain,
             CASE WHEN p.plain IS NOT NULL THEN search.pieces(p.plain) END, {code}
         FROM ({}) v (id, value) CROSS JOIN LATERAL (SELECT {plain} AS plain) p
         WHERE v.value <> ''",
        one.values
    )
}

/// Every type of record that has something to search, whoever asks.
async fn units(tx: &mut TenantTx, tables: &'static [Table]) -> Result<Vec<Unit>> {
    let fields = sought(tx, tables).await?;
    let looking = events::look_as_them(tx);
    let records = tx.records().await;
    looking.over(tx);
    let records = records?;
    let mut by_object: BTreeMap<String, Vec<Sought>> = BTreeMap::new();
    for one in fields {
        if let Kind::Record(to) = &one.kind {
            by_object.entry(to.clone()).or_default();
        }
        by_object
            .entry(one.object.to_owned())
            .or_default()
            .push(one);
    }
    let units = by_object.into_iter().filter_map(|(object, fields)| {
        let record = records.iter().find(|one| one.object.name == object)?;
        Some(Unit {
            record: record.clone(),
            fields,
        })
    });
    Ok(units.collect())
}

async fn lock(tx: &mut TenantTx, what: &str) -> Result<()> {
    sqlx::query(AssertSqlSafe(format!("SELECT {what}")))
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Waits for whoever is doing the same records, and has the next ones wait.
async fn hold(tx: &mut TenantTx, ids: &[Uuid]) -> Result<()> {
    if i64::try_from(ids.len()).is_ok_and(|count| count > CHUNK) {
        return lock(tx, &format!("pg_advisory_xact_lock({RECORDS})")).await;
    }
    lock(tx, &format!("pg_advisory_xact_lock_shared({RECORDS})")).await?;
    // In the same order for everyone.
    sqlx::query(
        "SELECT count(pg_advisory_xact_lock(key))
         FROM (SELECT DISTINCT hashtextextended(id::text, 0) AS key
               FROM unnest($1::uuid[]) id ORDER BY key) k",
    )
    .bind(ids)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// At the end of every operation: see [`crm_kernel::Module::settle`].
pub async fn after(tx: &mut TenantTx, tables: &'static [Table]) -> Result<()> {
    let changed: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT table_name FROM kernel.tracking
         WHERE operation_id = kernel.current_operation()",
    )
    .fetch_all(tx.conn())
    .await?;
    if changed.is_empty() {
        return Ok(());
    }
    let changed: HashSet<String> = changed.into_iter().collect();
    if changed.contains("kernel.members") {
        crate::opened::leave(tx).await?;
    }
    // Before looking at what is searched: see `look`.
    lock(tx, &format!("pg_advisory_xact_lock_shared({LOOKING})")).await?;
    let any: bool = sqlx::query_scalar(AssertSqlSafe(format!("SELECT {IS_ANY}")))
        .fetch_one(tx.conn())
        .await?;
    if !any {
        return Ok(());
    }
    if tx.changes_settings().await? {
        sqlx::query("UPDATE search.state SET checked = false WHERE checked")
            .execute(tx.conn())
            .await?;
    }
    for unit in units(tx, tables).await? {
        let mut ids = Vec::new();
        for (table, owner) in unit.tables() {
            if !changed.contains(table) {
                continue;
            }
            let found: Vec<Uuid> = match owner {
                "id" => sqlx::query_scalar("SELECT schemas.changed_rows($1, NULL)").bind(table),
                _ => sqlx::query_scalar("SELECT schemas.changed_owners($1, $2)")
                    .bind(table)
                    .bind(owner),
            }
            .fetch_all(tx.conn())
            .await?;
            ids.extend(found);
        }
        if ids.is_empty() {
            continue;
        }
        ids.sort_unstable();
        ids.dedup();
        hold(tx, &ids).await?;
        unit.write(tx, &ids).await?;
    }
    Ok(())
}

/// Whether all that is searched is there. Otherwise, some records may be missing.
pub async fn is_complete(tx: &mut TenantTx) -> Result<bool> {
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT FROM search.state WHERE checked AND applied = {APPLIED})
             AND NOT EXISTS (SELECT FROM search.indexed WHERE NOT done)"
    )))
    .fetch_one(tx.conn())
    .await?)
}

/// Does a part of what waits. Returns whether there was anything.
pub async fn work(tx: &mut TenantTx, tables: &'static [Table]) -> Result<bool> {
    let (goes_on, unchecked): (bool, bool) = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT FROM search.indexed WHERE NOT done),
             {IS_ANY} AND NOT EXISTS (SELECT FROM search.state
                                      WHERE checked AND applied = {APPLIED})"
    )))
    .fetch_one(tx.conn())
    .await?;
    if unchecked {
        look(tx, tables).await?;
        return Ok(true);
    }
    if goes_on {
        return go_on(tx, tables).await;
    }
    Ok(false)
}

/// Looks for what has to be indexed again.
async fn look(tx: &mut TenantTx, tables: &'static [Table]) -> Result<()> {
    // Those who are saving something without knowing that it is searched end first. The next
    // ones will know.
    lock(tx, &format!("pg_advisory_xact_lock({LOOKING})")).await?;
    // What comes with a version was maybe written without being tracked.
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE search.indexed SET cursor = NULL, done = false
         WHERE {APPLIED} > (SELECT applied FROM search.state)"
    )))
    .execute(tx.conn())
    .await?;
    // Before the settings are read: whatever changes meanwhile is looked at again.
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO search.state (checked, applied) VALUES (true, {APPLIED})
         ON CONFLICT (only_one) DO UPDATE SET checked = true, applied = excluded.applied"
    )))
    .execute(tx.conn())
    .await?;
    let units = units(tx, tables).await?;
    for unit in &units {
        sqlx::query(
            "INSERT INTO search.indexed AS i (object, signature) VALUES ($1, $2)
             ON CONFLICT (object) DO UPDATE
                 SET signature = excluded.signature, cursor = NULL, done = false
                 WHERE i.signature <> excluded.signature",
        )
        .bind(unit.record.object.name)
        .bind(unit.signature())
        .execute(tx.conn())
        .await?;
    }
    let kept: Vec<&str> = units.iter().map(|unit| unit.record.object.name).collect();
    sqlx::query(
        "WITH gone AS (DELETE FROM search.indexed WHERE object <> ALL ($1) RETURNING object),
              names AS (DELETE FROM search.names USING gone WHERE names.object = gone.object)
         DELETE FROM search.entries USING gone WHERE entries.object = gone.object",
    )
    .bind(kept)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Goes on with a type of record.
async fn go_on(tx: &mut TenantTx, tables: &'static [Table]) -> Result<bool> {
    let next: Option<(String, Option<Uuid>)> = sqlx::query_as(
        "SELECT object, cursor FROM search.indexed WHERE NOT done
         ORDER BY object LIMIT 1 FOR UPDATE SKIP LOCKED",
    )
    .fetch_optional(tx.conn())
    .await?;
    let Some((object, cursor)) = next else {
        return Ok(false);
    };
    let units = units(tx, tables).await?;
    let unit = units.iter().find(|one| one.record.object.name == object);
    let mut ids: Vec<Uuid> = Vec::new();
    if let Some(unit) = unit {
        ids = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT id FROM {} WHERE $1::uuid IS NULL OR id > $1 ORDER BY id LIMIT {CHUNK}",
            unit.record.object.table
        )))
        .bind(cursor)
        .fetch_all(tx.conn())
        .await?;
        hold(tx, &ids).await?;
        unit.write(tx, &ids).await?;
    }
    let done = i64::try_from(ids.len()).map_err(|error| Error::Internal(error.to_string()))?;
    sqlx::query(
        "UPDATE search.indexed SET cursor = COALESCE($2, cursor), done = $3 WHERE object = $1",
    )
    .bind(&object)
    .bind(ids.last())
    .bind(done < CHUNK)
    .execute(tx.conn())
    .await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_value_is_the_same_with_or_without_spaces() {
        assert_eq!(whole("FR76 3000 6000"), whole("fr7630006000"));
        assert_ne!(whole("FR76 3000 6000"), whole("FR76 3000 600"));
    }
}

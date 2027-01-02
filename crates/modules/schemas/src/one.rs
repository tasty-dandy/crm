//! A yes or no of a linked table that a single row of each record has at yes: the billing
//! address of an account. Ticking a row unticks the other one, in the same change. The
//! database refuses a second one, whoever writes.
//!
//! When one of them always has it, the first row gets it by itself, nobody takes it away, and
//! whoever removes the row that has it says which one takes over.

use std::collections::{BTreeMap, HashMap, HashSet};

use crm_kernel::culture::{Labels, Language, Names};
use crm_kernel::fields::{Choice, Field as Asked, Kind as AskedKind};
use crm_kernel::records::{EXTENDED, SPECIALIZATIONS, Values};
use crm_kernel::{Adjusted, Error, Result, SettingsState, TenantTx};
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::linked::{Kind, ROW};
use crate::model::{Field, FieldType};
use crate::rows::Line;
use crate::structure::{Properties, stays};
use crate::{Definition, Reason, Table, approvals, linked, own, specializations, unseen, values};

pub const ONLY: Names = Names::new(
    "Un seul par fiche",
    "Only one per record",
    "Uno solo por ficha",
    "Nur eine pro Eintrag",
    "Uno solo per scheda",
);

pub const ALWAYS: Names = Names::new(
    "Toujours un",
    "Always one",
    "Siempre uno",
    "Immer eine",
    "Sempre uno",
);

/// What a field asks of the rows of a record.
#[derive(Clone, Copy)]
pub struct One {
    pub only: bool,
    pub always: bool,
}

impl One {
    pub async fn check(
        self,
        tx: &mut TenantTx,
        table: Option<&Table>,
        field_type: FieldType,
        multiple: bool,
    ) -> Result<()> {
        if self.always && !self.only {
            return Err(Error::invalid(Reason::RuleMismatch).on("always_one"));
        }
        let fits = field_type == FieldType::Boolean && !multiple;
        if self.only && !(fits && has_rows(tx, table).await?) {
            return Err(Error::invalid(Reason::RuleMismatch).on("only_one"));
        }
        Ok(())
    }
}

/// Whether a record has several rows there: not what only some records have, a single time.
pub async fn has_rows(tx: &mut TenantTx, table: Option<&Table>) -> Result<bool> {
    let Some(table) = table.filter(|table| table.owner.is_some()) else {
        return Ok(false);
    };
    let linked = linked::find_every(tx).await?;
    let single = |one: &linked::Linked| {
        one.kind == Kind::Specialization
            && one.host.is_none()
            && one.table().as_deref() == Some(table.target)
    };
    Ok(!linked.iter().any(single))
}

impl Field {
    /// One of the rows of each record has to have it now.
    fn always_has_one(&self) -> bool {
        self.only_one && self.always_one && self.archived_at.is_none()
    }

    /// The index that keeps a second row from having it.
    fn one_index(&self, table: &Table) -> Option<String> {
        let (module, _) = table.name.split_once('.')?;
        Some(format!("{module}.one_{}", self.id.simple()))
    }
}

/// Where the rows of a record are, and what tells which one has it. All the names only come
/// from the code, or are in [a-z0-9_].
struct Spot<'a> {
    table: &'a str,
    owner: &'a str,
    column: &'a str,
}

impl<'a> Spot<'a> {
    fn of(table: &'a Table, field: &'a Field) -> Option<Self> {
        Some(Self {
            table: table.name,
            owner: table.owner.as_ref()?.key,
            column: field.column_name.as_deref()?,
        })
    }

    /// The records where several rows have it.
    fn several(&self) -> String {
        let Self {
            table,
            owner,
            column,
        } = self;
        format!("SELECT {owner} FROM {table} WHERE \"{column}\" GROUP BY 1 HAVING count(*) > 1")
    }

    /// Those with rows, and none that has it. `there`: some may have it already.
    fn none(&self, there: bool) -> String {
        let Self {
            table,
            owner,
            column,
        } = self;
        let having = match there {
            true => format!(" HAVING bool_or(\"{column}\") IS NOT TRUE"),
            false => String::new(),
        };
        format!("SELECT {owner} FROM {table} GROUP BY 1{having}")
    }

    /// Only the most recent row keeps it.
    fn keep_last(&self) -> String {
        let Self {
            table,
            owner,
            column,
        } = self;
        format!(
            "UPDATE {table} r SET \"{column}\" = false
             WHERE r.\"{column}\" AND EXISTS (SELECT FROM {table} o
                 WHERE o.{owner} = r.{owner} AND o.\"{column}\" AND o.id > r.id);"
        )
    }

    /// The oldest row gets it where none has. `record`: in this one only.
    fn give_first(&self, record: Option<&str>) -> String {
        let Self {
            table,
            owner,
            column,
        } = self;
        let within = record.map_or(String::new(), |id| format!("r.{owner} = {id} AND "));
        format!(
            "UPDATE {table} r SET \"{column}\" = true
             WHERE {within}NOT EXISTS (SELECT FROM {table} o
                 WHERE o.{owner} = r.{owner} AND (o.\"{column}\" OR o.id < r.id))"
        )
    }
}

/// What changes in the rows once these fields have their rules: what goes first, before the
/// columns move, then what comes last.
pub fn changes(table: &Table, before: &[Field], after: &[Field]) -> (Vec<String>, Vec<String>) {
    let (mut off, mut on, mut indexes) = (Vec::new(), Vec::new(), Vec::new());
    let find = |all: &'_ [Field], id| all.iter().find(|one| one.id == id).cloned();
    for was in before.iter().filter(|field| field.only_one) {
        let still = find(after, was.id).is_some_and(|now| now.only_one && stays(was, &now));
        if let Some(index) = was.one_index(table).filter(|_| !still) {
            off.push(format!("DROP INDEX IF EXISTS {index};"));
        }
    }
    for now in after.iter().filter(|field| field.only_one) {
        let Some(spot) = Spot::of(table, now) else {
            continue;
        };
        let was = find(before, now.id).filter(|was| stays(was, now));
        let new = !was.as_ref().is_some_and(|was| was.only_one);
        if new {
            on.push(spot.keep_last());
        }
        if now.always_has_one() && !was.is_some_and(|was| was.always_has_one()) {
            on.push(spot.give_first(None) + ";");
        }
        if new && let Some(index) = now.one_index(table) {
            let (_, name) = index.split_once('.').unwrap_or_default();
            indexes.push(format!(
                "CREATE UNIQUE INDEX {name} ON {} ({}) WHERE \"{}\";",
                spot.table, spot.owner, spot.column
            ));
        }
    }
    if !indexes.is_empty() {
        on.push(checked(table.name));
        on.extend(indexes);
    }
    (off, on)
}

/// Checks now what this table points to, rather than at the end: it gets no index while some
/// of its rows are still to be checked.
pub fn checked(table: &str) -> String {
    format!(
        "DO 'DECLARE one text; BEGIN
             FOR one IN SELECT format(''%s.%I'', connamespace::regnamespace, conname)
                 FROM pg_constraint WHERE conrelid = ''{table}''::regclass AND condeferrable
             LOOP
                 EXECUTE ''SET CONSTRAINTS '' || one || '' IMMEDIATE'';
                 EXECUTE ''SET CONSTRAINTS '' || one || '' DEFERRED'';
             END LOOP;
         END';"
    )
}

async fn count(tx: &mut TenantTx, records: &str) -> Result<i64> {
    let query = format!("SELECT count(*) FROM ({records}) r");
    Ok(sqlx::query_scalar(AssertSqlSafe(query))
        .fetch_one(tx.conn())
        .await?)
}

/// How many records have several rows with this field at yes.
pub async fn several(tx: &mut TenantTx, table: Option<&Table>, field: &Field) -> Result<i64> {
    match table.and_then(|table| Spot::of(table, field)) {
        Some(spot) => count(tx, &spot.several()).await,
        None => Ok(0),
    }
}

/// What [`changes`] would do to the records of this tenant, by the id of the field.
pub async fn between(
    tx: &mut TenantTx,
    tables: &'static [Table],
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<(Uuid, Adjusted)>> {
    let (old, new) = (Properties::of(before), Properties::of(after));
    let known: HashSet<_> = own::tables_in(tables, &[before])
        .into_iter()
        .map(|table| table.name)
        .collect();
    let mut found = Vec::new();
    for table in own::tables_in(tables, &[after]) {
        // A table to come has no row.
        let Some(root) = new.root(table).filter(|_| known.contains(table.name)) else {
            continue;
        };
        for now in new.fields_of(root.schema) {
            let Some(spot) = Spot::of(table, now).filter(|_| now.only_one) else {
                continue;
            };
            let mut was = old.fields.iter();
            let was = was.find(|was| was.id == now.id && stays(was, now));
            let mut adjusted = Adjusted::default();
            if was.is_some_and(|was| !was.only_one) {
                adjusted.several = count(tx, &spot.several()).await?;
            }
            if now.always_has_one() && !was.is_some_and(Field::always_has_one) {
                adjusted.none = count(tx, &spot.none(was.is_some())).await?;
            }
            if adjusted != Adjusted::default() {
                found.push((now.id, adjusted));
            }
        }
    }
    Ok(found)
}

/// The fields of these rows that a single one has.
fn only(definition: Option<&Definition>) -> Vec<&Field> {
    let named = values::named(definition).map(|(field, _)| field);
    named.filter(|field| field.only_one).collect()
}

/// Nobody else changes which row of this record has what, until the end of the transaction.
/// To call before the row itself is held.
pub async fn hold(tx: &mut TenantTx, record: Uuid) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('schemas.one:' || $1, 0))")
        .bind(record.to_string())
        .execute(tx.conn())
        .await?;
    Ok(())
}

fn is_yes(values: &Map<String, Value>, field: &Field) -> bool {
    values.get(&field.key) == Some(&Value::Bool(true))
}

/// Before the values of a row are written: the others make way. Returns the record that has
/// it, if [`settle`] has anything to do.
pub async fn make_way(
    tx: &mut TenantTx,
    table: &Table,
    row: Uuid,
    definition: &Definition,
    wanted: &Map<String, Value>,
    current: &Map<String, Value>,
) -> Result<Option<Uuid>> {
    let fields = only(Some(definition));
    let (Some(owner), false) = (&table.owner, fields.is_empty()) else {
        return Ok(None);
    };
    let record: Uuid = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT {} FROM {} WHERE id = $1",
        owner.key, table.name
    )))
    .bind(row)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)?;
    hold(tx, record).await?;
    for field in fields {
        let Some(spot) = Spot::of(table, field) else {
            continue;
        };
        let (yes, was) = (is_yes(wanted, field), is_yes(current, field));
        if yes && !was {
            take_from_others(tx, &spot, record, row).await?;
        } else if was && !yes && field.always_one && has_it(tx, &spot, row).await? {
            let at = format!("{EXTENDED}.{}", field.key);
            return Err(Error::conflict(Reason::AlwaysOne).on(at));
        }
    }
    Ok(Some(record))
}

async fn take_from_others(
    tx: &mut TenantTx,
    spot: &Spot<'_>,
    record: Uuid,
    row: Uuid,
) -> Result<()> {
    let Spot {
        table,
        owner,
        column,
    } = spot;
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE {table} SET \"{column}\" = false
         WHERE {owner} = $1 AND id <> $2 AND \"{column}\""
    )))
    .bind(record)
    .bind(row)
    .execute(tx.conn())
    .await?;
    Ok(())
}

async fn give(tx: &mut TenantTx, spot: &Spot<'_>, row: Uuid) -> Result<()> {
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE {} SET \"{}\" = true WHERE id = $1",
        spot.table, spot.column
    )))
    .bind(row)
    .execute(tx.conn())
    .await?;
    Ok(())
}

async fn has_it(tx: &mut TenantTx, spot: &Spot<'_>, row: Uuid) -> Result<bool> {
    let found: Option<bool> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT \"{}\" IS TRUE FROM {} WHERE id = $1",
        spot.column, spot.table
    )))
    .bind(row)
    .fetch_optional(tx.conn())
    .await?;
    Ok(found.unwrap_or_default())
}

/// Once they are written: the first row has what one of them always has.
pub async fn settle(
    tx: &mut TenantTx,
    table: &Table,
    definition: &Definition,
    record: Uuid,
) -> Result<()> {
    for field in only(Some(definition)) {
        let Some(spot) = Spot::of(table, field).filter(|_| field.always_one) else {
            continue;
        };
        sqlx::query(AssertSqlSafe(spot.give_first(Some("$1"))))
            .bind(record)
            .execute(tx.conn())
            .await?;
    }
    Ok(())
}

/// The same in the table and in what only some of its rows have.
pub(crate) async fn settle_all(tx: &mut TenantTx, table: &Table, record: Uuid) -> Result<()> {
    for (place, _) in places(tx, table).await? {
        if let Some(definition) = place.definition(tx).await? {
            settle(tx, place, &definition, record).await?;
        }
    }
    Ok(())
}

/// For a message, which nobody is there to correct: what it takes away from a row goes to the
/// oldest of the others, or stays if there is none.
pub async fn hand_over(
    tx: &mut TenantTx,
    table: &Table,
    (record, row): (Uuid, Uuid),
    definition: Option<&Definition>,
    wanted: &mut Map<String, Value>,
    current: &Map<String, Value>,
) -> Result<()> {
    for field in only(definition).into_iter().filter(|one| one.always_one) {
        let Some(spot) = Spot::of(table, field) else {
            continue;
        };
        if !is_yes(current, field) || is_yes(wanted, field) {
            continue;
        }
        let others = others(tx, &spot, "id", record, &[row]).await?;
        match others.into_iter().next() {
            Some((_, other)) => {
                take_from_others(tx, &spot, record, other).await?;
                give(tx, &spot, other).await?;
            }
            None => {
                wanted.insert(field.key.clone(), true.into());
            }
        }
    }
    Ok(())
}

/// The rows of the record that are not among these, the oldest first: what people know them
/// by, then their id.
async fn others(
    tx: &mut TenantTx,
    spot: &Spot<'_>,
    known_by: &str,
    record: Uuid,
    rows: &[Uuid],
) -> Result<Vec<(Uuid, Uuid)>> {
    let Spot { table, owner, .. } = spot;
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {known_by}, id FROM {table}
         WHERE {owner} = $1 AND {known_by} <> ALL ($2) ORDER BY {known_by}"
    )))
    .bind(record)
    .bind(rows)
    .fetch_all(tx.conn())
    .await?)
}

/// What tells the row that takes over, for each field: `replacement.billing`, or
/// `replacement.site.main` in a specialization of the rows.
const REPLACEMENT: &str = "replacement.";

/// The rows that take over from those that are removed.
#[derive(Clone, Debug)]
pub enum Heirs {
    /// As someone said, by field.
    Told(HashMap<String, Uuid>),
    /// Nobody is there to say it.
    Oldest,
}

impl Heirs {
    /// From the address of a request.
    pub fn asked(all: &BTreeMap<String, String>) -> Result<Self> {
        let all = all.iter().filter_map(|(key, row)| {
            let field = key.strip_prefix(REPLACEMENT)?;
            let row = row.parse();
            let row = row.map_err(|_| Error::invalid(Reason::UnknownReplacement).on(key));
            Some(row.map(|row| (field.to_owned(), row)))
        });
        Ok(Self::Told(all.collect::<Result<_>>()?))
    }

    /// From the values of a deed: see [`asks`].
    pub fn given(values: &Values) -> Result<Self> {
        let texts = values.iter().filter_map(|(key, value)| {
            let value = value.as_str()?;
            Some((key.clone(), value.to_owned()))
        });
        Self::asked(&texts.collect())
    }

    /// The row that takes over, among these.
    fn choose(&self, field: &str, others: &[(Uuid, Uuid)]) -> Result<Option<Uuid>> {
        let Some((_, oldest)) = others.first() else {
            return Ok(None);
        };
        let at = || format!("{REPLACEMENT}{field}");
        let Self::Told(told) = self else {
            return Ok(Some(*oldest));
        };
        let Some(wanted) = told.get(field) else {
            return Err(Error::conflict(Reason::ReplacementNeeded).on(at()));
        };
        let found = others.iter().find(|(known, _)| known == wanted);
        match found {
            Some((_, row)) => Ok(Some(*row)),
            None => Err(Error::invalid(Reason::UnknownReplacement).on(at())),
        }
    }
}

/// Rows about to be removed from a linked table.
#[must_use = "what they had goes to others once they are gone"]
pub struct Leaving {
    /// With those that say what only some of them have.
    rows: Vec<Uuid>,
    /// Gives to others what one of them always has.
    heirs: Vec<(String, Uuid)>,
}

/// To call before these rows of a record are removed.
pub async fn leaving(
    tx: &mut TenantTx,
    table: &Table,
    (record, rows): (Uuid, &[Uuid]),
    heirs: &Heirs,
) -> Result<Leaving> {
    let mut taken = Vec::new();
    let unseen = unseen::targets(tx).await?;
    for (place, key) in places(tx, table).await? {
        // Nobody is asked about what they may not know of.
        let heirs = match unseen.iter().any(|one| one == place.name) {
            true => &Heirs::Oldest,
            false => heirs,
        };
        let definition = place.definition(tx).await?;
        let (of, known_by) = match &key {
            Some(key) => (format!("{key}."), ROW),
            None => (String::new(), "id"),
        };
        let fields = only(definition.as_ref());
        for field in fields.into_iter().filter(|field| field.always_one) {
            let Some(spot) = Spot::of(place, field) else {
                continue;
            };
            hold(tx, record).await?;
            let goes: bool = sqlx::query_scalar(AssertSqlSafe(format!(
                "SELECT EXISTS (SELECT FROM {} WHERE {} = $1 AND {known_by} = ANY ($2) AND \"{}\")",
                spot.table, spot.owner, spot.column
            )))
            .bind(record)
            .bind(rows)
            .fetch_one(tx.conn())
            .await?;
            if !goes {
                continue;
            }
            let others = others(tx, &spot, known_by, record, rows).await?;
            let name = format!("{of}{}", field.key);
            if let Some(heir) = heirs.choose(&name, &others)? {
                let give = format!(
                    "UPDATE {} SET \"{}\" = true WHERE id = $1",
                    spot.table, spot.column
                );
                taken.push((give, heir));
            }
        }
    }
    Ok(Leaving {
        rows: specializations::with_theirs(tx, table, rows).await?,
        heirs: taken,
    })
}

impl Leaving {
    /// Once they are gone.
    pub async fn gone(self, tx: &mut TenantTx) -> Result<()> {
        approvals::rows_removed(tx, &self.rows).await?;
        for (give, heir) in self.heirs {
            sqlx::query(AssertSqlSafe(give))
                .bind(heir)
                .execute(tx.conn())
                .await?;
        }
        Ok(())
    }
}

/// This table, then those that say what only some of its rows have, each with its key.
async fn places<'a>(
    tx: &mut TenantTx,
    table: &'a Table,
) -> Result<Vec<(&'a Table, Option<&'static str>)>> {
    let theirs = specializations::all(tx, table).await?.into_iter();
    let theirs = theirs.map(|own| (&own.table, Some(specializations::key(own))));
    Ok(std::iter::once((table, None)).chain(theirs).collect())
}

/// What someone has to say to remove this row: which one takes over what it always has.
pub async fn asks(
    tx: &mut TenantTx,
    table: &Table,
    chosen: &Line,
    lines: &[Line],
) -> Result<Vec<Asked>> {
    let mut asked = Vec::new();
    for (place, key) in places(tx, table).await? {
        let definition = place.definition(tx).await?;
        let of = key.map_or(String::new(), |key| format!("{key}."));
        let within = match key {
            Some(key) => format!("{SPECIALIZATIONS}.{key}."),
            None => format!("{EXTENDED}."),
        };
        let fields = only(definition.as_ref());
        for field in fields.into_iter().filter(|field| field.always_one) {
            if chosen.values.get(&format!("{within}{}", field.key)) != Some(&Value::Bool(true)) {
                continue;
            }
            // Only the rows that have the specialization can have what is in it.
            let can = |line: &&Line| {
                line.id != chosen.id
                    && (key.is_none() || line.values.keys().any(|name| name.starts_with(&within)))
            };
            let choices = lines.iter().filter(can).map(|line| Choice {
                key: line.id.to_string(),
                labels: Labels::in_every_language(&line.name),
            });
            let choices: Vec<_> = choices.collect();
            if choices.is_empty() {
                continue;
            }
            let labels = Labels::in_each(|language| {
                goes_to(language, field.labels.get(language).unwrap_or(&field.key))
            });
            asked.push(Asked {
                choices,
                labels,
                ..Asked::new(
                    format!("{REPLACEMENT}{of}{}", field.key),
                    ONLY,
                    AskedKind::Choice,
                )
                .required()
            });
        }
    }
    Ok(asked)
}

fn goes_to(language: Language, field: &str) -> String {
    match language {
        Language::Fr => format!("« {field} » passe à"),
        Language::En => format!("“{field}” goes to"),
        Language::Es => format!("«{field}» pasa a"),
        Language::De => format!("„{field}“ geht an"),
        Language::It => format!("«{field}» passa a"),
    }
}

/// Before rows delivered with a module are written all at once from `from`, which has the id
/// of each, its record and its values: those that lose it do so first.
pub(crate) fn before_delivery(
    table: &Table,
    definition: Option<&Definition>,
    from: &str,
) -> Vec<String> {
    let spots = only(definition).into_iter().filter_map(|field| {
        let Spot {
            table,
            owner,
            column,
        } = Spot::of(table, field)?;
        let key = &field.key;
        Some(format!(
            "UPDATE {table} r SET \"{column}\" = false
FROM {from} d WHERE d.{owner} = r.{owner} AND d.id = r.id AND r.\"{column}\"
    AND (d.extended ->> '{key}')::boolean IS NOT TRUE;"
        ))
    });
    spots.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(ids: &[u128]) -> Vec<(Uuid, Uuid)> {
        let id = |one: &u128| (Uuid::from_u128(*one), Uuid::from_u128(*one + 100));
        ids.iter().map(id).collect()
    }

    #[test]
    fn whoever_removes_a_row_says_which_one_takes_over() {
        let told = BTreeMap::from([
            (
                "replacement.billing".to_owned(),
                Uuid::from_u128(2).to_string(),
            ),
            ("other".to_owned(), "x".to_owned()),
        ]);
        let heirs = Heirs::asked(&told).unwrap();
        let others = rows(&[1, 2]);
        let chosen = heirs.choose("billing", &others).unwrap();
        assert_eq!(chosen, Some(Uuid::from_u128(102)));
        // Nothing is asked when no other is left.
        assert_eq!(heirs.choose("delivery", &[]).unwrap(), None);
        assert!(heirs.choose("delivery", &others).is_err());
        assert!(heirs.choose("billing", &rows(&[1, 3])).is_err());
        let wrong = BTreeMap::from([("replacement.billing".to_owned(), "x".to_owned())]);
        assert!(Heirs::asked(&wrong).is_err());
    }

    #[test]
    fn a_message_leaves_it_to_the_oldest() {
        let chosen = Heirs::Oldest.choose("billing", &rows(&[1, 2])).unwrap();
        assert_eq!(chosen, Some(Uuid::from_u128(101)));
        assert_eq!(Heirs::Oldest.choose("billing", &[]).unwrap(), None);
    }
}

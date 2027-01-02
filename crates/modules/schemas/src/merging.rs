//! Two records are merged: the rows of the other one in the linked tables are those of the one
//! that stays, and so are the links that lead to it. What only some records have is compared
//! like the other fields, and is not moved.
//!
//! A row that both records have is there once. The other one stays where it was: the record
//! that was merged can still be read. A yes that a single row has stays where the record that
//! is kept has it: see [`crate::one`].

use std::collections::HashMap;

use crm_kernel::culture::{Labels, Language};
use crm_kernel::merging::{Merge, Moved};
use crm_kernel::{Permission, Result, TenantTx, files};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::linked::{self, Kind, OWNER, ROW};
use crate::{Table, one, own, specializations};

/// When two rows are the same.
#[derive(Clone, Copy, Debug)]
pub enum Same<'a> {
    /// All that they say is, but for these columns.
    Without(&'a [&'a str]),
    /// This column is: each record can only have a value once.
    On(&'a str),
}

/// A row that goes, and the same one that stays.
type Pair = (Uuid, Uuid);

/// A yes that a single row of a record has, in the table or in what only some of its rows have.
struct Tick {
    table: String,
    owner: String,
    column: String,
    /// The column that has the id of the row.
    row: &'static str,
}

/// The tables that say what only some rows of this one have, archived or not.
async fn about_rows(tx: &mut TenantTx, table: &Table) -> Result<Vec<String>> {
    let all = linked::find_every(tx).await?.into_iter();
    let theirs = all.filter(|one| one.host.as_deref() == Some(table.target));
    Ok(theirs.filter_map(|one| one.table()).collect())
}

/// Archived fields too: their values are still there, and the database still refuses two.
/// `ones`: those that the table has of its own.
async fn ticks(tx: &mut TenantTx, table: &Table, owner: &str, ones: &[&str]) -> Result<Vec<Tick>> {
    let mut places = vec![(table.target.to_owned(), table.name.to_owned(), owner, "id")];
    let theirs = about_rows(tx, table).await?.into_iter();
    places.extend(theirs.map(|name| (name.clone(), name, OWNER, ROW)));
    let ones = ones.iter().map(|column| Tick {
        table: table.name.to_owned(),
        owner: owner.to_owned(),
        column: (*column).to_owned(),
        row: "id",
    });
    let mut ticks: Vec<_> = ones.collect();
    for (target, name, owner, row) in places {
        let columns: Vec<String> = sqlx::query_scalar(
            "SELECT f.column_name FROM schemas.fields f
             JOIN schemas.schemas s ON s.id = f.schema_id
             WHERE s.target = $1 AND f.only_one AND f.column_name IS NOT NULL ORDER BY f.id",
        )
        .bind(target)
        .fetch_all(tx.conn())
        .await?;
        ticks.extend(columns.into_iter().map(|column| Tick {
            table: name.clone(),
            owner: owner.to_owned(),
            column,
            row,
        }));
    }
    Ok(ticks)
}

/// All that a row says, in SQL.
fn content(row: &str, table: &str, left_out: &[&str]) -> String {
    let left_out = left_out.iter().map(|one| format!("'{one}'"));
    let left_out: Vec<_> = left_out.collect();
    format!(
        "jsonb_strip_nulls((to_jsonb({row}) || {table}_inner({row}.id)) - ARRAY[{}]::text[])",
        left_out.join(", ")
    )
}

/// The rows of the record that is merged that the other one has too.
async fn pairs(
    tx: &mut TenantTx,
    merge: &Merge<'_>,
    table: &Table,
    owner: &str,
    same: Same<'_>,
    ticks: &[Tick],
) -> Result<Vec<Pair>> {
    let of = |name: &str| {
        let ticks = ticks.iter().filter(move |tick| tick.table == name);
        ticks.map(|tick| tick.column.as_str()).collect::<Vec<_>>()
    };
    let equal = match same {
        Same::On(column) => format!("k.{column} = o.{column}"),
        Same::Without(columns) => {
            let mut left_out = vec!["id", owner];
            left_out.extend(columns);
            left_out.extend(of(table.name));
            let mut parts = vec![format!(
                "{} = {}",
                content("k", table.name, &left_out),
                content("o", table.name, &left_out)
            )];
            for name in about_rows(tx, table).await? {
                let mut left_out = vec!["id", OWNER, ROW];
                left_out.extend(of(&name));
                let said = content("s", &name, &left_out);
                let said = |row: &str| {
                    format!(
                        "COALESCE((SELECT {said} FROM {name} s WHERE s.{ROW} = {row}.id), '{{}}')"
                    )
                };
                parts.push(format!("{} = {}", said("k"), said("o")));
            }
            parts.join(" AND ")
        }
    };
    let name = table.name;
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT o.id, k.id FROM {name} o CROSS JOIN LATERAL (
             SELECT k.id FROM {name} k WHERE k.{owner} = $1 AND {equal} ORDER BY k.id LIMIT 1) k
         WHERE o.{owner} = $2 ORDER BY o.id"
    )))
    .bind(merge.kept)
    .bind(merge.other)
    .fetch_all(tx.conn())
    .await?)
}

impl Tick {
    async fn is_there(&self, tx: &mut TenantTx, record: Uuid) -> Result<bool> {
        let Self {
            table,
            owner,
            column,
            ..
        } = self;
        Ok(sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT EXISTS (SELECT FROM {table} WHERE {owner} = $1 AND \"{column}\")"
        )))
        .bind(record)
        .fetch_one(tx.conn())
        .await?)
    }

    /// Gives it to a row if the one that goes had it. Says whether it did.
    async fn hand(&self, tx: &mut TenantTx, pairs: &[Pair]) -> Result<bool> {
        let Self {
            table, column, row, ..
        } = self;
        for (gone, stays) in pairs {
            let had: bool = sqlx::query_scalar(AssertSqlSafe(format!(
                "SELECT EXISTS (SELECT FROM {table} WHERE {row} = $1 AND \"{column}\")"
            )))
            .bind(gone)
            .fetch_one(tx.conn())
            .await?;
            if !had {
                continue;
            }
            let given = sqlx::query(AssertSqlSafe(format!(
                "UPDATE {table} SET \"{column}\" = true WHERE {row} = $1"
            )))
            .bind(stays)
            .execute(tx.conn())
            .await?;
            if given.rows_affected() > 0 {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Takes it from the rows that are about to move.
    async fn take(&self, tx: &mut TenantTx, other: Uuid, staying: &[Uuid]) -> Result<()> {
        let Self {
            table,
            owner,
            column,
            row,
        } = self;
        sqlx::query(AssertSqlSafe(format!(
            "UPDATE {table} SET \"{column}\" = false
             WHERE {owner} = $1 AND {row} <> ALL ($2) AND \"{column}\""
        )))
        .bind(other)
        .bind(staying)
        .execute(tx.conn())
        .await?;
        Ok(())
    }
}

/// Has the rows of the record that is merged in a linked table, with what only some of them
/// have and their files, be those of the one that stays. `ones`: its own columns that say yes
/// for a single row of each record.
pub async fn move_rows(
    tx: &mut TenantTx,
    merge: &Merge<'_>,
    table: &Table,
    same: Same<'_>,
    ones: &[&str],
) -> Result<Moved> {
    let owner = table.owner.as_ref().map_or(OWNER, |owner| owner.key);
    table.hold(tx).await?;
    one::hold(tx, merge.kept).await?;
    one::hold(tx, merge.other).await?;
    let ticks = ticks(tx, table, owner, ones).await?;
    let pairs = pairs(tx, merge, table, owner, same, &ticks).await?;
    let staying: Vec<Uuid> = pairs.iter().map(|(gone, _)| *gone).collect();
    for tick in &ticks {
        if tick.is_there(tx, merge.kept).await? || tick.hand(tx, &pairs).await? {
            tick.take(tx, merge.other, &staying).await?;
        }
    }
    let moved: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
        "UPDATE {} SET {owner} = $1 WHERE {owner} = $2 AND id <> ALL ($3) RETURNING id",
        table.name
    )))
    .bind(merge.kept)
    .bind(merge.other)
    .bind(&staying)
    .fetch_all(tx.conn())
    .await?;
    for name in about_rows(tx, table).await? {
        sqlx::query(AssertSqlSafe(format!(
            "UPDATE {name} SET {OWNER} = $1 WHERE {ROW} = ANY ($2)"
        )))
        .bind(merge.kept)
        .bind(&moved)
        .execute(tx.conn())
        .await?;
    }
    let every = specializations::with_theirs(tx, table, &moved).await?;
    files::follow(tx, &every, merge.kept).await?;
    one::settle_all(tx, table, merge.kept).await?;
    let total: i64 = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM {} WHERE {owner} = $1",
        table.name
    )))
    .bind(merge.kept)
    .fetch_one(tx.conn())
    .await?;
    Ok(Moved {
        same: count(staying.len()),
        total: Some(total),
        ..Moved::new(table.names, count(moved.len()))
    })
}

fn count(of: usize) -> i64 {
    i64::try_from(of).unwrap_or(i64::MAX)
}

/// What a row that is about to be removed has alone goes to this one: they are the same for
/// this record, and it only keeps one.
pub async fn hand_over(tx: &mut TenantTx, table: &Table, pair: Pair) -> Result<()> {
    let owner = table.owner.as_ref().map_or(OWNER, |owner| owner.key);
    for tick in ticks(tx, table, owner, &[]).await? {
        let Tick {
            table, column, row, ..
        } = &tick;
        let taken = sqlx::query(AssertSqlSafe(format!(
            "UPDATE {table} SET \"{column}\" = false WHERE {row} = $1 AND \"{column}\""
        )))
        .bind(pair.0)
        .execute(tx.conn())
        .await?;
        if taken.rows_affected() > 0 {
            sqlx::query(AssertSqlSafe(format!(
                "UPDATE {table} SET \"{column}\" = true WHERE {row} = $1"
            )))
            .bind(pair.1)
            .execute(tx.conn())
            .await?;
        }
    }
    Ok(())
}

pub async fn merge(
    tx: &mut TenantTx,
    known: &'static [Table],
    merge: &Merge<'_>,
) -> Result<Vec<Moved>> {
    let Some(properties) = &merge.record.object.properties else {
        return Ok(Vec::new());
    };
    let mut all = Vec::new();
    let objects = own::all(tx).await?.into_iter().map(|own| &own.table);
    let object = known.iter().chain(objects);
    let mut object = object.filter(|table| table.owner.is_none());
    if let Some(object) = object.find(|table| table.target == properties.target) {
        let linked = linked::find_every(tx).await?;
        for own in linked::tell(&linked, &[object], Language::En) {
            if own.kind == Kind::Lines {
                all.push(move_rows(tx, merge, &own.table, Same::Without(&[]), &[]).await?);
            }
        }
    }
    all.extend(follow_links(tx, known, merge, properties.target).await?);
    Ok(all)
}

/// A table that has links: where its rows are, and how people know them.
struct Holder {
    table: &'static str,
    labels: Labels,
    /// Its rows are records, that people can have open.
    records: bool,
    needs: Option<Permission>,
}

/// The fields that lead to the other record lead to the one that stays, wherever they are.
async fn follow_links(
    tx: &mut TenantTx,
    known: &'static [Table],
    merge: &Merge<'_>,
    target: &str,
) -> Result<Vec<Moved>> {
    let fields: Vec<(String, String, bool)> = sqlx::query_as(
        "SELECT s.target, f.column_name, f.multiple FROM schemas.fields f
         JOIN schemas.schemas s ON s.id = f.schema_id
         WHERE f.target = $1 AND f.column_name IS NOT NULL AND s.target IS NOT NULL
         ORDER BY f.id",
    )
    .bind(target)
    .fetch_all(tx.conn())
    .await?;
    if fields.is_empty() {
        return Ok(Vec::new());
    }
    let holders = holders(tx, known).await?;
    let mut all = Vec::new();
    for (of, column, several) in fields {
        let holder = holders.get(of.as_str());
        // That of something archived is not told, and has its links all the same.
        let table = holder.map_or(of.as_str(), |holder| holder.table);
        let there: bool = sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL")
            .bind(table)
            .fetch_one(tx.conn())
            .await?;
        if !there {
            continue;
        }
        let itself = table == merge.record.object.table;
        let (to, but) = match itself {
            // Nothing leads from a record to itself.
            true => ("CASE WHEN id = $1 THEN NULL ELSE $1 END", "t.id <> $2"),
            false => ("$1", "true"),
        };
        let newer = match holder {
            // Whoever has it open reads it again before changing it.
            Some(holder) if holder.records => ", version = version + 1, updated_at = now()",
            _ => "",
        };
        // Nothing of someone who was anonymised changes.
        const KNOWN: &str = "to_jsonb(t) ->> 'anonymised_at' IS NULL";
        if several {
            let module = table.split_once('.').map_or(table, |(module, _)| module);
            let values = format!("{module}.\"{column}\"");
            let with = format!("SELECT t.id FROM {table} t WHERE {but} AND {KNOWN}");
            let leading = format!("SELECT parent_id FROM {values} WHERE value = $2");
            let records: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
                "{with} AND $1::uuid IS NOT NULL AND t.id IN ({leading})"
            )))
            .bind(merge.kept)
            .bind(merge.other)
            .fetch_all(tx.conn())
            .await?;
            // One that led to both only leads to the one that stays, which leads to neither.
            sqlx::query(AssertSqlSafe(format!(
                "DELETE FROM {values} v WHERE v.parent_id = ANY ($3) AND v.value = $2
                     AND (v.parent_id = $1 OR EXISTS (
                         SELECT FROM {values} o
                         WHERE o.parent_id = v.parent_id AND o.value = $1))"
            )))
            .bind(merge.kept)
            .bind(merge.other)
            .bind(&records)
            .execute(tx.conn())
            .await?;
            sqlx::query(AssertSqlSafe(format!(
                "UPDATE {values} SET value = $1 WHERE parent_id = ANY ($3) AND value = $2"
            )))
            .bind(merge.kept)
            .bind(merge.other)
            .bind(&records)
            .execute(tx.conn())
            .await?;
            if !newer.is_empty() && !records.is_empty() {
                sqlx::query(AssertSqlSafe(format!(
                    "UPDATE {table} SET version = version + 1, updated_at = now()
                     WHERE id = ANY ($1)"
                )))
                .bind(&records)
                .execute(tx.conn())
                .await?;
            }
            if let Some(holder) = holder {
                all.push(Moved {
                    needs: holder.needs,
                    ..Moved::new(
                        holder.labels.clone(),
                        i64::try_from(records.len()).unwrap_or(i64::MAX),
                    )
                });
            }
            continue;
        }
        let moved = sqlx::query(AssertSqlSafe(format!(
            "UPDATE {table} t SET \"{column}\" = {to}{newer}
             WHERE \"{column}\" = $2 AND {but} AND {KNOWN}"
        )))
        .bind(merge.kept)
        .bind(merge.other)
        .execute(tx.conn())
        .await?;
        if let Some(holder) = holder {
            let moved = i64::try_from(moved.rows_affected()).unwrap_or(i64::MAX);
            all.push(Moved {
                needs: holder.needs,
                ..Moved::new(holder.labels.clone(), moved)
            });
        }
    }
    Ok(all)
}

/// By the name of the table in the schemas.
async fn holders(
    tx: &mut TenantTx,
    known: &'static [Table],
) -> Result<HashMap<&'static str, Holder>> {
    let objects = own::all(tx).await?.into_iter();
    let tables = known.iter().chain(objects.map(|own| &own.table));
    let tables = tables.map(|table| (table, None));
    let linked = linked::all(tx, known).await?.into_iter();
    let linked = linked.map(|own| (&own.table, own.part.rights.map(|rights| rights.read)));
    let all = tables.chain(linked).map(|(table, needs)| {
        let holder = Holder {
            table: table.name,
            labels: table.names.into(),
            records: table.owner.is_none(),
            needs,
        };
        (table.target, holder)
    });
    Ok(all.collect())
}

//! What the calculated fields of a record tell besides their value: whether it is up to date,
//! how many records it comes from, and which ones.

use std::collections::HashSet;

use axum::Router;
use axum::extract::State;
use axum::routing::get;
use crm_kernel::culture::Labels;
use crm_kernel::http::{Json, Path};
use crm_kernel::masks::Masks;
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx};
use serde::Serialize;
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::calculated::{self, Book, OWNER, Place};
use crate::formula::{self, Related};
use crate::formulas::owner_of;
use crate::{Table, linked, links, store};

pub fn routes() -> Router<Db> {
    Router::new().route("/formulas/records/{object}/{id}", get(states))
}

/// A calculated field of a record.
#[derive(Serialize, TS)]
#[ts(export)]
struct CalculatedState {
    field: Uuid,
    /// Something that it reads changed: it is being worked out again.
    pending: bool,
    /// When it comes from the records that lead to this one.
    gathered: Option<Gathered>,
}

/// The records that a field is worked out from.
#[derive(Serialize, TS)]
#[ts(export, rename = "GatheredRecords")]
struct Gathered {
    /// All of them, even those that whoever asks does not see: the result is the same for
    /// everyone.
    #[ts(type = "number")]
    count: i64,
    /// Several of them, as shown to people.
    names: Labels,
    /// What they meet.
    guard: Option<Labels>,
    /// The object whose records are to be listed, with `counted_by`. None for the rows of this record, and
    /// for what whoever asks may not read.
    list: Option<&'static str>,
    /// What lists them.
    counted_by: String,
}

/// The place, when whoever asks sees this row of it.
async fn seen<'a>(
    tx: &mut TenantTx,
    book: &'a Book,
    target: &str,
    id: Uuid,
) -> Result<Option<&'a Place>> {
    let Some(place) = book.place(target) else {
        return Ok(None);
    };
    let record = owner_of(book, place)?;
    let unseen = Masks::of(tx).await?.unseen().contains(place.table);
    if unseen || !tx.allows(record.table.read) {
        return Ok(None);
    }
    let owner: Option<Uuid> = match place.owner {
        None => Some(id),
        Some((column, _)) => {
            sqlx::query_scalar(AssertSqlSafe(format!(
                "SELECT \"{column}\" FROM {} WHERE id = $1",
                place.table
            )))
            .bind(id)
            .fetch_optional(tx.conn())
            .await?
        }
    };
    let Some(owner) = owner else {
        return Ok(None);
    };
    let names = links::names(tx, record, &[owner]).await?;
    Ok(names.contains_key(&owner).then_some(place))
}

/// Those of a record, and of what it has once at most: its specializations.
async fn states(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id)): Path<(String, Uuid)>,
) -> Result<Json<Vec<CalculatedState>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let book = Book::read(&mut tx).await?;
    let mut places = book.places.iter();
    let place = places.find(|place| place.owner.is_none() && place.about == object);
    let target = place.ok_or(Error::NotFound)?.target;
    let place = seen(&mut tx, &book, target, id).await?;
    let place = place.ok_or(Error::NotFound)?;
    let unseen = Masks::of(&mut tx).await?.unseen().clone();
    let mut all = Vec::new();
    for one in &book.places {
        let row = match one.owner {
            None if one.target == place.target => Some(id),
            Some((column, table)) if one.single && table == place.table => {
                // Nothing tells that there is one that they do not see.
                if unseen.contains(one.table) || !is_calculated(&book, one) {
                    continue;
                }
                let sql = format!("SELECT id FROM {} WHERE \"{column}\" = $1", one.table);
                sqlx::query_scalar(AssertSqlSafe(sql))
                    .bind(id)
                    .fetch_optional(tx.conn())
                    .await?
            }
            _ => None,
        };
        if let Some(row) = row {
            states_of(&mut tx, &book, one, row, &mut all).await?;
        }
    }
    Ok(Json(all))
}

fn is_calculated(book: &Book, place: &Place) -> bool {
    let mut fields = book.fields_of(place.target).iter();
    fields.any(|field| field.is_calculated() && field.archived_at.is_none())
}

async fn states_of(
    tx: &mut TenantTx,
    book: &Book,
    place: &Place,
    id: Uuid,
    all: &mut Vec<CalculatedState>,
) -> Result<()> {
    for field in book.fields_of(place.target) {
        let Some(pieces) = field.formula.as_deref() else {
            continue;
        };
        if field.archived_at.is_some() {
            continue;
        }
        let related = formula::related(pieces);
        let gathered = match related {
            // One that no longer holds: it is told in the settings.
            Some(related) => match gathered(tx, book, place, related, (field.id, id)).await {
                Err(error) if error.reason().is_some() => None,
                found => found?,
            },
            None => None,
        };
        let pending = pending(tx, book, place, related, id).await?;
        all.push(CalculatedState {
            field: field.id,
            pending,
            gathered,
        });
    }
    Ok(())
}

/// The rows that a field gathers for this one, called `g`: what follows FROM, with what its
/// guard needs as the second parameter. The first one is the row.
async fn rows(
    tx: &mut TenantTx,
    book: &Book,
    place: &Place,
    related: &Related,
) -> Result<Option<Rows>> {
    let Some((there, _)) = book.gathered(place, related) else {
        return Ok(None);
    };
    let guard = match &related.guard {
        Some(key) => Some(calculated::guard(tx, there, key, "g", 2).await?),
        None => None,
    };
    let sql = guard.as_ref().map(|guard| guard.sql.as_str());
    let Some(rows) = calculated::rows_of(book, place, related, sql, "r0") else {
        return Ok(None);
    };
    let (input, labels) = match guard {
        Some(guard) => (guard.input.0, Some(guard.labels)),
        None => (serde_json::Value::Null, None),
    };
    Ok(Some(Rows {
        from: format!(
            "{} r0, {rows} AND r0.id = $1 AND ($2::jsonb IS NULL OR true)",
            place.table
        ),
        input,
        guard: labels,
    }))
}

struct Rows {
    from: String,
    input: serde_json::Value,
    /// Its name.
    guard: Option<Labels>,
}

async fn gathered(
    tx: &mut TenantTx,
    book: &Book,
    place: &Place,
    related: &Related,
    (field, id): (Uuid, Uuid),
) -> Result<Option<Gathered>> {
    let Some((there, _)) = book.gathered(place, related) else {
        return Ok(None);
    };
    let Some(rows) = rows(tx, book, place, related).await? else {
        return Ok(None);
    };
    let count = sqlx::query_scalar(AssertSqlSafe(format!("SELECT count(*) FROM {}", rows.from)))
        .bind(id)
        .bind(rows.input)
        .fetch_one(tx.conn())
        .await?;
    let record = owner_of(book, there)?;
    let unseen = Masks::of(tx).await?.unseen().contains(there.table);
    let opens = related.link != OWNER && !unseen && tx.allows(record.table.read);
    let mut places = book.places.iter();
    let home = places.find(|one| one.owner.is_none() && one.table == there.home());
    Ok(Some(Gathered {
        count,
        names: there.names.clone(),
        guard: rows.guard,
        list: home.filter(|_| opens).map(|home| home.target),
        counted_by: format!("{field}:{id}"),
    }))
}

/// Whether the result may be another one soon: this row waits, or one that it gathers does.
async fn pending(
    tx: &mut TenantTx,
    book: &Book,
    place: &Place,
    related: Option<&Related>,
    id: Uuid,
) -> Result<bool> {
    let unchecked: bool = sqlx::query_scalar(
        "SELECT NOT EXISTS (SELECT FROM schemas.calculation WHERE checked)
             OR EXISTS (SELECT FROM schemas.computed WHERE target = $1 AND NOT done)",
    )
    .bind(place.target)
    .fetch_one(tx.conn())
    .await?;
    if unchecked || waits(tx, place, "t.id = $2", id).await? {
        return Ok(true);
    }
    let found = related.and_then(|related| book.gathered(place, related));
    let (Some((there, way)), Some(arrival)) = (found, place.arrival()) else {
        return Ok(false);
    };
    let leads = format!(
        "t.\"{}\" = (SELECT \"{arrival}\" FROM {} WHERE id = $2)",
        way.column, place.table
    );
    waits(tx, there, &leads, id).await
}

/// Whether one of these rows, called `t`, waits for its result.
async fn waits(tx: &mut TenantTx, place: &Place, which: &str, id: Uuid) -> Result<bool> {
    let table = place.table;
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT FROM schemas.to_compute w JOIN {table} t ON t.id = w.record_id
                        WHERE w.target = $1 AND w.column_name IS NULL AND {which})
             OR EXISTS (SELECT FROM schemas.to_compute w JOIN {table} t
                            ON to_jsonb(t) ->> w.column_name = w.record_id::text
                        WHERE w.target = $1 AND w.column_name IS NOT NULL AND {which})"
    )))
    .bind(place.target)
    .bind(id)
    .fetch_one(tx.conn())
    .await?)
}

/// The records of a table that a field is worked out from, or that have some of its rows.
/// `asked` is the field, then the row that has it: `<id>:<id>`. None of them when whoever asks
/// does not see that row. The list still has to keep to those that they see.
async fn counted_by(tx: &mut TenantTx, table: &str, asked: &str) -> Result<HashSet<Uuid>> {
    let none = HashSet::new();
    let ids = asked.split_once(':');
    let ids =
        ids.and_then(|(field, row)| Some((field.parse::<Uuid>().ok()?, row.parse::<Uuid>().ok()?)));
    let Some((field, row)) = ids else {
        return Err(Error::NotFound);
    };
    let book = Book::read(tx).await?;
    let mut places = book.places.iter();
    let found = places.find_map(|place| {
        let mut fields = book.fields_of(place.target).iter();
        let field = fields.find(|one| one.id == field && one.archived_at.is_none())?;
        Some((place, formula::related(field.formula.as_deref()?)?))
    });
    let Some((place, related)) = found else {
        return Ok(none);
    };
    if seen(tx, &book, place.target, row).await?.is_none() {
        return Ok(none);
    }
    let Some((there, _)) = book.gathered(place, related) else {
        return Ok(none);
    };
    if there.home() != table || Masks::of(tx).await?.unseen().contains(there.table) {
        return Ok(none);
    }
    let Some(rows) = rows(tx, &book, place, related).await? else {
        return Ok(none);
    };
    let column = there.owner.map_or("id", |(column, _)| column);
    let ids: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT DISTINCT g.\"{column}\" FROM {}",
        rows.from
    )))
    .bind(row)
    .bind(rows.input)
    .fetch_all(tx.conn())
    .await?;
    Ok(ids.into_iter().collect())
}

/// Ids of the only records that a list can show, when it was asked to keep to some of them:
/// those that do not respect what a field asks, those that a calculated field comes from.
/// `others`: the tables of `table` whose fields can ask something.
pub async fn narrowed(
    tx: &mut TenantTx,
    table: &'static Table,
    others: &[&'static Table],
    off_rule: Option<Uuid>,
    counted: Option<&str>,
    archived: bool,
) -> Result<Option<Vec<Uuid>>> {
    let mut only: Option<HashSet<Uuid>> = None;
    if let Some(field) = off_rule {
        let mut tables = vec![table];
        tables.extend(others);
        tables.extend(linked::linked_to(tx, table).await?);
        let (found, _) = store::off_rule(tx, &tables, field, archived).await?;
        only = Some(found);
    }
    if let Some(asked) = counted {
        let found = counted_by(tx, table.name, asked).await?;
        only = Some(match only {
            Some(only) => only.intersection(&found).copied().collect(),
            None => found,
        });
    }
    Ok(only.map(|only| only.into_iter().collect()))
}

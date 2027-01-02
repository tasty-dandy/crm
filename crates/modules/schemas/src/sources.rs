//! The records that another one comes from: a field of this one leads to them, and has their
//! history told with its own. Nothing is copied: what happens there later shows here too.
//!
//! Nobody learns that there is a record that they do not see: it is left out, and so is what it
//! comes from.

use std::collections::{HashMap, HashSet};

use axum::extract::State;
use axum::routing::get;
use axum::{Extension, Router};
use crm_kernel::culture::Names;
use crm_kernel::events::{self, Event, Source};
use crm_kernel::http::{Json, Path};
use crm_kernel::records::RecordType;
use crm_kernel::{Context, Db, Error, Permission, Reason as Common, Result, TenantTx};
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::routes::Tables;
use crate::{Field, Reason, Table, links, named, own};

pub const TELLS: Names = Names::new(
    "Montrer aussi son historique",
    "Show its history too",
    "Mostrar también su historial",
    "Auch seinen Verlauf zeigen",
    "Mostra anche la sua cronologia",
);

/// Those that a history tells of at most, the closest ones first.
const MAX_SOURCES: usize = 200;

/// Whether the fields of a table can tell the history of what they lead to: those of the
/// records themselves, and not of the rows linked to them, which have no history of their own.
pub fn takes(table: Option<&Table>) -> bool {
    table.is_some_and(|table| table.owner.is_none())
}

/// Refuses this setting for a field that leads to no record.
pub fn check(table: Option<&Table>, target: Option<&str>, tells: bool) -> Result<()> {
    let leads = target.is_some_and(|target| named::named(target).is_none());
    if tells && !(leads && takes(table)) {
        return Err(Error::invalid(Reason::RuleMismatch).on("tells_history"));
    }
    Ok(())
}

/// A field that leads to what its records come from.
struct Way {
    from: RecordType,
    to: RecordType,
    field: Field,
}

impl Way {
    /// Every one of them, but for what is archived.
    async fn all(tx: &mut TenantTx) -> Result<Vec<Self>> {
        let fields: Vec<(String, Field)> = {
            #[derive(sqlx::FromRow)]
            struct Row {
                of: String,
                #[sqlx(flatten)]
                field: Field,
            }
            let rows: Vec<Row> = sqlx::query_as(
                "SELECT s.target AS of, f.* FROM schemas.fields f
                 JOIN schemas.schemas s ON s.id = f.schema_id
                 WHERE f.tells_history AND f.archived_at IS NULL AND s.target IS NOT NULL
                 ORDER BY f.position, f.id",
            )
            .fetch_all(tx.conn())
            .await?;
            rows.into_iter().map(|row| (row.of, row.field)).collect()
        };
        if fields.is_empty() {
            return Ok(Vec::new());
        }
        let records = tx.records().await?;
        let with = |target: &str| {
            let mut records = records.iter();
            let is = |record: &&RecordType| {
                let properties = record.object.properties.as_ref();
                properties.is_some_and(|properties| properties.target == target)
            };
            records.find(is).cloned()
        };
        let ways = fields.into_iter().filter_map(|(of, field)| {
            let (from, to) = (with(&of)?, with(field.target.as_deref()?)?);
            Some(Self { from, to, field })
        });
        Ok(ways.collect())
    }

    /// What these records lead to, or, the other way round, those that lead to them.
    async fn follow(&self, tx: &mut TenantTx, ids: &[Uuid], back: bool) -> Result<Vec<Uuid>> {
        let table = self.from.object.table;
        let (from, here, there) = match self.field.values_table(table) {
            Some(values) => (values, "parent_id".to_owned(), "value".to_owned()),
            None => {
                let column = self.field.column_name.as_deref().unwrap_or_default();
                (table.to_owned(), "id".to_owned(), format!("\"{column}\""))
            }
        };
        let (here, there) = match back {
            true => (there, here),
            false => (here, there),
        };
        // These names only come from the code, or were checked when the field was made.
        Ok(sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT DISTINCT {there} FROM {from}
             WHERE {here} = ANY ($1) AND {there} IS NOT NULL LIMIT {MAX_SOURCES}"
        )))
        .bind(ids)
        .fetch_all(tx.conn())
        .await?)
    }
}

fn target_of(record: &RecordType) -> &'static str {
    (record.object.properties.as_ref()).map_or(record.object.table, |own| own.target)
}

/// The records that this one comes from, those that they come from, and so on. Only those that
/// whoever asks sees.
async fn of(tx: &mut TenantTx, object: &str, id: Uuid) -> Result<Vec<Source>> {
    let ways = Way::all(tx).await?;
    let mut known = HashSet::from([id]);
    let mut found: Vec<Source> = Vec::new();
    let mut last: HashMap<&str, Vec<Uuid>> = HashMap::from([(object, vec![id])]);
    while !last.is_empty() && !ways.is_empty() {
        let mut next: HashMap<&str, Vec<Uuid>> = HashMap::new();
        for way in &ways {
            let Some(ids) = last.get(way.from.object.name) else {
                continue;
            };
            let mut ids = way.follow(tx, ids, false).await?;
            // One that leads back here, however far, ends there.
            ids.retain(|id| !known.contains(id));
            let mut names = links::names(tx, &way.to, &ids).await?;
            for id in ids {
                if found.len() == MAX_SOURCES {
                    return Ok(found);
                }
                let Some(name) = names.remove(&id) else {
                    continue;
                };
                known.insert(id);
                found.push(Source {
                    object: way.to.object.name.to_owned(),
                    target: target_of(&way.to).to_owned(),
                    id,
                    name,
                });
                next.entry(way.to.object.name).or_default().push(id);
            }
        }
        last = next;
    }
    Ok(found)
}

/// What is asked of the history of a record.
#[derive(Debug, Deserialize)]
pub struct HistoryQuery {
    /// Id of the last event already read.
    before: Option<i64>,
    limit: Option<i64>,
    /// With that of the records that it comes from.
    #[serde(default)]
    sources: bool,
}

/// The history of a record that whoever asks was checked to see.
pub async fn history(
    tx: &mut TenantTx,
    object: &str,
    id: Uuid,
    asked: &HistoryQuery,
) -> Result<Vec<Event>> {
    let limit = asked.limit.unwrap_or(100);
    if !(1..=100).contains(&limit) {
        return Err(Error::invalid(Common::OutOfRange { min: 1, max: 100 }).on("limit"));
    }
    let sources = match asked.sources {
        true => of(tx, object, id).await?,
        false => Vec::new(),
    };
    events::history_of(tx, id, &sources, asked.before, limit).await
}

/// The same by pages, with how many events there are in all.
pub async fn history_page(
    tx: &mut TenantTx,
    object: &str,
    id: Uuid,
    sources: bool,
    page: crm_kernel::views::Page,
) -> Result<(Vec<Event>, i64)> {
    let sources = match sources {
        true => of(tx, object, id).await?,
        false => Vec::new(),
    };
    events::history_page(tx, id, &sources, page).await
}

pub fn routes() -> Router<Db> {
    Router::new().route("/sources/{target}/{id}", get(around))
}

/// A record that comes from another one.
#[derive(Serialize, TS)]
#[ts(export, rename = "RecordGiven")]
struct Given {
    /// Name of its properties in the schemas.
    target: String,
    /// What one of its object is called.
    one: Names,
    id: Uuid,
    name: String,
    archived: bool,
}

/// Where a record comes from, and what came from it.
#[derive(Serialize, TS)]
#[ts(export)]
struct RecordSources {
    /// Those whose history can be told with its own.
    from: Vec<Source>,
    gave: Vec<Given>,
}

async fn around(
    State(db): State<Db>,
    Extension(known): Tables,
    ctx: Context,
    Path((target, id)): Path<(String, Uuid)>,
) -> Result<Json<RecordSources>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let tables = own::tables(&mut tx, known).await?;
    if !tables
        .iter()
        .any(|one| takes(Some(one)) && one.target == target)
    {
        return Err(Error::NotFound);
    }
    let records = tx.records().await?;
    let record = records.iter().find(|record| target_of(record) == target);
    let record = record.ok_or(Error::NotFound)?;
    if links::names(&mut tx, record, &[id]).await?.is_empty() {
        return Err(Error::NotFound);
    }
    let from = of(&mut tx, record.object.name, id).await?;
    let mut gave = Vec::new();
    let mut told = HashSet::from([id]);
    for way in Way::all(&mut tx).await? {
        if way.to.object.name != record.object.name {
            continue;
        }
        let ids = way.follow(&mut tx, &[id], true).await?;
        let seen = links::seen_of(&mut tx, &way.from, links::Asked::Ids(&ids)).await?;
        for one in seen {
            if told.insert(one.id) {
                gave.push(Given {
                    target: target_of(&way.from).to_owned(),
                    one: way.from.object.names,
                    id: one.id,
                    name: one.name,
                    archived: one.archived,
                });
            }
        }
    }
    Ok(Json(RecordSources { from, gave }))
}

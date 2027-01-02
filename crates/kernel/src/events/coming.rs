//! What will leave by itself, as shown to the administrators: the agenda, the nearest
//! first. The modules describe what they planned, see [`crate::Module::coming`]: nothing
//! here knows how.

use std::collections::{HashMap, HashSet};

use axum::Extension;
use axum::extract::State;
use chrono::{DateTime, NaiveDateTime, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{AssertSqlSafe, QueryBuilder};
use ts_rs::TS;
use uuid::Uuid;

use super::business::ModuleTold;
use super::failures::Known;
use super::journal::{Journal, MAX_PAGE, Title, out_of_range};
use super::reminders;
use crate::culture::{Labels, Names};
use crate::http::{Json, Query};
use crate::{Context, Db, Error, Permission, Result, TenantTx, timezone};

const PAGE: i64 = 50;

/// Something that is planned or paused.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Coming {
    /// Of the row of the agenda.
    pub id: Uuid,
    pub due_at: DateTime<Utc>,
    /// What [`super::plan`] or [`super::pause`] was given.
    pub rule_id: Uuid,
    pub object_id: Uuid,
}

/// What its module says of it.
#[derive(Clone, Debug)]
pub struct Told {
    /// The one of the [`Coming`].
    pub id: Uuid,
    /// Name of the event that leaves, or of what goes on.
    pub labels: Labels,
    /// The module of the tenant that has it.
    pub module: ModuleTold,
    /// Whose clocks tell when. None for those of the tenant.
    pub zone: Option<Tz>,
    /// Type of object of the setting that had it planned.
    pub setting: &'static str,
    /// None if that one is not there any more.
    pub setting_id: Option<Uuid>,
    /// Whatever else its screen shows.
    pub details: Value,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    due_at: DateTime<Utc>,
    kind: String,
    object_id: Uuid,
    object_type: Option<String>,
    rule_id: Option<Uuid>,
}

/// The last one already read. Two that leave together follow their ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cursor {
    due_at: DateTime<Utc>,
    id: Uuid,
}

impl Cursor {
    fn read(text: &str) -> Option<Self> {
        let (at, id) = text.split_once('_')?;
        Some(Self {
            due_at: DateTime::from_timestamp_micros(at.parse().ok()?)?,
            id: id.parse().ok()?,
        })
    }

    /// The database keeps no less than a microsecond.
    fn write(self) -> String {
        format!("{}_{}", self.due_at.timestamp_micros(), self.id)
    }
}

#[derive(Deserialize)]
pub(super) struct Filters {
    /// Type of the records.
    object: Option<String>,
    /// What leaves, as [`choices`] gives it.
    event: Option<String>,
    /// `next` of the page before.
    after: Option<String>,
    limit: Option<i64>,
}

/// Something that will leave by itself.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct ComingEvent {
    id: Uuid,
    due_at: DateTime<Utc>,
    /// The same, as the clocks of its time zone show it.
    #[ts(as = "String")]
    leaves: NaiveDateTime,
    timezone: String,
    /// `event.to_renew`, for instance.
    event: String,
    labels: Labels,
    object_type: Option<String>,
    object_names: Option<Names>,
    object_id: Uuid,
    /// Latest name of the record, even if it is gone.
    title: Option<Title>,
    /// The record is not there any more.
    gone: bool,
    module: Option<ModuleTold>,
    /// Type of object of the setting that had it planned: the screen of its module shows
    /// the details.
    setting: Option<&'static str>,
    /// None if this setting is not there any more.
    setting_id: Option<Uuid>,
    #[ts(type = "unknown")]
    details: Value,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct ComingEvents {
    items: Vec<ComingEvent>,
    /// To give as `after` for those that come next. None if there are no others.
    next: Option<String>,
    /// That of the tenant.
    timezone: String,
    /// A version of the settings is being applied: nothing leaves until it is.
    held: bool,
}

/// The nearest first.
pub(super) async fn list(
    State(db): State<Db>,
    Extension(known): Extension<std::sync::Arc<Known>>,
    ctx: Context,
    Query(filters): Query<Filters>,
) -> Result<Json<ComingEvents>> {
    let limit = filters.limit.unwrap_or(PAGE);
    if !(1..=MAX_PAGE).contains(&limit) {
        return Err(out_of_range(MAX_PAGE).on("limit"));
    }
    let read = |text: &String| Cursor::read(text).ok_or(Error::NotFound);
    let mut after = filters.after.as_ref().map(read).transpose()?;
    let mut journal = Journal::open(&db, &ctx, &known.catalogue).await?;
    let company = timezone::of_company(&mut journal.company).await?;
    let wanted = usize::try_from(limit).unwrap_or(usize::MAX);
    let mut items = Vec::new();
    // What no module knows is not shown: the page is then completed with what follows.
    while items.len() <= wanted {
        let rows = select(&filters, after, limit + 1)
            .build_query_as::<Row>()
            .fetch_all(journal.company.conn())
            .await?;
        let is_last = rows.len() <= wanted;
        after = rows.last().map(|row| Cursor {
            due_at: row.due_at,
            id: row.id,
        });
        items.extend(told(&mut journal, rows, company).await?);
        if is_last {
            break;
        }
    }
    let more = items.len() > wanted;
    items.truncate(wanted);
    let next = items.last().filter(|_| more).map(|last| Cursor {
        due_at: last.due_at,
        id: last.id,
    });
    let current = known.catalogue.of(&mut journal.company).await?;
    let here = present(&mut journal.company, &current, &items).await?;
    for item in &mut items {
        item.gone = !here.contains(&item.object_id);
    }
    Ok(Json(ComingEvents {
        items,
        next: next.map(Cursor::write),
        timezone: company.name().to_owned(),
        held: reminders::is_paused(&mut journal.company).await?,
    }))
}

fn select(filters: &Filters, after: Option<Cursor>, limit: i64) -> QueryBuilder<sqlx::Postgres> {
    let mut query = QueryBuilder::new(
        "SELECT id, due_at, kind, object_id, object_type, rule_id
         FROM kernel.reminders WHERE true",
    );
    if let Some(object) = &filters.object {
        query.push(" AND object_type = ").push_bind(object.clone());
    }
    if let Some(event) = &filters.event {
        query.push(" AND kind = ").push_bind(event.clone());
    }
    if let Some(after) = after {
        query.push(" AND (due_at, id) > (").push_bind(after.due_at);
        query.push(", ").push_bind(after.id).push(")");
    }
    query.push(" ORDER BY due_at, id LIMIT ").push_bind(limit);
    query
}

async fn told(journal: &mut Journal, rows: Vec<Row>, company: Tz) -> Result<Vec<ComingEvent>> {
    let planned: Vec<Coming> = rows
        .iter()
        .filter_map(|row| {
            Some(Coming {
                id: row.id,
                due_at: row.due_at,
                rule_id: row.rule_id?,
                object_id: row.object_id,
            })
        })
        .collect();
    let mut known: HashMap<Uuid, Told> = HashMap::new();
    if !planned.is_empty() {
        let settings = journal.company.settings();
        for module in settings.modules() {
            let told = module.coming(&mut journal.company, &planned).await?;
            known.extend(told.into_iter().map(|one| (one.id, one)));
        }
    }
    let named = rows.iter().filter_map(|row| {
        let object = journal.catalogue.object(row.object_type.as_deref()?)?;
        Some((object.name, row.object_id.to_string()))
    });
    let named: HashSet<_> = named.collect();
    let titles = journal.titles(named).await?;
    let told = rows.into_iter().filter_map(|row| {
        let object = row.object_type.as_deref();
        let object = object.and_then(|name| journal.catalogue.object(name));
        let told = known.remove(&row.id);
        let labels = match (&told, row.rule_id) {
            (Some(told), _) => told.labels.clone(),
            (None, Some(_)) => return None,
            // Asked for by the program itself.
            (None, None) => journal.catalogue.event(&row.kind)?.names.into(),
        };
        let zone = told.as_ref().and_then(|told| told.zone).unwrap_or(company);
        let (module, setting, setting_id, details) = match told {
            Some(told) => (
                Some(told.module),
                Some(told.setting),
                told.setting_id,
                told.details,
            ),
            None => (None, None, None, Value::Null),
        };
        Some(ComingEvent {
            id: row.id,
            due_at: row.due_at,
            leaves: row.due_at.with_timezone(&zone).naive_local(),
            timezone: zone.name().to_owned(),
            event: row.kind,
            labels,
            object_names: object.map(|object| object.names),
            title: object.and_then(|object| {
                let named = (object.name, row.object_id.to_string());
                titles.get(&named).cloned()
            }),
            object_type: row.object_type,
            object_id: row.object_id,
            gone: false,
            module,
            setting,
            setting_id,
            details,
        })
    });
    Ok(told.collect())
}

/// Ids of the records that are still there, archived or not.
async fn present(
    tx: &mut TenantTx,
    catalogue: &super::Catalogue,
    items: &[ComingEvent],
) -> Result<HashSet<Uuid>> {
    let mut by_type: HashMap<&str, Vec<Uuid>> = HashMap::new();
    for item in items {
        if let Some(object) = &item.object_type {
            by_type.entry(object).or_default().push(item.object_id);
        }
    }
    let mut here = HashSet::new();
    for (object, ids) in by_type {
        let Some(object) = catalogue.object(object) else {
            continue;
        };
        // Names only come from the code, or were checked when the tenant made the object.
        let found: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT {id} FROM {table} WHERE {id} = ANY ($1)",
            id = object.id,
            table = object.table,
        )))
        .bind(ids)
        .fetch_all(tx.conn())
        .await?;
        here.extend(found);
    }
    Ok(here)
}

/// What the filters can ask for: only what there is.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct ComingChoices {
    objects: Vec<String>,
    events: Vec<String>,
}

pub(super) async fn choices(State(db): State<Db>, ctx: Context) -> Result<Json<ComingChoices>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    Ok(Json(ComingChoices {
        objects: distinct(&mut tx, "object_type").await?,
        events: distinct(&mut tx, "kind").await?,
    }))
}

/// Goes from one to the next in the index, instead of reading the whole agenda.
async fn distinct(tx: &mut TenantTx, column: &'static str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "WITH RECURSIVE known AS (
             (SELECT {column} AS one FROM kernel.reminders WHERE {column} IS NOT NULL
              ORDER BY {column} LIMIT 1)
             UNION ALL
             SELECT (SELECT r.{column} FROM kernel.reminders r WHERE r.{column} > known.one
                     ORDER BY r.{column} LIMIT 1)
             FROM known WHERE known.one IS NOT NULL
         ) SELECT one FROM known WHERE one IS NOT NULL"
    )))
    .fetch_all(tx.conn())
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_starts_again_right_after_the_last_one_read() {
        let cursor = Cursor {
            due_at: "2027-01-04T07:00:00.123456Z".parse().unwrap(),
            id: Uuid::from_u128(7),
        };
        assert_eq!(Cursor::read(&cursor.write()), Some(cursor));
        for unreadable in [
            "",
            "_",
            "12",
            "x_00000000-0000-0000-0000-000000000007",
            "12_7",
        ] {
            assert_eq!(Cursor::read(unreadable), None, "{unreadable}");
        }
    }
}

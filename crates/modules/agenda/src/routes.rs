use std::collections::BTreeMap;

use axum::Router;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::routing::{get, put};
use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use crm_guards::Catalogue;
use crm_kernel::actions::Action;
use crm_kernel::culture::Labels;
use crm_kernel::http::{Json, Path};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, timezone};
use crm_presets::Fill;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::building::DateDeed;
use crate::choices::{self, Object};
use crate::rule::{DateRuleInput, Fills, Place, Rule, Side, State as Departed, Unit, WhenPast};
use crate::store;

/// Departures shown at once.
const PAGE: i64 = 25;

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/rules", get(list))
        .route("/rules/actions", get(actions))
        .route("/events/{event}/objects", get(objects))
        .route("/events/{event}/rules", axum::routing::post(create))
        .route("/rules/{id}", put(update).delete(delete))
        .route("/rules/{id}/departures", get(departures))
}

/// A date that has an event leave.
#[derive(Serialize, TS)]
#[ts(export, rename = "DateRule")]
struct RuleView {
    id: Uuid,
    /// Key of the event.
    event: String,
    object: String,
    /// One of these records.
    one: Option<Labels>,
    /// Key of their date, and its name.
    field: String,
    labels: Labels,
    amount: i32,
    unit: Unit,
    side: Side,
    at: String,
    timezone: Option<Place>,
    guard: Option<String>,
    when_past: WhenPast,
    #[ts(as = "BTreeMap<String, Fill>")]
    values: Fills,
    version: i32,
}

/// With the names of today.
fn view(catalogue: &Catalogue, rule: Rule) -> RuleView {
    let labels = choices::dates(catalogue, &rule.object).find(|date| date.key == rule.field);
    let labels = labels.map(|date| date.labels.clone());
    RuleView {
        one: (catalogue.record(&rule.object).ok()).map(|record| record.object.names.into()),
        labels: labels.unwrap_or_else(|| rule.labels.clone()),
        timezone: rule.place(),
        id: rule.id,
        event: rule.event,
        object: rule.object,
        field: rule.field,
        amount: rule.amount,
        unit: rule.unit,
        side: rule.side,
        at: rule.at,
        guard: rule.guard,
        when_past: rule.when_past,
        values: rule.values,
        version: rule.version,
    }
}

/// Every member can read them, as the other settings.
async fn list(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<RuleView>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let rules = store::all(&mut tx).await?;
    let catalogue = Catalogue::load(&mut tx).await?;
    let views = rules.into_iter().map(|rule| view(&catalogue, rule));
    Ok(Json(views.collect()))
}

/// The same for each date.
async fn actions(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Action<DateDeed>>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let lock = crm_schemas::module_lock(&mut tx).await?;
    let all = [DateDeed::Add, DateDeed::Change, DateDeed::Delete];
    let all = all.map(|one| Action::new(one, one.names(), lock.as_ref()));
    Ok(Json(all.into()))
}

/// The records that can have an event leave, with all that a rule can use of them.
async fn objects(
    State(db): State<Db>,
    ctx: Context,
    Path(event): Path<String>,
) -> Result<Json<Vec<Object>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let (event, fields) = store::event(&mut tx, &event).await?;
    let fields: Vec<_> = fields.active_fields().collect();
    Ok(Json(choices::all(&mut tx, &event, &fields).await?))
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Path(event): Path<String>,
    Json(input): Json<DateRuleInput>,
) -> Result<(StatusCode, Json<RuleView>)> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    let created = store::create(&mut tx, &event, input).await?;
    let view = view(&Catalogue::load(&mut tx).await?, created);
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(view)))
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct DateRuleUpdate {
    /// The one that was read.
    version: i32,
    rule: DateRuleInput,
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<DateRuleUpdate>,
) -> Result<Json<RuleView>> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    let saved = store::update(&mut tx, id, input.version, input.rule).await?;
    let view = view(&Catalogue::load(&mut tx).await?, saved);
    tx.commit().await?;
    Ok(Json(view))
}

async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    store::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    offset: i64,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct Departures {
    /// False for whoever does not see these records at all.
    visible: bool,
    /// The records that were there before the rule are still being looked at.
    filling: bool,
    /// What leaves first, then what does not. Only of the records that the person sees.
    items: Vec<Departure>,
    /// Whether there are others after them.
    more: bool,
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct Departure {
    /// Of the record.
    id: Uuid,
    name: String,
    /// Its date.
    #[ts(as = "String")]
    day: NaiveDate,
    state: Departed,
    #[serde(skip)]
    due_at: DateTime<Utc>,
    /// When it leaves, or would have, as the clocks of its time zone show it.
    #[ts(as = "String")]
    #[sqlx(skip)]
    leaves: NaiveDateTime,
    timezone: String,
    /// Of one that was too late: someone had just typed the date.
    typed: bool,
    /// Why the event was refused, as an error of the API.
    #[ts(type = "Record<string, unknown> | null")]
    reason: Option<Value>,
    /// When the date changed last, if it did.
    moved_at: Option<DateTime<Utc>>,
}

async fn departures(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(page): Query<Page>,
) -> Result<Json<Departures>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let rule = store::find(&mut tx, id).await?;
    let filling = is_filling(&mut tx, id).await?;
    let catalogue = Catalogue::load(&mut tx).await?;
    let record = catalogue.record(&rule.object).map_err(Error::conflict)?;
    if !tx.allows(record.table.read) {
        return Ok(Json(Departures {
            visible: false,
            filling,
            items: Vec::new(),
            more: false,
        }));
    }
    let object = record.object;
    let seen = catalogue.seen(object.table, "r");
    let seen = seen.map_or(String::new(), |seen| format!("AND {seen}"));
    let archived = match object.archivable {
        true => "AND r.archived_at IS NULL",
        false => "",
    };
    let title: Vec<_> = object.title.iter().map(|one| format!("r.{one}")).collect();
    let title = title.join(", ");
    // Names only come from the code, or were checked: see `Object::table`.
    let mut items: Vec<Departure> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT r.id, concat_ws(' ', {title}) AS name, d.day, d.state, d.due_at, d.timezone,
                d.typed, d.reason, d.moved_at
         FROM agenda.departures d JOIN {} r ON r.id = d.object_id
         WHERE d.rule_id = $1 AND d.state <> 'sent' {archived} {seen}
         ORDER BY d.state <> 'planned', CASE WHEN d.state = 'planned' THEN d.due_at END,
                  d.due_at DESC, r.id
         LIMIT $2 OFFSET $3",
        object.table
    )))
    .bind(id)
    .bind(PAGE + 1)
    .bind(page.offset.max(0))
    .fetch_all(tx.conn())
    .await?;
    let more = items.len() > usize::try_from(PAGE).unwrap_or(usize::MAX);
    if more {
        items.pop();
    }
    for item in &mut items {
        let zone = timezone::named(&item.timezone)?;
        item.leaves = item.due_at.with_timezone(&zone).naive_local();
    }
    Ok(Json(Departures {
        visible: true,
        filling,
        items,
        more,
    }))
}

async fn is_filling(tx: &mut TenantTx, id: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT NOT EXISTS (SELECT FROM agenda.rules r JOIN agenda.fills f ON f.rule_id = r.id
                            WHERE r.id = $1 AND f.done AND f.basis = agenda.basis(r))",
    )
    .bind(id)
    .fetch_one(tx.conn())
    .await?)
}

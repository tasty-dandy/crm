use std::collections::BTreeMap;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use chrono::{DateTime, Utc};
use crm_guards::Narrowing;
use crm_kernel::events::{self, Event};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::measures::Measure;
use crm_kernel::{Context, Db, Error, Permission, Reason, Result, TenantTx};
use crm_schemas::{Creating, Own};
use serde::de::IntoDeserializer;
use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::model::{Detail, Extended, Input, Record};
use crate::store::{self, Sort};

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/{module}/{object}", get(list).post(create))
        .route("/{module}/{object}/{id}", get(detail).put(update))
        .route("/{module}/{object}/{id}/archive", post(archive))
        .route("/{module}/{object}/{id}/restore", post(restore))
        .route("/{module}/{object}/{id}/delivered", post(take_back))
        .route("/{module}/{object}/{id}/history", get(history))
}

/// Keys of the module and of the object.
type Of = (String, String);
type One = (String, String, Uuid);

#[derive(Clone, Copy)]
enum To {
    Read,
    Write,
    Archive,
}

/// The transaction, for those who may do this with the records of the object.
async fn begin(
    db: &Db,
    ctx: &Context,
    (module, object): (&str, &str),
    to: To,
) -> Result<(TenantTx, &'static Own)> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let own = store::object(&mut tx, module, object).await?;
    let [read, write, archive, _] = own.object.permissions;
    ctx.require(match to {
        To::Read => read,
        To::Write => write,
        To::Archive => archive,
    })?;
    Ok((tx, own))
}

#[derive(Deserialize)]
struct ListQuery {
    search: Option<String>,
    assigned_user_id: Option<Uuid>,
    /// Only those with a value that does not respect what this property asks.
    off_rule: Option<Uuid>,
    /// Key of a guard that they meet.
    guard: Option<String>,
    /// `true` lists archived records instead of active ones.
    #[serde(default)]
    archived: bool,
    #[serde(default, deserialize_with = "sort")]
    sort: Sort,
    #[serde(default)]
    descending: bool,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

/// The usual one after something measured: see [`Narrowing`].
fn sort<'de, D: Deserializer<'de>>(given: D) -> std::result::Result<Sort, D::Error> {
    let given = String::deserialize(given)?;
    match Measure::is_one(&given) {
        true => Ok(Sort::default()),
        false => Sort::deserialize(given.into_deserializer()),
    }
}

#[derive(Serialize, TS)]
#[ts(export, rename = "OwnRecordPage")]
struct Page {
    items: Vec<Extended>,
    total: i64,
}

async fn list(
    State(db): State<Db>,
    ctx: Context,
    Path((module, object)): Path<Of>,
    Query(query): Query<ListQuery>,
    Query(all): Query<BTreeMap<String, String>>,
) -> Result<Json<Page>> {
    let limit = query.limit.unwrap_or(50);
    if !(1..=200).contains(&limit) || query.offset < 0 {
        return Err(Error::invalid(Reason::OutOfRange { min: 1, max: 200 }).on("limit"));
    }
    let search = query.search.map(|s| s.trim().to_owned());
    if search.as_ref().is_some_and(|s| s.contains('\0')) {
        return Err(Error::invalid(Reason::ForbiddenCharacter).on("search"));
    }
    let filter = store::Filter {
        search: search.filter(|s| !s.is_empty()),
        assigned_user_id: query.assigned_user_id,
        off_rule: query.off_rule,
        narrowing: Narrowing::read(query.guard, &all),
        people: crm_schemas::people_asked(&all),
        archived: query.archived,
        sort: query.sort,
        descending: query.descending,
        limit,
        offset: query.offset,
    };
    let (mut tx, own) = begin(&db, &ctx, (&module, &object), To::Read).await?;
    let (items, total) = store::list(&mut tx, &ctx, own, &filter).await?;
    Ok(Json(Page { items, total }))
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Path((module, object)): Path<Of>,
    Query(creating): Query<Creating>,
    Json(input): Json<Input>,
) -> Result<(StatusCode, Json<Extended>)> {
    let (mut tx, own) = begin(&db, &ctx, (&module, &object), To::Write).await?;
    let record = store::create(&mut tx, own, input).await?;
    crm_schemas::created(&mut tx, own.table.name, record.record.id, creating, &[]).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(record)))
}

#[derive(Deserialize)]
struct DetailQuery {
    /// Shows the record as it was at that time.
    at: Option<DateTime<Utc>>,
}

async fn detail(
    State(db): State<Db>,
    ctx: Context,
    Path((module, object, id)): Path<One>,
    Query(query): Query<DetailQuery>,
) -> Result<Json<Detail>> {
    let (mut tx, own) = begin(&db, &ctx, (&module, &object), To::Read).await?;
    let (record, specializations) = match query.at {
        Some(at) => (
            store::get_at(&mut tx, own, id, at).await?,
            crm_schemas::specializations_at(&mut tx, &own.table, id, at).await?,
        ),
        None => (
            store::get_extended(&mut tx, own, id).await?,
            crm_schemas::specializations(&mut tx, &own.table, id).await?,
        ),
    };
    Ok(Json(Detail {
        record,
        specializations,
    }))
}

/// The version is the one the client last read.
#[derive(Deserialize, TS)]
#[ts(export, rename = "OwnRecordUpdate")]
struct UpdateBody {
    version: i32,
    record: Input,
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path((module, object, id)): Path<One>,
    Json(body): Json<UpdateBody>,
) -> Result<Json<Extended>> {
    let (mut tx, own) = begin(&db, &ctx, (&module, &object), To::Read).await?;
    let [_, write, ..] = own.object.permissions;
    ctx.require(crm_schemas::edit_needs(&mut tx, own.table.target, write).await?)?;
    let needs = Some(write);
    let record = store::update(&mut tx, own, id, body.version, body.record, needs).await?;
    tx.commit().await?;
    Ok(Json(record))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "OwnRecordTakenBack")]
struct TakenBack {
    version: i32,
}

/// The record is again what its module says.
async fn take_back(
    State(db): State<Db>,
    ctx: Context,
    Path((module, object, id)): Path<One>,
    Json(body): Json<TakenBack>,
) -> Result<Json<Extended>> {
    let (mut tx, own) = begin(&db, &ctx, (&module, &object), To::Write).await?;
    let record = store::take_back(&mut tx, own, id, body.version).await?;
    tx.commit().await?;
    Ok(Json(record))
}

async fn archive(db: State<Db>, ctx: Context, one: Path<One>) -> Result<Json<Record>> {
    set_archived(db, ctx, one, true).await
}

async fn restore(db: State<Db>, ctx: Context, one: Path<One>) -> Result<Json<Record>> {
    set_archived(db, ctx, one, false).await
}

async fn set_archived(
    State(db): State<Db>,
    ctx: Context,
    Path((module, object, id)): Path<One>,
    archived: bool,
) -> Result<Json<Record>> {
    let (mut tx, own) = begin(&db, &ctx, (&module, &object), To::Archive).await?;
    let record = store::set_archived(&mut tx, own, id, archived).await?;
    tx.commit().await?;
    Ok(Json(record))
}

#[derive(Deserialize)]
struct HistoryQuery {
    /// Id of the last event already read.
    before: Option<i64>,
    limit: Option<i64>,
}

async fn history(
    State(db): State<Db>,
    ctx: Context,
    Path((module, object, id)): Path<One>,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<Vec<Event>>> {
    let limit = query.limit.unwrap_or(100);
    if !(1..=100).contains(&limit) {
        return Err(Error::invalid(Reason::OutOfRange { min: 1, max: 100 }).on("limit"));
    }
    let (mut tx, own) = begin(&db, &ctx, (&module, &object), To::Read).await?;
    store::get(&mut tx, own, id).await?;
    Ok(Json(
        events::history(&mut tx, id, query.before, limit).await?,
    ))
}

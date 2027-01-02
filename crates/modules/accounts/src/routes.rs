use std::collections::BTreeMap;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use chrono::{DateTime, Utc};
use crm_kernel::events::{self, Event};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Error, Reason, Result};
use crm_schemas::{Creating, Heirs, Specialization};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::model::{Account, AccountInput, AddressInput, ExtendedAccount, ExtendedAddress};
use crate::{
    ADDRESS_TYPES, ADDRESSES, ARCHIVE, INDUSTRIES, LEGAL_FORMS, READ, Status, TABLE, WRITE, store,
};

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(list).post(create))
        .nest("/address-types", ADDRESS_TYPES.routes())
        .nest("/industries", INDUSTRIES.routes())
        .nest("/legal-forms", LEGAL_FORMS.routes())
        .route("/{id}", get(detail).put(update))
        .route("/{id}/archive", post(archive))
        .route("/{id}/restore", post(restore))
        .route("/{id}/history", get(history))
        .route("/{id}/addresses", post(add_address))
        .route(
            "/{id}/addresses/{address_id}",
            put(update_address).delete(remove_address),
        )
}

#[derive(Deserialize)]
struct ListQuery {
    search: Option<String>,
    status: Option<Status>,
    assigned_user_id: Option<Uuid>,
    /// Also gives the accounts of the industries below it.
    industry: Option<String>,
    /// Only those with a value that does not respect what this property asks.
    off_rule: Option<Uuid>,
    /// Only those that a calculated field comes from: the field, then its record.
    counted_by: Option<String>,
    /// Key of a guard that they meet.
    guard: Option<String>,
    /// `true` lists archived accounts instead of active ones.
    #[serde(default)]
    archived: bool,
    /// A calculated field: `extended.revenue`.
    sort: Option<String>,
    #[serde(default)]
    descending: bool,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "AccountPage")]
struct Page {
    items: Vec<Account>,
    total: i64,
}

async fn list(
    State(db): State<Db>,
    ctx: Context,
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
        status: query.status,
        assigned_user_id: query.assigned_user_id,
        industry: query.industry,
        off_rule: query.off_rule,
        counted_by: query.counted_by,
        by: crm_schemas::by_field(query.sort.as_deref(), query.descending),
        guard: query.guard,
        people: crm_schemas::people_asked(&all),
        archived: query.archived,
        limit,
        offset: query.offset,
    };
    let mut tx = db.begin(&ctx, READ).await?;
    let (items, total) = store::list(&mut tx, &ctx, &filter).await?;
    Ok(Json(Page { items, total }))
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Query(creating): Query<Creating>,
    Json(input): Json<AccountInput>,
) -> Result<(StatusCode, Json<ExtendedAccount>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let account = store::create(&mut tx, input).await?;
    crm_schemas::created(&mut tx, TABLE.name, account.account.id, creating, &[]).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(account)))
}

#[derive(Serialize, TS)]
#[ts(export, rename = "AccountDetail")]
struct Detail {
    #[serde(flatten)]
    account: ExtendedAccount,
    addresses: Vec<ExtendedAddress>,
    specializations: Vec<Specialization>,
}

#[derive(Deserialize)]
struct DetailQuery {
    /// Shows the record as it was at that time.
    at: Option<DateTime<Utc>>,
}

async fn detail(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(query): Query<DetailQuery>,
) -> Result<Json<Detail>> {
    let mut tx = db.begin(&ctx, READ).await?;
    if let Some(at) = query.at {
        let (account, addresses) = store::get_at(&mut tx, id, at).await?;
        let specializations = crm_schemas::specializations_at(&mut tx, &TABLE, id, at).await?;
        return Ok(Json(Detail {
            account,
            addresses,
            specializations,
        }));
    }
    let account = store::get_extended(&mut tx, id).await?;
    let addresses = store::addresses(&mut tx, id).await?;
    Ok(Json(Detail {
        account,
        addresses,
        specializations: crm_schemas::specializations(&mut tx, &TABLE, id).await?,
    }))
}

/// The version is the one the client last read.
#[derive(Deserialize, TS)]
#[ts(export, rename = "AccountUpdate")]
struct UpdateBody {
    version: i32,
    account: AccountInput,
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateBody>,
) -> Result<Json<ExtendedAccount>> {
    let mut tx = db.begin(&ctx, READ).await?;
    ctx.require(crm_schemas::edit_needs(&mut tx, TABLE.target, WRITE).await?)?;
    let needs = Some(WRITE);
    let account = store::update(&mut tx, id, body.version, body.account, needs).await?;
    tx.commit().await?;
    Ok(Json(account))
}

async fn archive(db: State<Db>, ctx: Context, id: Path<Uuid>) -> Result<Json<Account>> {
    set_archived(db, ctx, id, true).await
}

async fn restore(db: State<Db>, ctx: Context, id: Path<Uuid>) -> Result<Json<Account>> {
    set_archived(db, ctx, id, false).await
}

async fn set_archived(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    archived: bool,
) -> Result<Json<Account>> {
    let mut tx = db.begin(&ctx, ARCHIVE).await?;
    let account = store::set_archived(&mut tx, id, archived).await?;
    tx.commit().await?;
    Ok(Json(account))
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
    Path(id): Path<Uuid>,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<Vec<Event>>> {
    let limit = query.limit.unwrap_or(100);
    if !(1..=100).contains(&limit) {
        return Err(Error::invalid(Reason::OutOfRange { min: 1, max: 100 }).on("limit"));
    }
    let mut tx = db.begin(&ctx, READ).await?;
    store::get(&mut tx, id).await?;
    Ok(Json(
        events::history(&mut tx, id, query.before, limit).await?,
    ))
}

async fn add_address(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<AddressInput>,
) -> Result<(StatusCode, Json<ExtendedAddress>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let address = store::add_address(&mut tx, id, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(address)))
}

async fn update_address(
    State(db): State<Db>,
    ctx: Context,
    Path((id, address_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<AddressInput>,
) -> Result<Json<ExtendedAddress>> {
    let mut tx = db.begin(&ctx, READ).await?;
    ctx.require(crm_schemas::edit_needs(&mut tx, ADDRESSES.target, WRITE).await?)?;
    let address = store::update_address(&mut tx, (id, address_id), input, Some(WRITE)).await?;
    tx.commit().await?;
    Ok(Json(address))
}

async fn remove_address(
    State(db): State<Db>,
    ctx: Context,
    Path((id, address_id)): Path<(Uuid, Uuid)>,
    Query(query): Query<BTreeMap<String, String>>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    store::remove_address(&mut tx, id, address_id, &Heirs::asked(&query)?).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

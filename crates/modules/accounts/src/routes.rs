use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use chrono::{DateTime, Utc};
use crm_kernel::events::{self, Event};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Error, Result};
use crm_schemas::Schema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::model::{Account, AccountInput, Address, AddressInput, ExtendedAccount};
use crate::store;
use crate::{ARCHIVE, READ, Status, WRITE};

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/schema", put(ensure_schema))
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
    /// `true` lists archived accounts instead of active ones.
    #[serde(default)]
    archived: bool,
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
) -> Result<Json<Page>> {
    let limit = query.limit.unwrap_or(50);
    if !(1..=200).contains(&limit) || query.offset < 0 {
        return Err(Error::invalid(
            "limit doit être entre 1 et 200, offset positif",
        ));
    }
    let search = query.search.map(|s| s.trim().to_owned());
    if search.as_ref().is_some_and(|s| s.contains('\0')) {
        return Err(Error::invalid("search : caractère interdit"));
    }
    let filter = store::Filter {
        search: search.filter(|s| !s.is_empty()),
        status: query.status,
        assigned_user_id: query.assigned_user_id,
        archived: query.archived,
        limit,
        offset: query.offset,
    };
    let mut tx = db.begin(&ctx, READ).await?;
    let (items, total) = store::list(&mut tx, &filter).await?;
    Ok(Json(Page { items, total }))
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<AccountInput>,
) -> Result<(StatusCode, Json<ExtendedAccount>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let account = store::create(&mut tx, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(account)))
}

#[derive(Serialize, TS)]
#[ts(export, rename = "AccountDetail")]
struct Detail {
    #[serde(flatten)]
    account: ExtendedAccount,
    addresses: Vec<Address>,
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
        return Ok(Json(Detail { account, addresses }));
    }
    let account = store::get_extended(&mut tx, id).await?;
    let addresses = store::addresses(&mut tx, id).await?;
    Ok(Json(Detail { account, addresses }))
}

/// Returns the schema of the custom properties of accounts, creating it the
/// first time. Its properties are then managed under `/api/schemas/{id}`.
async fn ensure_schema(State(db): State<Db>, ctx: Context) -> Result<Json<Schema>> {
    let mut tx = db.begin(&ctx, crm_schemas::WRITE).await?;
    let schema = crm_schemas::ensure(&mut tx, store::TARGET, "Sociétés").await?;
    tx.commit().await?;
    Ok(Json(schema))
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
    let mut tx = db.begin(&ctx, WRITE).await?;
    let account = store::update(&mut tx, id, body.version, body.account).await?;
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
        return Err(Error::invalid("limit doit être entre 1 et 100"));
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
) -> Result<(StatusCode, Json<Address>)> {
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
) -> Result<Json<Address>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let address = store::update_address(&mut tx, id, address_id, input).await?;
    tx.commit().await?;
    Ok(Json(address))
}

async fn remove_address(
    State(db): State<Db>,
    ctx: Context,
    Path((id, address_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    store::remove_address(&mut tx, id, address_id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

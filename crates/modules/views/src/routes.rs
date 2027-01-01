use axum::Router;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::{any, get};
use crm_kernel::culture::Labels;
use crm_kernel::deeds::Place;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Permission, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

use crate::Program;
use crate::calls::{self, Chosen, Opening};
use crate::contract::{Action, Doing, Done, Record, Records, View, Views};
use crate::listing::{self, ListingView};
use crate::{deeds, mcp};

pub fn for_screens() -> Router<Db> {
    Router::new()
        .route("/{object}", get(of_object))
        .route("/{object}/actions", get(actions_of_list))
        .route("/{object}/actions/create", get(new_record))
        .route("/{object}/records/{id}/actions", get(actions_of_record))
}

/// A button of a screen. It is there for everyone: without the right, it says so.
#[derive(Serialize, TS)]
#[ts(export)]
struct ScreenAction {
    key: String,
    names: Labels,
    /// Why it cannot be done now, as in a refusal. `None` if it can.
    #[ts(type = "{ reason: string } | null")]
    off: Option<Map<String, Value>>,
}

async fn actions(
    db: &Db,
    ctx: &Context,
    object: &str,
    id: Option<Uuid>,
) -> Result<Vec<ScreenAction>> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let place = Place::of(&mut tx, object, id).await?;
    let deeds = deeds::at(&mut tx, &place).await?;
    let told = deeds.into_iter().map(|deed| ScreenAction {
        off: deed.off.map(|error| error.told()),
        key: deed.key,
        names: deed.names,
    });
    Ok(told.collect())
}

async fn actions_of_list(
    State(db): State<Db>,
    ctx: Context,
    Path(object): Path<String>,
) -> Result<Json<Vec<ScreenAction>>> {
    Ok(Json(actions(&db, &ctx, &object, None).await?))
}

async fn actions_of_record(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id)): Path<(String, Uuid)>,
) -> Result<Json<Vec<ScreenAction>>> {
    Ok(Json(actions(&db, &ctx, &object, Some(id)).await?))
}

/// What the form of a new record starts with, before any preset.
#[derive(Serialize, TS)]
#[ts(export)]
struct NewRecord {
    /// By the key of each field.
    #[ts(type = "Record<string, unknown>")]
    usual: Map<String, Value>,
}

async fn new_record(
    State(db): State<Db>,
    ctx: Context,
    Path(object): Path<String>,
) -> Result<Json<NewRecord>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let place = Place::of(&mut tx, &object, None).await?;
    let usual = crm_schemas::usual(&mut tx, &place.record).await?;
    Ok(Json(NewRecord { usual }))
}

#[derive(Deserialize)]
struct Arranged {
    /// What the settings of a page have, between commas.
    columns: Option<String>,
}

/// Every member can read it, like the definition of the properties.
async fn of_object(
    State(db): State<Db>,
    ctx: Context,
    Path(object): Path<String>,
    Query(chosen): Query<Arranged>,
) -> Result<Json<ListingView>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let chosen = chosen.columns.map(|all| {
        let keys = all.split(',').map(str::to_owned);
        keys.collect::<Vec<_>>()
    });
    let listing = listing::listing(&mut tx, &object, chosen.as_deref()).await?;
    Ok(Json(listing.into()))
}

/// Each address is in the contract: see [`crate::openapi`]. That of agents has its own
/// way to tell what it does: see [`mcp`].
pub fn for_programs(program: Program) -> Router<Db> {
    Router::new()
        .route("/views", get(all))
        .route("/views/{view}", get(describe))
        .route("/views/{view}/records", get(records))
        .route("/views/{view}/records/{key}", get(open))
        .route(
            "/views/{view}/actions/{action}",
            get(of_view).post(do_of_view),
        )
        .route(
            "/views/{view}/records/{key}/actions/{action}",
            get(of_record).post(do_of_record),
        )
        .route("/mcp", any(mcp::serve))
        .layer(axum::Extension(program))
}

async fn all(State(db): State<Db>, ctx: Context, headers: HeaderMap) -> Result<Json<Views>> {
    Ok(Json(calls::all(&db, &ctx, &headers).await?))
}

async fn describe(
    State(db): State<Db>,
    ctx: Context,
    headers: HeaderMap,
    Path(view): Path<String>,
) -> Result<Json<View>> {
    Ok(Json(calls::describe(&db, &ctx, &headers, &view).await?))
}

async fn records(
    State(db): State<Db>,
    ctx: Context,
    headers: HeaderMap,
    Path(view): Path<String>,
    Query(parameters): Query<Vec<(String, String)>>,
) -> Result<Json<Records>> {
    let records = calls::records(&db, &ctx, &headers, &view, parameters).await?;
    Ok(Json(records))
}

async fn open(
    State(db): State<Db>,
    axum::Extension(program): axum::Extension<Program>,
    ctx: Context,
    headers: HeaderMap,
    Path((view, key)): Path<(String, String)>,
    Query(opening): Query<Opening>,
) -> Result<Json<Record>> {
    let record = calls::open(&db, &ctx, &headers, program, &view, &key, opening).await?;
    Ok(Json(record))
}

async fn of_view(
    State(db): State<Db>,
    axum::Extension(program): axum::Extension<Program>,
    ctx: Context,
    headers: HeaderMap,
    Path((view, action)): Path<(String, String)>,
) -> Result<Json<Action>> {
    let chosen = Chosen {
        view: &view,
        key: None,
        action: &action,
    };
    let action = calls::describe_action(&db, &ctx, &headers, program, chosen, &Map::new()).await?;
    Ok(Json(action))
}

async fn do_of_view(
    State(db): State<Db>,
    axum::Extension(program): axum::Extension<Program>,
    ctx: Context,
    headers: HeaderMap,
    Path((view, action)): Path<(String, String)>,
    Json(doing): Json<Doing>,
) -> Result<Json<Done>> {
    let chosen = Chosen {
        view: &view,
        key: None,
        action: &action,
    };
    Ok(Json(
        calls::act(&db, &ctx, &headers, program, chosen, doing).await?,
    ))
}

async fn of_record(
    State(db): State<Db>,
    axum::Extension(program): axum::Extension<Program>,
    ctx: Context,
    headers: HeaderMap,
    Path((view, key, action)): Path<(String, String, String)>,
) -> Result<Json<Action>> {
    let chosen = Chosen {
        view: &view,
        key: Some(&key),
        action: &action,
    };
    let action = calls::describe_action(&db, &ctx, &headers, program, chosen, &Map::new()).await?;
    Ok(Json(action))
}

async fn do_of_record(
    State(db): State<Db>,
    axum::Extension(program): axum::Extension<Program>,
    ctx: Context,
    headers: HeaderMap,
    Path((view, key, action)): Path<(String, String, String)>,
    Json(doing): Json<Doing>,
) -> Result<Json<Done>> {
    let chosen = Chosen {
        view: &view,
        key: Some(&key),
        action: &action,
    };
    Ok(Json(
        calls::act(&db, &ctx, &headers, program, chosen, doing).await?,
    ))
}

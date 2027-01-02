use std::collections::HashMap;

use axum::Router;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::HeaderMap;
use axum::routing::{any, get, post};
use crm_kernel::deeds::{Place, ScreenAction};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::services::Caller;
use crm_kernel::{Context, Db, Error, Permission, Reason, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

use crate::Program;
use crate::calls::{self, Chosen, Opening};
use crate::contract::{Action, Doing, Done, Record, Records, View, Views};
use crate::listing::ListingView;
use crate::{deeds, exports, files, mcp, merging, reason};

pub fn for_screens(program: Program) -> Router<Db> {
    Router::new()
        .merge(exports::routes())
        .route("/{object}", get(of_object))
        .route("/{object}/measures", get(measures_of))
        .route("/{object}/actions", get(actions_of_list))
        .route("/{object}/actions/create", get(new_record))
        .route("/{object}/records/{id}/actions", get(actions_of_record))
        .route(
            "/{object}/records/{id}/merge",
            get(merging::preview).post(merging::merge),
        )
        .route("/{object}/records/{id}/merged", get(merging::merged))
        .layer(axum::Extension(program))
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
    Ok(deeds.iter().map(ScreenAction::from).collect())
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

#[derive(Deserialize)]
struct Measuring {
    /// Of some records, between commas.
    ids: String,
    /// Keys of the columns, between commas.
    columns: String,
}

/// How many records are measured together: those of a page of a list.
const MAX_MEASURED: usize = 200;

/// What the columns of a list measure for these records, by their id then by column. Those
/// that the person does not see are left out.
async fn measures_of(
    State(db): State<Db>,
    ctx: Context,
    Path(object): Path<String>,
    Query(asked): Query<Measuring>,
) -> Result<Json<HashMap<Uuid, Map<String, Value>>>> {
    let ids = asked.ids.split(',').map(str::parse::<Uuid>);
    let ids = ids.map(|id| id.map_err(|_| Error::NotFound));
    let ids: Vec<Uuid> = ids.collect::<Result<_>>()?;
    if ids.len() > MAX_MEASURED {
        let max = i64::try_from(MAX_MEASURED).unwrap_or(i64::MAX);
        return Err(Error::invalid(Reason::OutOfRange { min: 1, max }).on("ids"));
    }
    let keys: Vec<String> = asked.columns.split(',').map(str::to_owned).collect();
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(
        crm_guards::measured(&mut tx, &object, &ids, &keys).await?,
    ))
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
    Ok(Json(
        ListingView::of(&mut tx, &object, chosen.as_deref()).await?,
    ))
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
        .route(
            "/files/{key}",
            // For a field when one is sent: each of them has its own limit.
            post(files::send)
                .layer(DefaultBodyLimit::disable())
                .get(files::read),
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

/// What a program said of an action so far.
#[derive(Deserialize)]
struct Said {
    /// Values by the name of each parameter, in JSON.
    given: Option<String>,
}

impl Said {
    fn values(self) -> Result<Map<String, Value>> {
        let Some(given) = self.given else {
            return Ok(Map::new());
        };
        serde_json::from_str(&given).map_err(|_| reason::not_values())
    }
}

async fn of_view(
    State(db): State<Db>,
    axum::Extension(program): axum::Extension<Program>,
    ctx: Context,
    headers: HeaderMap,
    Path((view, action)): Path<(String, String)>,
    Query(said): Query<Said>,
) -> Result<Json<Action>> {
    let given = said.values()?;
    let chosen = Chosen {
        view: &view,
        key: None,
        action: &action,
    };
    let action = calls::describe_action(&db, &ctx, &headers, program, chosen, &given).await?;
    Ok(Json(action))
}

async fn do_of_view(
    State(db): State<Db>,
    axum::Extension(program): axum::Extension<Program>,
    axum::Extension(caller): axum::Extension<Caller>,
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
        calls::act((&db, &ctx, &caller), &headers, program, chosen, doing).await?,
    ))
}

async fn of_record(
    State(db): State<Db>,
    axum::Extension(program): axum::Extension<Program>,
    ctx: Context,
    headers: HeaderMap,
    Path((view, key, action)): Path<(String, String, String)>,
    Query(said): Query<Said>,
) -> Result<Json<Action>> {
    let given = said.values()?;
    let chosen = Chosen {
        view: &view,
        key: Some(&key),
        action: &action,
    };
    let action = calls::describe_action(&db, &ctx, &headers, program, chosen, &given).await?;
    Ok(Json(action))
}

async fn do_of_record(
    State(db): State<Db>,
    axum::Extension(program): axum::Extension<Program>,
    axum::Extension(caller): axum::Extension<Caller>,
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
        calls::act((&db, &ctx, &caller), &headers, program, chosen, doing).await?,
    ))
}

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use crm_kernel::actions::Action;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Permission, Result};
use crm_services::{Field, Given, Offer};
use serde::Deserialize;
use uuid::Uuid;

use super::building::{self, AutomationDeed};
use super::running;
use super::shown::{self, Runs};
use super::store::{self, Automation, AutomationInput, AutomationUpdate};

/// Beside `/{module}` of the workflows: no module has a key with a hyphen.
pub fn routes() -> Router<Db> {
    Router::new()
        .route("/module-automations", get(list))
        .route("/module-automations/actions", get(actions))
        .route("/module-automations/{module}", post(create))
        .route(
            "/module-automations/{module}/{key}",
            put(update).delete(delete),
        )
        .route("/automation-runs/{object}/{id}", get(runs))
        .route("/automation-runs/{id}/stop", post(stop))
        .route("/automation-services/{module}", get(services))
        .route("/automation-services/{module}/{name}/fields", get(fields))
}

/// Every member can read them, as the other settings.
async fn list(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Automation>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(store::all(&mut tx).await?))
}

/// What can be done with them, for the screens.
async fn actions(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Action<AutomationDeed>>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(building::actions(&mut tx).await?))
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Path(module): Path<String>,
    Json(input): Json<AutomationInput>,
) -> Result<(StatusCode, Json<Automation>)> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    let created = store::create(&mut tx, module, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path((module, key)): Path<(String, String)>,
    Json(input): Json<AutomationUpdate>,
) -> Result<Json<Automation>> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    let saved = store::update(&mut tx, (&module, &key), input).await?;
    tx.commit().await?;
    Ok(Json(saved))
}

async fn delete(
    State(db): State<Db>,
    ctx: Context,
    Path((module, key)): Path<(String, String)>,
) -> Result<StatusCode> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    store::delete(&mut tx, &module, &key).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Shown {
    /// How many that are over.
    #[serde(default)]
    ended: u32,
}

/// What the automations do and did on a record, for whoever sees it.
async fn runs(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id)): Path<(String, Uuid)>,
    Query(shown): Query<Shown>,
) -> Result<Json<Runs>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let runs = shown::of_record(&mut tx, &object, id, shown.ended).await?;
    Ok(Json(runs))
}

async fn stop(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    running::stop(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The services that a box of this module can call. Whoever reads an automation reads what
/// its boxes do: their names, and never how the service is reached.
async fn services(
    State(db): State<Db>,
    ctx: Context,
    Path(module): Path<String>,
) -> Result<Json<Vec<Offer>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(crm_services::offers(&mut tx, Some(&module)).await?))
}

/// What one of them asks for in this context: `?object=account`.
async fn fields(
    State(db): State<Db>,
    ctx: Context,
    Path((module, name)): Path<(String, String)>,
    Query(given): Query<Given>,
) -> Result<Json<Vec<Field>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    crm_schemas::check_module(&mut tx, &module).await?;
    let offer = crm_services::find(&mut tx, &name).await?;
    Ok(Json(offer.fields(&mut tx, &given).await?))
}

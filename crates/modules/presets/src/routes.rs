use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use crm_kernel::actions::Action;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Permission, Result};
use crm_schemas::Table;
use serde::Deserialize;
use uuid::Uuid;

use crate::building::{self, PresetDeed};
use crate::fillable::{self, TargetView};
use crate::model::{AvailablePreset, GivenPreset, PresetDetail, PresetInput, PresetUpdate};
use crate::{WRITE, source, store};

pub fn routes(tables: &'static [Table]) -> Router<Db> {
    let objects = move |db, ctx| objects(tables, db, ctx);
    let available = move |db, ctx, query| available(tables, db, ctx, query);
    let create = move |db, ctx, input| create(tables, db, ctx, input);
    let update = move |db, ctx, id, input| update(tables, db, ctx, id, input);
    Router::new()
        .route("/", get(list).post(create))
        .route("/objects", get(objects))
        .route("/actions", get(actions))
        .route("/available", get(available))
        .route("/profiles/{id}", put(give))
        .route("/{id}", put(update).delete(delete))
}

async fn list(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<PresetDetail>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(store::all(&mut tx).await?))
}

/// What presets can fill, besides the properties of the tenant.
async fn objects(
    tables: &'static [Table],
    State(db): State<Db>,
    ctx: Context,
) -> Result<Json<Vec<TargetView>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let tables = &crm_schemas::tables(&mut tx, tables).await?;
    let properties = crm_schemas::fields_by_target(&mut tx).await?;
    let records = tx.records().await?;
    let view = |target| {
        let sources = source::all(&records, tables, &properties, &target);
        TargetView::new(target, sources)
    };
    let targets = fillable::all(&records, tables).into_iter();
    Ok(Json(targets.map(view).collect()))
}

/// The buttons of the screens about the presets.
async fn actions(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Action<PresetDeed>>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(building::actions(&mut tx).await?))
}

/// What someone is about to create.
#[derive(Deserialize)]
struct NewRow {
    /// Only the presets for this object.
    target: Option<String>,
    /// The record that it will belong to, whose values can be copied. Needs
    /// `target`.
    parent: Option<Uuid>,
}

/// Those that the profile of the person has.
async fn available(
    tables: &'static [Table],
    State(db): State<Db>,
    ctx: Context,
    Query(NewRow { target, parent }): Query<NewRow>,
) -> Result<Json<Vec<AvailablePreset>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let tables = &crm_schemas::tables(&mut tx, tables).await?;
    Ok(Json(
        store::available(&mut tx, &ctx, tables, target.as_deref(), parent).await?,
    ))
}

async fn create(
    tables: &'static [Table],
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<PresetInput>,
) -> Result<(StatusCode, Json<PresetDetail>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let tables = &crm_schemas::tables(&mut tx, tables).await?;
    let id = store::create(&mut tx, tables, input).await?;
    let detail = store::get(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(detail)))
}

async fn update(
    tables: &'static [Table],
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<PresetUpdate>,
) -> Result<Json<PresetDetail>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let tables = &crm_schemas::tables(&mut tx, tables).await?;
    store::update(&mut tx, tables, id, input).await?;
    let detail = store::get(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(detail))
}

/// The profiles that had it no longer do.
async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    store::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Makes these presets, and no other, available to a profile. Those that every
/// tenant has can have some too.
async fn give(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(given): Json<Vec<GivenPreset>>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    store::give(&mut tx, id, &given).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

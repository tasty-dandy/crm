use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Permission, Result};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::WRITE;
use crate::model::{Field, FieldInput, FieldUpdate, Schema, SchemaInput};
use crate::store;

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(detail).put(rename))
        .route("/{id}/archive", post(archive))
        .route("/{id}/restore", post(restore))
        .route("/{id}/fields", post(add_field))
        .route("/{id}/fields/{field_id}", put(update_field))
        .route("/{id}/fields/{field_id}/archive", post(archive_field))
        .route("/{id}/fields/{field_id}/restore", post(restore_field))
}

#[derive(Deserialize)]
struct ListQuery {
    #[serde(default)]
    archived: bool,
}

async fn list(
    State(db): State<Db>,
    ctx: Context,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<Schema>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(store::list(&mut tx, query.archived).await?))
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<SchemaInput>,
) -> Result<(StatusCode, Json<Schema>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let schema = store::create(&mut tx, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(schema)))
}

#[derive(Serialize)]
struct Detail {
    #[serde(flatten)]
    schema: Schema,
    fields: Vec<Field>,
}

async fn detail(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<Json<Detail>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let schema = store::get(&mut tx, id).await?;
    let fields = store::fields(&mut tx, id).await?;
    Ok(Json(Detail { schema, fields }))
}

async fn rename(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<SchemaInput>,
) -> Result<Json<Schema>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let schema = store::rename(&mut tx, id, input).await?;
    tx.commit().await?;
    Ok(Json(schema))
}

async fn archive(db: State<Db>, ctx: Context, id: Path<Uuid>) -> Result<Json<Schema>> {
    set_archived(db, ctx, id, true).await
}

async fn restore(db: State<Db>, ctx: Context, id: Path<Uuid>) -> Result<Json<Schema>> {
    set_archived(db, ctx, id, false).await
}

async fn set_archived(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    archived: bool,
) -> Result<Json<Schema>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let schema = store::set_archived(&mut tx, id, archived).await?;
    tx.commit().await?;
    Ok(Json(schema))
}

async fn add_field(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<FieldInput>,
) -> Result<(StatusCode, Json<Field>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let field = store::add_field(&mut tx, id, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(field)))
}

async fn update_field(
    State(db): State<Db>,
    ctx: Context,
    Path((id, field_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<FieldUpdate>,
) -> Result<Json<Field>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let field = store::update_field(&mut tx, id, field_id, input).await?;
    tx.commit().await?;
    Ok(Json(field))
}

async fn archive_field(
    db: State<Db>,
    ctx: Context,
    ids: Path<(Uuid, Uuid)>,
) -> Result<Json<Field>> {
    set_field_archived(db, ctx, ids, true).await
}

async fn restore_field(
    db: State<Db>,
    ctx: Context,
    ids: Path<(Uuid, Uuid)>,
) -> Result<Json<Field>> {
    set_field_archived(db, ctx, ids, false).await
}

async fn set_field_archived(
    State(db): State<Db>,
    ctx: Context,
    Path((id, field_id)): Path<(Uuid, Uuid)>,
    archived: bool,
) -> Result<Json<Field>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let field = store::set_field_archived(&mut tx, id, field_id, archived).await?;
    tx.commit().await?;
    Ok(Json(field))
}

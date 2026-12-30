//! Typing the reference data of an object of the tenant. The records that come
//! from them follow at once, in the environment where they are typed.

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use crm_kernel::http::{Json, Path};
use crm_kernel::text::required;
use crm_kernel::{Context, Db, Error, Result, TenantTx, events};
use serde::Deserialize;
use serde_json::{Map, Value};
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::own::Object;
use crate::reference::{
    Content, REFERENCE_CREATED, REFERENCE_DELETED, REFERENCE_UPDATED, Reference, deliver,
};
use crate::{WRITE, modules, own, store, values};

/// Next to those of the objects.
pub fn routes() -> Router<Db> {
    Router::new()
        .route(
            "/modules/{module}/objects/{key}/reference",
            get(all).post(add),
        )
        .route(
            "/modules/{module}/objects/{key}/reference/{id}",
            put(update).delete(remove),
        )
}

/// Keys of the module and of the object.
type Of = (String, String);

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ReferenceRecordInput")]
struct Input {
    name: String,
    /// Values of the fields, by key.
    #[serde(default)]
    extended: Map<String, Value>,
}

async fn object(tx: &mut TenantTx, (module, key): &Of) -> Result<Object> {
    let mut all = own::find_all(tx).await?.into_iter();
    all.find(|object| object.module == *module && object.key == *key)
        .ok_or(Error::NotFound)
}

async fn of(tx: &mut TenantTx, object: Uuid) -> Result<Vec<Reference>> {
    Ok(
        sqlx::query_as("SELECT * FROM schemas.reference WHERE object_id = $1 ORDER BY id")
            .bind(object)
            .fetch_all(tx.conn())
            .await?,
    )
}

/// For those who make modules: people see the records themselves.
async fn all(
    State(db): State<Db>,
    ctx: Context,
    Path(keys): Path<Of>,
) -> Result<Json<Vec<Reference>>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let object = object(&mut tx, &keys).await?;
    Ok(Json(of(&mut tx, object.id).await?))
}

/// What someone typed, as it is kept. `current` are the values it has already.
async fn checked(
    tx: &mut TenantTx,
    object: &Object,
    input: Input,
    current: &Map<String, Value>,
) -> Result<(String, Map<String, Value>)> {
    let name = required("name", input.name)?;
    let definition = match object.table() {
        Some(table) => store::for_target(tx, &table).await?,
        None => return Err(Error::NotFound),
    };
    let extended = values::validate(definition.as_ref(), &input.extended, current)?;
    Ok((name, extended))
}

/// Has the records follow, then ends the transaction.
async fn follow(mut tx: TenantTx, before: &Content) -> Result<()> {
    let after = Content::read(&mut tx).await?;
    let properties = store::properties(&mut tx).await?;
    let statements = deliver(before, &after, &properties);
    if !statements.is_empty() {
        store::run(&mut tx, &statements).await?;
    }
    tx.commit().await
}

async fn add(
    State(db): State<Db>,
    ctx: Context,
    Path(keys): Path<Of>,
    Json(input): Json<Input>,
) -> Result<(StatusCode, Json<Reference>)> {
    let mut tx = modules::begin(&db, &ctx).await?;
    let object = object(&mut tx, &keys).await?;
    let (name, extended) = checked(&mut tx, &object, input, &Map::new()).await?;
    let before = Content::read(&mut tx).await?;
    let one: Reference = sqlx::query_as(
        "INSERT INTO schemas.reference (id, object_id, record_id, name, extended)
         VALUES ($1, $2, $3, $4, $5) RETURNING *",
    )
    .bind(Uuid::now_v7())
    .bind(object.id)
    .bind(Uuid::now_v7())
    .bind(name)
    .bind(Jsonb(extended))
    .fetch_one(tx.conn())
    .await?;
    events::record(&mut tx, REFERENCE_CREATED, one.id).await?;
    follow(tx, &before).await?;
    Ok((StatusCode::CREATED, Json(one)))
}

async fn find(tx: &mut TenantTx, object: Uuid, id: Uuid) -> Result<Reference> {
    let mut all = of(tx, object).await?.into_iter();
    all.find(|one| one.id == id).ok_or(Error::NotFound)
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path((module, key, id)): Path<(String, String, Uuid)>,
    Json(input): Json<Input>,
) -> Result<Json<Reference>> {
    let mut tx = modules::begin(&db, &ctx).await?;
    let object = object(&mut tx, &(module, key)).await?;
    let old = find(&mut tx, object.id, id).await?;
    let (name, extended) = checked(&mut tx, &object, input, &old.extended).await?;
    let before = Content::read(&mut tx).await?;
    let one: Reference = sqlx::query_as(
        "UPDATE schemas.reference SET name = $2, extended = $3 WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .bind(name)
    .bind(Jsonb(extended))
    .fetch_one(tx.conn())
    .await?;
    events::record(&mut tx, REFERENCE_UPDATED, id).await?;
    follow(tx, &before).await?;
    Ok(Json(one))
}

/// It no longer comes with the module. The record that came from it stays, here
/// as everywhere else: others may lead to it.
async fn remove(
    State(db): State<Db>,
    ctx: Context,
    Path((module, key, id)): Path<(String, String, Uuid)>,
) -> Result<StatusCode> {
    let mut tx = modules::begin(&db, &ctx).await?;
    let object = object(&mut tx, &(module, key)).await?;
    find(&mut tx, object.id, id).await?;
    sqlx::query("DELETE FROM schemas.reference WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, REFERENCE_DELETED, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

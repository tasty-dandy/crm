use std::collections::BTreeMap;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Permission, Result, TenantTx};
use crm_schemas::{Heirs, Table};
use serde::Deserialize;
use uuid::Uuid;

use crate::store::{self, Input, Place, Row};

type Tables = Extension<&'static [Table]>;

pub fn routes(tables: &'static [Table]) -> Router<Db> {
    Router::new()
        .route("/{table}/{record}", get(all).post(add))
        .route("/{table}/{record}/{id}", put(update).delete(remove))
        .layer(Extension(tables))
}

/// The transaction, for those who may see the records of the object.
async fn begin(
    db: &Db,
    ctx: &Context,
    tables: &'static [Table],
    table: &str,
) -> Result<(TenantTx, Place)> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let place = store::with_lines(&mut tx, tables, table).await?;
    ctx.require(place.assignment.read)?;
    Ok((tx, place))
}

/// The same for those who may change this one.
async fn change(
    db: &Db,
    ctx: &Context,
    tables: &'static [Table],
    (table, record): (&str, Uuid),
) -> Result<(TenantTx, Place)> {
    let (mut tx, place) = begin(db, ctx, tables, table).await?;
    ctx.require(place.assignment.write)?;
    store::check_open(&mut tx, &place, record).await?;
    Ok((tx, place))
}

#[derive(Deserialize)]
struct RowsQuery {
    /// Those that the record had at that time.
    at: Option<DateTime<Utc>>,
}

async fn all(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path((table, record)): Path<(String, Uuid)>,
    Query(query): Query<RowsQuery>,
) -> Result<Json<Vec<Row>>> {
    let (mut tx, place) = begin(&db, &ctx, tables, &table).await?;
    Ok(Json(store::all(&mut tx, &place, record, query.at).await?))
}

async fn add(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path((table, record)): Path<(String, Uuid)>,
    Json(input): Json<Input>,
) -> Result<(StatusCode, Json<Row>)> {
    let (mut tx, place) = change(&db, &ctx, tables, (&table, record)).await?;
    let row = store::add(&mut tx, &place, record, &input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn update(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path((table, record, id)): Path<(String, Uuid, Uuid)>,
    Json(input): Json<Input>,
) -> Result<Json<Row>> {
    let (mut tx, place) = begin(&db, &ctx, tables, &table).await?;
    let needs = place.assignment.write;
    ctx.require(crm_schemas::edit_needs(&mut tx, place.table.target, needs).await?)?;
    store::check_open(&mut tx, &place, record).await?;
    let row = store::update(&mut tx, &place, (record, id), input, Some(needs)).await?;
    tx.commit().await?;
    Ok(Json(row))
}

async fn remove(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path((table, record, id)): Path<(String, Uuid, Uuid)>,
    Query(query): Query<BTreeMap<String, String>>,
) -> Result<StatusCode> {
    let (mut tx, place) = change(&db, &ctx, tables, (&table, record)).await?;
    store::remove(&mut tx, &place, (record, id), &Heirs::asked(&query)?).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

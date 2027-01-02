use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Extension, Router};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Permission, Result};
use crm_schemas::Table;
use crm_views::Words;
use serde::Deserialize;
use uuid::Uuid;

use crate::finding::{self, Asked, Found};
use crate::opened::{self, OpenedRecord};
use crate::preview::{self, Preview};

#[derive(Clone, Copy)]
struct Tables(&'static [Table]);

pub fn routes(tables: &'static [Table]) -> Router<Db> {
    Router::new()
        .route("/", get(find))
        .route("/opened", get(last))
        .route("/opened/{object}/{id}", post(open))
        .route("/preview/{object}/{id}", get(preview))
        .layer(Extension(Tables(tables)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Typed {
    /// What is searched: a record has every word, in any order.
    #[serde(default)]
    text: String,
    /// Only the records of this type. Those of every type if none of it is found.
    object: Option<String>,
    /// How many of the first ones to leave out, and how many to tell: ten at most.
    #[serde(default)]
    skip: i64,
    take: Option<i64>,
}

async fn find(
    State(db): State<Db>,
    Extension(Tables(tables)): Extension<Tables>,
    ctx: Context,
    headers: HeaderMap,
    Query(typed): Query<Typed>,
) -> Result<Json<Found>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let words = Words::of(&mut tx, &ctx, &headers).await?;
    let asked = Asked {
        text: &typed.text,
        object: typed.object.as_deref(),
        skip: typed.skip,
        take: typed.take.unwrap_or(i64::MAX),
    };
    Ok(Json(finding::find(&mut tx, tables, &words, asked).await?))
}

async fn preview(
    State(db): State<Db>,
    ctx: Context,
    headers: HeaderMap,
    Path((object, id)): Path<(String, Uuid)>,
) -> Result<Json<Preview>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let words = Words::of(&mut tx, &ctx, &headers).await?;
    Ok(Json(preview::of(&mut tx, words, &object, id).await?))
}

async fn last(
    State(db): State<Db>,
    ctx: Context,
    headers: HeaderMap,
) -> Result<Json<Vec<OpenedRecord>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let words = Words::of(&mut tx, &ctx, &headers).await?;
    Ok(Json(opened::last(&mut tx, &words).await?))
}

async fn open(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id)): Path<(String, Uuid)>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    opened::note(&mut tx, &object, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

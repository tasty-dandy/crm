use axum::Router;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::{any, get};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Permission, Result};
use crm_widgets::Component;
use serde::Deserialize;

use crate::calls::{self, Opening};
use crate::contract::{Record, Records, View, Views};
use crate::listing::{self, ListingView};
use crate::mcp;

pub fn for_screens() -> Router<Db> {
    Router::new().route("/{object}", get(of_object))
}

#[derive(Deserialize)]
struct Chosen {
    /// What the settings of a page have, between commas.
    columns: Option<String>,
}

/// Every member can read it, like the definition of the properties.
async fn of_object(
    State(db): State<Db>,
    ctx: Context,
    Path(object): Path<String>,
    Query(chosen): Query<Chosen>,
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
pub fn for_programs(components: &'static [Component]) -> Router<Db> {
    Router::new()
        .route("/views", get(all))
        .route("/views/{view}", get(describe))
        .route("/views/{view}/records", get(records))
        .route("/views/{view}/records/{key}", get(open))
        .route("/mcp", any(mcp::serve))
        .layer(axum::Extension(Components(components)))
}

#[derive(Clone, Copy)]
pub struct Components(pub &'static [Component]);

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
    axum::Extension(Components(components)): axum::Extension<Components>,
    ctx: Context,
    headers: HeaderMap,
    Path((view, key)): Path<(String, String)>,
    Query(opening): Query<Opening>,
) -> Result<Json<Record>> {
    let record = calls::open(&db, &ctx, &headers, components, &view, &key, opening).await?;
    Ok(Json(record))
}

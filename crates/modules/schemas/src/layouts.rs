//! Where people moved the tables of the diagram of each object. Everyone sees the
//! same. Not a setting: it changes even when those are locked, and stays out of
//! the versions.

use std::collections::BTreeMap;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use crm_kernel::http::{Json, Path};
use crm_kernel::{Context, Db, Error, Permission, Reason as Common, Result, events};
use serde::{Deserialize, Serialize};
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::model::is_key;
use crate::{Reason, WRITE, objects, own};

pub const LAYOUTS: &str = "schemas.layouts";

/// Far more than any diagram, in both directions.
const FARTHEST: i32 = 100_000;

/// By key of a table.
type Places = BTreeMap<String, TablePlace>;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TablePlace {
    x: i32,
    y: i32,
}

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(all))
        .route("/{object}", put(arrange).delete(reset))
}

/// By name of an object. Those left as they come are not there.
async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<BTreeMap<String, Places>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let layouts: Vec<(String, Jsonb<Places>)> =
        sqlx::query_as("SELECT object, places FROM schemas.layouts")
            .fetch_all(tx.conn())
            .await?;
    let layouts = layouts.into_iter();
    Ok(Json(
        layouts
            .map(|(object, Jsonb(places))| (object, places))
            .collect(),
    ))
}

/// Only takes the tables that were moved: the others stay where someone else
/// may just have put them.
async fn arrange(
    State(db): State<Db>,
    ctx: Context,
    Path(object): Path<String>,
    Json(places): Json<Places>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    if !own::is_object(&object) {
        return Err(Error::NotFound);
    }
    for (table, TablePlace { x, y }) in &places {
        // Those of the modules are named after them.
        if !table.split('.').all(is_key) {
            return Err(Error::invalid(Reason::KeyFormat).on(table));
        }
        if [x, y].iter().any(|at| !(-FARTHEST..=FARTHEST).contains(at)) {
            let (min, max) = (i64::from(-FARTHEST), i64::from(FARTHEST));
            return Err(Error::invalid(Common::OutOfRange { min, max }).on(table));
        }
    }
    if places.is_empty() {
        return Ok(StatusCode::NO_CONTENT);
    }
    let changed: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO schemas.layouts AS l (object, places) VALUES ($1, $2)
         ON CONFLICT (object) DO UPDATE SET places = l.places || excluded.places
         WHERE l.places || excluded.places <> l.places
         RETURNING id",
    )
    .bind(&object)
    .bind(Jsonb(places))
    .fetch_optional(tx.conn())
    .await?;
    if let Some(id) = changed {
        events::record(&mut tx, objects::LAYOUT_CHANGED, id).await?;
        tx.commit().await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Each table takes back the place that the diagram gives it.
async fn reset(
    State(db): State<Db>,
    ctx: Context,
    Path(object): Path<String>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let gone: Option<Uuid> =
        sqlx::query_scalar("DELETE FROM schemas.layouts WHERE object = $1 RETURNING id")
            .bind(&object)
            .fetch_optional(tx.conn())
            .await?;
    if let Some(id) = gone {
        events::record(&mut tx, objects::LAYOUT_RESET, id).await?;
        tx.commit().await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

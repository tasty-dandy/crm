//! Where a tenant works, and where it tries its settings. Each version of the
//! settings is kept in a git repository that belongs to the tenant.

mod git;
mod objects;
mod pack;
mod repository;
mod settings;
mod versions;

use std::sync::Arc;

use axum::extract::State;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use serde::Serialize;
use ts_rs::TS;

use crate::auth::Oidc;
use crate::http::Json;
use crate::{Context, Db, Module, Permission, Result};

pub(crate) use objects::OBJECTS;
use settings::Settings;
pub use settings::{SettingsState, SettingsTable};

pub(crate) fn routes(oidc: Arc<Oidc>, modules: Vec<Arc<dyn Module>>) -> Router<Db> {
    Router::new()
        .route("/environments", get(show))
        .route("/environments/repository", put(repository::save))
        .route("/environments/repository/check", post(repository::check))
        .layer(Extension(oidc))
        .layer(Extension(Settings::new(modules)))
}

#[derive(Serialize, TS)]
#[ts(export)]
struct Environments {
    /// Name of the connection to the server that holds the production.
    connection: String,
    /// The version of the settings that the production has.
    version: Option<versions::View>,
    repository: Option<repository::View>,
}

async fn show(State(db): State<Db>, ctx: Context) -> Result<Json<Environments>> {
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let connection = sqlx::query_scalar(
        "SELECT s.name FROM system.tenants t JOIN system.servers s ON s.id = t.server_id
         WHERE t.id = $1",
    )
    .bind(ctx.tenant_id)
    .fetch_one(tx.conn())
    .await?;
    let version = versions::current(&mut tx).await?;
    let repository = repository::find(&mut tx).await?;
    Ok(Json(Environments {
        connection,
        version,
        repository,
    }))
}

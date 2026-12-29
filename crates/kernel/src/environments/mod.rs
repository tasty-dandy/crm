//! Where a tenant works, and where it tries its settings. Each version of the
//! settings is kept in a git repository that belongs to the tenant.

mod batches;
mod changes;
mod copied;
mod copies;
mod git;
mod objects;
mod pack;
mod repository;
mod settings;
mod tools;
mod versions;

use std::sync::Arc;

use axum::routing::{delete, get, post, put};
use axum::{Extension, Router};

use crate::Db;
use crate::auth::Oidc;

pub use copied::{CopiedTable, Mask};
pub(crate) use copies::{check_production, fill, keep_locked, locks, place, production_of, unlock};
pub(crate) use objects::OBJECTS;
pub(crate) use settings::Settings;
pub use settings::{SettingsState, SettingsTable};

pub(crate) fn routes(oidc: Arc<Oidc>) -> Router<Db> {
    Router::new()
        .route("/environments", get(copies::show).post(copies::create))
        .route("/environments/copies", get(copies::offer))
        .route(
            "/environments/batch",
            get(batches::show)
                .post(batches::open)
                .delete(batches::give_up),
        )
        .route("/environments/batch/close", post(batches::close))
        .route("/environments/{id}", delete(copies::give_up))
        .route("/environments/{id}/retry", post(copies::try_again))
        .route("/environments/repository", put(repository::save))
        .route("/environments/repository/check", post(repository::check))
        .layer(Extension(oidc))
}

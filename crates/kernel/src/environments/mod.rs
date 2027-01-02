//! Where a tenant works, and where it tries its settings. Each version of the
//! settings is kept in a git repository that belongs to the tenant.

mod backups;
mod batches;
mod branches;
mod changes;
mod code;
mod copied;
mod copies;
mod deletions;
mod deliveries;
mod git;
mod going_back;
mod live;
mod objects;
mod pack;
mod profiles;
mod removed;
mod repository;
mod settings;
pub(crate) mod tools;
mod updates;
pub(crate) mod versions;
mod wholes;

use std::sync::Arc;

use axum::routing::{delete, get, post, put};
use axum::{Extension, Router};

use crate::Db;
use crate::auth::Oidc;

pub use batches::{
    Batch, CHANGE as CHANGE_SETTINGS, SettingsLock, batch, check_batch, settings_lock,
    settings_since, start as start_batch,
};
pub(crate) use batches::{
    SettingsCopy, may_change, opens as opens_batch, settle, standing, touched,
};
pub(crate) use branches::start as start_branch;
pub use branches::{keep_sending as keep_sending_branches, send_late as send_branches};
pub use changes::{Action as SettingAction, Change as SettingChange};
pub use code::{Code, CodeRight, Sends, check_code};
pub use copied::{CopiedTable, Mask};
pub use copies::read_production;
pub(crate) use copies::{
    check_production, fill, keep_locked, locks, pause, place, production_of, unlock,
};
pub(crate) use deletions::close as close_copy;
pub use deletions::{finish_all as finish_deletions, keep_finishing as keep_finishing_deletions};
pub use deliveries::{Delivered, DeliveredField, DeliveredWidget, Delivery, WidgetDelivery};
pub(crate) use objects::{
    OBJECTS, RECEIVER_CREATED, RECEIVER_FORGOTTEN, RECEIVER_SECRET_GIVEN, SERVICE_CHANGED,
    SERVICE_FORGOTTEN, SERVICE_KEY_GIVEN, SITE_APPROVED, SITE_WITHDRAWN, SNOWFLAKE_LINKED,
    SNOWFLAKE_UNLINKED, SNOWFLAKE_UPDATED,
};
pub use removed::{Correction, Emptied, Held, Kept, Removal, Tried, quoted};
pub(crate) use settings::Settings;
pub use settings::{SettingsState, SettingsTable};
pub use updates::{
    Adjusted, finish_all as finish_updates, keep_finishing as keep_finishing_updates,
};
pub use wholes::{
    HeldRows, Whole, change_settings, check_held, check_settings, come_back, describe_settings,
    grant_permissions_again, module_with, revoke_permissions, settings_now, settings_without,
};

pub(crate) fn routes(oidc: Arc<Oidc>) -> Router<Db> {
    Router::new()
        .route("/environments", get(copies::show).post(copies::create))
        .route("/environments/copies", get(copies::offer))
        .route(
            "/environments/batch",
            get(batches::show)
                .post(batches::open)
                .delete(going_back::go_back),
        )
        .route("/environments/batch/back", get(going_back::preview))
        .route("/environments/batch/close", post(batches::close))
        .route("/environments/{id}", delete(copies::delete))
        .route(
            "/environments/{id}/update",
            get(updates::preview).post(updates::start),
        )
        .route("/environments/backups", get(backups::list))
        .route(
            "/environments/backups/{id}",
            get(backups::preview).post(backups::restore),
        )
        .route("/environments/version", post(updates::catch_up))
        .route("/environments/{id}/retry", post(copies::try_again))
        .route("/environments/repository", put(repository::save))
        .route(
            "/environments/repository/branches",
            post(repository::list_branches),
        )
        .route("/environments/repository/check", post(repository::check))
        .layer(Extension(oidc))
}

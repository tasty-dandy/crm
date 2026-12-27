//! Assembles the kernel, the installed modules and the screens.

mod web;

use axum::Router;
use crm_kernel::auth::Oidc;
use crm_kernel::{Registry, RegistryError};
use sqlx::PgPool;

/// The only place to edit when installing a new module. Those with custom
/// properties also give their table to `schemas`.
pub fn registry() -> Result<Registry, RegistryError> {
    Registry::new(vec![
        Box::new(crm_schemas::Schemas {
            tables: &[crm_accounts::TABLE, crm_contacts::TABLE],
        }),
        Box::new(crm_accounts::Accounts),
        Box::new(crm_contacts::Contacts),
    ])
}

/// Everything the program serves: the API, and the screens elsewhere.
pub fn router(registry: &Registry, pool: PgPool, oidc: Oidc) -> Router {
    registry.router(pool, oidc).fallback(web::serve)
}

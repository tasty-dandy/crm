//! Assembles the kernel, the installed modules and the screens.

mod web;

use axum::Router;
use crm_kernel::auth::{Oidc, SetupCode};
use crm_kernel::{Registry, RegistryError};
use sqlx::PgPool;

/// The only place to edit when installing a new module.
pub fn registry() -> Result<Registry, RegistryError> {
    Registry::new(vec![
        Box::new(crm_schemas::Schemas),
        Box::new(crm_accounts::Accounts),
    ])
}

/// Everything the program serves: the API, and the screens elsewhere.
pub fn router(registry: &Registry, pool: PgPool, oidc: Oidc, setup_code: SetupCode) -> Router {
    registry.router(pool, oidc, setup_code).fallback(web::serve)
}

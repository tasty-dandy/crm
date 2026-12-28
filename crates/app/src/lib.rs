//! Assembles the kernel, the installed modules and the screens.

mod web;

use axum::Router;
use crm_kernel::auth::Oidc;
use crm_kernel::{Module, Registry, RegistryError};
use crm_schemas::Table;
use sqlx::PgPool;

/// What tenants can extend with their own properties.
pub const TABLES: &[Table] = &[crm_accounts::TABLE, crm_contacts::TABLE];

pub fn registry() -> Result<Registry, RegistryError> {
    Registry::new(modules())
}

/// The only place to edit when installing a new module, with [`TABLES`] for
/// those with custom properties.
pub fn modules() -> Vec<Box<dyn Module>> {
    vec![
        Box::new(crm_schemas::Schemas { tables: TABLES }),
        Box::new(crm_accounts::Accounts),
        Box::new(crm_contacts::Contacts),
    ]
}

/// Everything the program serves: the API, and the screens elsewhere.
pub fn router(registry: &Registry, pool: PgPool, oidc: Oidc) -> Router {
    registry.router(pool, oidc).fallback(web::serve)
}

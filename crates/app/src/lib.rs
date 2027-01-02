//! Assembles the kernel, the installed modules and the screens.

mod web;

use std::sync::Arc;

use axum::Router;
use axum::handler::Handler;
use crm_kernel::auth::Oidc;
use crm_kernel::{Db, Module, Registry, RegistryError};
use crm_schemas::Table;

/// What tenants can extend with their own properties, and fill with presets.
pub const TABLES: &[Table] = &[
    crm_accounts::TABLE,
    crm_accounts::ADDRESSES,
    crm_contacts::TABLE,
    crm_contacts::EMAIL_TABLE,
    crm_contacts::PHONE_TABLE,
    crm_contacts::LINKS,
];

pub fn registry() -> Result<Registry, RegistryError> {
    Registry::new(modules())
}

/// The only place to edit when installing a new module, with [`TABLES`] for
/// those with custom properties.
pub fn modules() -> Vec<Box<dyn Module>> {
    vec![
        Box::new(crm_schemas::Schemas { tables: TABLES }),
        Box::new(crm_guards::Guards),
        Box::new(crm_widgets::Widgets {
            components: &crm_widgets::STANDARD,
        }),
        Box::new(crm_presets::Presets { tables: TABLES }),
        Box::new(crm_services::Services { tables: TABLES }),
        Box::new(crm_webhooks::Webhooks {
            uses: &[&crm_transactions::Versions { tables: TABLES }],
        }),
        Box::new(crm_agenda::Agenda),
        Box::new(crm_workflows::Workflows),
        Box::new(crm_relations::Relations),
        Box::new(crm_refusals::Refusals),
        Box::new(crm_records::Records),
        Box::new(crm_linked::Linked { tables: TABLES }),
        Box::new(crm_transactions::Transactions { tables: TABLES }),
        Box::new(crm_imports::Imports { tables: TABLES }),
        Box::new(crm_public_forms::PublicForms { tables: TABLES }),
        Box::new(crm_territories::Territories),
        Box::new(crm_accounts::Accounts),
        Box::new(crm_contacts::Contacts),
        Box::new(crm_feed::Feed),
        Box::new(crm_views::Views {
            components: &crm_widgets::STANDARD,
            tables: TABLES,
        }),
        Box::new(crm_search::Search { tables: TABLES }),
    ]
}

/// Everything the program serves: the API, and the screens elsewhere.
pub fn router(registry: &Registry, db: Db, oidc: impl Into<Arc<Oidc>>) -> Router {
    let screens = web::serve.with_state(db.clone());
    registry.router(db, oidc).fallback_service(screens)
}

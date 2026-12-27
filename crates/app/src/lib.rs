//! Assembles the kernel and the installed modules.

use crm_kernel::{Registry, RegistryError};

/// The only place to edit when installing a new module.
pub fn registry() -> Result<Registry, RegistryError> {
    Registry::new(vec![
        Box::new(crm_schemas::Schemas),
        Box::new(crm_accounts::Accounts),
    ])
}

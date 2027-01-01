//! What a module can have begin on a record, for whoever starts it by its name without
//! knowing which module has it.

use crate::culture::Labels;
use crate::{Result, TenantTx};

/// Something that a module can start: an automation, for instance.
#[derive(Clone, Debug)]
pub struct Process {
    pub labels: Labels,
    /// The type of record that it starts on.
    pub object: String,
}

/// The one with this full name, as the settings are now.
pub async fn find(tx: &mut TenantTx, name: &str) -> Result<Option<Process>> {
    let settings = tx.settings();
    for module in settings.modules() {
        if let Some(process) = module.process(tx, name).await? {
            return Ok(Some(process));
        }
    }
    Ok(None)
}

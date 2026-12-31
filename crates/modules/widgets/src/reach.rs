//! A module of the tenant only uses what is its own, or that of the modules that it
//! says it needs: here, the forms of its widgets.

use std::collections::{BTreeSet, HashMap};

use crm_kernel::structure::MODULE;
use crm_kernel::uses::Setting;
use crm_kernel::{Error, Result, SettingsState, TenantTx};
use crm_schemas::{BASE, block_of};

use crate::{Reason, WIDGETS};

/// Which module uses another one, when a widget on this type of record has this
/// component. A widget is in the module of its records. The base one needs nothing:
/// on its records, the module of the form is the one that uses the other.
fn link<'a>(object: &'a str, component: &'a str) -> Option<(&'a str, &'a str)> {
    // The key of a form is made like the name of an object.
    let form = block_of(component);
    match block_of(object) {
        _ if form == BASE => None,
        BASE => Some((form, BASE)),
        module if module == form => None,
        module => Some((module, form)),
    }
}

fn refusal(by: &str, module: &str) -> Error {
    let (by, module) = (by.to_owned(), module.to_owned());
    Error::invalid(Reason::FormOutOfReach { by, module }).on("component")
}

/// Refuses a widget with a form that is out of reach.
pub async fn check(tx: &mut TenantTx, object: &str, component: &str) -> Result<()> {
    let Some((by, module)) = link(object, component) else {
        return Ok(());
    };
    let needs = crm_schemas::needs_of(tx, by).await?;
    if needs.iter().any(|key| key == module) {
        return Ok(());
    }
    Err(refusal(by, module))
}

/// The same for all the widgets of some settings.
pub fn check_settings(
    settings: &SettingsState,
    needs: &HashMap<String, Vec<String>>,
) -> Result<()> {
    for widget in settings.get(WIDGETS).into_iter().flatten() {
        let text = |key: &str| widget[key].as_str().unwrap_or_default();
        let Some((by, module)) = link(text("object"), text("component")) else {
            continue;
        };
        let needed = needs.get(by).map(Vec::as_slice).unwrap_or_default();
        if !needed.iter().any(|key| key == module) {
            return Err(refusal(by, module));
        }
    }
    Ok(())
}

/// Whether a widget is why a module needs another one.
pub fn relies(object: &str, component: &str, need: &Setting<'_>) -> bool {
    need.kind == MODULE && link(object, component) == Some((need.within, need.key))
}

/// The modules that a page uses with a widget: that of its records and, on those of
/// the base one, that of its form. Another module answers for the forms that it uses.
pub fn modules<'a>(object: &'a str, component: &'a str) -> BTreeSet<&'a str> {
    let form = link(object, component).filter(|(_, module)| *module == BASE);
    let form = form.map(|(form, _)| form);
    form.into_iter().chain([block_of(object)]).collect()
}

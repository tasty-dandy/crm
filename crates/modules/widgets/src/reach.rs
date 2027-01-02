//! A module of the tenant only uses what is its own, or that of the modules that it
//! says it needs: here, the forms of its widgets, and the events that they send.

use std::collections::{BTreeSet, HashMap};

use crm_kernel::structure::MODULE;
use crm_kernel::uses::Setting;
use crm_kernel::{Error, Result, SettingsState, TenantTx};
use crm_schemas::{BASE, block_of, link};
use serde_json::Value;

use crate::{Reason, WIDGETS};

/// Refuses a widget with a form that is out of reach, or an event.
fn check_one(object: &str, component: &str, event: Option<&str>, needs: &[String]) -> Result<()> {
    let lacks = |(_, module): &(&str, &str)| !needs.iter().any(|key| key == module);
    if let Some((by, module)) = link(object, component).filter(lacks) {
        let (by, module) = (by.to_owned(), module.to_owned());
        return Err(Error::invalid(Reason::FormOutOfReach { by, module }).on("component"));
    }
    if let Some((by, module)) = event.and_then(|event| link(object, event)).filter(lacks) {
        let (by, module) = (by.to_owned(), module.to_owned());
        let reason = crm_schemas::Reason::EventOutOfReach { by, module };
        return Err(Error::invalid(reason).on("definition.button.event"));
    }
    Ok(())
}

/// The module that has to need the others, if there is one.
fn asking<'a>(object: &'a str, component: &'a str, event: Option<&'a str>) -> Option<&'a str> {
    let used = [Some(component), event].into_iter().flatten();
    let mut links = used.filter_map(|name| link(object, name));
    links.next().map(|(by, _)| by)
}

pub async fn check(
    tx: &mut TenantTx,
    object: &str,
    component: &str,
    event: Option<&str>,
) -> Result<()> {
    let Some(by) = asking(object, component, event) else {
        return Ok(());
    };
    let needs = crm_schemas::needs_of(tx, by).await?;
    check_one(object, component, event, &needs)
}

/// Whether a widget about this type of record can have this form, and send this event.
pub async fn allows(
    tx: &mut TenantTx,
    object: &str,
    component: &str,
    event: Option<&str>,
) -> Result<bool> {
    match check(tx, object, component, event).await {
        Ok(()) => Ok(true),
        Err(error) if error.reason().is_some() => Ok(false),
        Err(error) => Err(error),
    }
}

/// The event that the widget with this row sends.
pub fn event_of(widget: &Value) -> Option<&str> {
    widget["definition"]["button"]["event"].as_str()
}

/// The same for all the widgets of some settings.
pub fn check_settings(
    settings: &SettingsState,
    needs: &HashMap<String, Vec<String>>,
) -> Result<()> {
    for widget in settings.get(WIDGETS).into_iter().flatten() {
        let text = |key: &str| widget[key].as_str().unwrap_or_default();
        let (object, component, event) = (text("object"), text("component"), event_of(widget));
        if let Some(by) = asking(object, component, event) {
            let needs = needs.get(by).map(Vec::as_slice).unwrap_or_default();
            check_one(object, component, event, needs)?;
        }
    }
    Ok(())
}

/// Whether a widget is why a module needs another one.
pub fn relies(object: &str, component: &str, event: Option<&str>, need: &Setting<'_>) -> bool {
    let mut used = [Some(component), event].into_iter().flatten();
    need.kind == MODULE && used.any(|name| link(object, name) == Some((need.within, need.key)))
}

/// The modules that a page uses with a widget: that of its records and, on those of
/// the base one, that of its form and of its event. Another module answers for what it
/// uses itself.
pub fn modules<'a>(
    object: &'a str,
    component: &'a str,
    event: Option<&'a str>,
) -> BTreeSet<&'a str> {
    let used = [Some(component), event].into_iter().flatten();
    let used = used.filter_map(|name| link(object, name));
    let used = used.filter(|(_, module)| *module == BASE);
    used.map(|(by, _)| by).chain([block_of(object)]).collect()
}

//! The screens that accept widgets, and those that the modules supply. A screen
//! only has to be told here: what is put on it is a setting of the tenant.

use std::sync::Arc;

use crate::culture::Names;
use crate::records::RecordType;
use crate::views::Shows;
use crate::{Module, OwnPage, Permission, RegistryError};

/// Start of the key of what shows a table that the tenant linked to the record, before
/// the name of this table.
pub const LINKED: &str = "linked.";

/// A screen that each tenant arranges.
#[derive(Debug)]
pub struct Screen {
    /// Among those of all the modules. Never changes: settings name it.
    pub key: &'static str,
    pub names: Names,
    /// Type of the record that it shows. Everything on it is related to this one.
    pub object: Option<&'static str>,
}

/// A widget with a look and buttons of its own. It is put anywhere on its screen,
/// but nobody chooses what it shows.
#[derive(Debug)]
pub struct Supplied {
    /// `<module>.<name>`. Never changes: settings name it.
    pub key: &'static str,
    pub names: Names,
    /// Key of the [`Screen`], maybe of another module.
    pub screen: &'static str,
    /// What it needs, besides the permission to see the screen.
    pub read: Option<Permission>,
    /// In the narrow column of a screen that nobody arranged.
    pub aside: bool,
    /// It can show a record as it was at some time.
    pub past: bool,
    /// What its information is, for whoever reads the record without the screen.
    pub shows: Shows,
    /// Full name of the table whose properties it shows, when the tenant can choose which.
    pub fields: Option<&'static str>,
}

/// A screen, with what the modules supply for it.
#[derive(Clone, Debug)]
pub struct ScreenType {
    pub screen: &'static Screen,
    /// In the order of a screen that nobody arranged: those of the other modules,
    /// then its own.
    pub supplied: Vec<&'static Supplied>,
    /// Of a page that the tenant made.
    pub page: Option<&'static OwnPage>,
}

/// Gathers the screens, and refuses one that does not hold.
pub(crate) fn of(
    modules: &[Arc<dyn Module>],
    records: &[RecordType],
) -> Result<Arc<[ScreenType]>, RegistryError> {
    let refused = |key, why| RegistryError::InvalidScreen { key, why };
    let mut keys = Vec::new();
    for supplied in modules.iter().flat_map(|module| module.supplied()) {
        if keys.contains(&supplied.key) {
            return Err(refused(supplied.key, "is told twice"));
        }
        keys.push(supplied.key);
    }
    let mut screens: Vec<ScreenType> = Vec::new();
    for module in modules {
        for supplied in module.supplied() {
            let mut all = modules.iter().flat_map(|module| module.screens());
            if !all.any(|screen| screen.key == supplied.screen) {
                return Err(refused(supplied.key, "is for an unknown screen"));
            }
            if supplied.key.split_once('.').map(|(prefix, _)| prefix) != Some(module.name()) {
                return Err(refused(supplied.key, "is not named after its module"));
            }
        }
        for screen in module.screens() {
            if screens.iter().any(|known| known.screen.key == screen.key) {
                return Err(refused(screen.key, "is told twice"));
            }
            let known = |object| records.iter().any(|record| record.object.name == object);
            if screen.object.is_some_and(|object| !known(object)) {
                return Err(refused(screen.key, "shows an unknown type of record"));
            }
            let others = modules.iter().filter(|other| other.name() != module.name());
            let supplied = others
                .chain([module])
                .flat_map(|module| module.supplied())
                .filter(|supplied| supplied.screen == screen.key)
                .collect();
            screens.push(ScreenType {
                screen,
                supplied,
                page: None,
            });
        }
    }
    Ok(screens.into())
}

//! Presets: values to start with when something is created.
//!
//! A preset is a setting of the tenant: some values for a type of record, or for a
//! table linked to one, such as the addresses. A profile makes some of them
//! available to its members, and can have one applied without asking for each
//! target.
//!
//! They fill forms, and impose nothing: the modules know nothing of them, and check
//! what they receive as usual. An import can also have one, for the records that it makes:
//! see [`Filling`]. What can be filled comes from what each module
//! declares of its tables: see `fillable.rs`. How each field is filled is told by its
//! [`model::Fill`]: a constant, or a copy of a
//! source: the tenant, the person signed in, or the records that a new row belongs to (`source.rs`).
//!
//! The actions of the workflows fill their fields in the same words, with more ways
//! that no form has: a link to a record, a day counted from a step, and a text with holes,
//! that a guard can choose.

mod building;
mod building_words;
pub mod fillable;
mod model;
mod objects;
mod reason;
mod routes;
mod source;
mod store;

use axum::Router;
use crm_kernel::building::{Built, Form, Site};
use crm_kernel::culture::Labels;
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{Detail, Element};
use crm_kernel::events::{BoxFuture, ObjectType};
use crm_kernel::records::Values;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{
    Db, Migration, Module, Permission, Result, SettingsState, SettingsTable, TenantTx, Whole,
};
use crm_schemas::Table;

pub use model::{
    AvailablePreset, Case, Composed, Fill, Fills, Hole, Look, Part, Sharing, Since, Way,
};
pub use reason::Reason;
pub use source::{Row, row};
pub use store::{Filled, Filling, available, chosen, offered};

/// Kind of a preset among what uses a setting.
pub const PRESET: &str = "preset";

/// To make presets, change them and remove them. Giving them to a profile is for the
/// administrators, as the rest of the profile.
pub const WRITE: Permission = Permission::new("presets.write");

const TABLE: &str = "presets.presets";
const OF_PROFILES: &str = "presets.profile_presets";

pub struct Presets {
    /// What can be filled, in the order shown to people.
    pub tables: &'static [Table],
}

impl Module for Presets {
    fn name(&self) -> &'static str {
        "presets"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas"]
    }

    fn migrations(&self) -> &'static [Migration] {
        &[
            Migration {
                version: 1,
                sql: include_str!("../migrations/0001_presets.sql"),
            },
            Migration {
                version: 2,
                sql: include_str!("../migrations/0002_fill_modes.sql"),
            },
        ]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[WRITE]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn settings(&self) -> &'static [SettingsTable] {
        const {
            &[
                SettingsTable::new(TABLE)
                    .also_in_modules(|all| crm_schemas::rows_in_modules(all, TABLE, "target")),
                SettingsTable::new(OF_PROFILES),
            ]
        }
    }

    fn take_away(&self, state: &mut SettingsState, whole: &Whole) {
        // The profiles that had one have a row with its target too.
        for table in [TABLE, OF_PROFILES] {
            if let Some(rows) = state.get_mut(table) {
                rows.retain(|row| !row["target"].as_str().is_some_and(|name| whole.has(name)));
            }
        }
    }

    fn upgrade_settings(&self, state: &mut SettingsState) {
        store::upgrade(state);
    }

    fn uses<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(store::relying_on(tx, self.tables, setting))
    }

    fn elements<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Element>>> {
        Box::pin(store::elements(tx))
    }

    fn element<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        element: &'a Element,
    ) -> BoxFuture<'a, Result<Option<Detail>>> {
        Box::pin(building::detail(tx, self.tables, element))
    }

    fn build_deeds<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
    ) -> BoxFuture<'a, Result<Vec<Deed>>> {
        Box::pin(building::deeds(tx, site))
    }

    fn build_form<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
        given: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Form>>> {
        Box::pin(building::form(tx, self.tables, site, key, given))
    }

    fn build_confirmation<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
    ) -> BoxFuture<'a, Result<Option<Labels>>> {
        Box::pin(building::confirmation(tx, site, key))
    }

    fn build<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
        values: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Built>>> {
        Box::pin(building::build(tx, self.tables, site, key, values))
    }

    fn routes(&self) -> Router<Db> {
        routes::routes(self.tables)
    }
}

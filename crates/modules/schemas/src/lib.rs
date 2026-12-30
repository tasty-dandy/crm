//! Schemas: custom data structures each tenant defines without any code.
//!
//! Each type of record has at most one schema per tenant, created with its
//! first property. A module that wants custom properties declares its [`Table`]
//! when the program is assembled, then reads, checks and writes their values
//! with the functions of [`Table`] and [`validate`]. Each property becomes a
//! column of the table of the module, or a table of its own if it can have
//! several values or is a group, in the database of that tenant only.
//! See `accounts` for an example.
//!
//! The lists of values that tenants change are here too, those of the modules
//! and those they make for their properties: see [`ValueList`]. So are the norms
//! that the values of a property have to respect: see `rules`. The modules that
//! tenants make are in `modules`.

mod definition;
mod layouts;
mod lists;
mod model;
mod modules;
mod norms;
mod objects;
mod reason;
mod routes;
mod rules;
mod store;
mod structure;
mod table;
mod values;

use axum::Router;
use crm_kernel::events::ObjectType;
use crm_kernel::structure::Block;
use crm_kernel::{
    CopiedTable, Correction, Db, Migration, Module, Permission, Removal, Result, SettingsState,
    SettingsTable,
};

pub use definition::Definition;
pub use lists::{Listed, VALUES, ValueEvents, ValueList, listed, trees, value_keys};
pub use model::{Field, FieldType, Schema, is_key};
pub use reason::{ModuleUse, Reason};
pub use store::{fields_by_target, off_rule};
pub use table::{Inner, Table};
pub use values::validate;

/// Definitions are visible to every member: forms need them.
pub const WRITE: Permission = Permission::new("schemas.write");

/// To make modules, always in a copy: whoever has it also starts and ends
/// changing the settings there.
pub const CREATE_MODULES: Permission = Permission::needing("schemas.create_modules", WRITE);

pub struct Schemas {
    /// The tables that tenants can extend, in the order shown to people.
    pub tables: &'static [Table],
}

const SETTINGS: [SettingsTable; 6] = [
    SettingsTable::new(modules::MODULES).in_modules("key"),
    SettingsTable::new("schemas.schemas"),
    // The others come with the modules.
    SettingsTable::new(lists::LISTS).only_rows("module IS NULL"),
    SettingsTable::new(norms::NORMS).only_rows("module IS NULL"),
    SettingsTable::new("schemas.fields"),
    SettingsTable::of_lists(VALUES),
];

impl Module for Schemas {
    fn name(&self) -> &'static str {
        "schemas"
    }

    fn migrations(&self) -> &'static [Migration] {
        &[
            Migration {
                version: 1,
                sql: include_str!("../migrations/0001_schemas.sql"),
            },
            Migration {
                version: 2,
                sql: include_str!("../migrations/0002_deferrable.sql"),
            },
            Migration {
                version: 3,
                sql: include_str!("../migrations/0003_settings_lock.sql"),
            },
            Migration {
                version: 4,
                sql: include_str!("../migrations/0004_erased_values.sql"),
            },
            Migration {
                version: 5,
                sql: include_str!("../migrations/0005_lists_of_values.sql"),
            },
            Migration {
                version: 6,
                sql: include_str!("../migrations/0006_layouts.sql"),
            },
            Migration {
                version: 7,
                sql: include_str!("../migrations/0007_unlocked_layouts.sql"),
            },
            Migration {
                version: 8,
                sql: include_str!("../migrations/0008_norms.sql"),
            },
            Migration {
                version: 9,
                sql: include_str!("../migrations/0009_values_below.sql"),
            },
            Migration {
                version: 10,
                sql: include_str!("../migrations/0010_modules.sql"),
            },
        ]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[WRITE, CREATE_MODULES]
    }

    fn batches(&self) -> &'static [Permission] {
        &[CREATE_MODULES]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn settings(&self) -> &'static [SettingsTable] {
        &SETTINGS
    }

    fn upgrade_settings(&self, state: &mut SettingsState) {
        structure::upgrade(state);
        // They were settings, for a short while.
        state.remove(layouts::LAYOUTS);
    }

    fn unlocked(&self) -> &'static [&'static str] {
        &[layouts::LAYOUTS]
    }

    /// A copy starts with the diagrams as people know them.
    fn copied(&self, _: &SettingsState) -> Vec<CopiedTable> {
        vec![CopiedTable::new(layouts::LAYOUTS)]
    }

    /// Each property of a table is one of its columns, or a table of its own.
    fn restructure(&self, before: &SettingsState, after: &SettingsState) -> Vec<String> {
        structure::restructure(self.tables, before, after)
    }

    fn corrections(&self, before: &SettingsState, after: &SettingsState) -> Vec<Correction> {
        structure::corrections(self.tables, before, after)
    }

    fn check_settings(&self, settings: &SettingsState, blocks: &[Block]) -> Result<()> {
        modules::check(settings, blocks)
    }

    fn removals(&self, before: &SettingsState, after: &SettingsState) -> Vec<Removal> {
        structure::removals(self.tables, before, after)
    }

    fn routes(&self) -> Router<Db> {
        routes::routes(self.tables)
    }
}

//! Schemas: custom data structures each tenant defines without any code.
//!
//! Each type of record has at most one schema per tenant, created with its
//! first property. A module that wants custom properties declares its [`Table`]
//! when the program is assembled, creates the table of its values, then reads,
//! checks and writes them with the functions of [`Table`] and [`validate`].
//! See `accounts` for an example.
//!
//! Lists of types that tenants change are here too: see [`TypeList`].

mod definition;
mod model;
mod objects;
mod reason;
mod routes;
mod store;
mod table;
mod types;
mod values;

use axum::Router;
use crm_kernel::events::ObjectType;
use crm_kernel::{Db, Migration, Module, Permission};

pub use definition::Definition;
pub use model::{Choice, Field, FieldType, Schema};
pub use reason::Reason;
pub use table::Table;
pub use types::{TypeEvents, TypeList};
pub use values::validate;

/// Definitions are visible to every member: forms need them.
pub const WRITE: Permission = Permission::new("schemas.write");

pub struct Schemas {
    /// The tables that tenants can extend, in the order shown to people.
    pub tables: &'static [Table],
}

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
                sql: include_str!("../migrations/0002_one_schema_per_table.sql"),
            },
            Migration {
                version: 3,
                sql: include_str!("../migrations/0003_plain_labels.sql"),
            },
            Migration {
                version: 4,
                sql: include_str!("../migrations/0004_names_per_language.sql"),
            },
        ]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[WRITE]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn routes(&self) -> Router<Db> {
        routes::routes(self.tables)
    }
}

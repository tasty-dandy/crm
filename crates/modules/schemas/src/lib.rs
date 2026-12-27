//! Schemas: custom data structures each tenant defines without any code.
//!
//! Each type of record has at most one schema per tenant. A module that wants
//! custom properties creates it with [`ensure`], keeps one value per field in a
//! table of its own, and uses [`for_target`] then [`Definition::validate`]
//! before writing. See `accounts` for an example.

mod definition;
mod model;
mod routes;
mod store;

use axum::Router;
use crm_kernel::{Db, Migration, Module, Permission};

pub use definition::Definition;
pub use model::{Field, FieldType, Schema};
pub use store::{active_keys_at, ensure, for_target};

/// Definitions are visible to every member: forms need them.
pub const WRITE: Permission =
    Permission::new("schemas.write", "Gérer les propriétés personnalisées");

pub struct Schemas;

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
        ]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[WRITE]
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

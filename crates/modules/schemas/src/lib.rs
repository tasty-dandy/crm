//! Schemas: custom data structures each tenant defines without any code.
//!
//! A module that wants custom properties stores a schema id on its records,
//! keeps one value per field in a table of its own, and uses [`load`] then
//! [`Definition::validate`] before writing. See `accounts` for an example.

mod definition;
mod model;
mod routes;
mod store;

use axum::Router;
use crm_kernel::{Db, Migration, Module};

pub use definition::Definition;
pub use model::{Field, FieldType, Schema};
pub use store::load;

pub struct Schemas;

impl Module for Schemas {
    fn name(&self) -> &'static str {
        "schemas"
    }

    fn migrations(&self) -> &'static [Migration] {
        &[Migration {
            version: 1,
            sql: include_str!("../migrations/0001_schemas.sql"),
        }]
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

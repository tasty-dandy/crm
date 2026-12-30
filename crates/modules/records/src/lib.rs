//! Records of the objects that each tenant makes in its modules, all of them
//! the same way: as those of `accounts`. Their tables are made by `schemas`.
//!
//! An object is found among those of the tenant before anything else: its table
//! and its permissions come from there, never from what was asked.

mod model;
mod routes;
mod store;

use axum::Router;
use crm_kernel::{Db, Migration, Module};

pub struct Records;

impl Module for Records {
    fn name(&self) -> &'static str {
        "records"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas", "guards"]
    }

    /// It has no table of its own.
    fn migrations(&self) -> &'static [Migration] {
        &[]
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

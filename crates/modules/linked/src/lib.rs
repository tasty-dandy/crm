//! The rows of the tables that each tenant links to its objects or to those of
//! the program, all of them the same way: as the addresses of an account. Their
//! tables are made by `schemas`.
//!
//! A table is found among those of the tenant before anything else: what it is
//! linked to, and who may see or change its rows, come from there, never from
//! what was asked. The rights are those of the object.

mod routes;
mod store;

use axum::Router;
use crm_kernel::{Db, Migration, Module};
use crm_schemas::Table;

pub use store::{Place, change, check_open, find, ids, put, take_out, tell};

pub struct Linked {
    /// Those of the program that tenants can extend.
    pub tables: &'static [Table],
}

impl Module for Linked {
    fn name(&self) -> &'static str {
        "linked"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas"]
    }

    /// It has no table of its own.
    fn migrations(&self) -> &'static [Migration] {
        &[]
    }

    fn routes(&self) -> Router<Db> {
        routes::routes(self.tables)
    }
}

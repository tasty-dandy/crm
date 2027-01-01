//! The rows of the tables that each tenant links to its objects or to those of
//! the program, all of them the same way: as the addresses of an account. Their
//! tables are made by `schemas`.
//!
//! A table is found among those of the tenant before anything else: what it is
//! linked to, and who may see or change its rows, come from there, never from
//! what was asked. The rights are those of the object.

mod routes;
mod store;
mod views;

use axum::Router;
use crm_kernel::events::BoxFuture;
use crm_kernel::views::{Page, Part};
use crm_kernel::{Db, Migration, Module, Result, TenantTx};
use crm_schemas::Table;
use uuid::Uuid;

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

    fn part<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        key: &'a str,
        object: &'a str,
        id: Uuid,
        page: Page,
    ) -> BoxFuture<'a, Result<Option<Part>>> {
        let _ = object;
        Box::pin(views::part(tx, self.tables, key, id, page))
    }

    fn routes(&self) -> Router<Db> {
        routes::routes(self.tables)
    }
}

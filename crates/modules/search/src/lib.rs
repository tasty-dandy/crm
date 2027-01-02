//! The search of the whole CRM: what is typed once is looked for in every type of record.
//!
//! - It looks in the fields that the company chose: see [`crm_schemas::sought`]. None at first.
//! - [`index`] keeps what they have apart, ready to be searched, as the records change.
//! - [`finding`] answers, with what whoever asks may see and nothing else: a record, a field or
//!   a count that they have no right to is not there at all.
//! - What a value leads to, such as a step of a list or someone, is found by what it is called
//!   now, in the language of whoever asks: see [`codes`].
//! - [`opened`] has the last records that each person opened, and [`preview`] what is shown of
//!   one that is not open yet.
//!
//! Nothing is written here for a type of record: those that a company makes are searched too.

mod codes;
mod finding;
mod index;
mod opened;
mod preview;
mod routes;
mod typed;

use axum::Router;
use crm_kernel::events::BoxFuture;
use crm_kernel::merging::{Holding, Merge, Moved};
use crm_kernel::{Db, Migration, Module, Result, TenantTx};
use crm_schemas::Table;

pub struct Search {
    /// Those that the fields of a company go in.
    pub tables: &'static [Table],
}

/// Why what it has does not follow a merge.
const MADE_AGAIN: &str = "it is made again from the records";

impl Module for Search {
    fn name(&self) -> &'static str {
        "search"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas", "views"]
    }

    fn holdings(&self) -> &'static [Holding] {
        const {
            &[
                Holding::stays("search.names", "record_id", MADE_AGAIN),
                Holding::stays("search.entries", "record_id", MADE_AGAIN),
                Holding::follows("search.opened", "record_id"),
            ]
        }
    }

    fn migrations(&self) -> &'static [Migration] {
        &[Migration {
            version: 1,
            sql: include_str!("../migrations/0001_search.sql"),
        }]
    }

    /// What someone opened says nothing in another environment.
    fn derived(&self) -> &'static [&'static str] {
        &[
            "search.names",
            "search.entries",
            "search.indexed",
            "search.state",
            "search.opened",
        ]
    }

    fn merge<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        merge: &'a Merge<'a>,
    ) -> BoxFuture<'a, Result<Vec<Moved>>> {
        Box::pin(opened::merge(tx, merge))
    }

    fn work<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<bool>> {
        Box::pin(index::work(tx, self.tables))
    }

    fn settle<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<()>> {
        Box::pin(index::after(tx, self.tables))
    }

    fn routes(&self) -> Router<Db> {
        routes::routes(self.tables)
    }
}

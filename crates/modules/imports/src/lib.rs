//! Files of spreadsheets that fill the accounts, the contacts and the objects of the tenant,
//! without any script.
//!
//! - An **import** says once where each column goes. It is then run again with each new file.
//!   It is settled right in the production: neither a setting, nor in a version, nor in a copy.
//! - A **run** is a file that was sent, by the screen or by a program, at the same address. It
//!   is read at once ([`file`]), and its rows then wait in the database.
//! - Each row is what a message is for a transaction: it enters whole, or not at all, and it
//!   is written by the same [`crm_transactions::put`], with the same norms, lists, links,
//!   events and history as on the screens. Only what it gives was worked out from its cells
//!   ([`plan`]) instead of a script. An account and a contact are written by their own
//!   functions, with what goes with them on the same row ([`beside`]). The messages that programs send are done one after the
//!   other, and never wait for a file: rows have their own table, and their own turn ([`work`]).
//! - What neither a column nor the import says of a new record can come from a preset
//!   ([`presets`]), read again each time.
//! - The record that a row is already is told by the duplicate rules of the object, and by
//!   nothing else.
//! - A **trial** does all of it, and takes each row back. What the record would have been is
//!   kept, to look at it ([`preview`]), until the rows are imported or forgotten.
//! - A row that is refused stays so until someone settles it ([`settling`]): it is corrected,
//!   tried again with the import as it is now, or given up. What enters then belongs to the
//!   same run.
//! - A row that only looks like a record is set aside ([`alike`]): someone says whether it is
//!   another one, or which record it is. A program is not asked, but told.
//! - The last run of an import can be undone, but for what someone changed since.

mod alike;
mod beside;
mod cell;
mod convert;
mod file;
mod model;
mod objects;
mod plan;
mod presets;
mod preview;
mod problem;
pub mod published;
mod reading;
mod reason;
mod receive;
mod refusals;
mod routes;
mod runs;
mod settling;
mod slots;
mod store;
mod work;

use axum::Router;
use crm_kernel::events::{BoxFuture, CalledOut, ObjectType};
use crm_kernel::merging::Holding;
use crm_kernel::people::Person;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{Context, Db, Migration, Module, Permission, Result, TenantTx};
use crm_schemas::Table;

pub use reason::Reason;

/// To settle imports and to run them. What they write still needs the rights on the object.
pub const RUN: Permission = Permission::new("imports.run");

const IMPORT: &str = "import";
const IMPORTS: &str = "imports.imports";

pub struct Imports {
    /// Those of the program, that links can lead to.
    pub tables: &'static [Table],
}

impl Module for Imports {
    fn name(&self) -> &'static str {
        "imports"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &[
            "schemas",
            "presets",
            "accounts",
            "contacts",
            "workflows",
            "records",
            "transactions",
            "webhooks",
        ]
    }

    fn holdings(&self) -> &'static [Holding] {
        const {
            &[Holding::stays(
                "imports.rows",
                "record_id",
                "it tells what the line of the file became",
            )]
        }
    }

    fn migrations(&self) -> &'static [Migration] {
        &[
            Migration {
                version: 1,
                sql: include_str!("../migrations/0001_imports.sql"),
            },
            Migration {
                version: 2,
                sql: include_str!("../migrations/0002_settling.sql"),
            },
            Migration {
                version: 3,
                sql: include_str!("../migrations/0003_preview.sql"),
            },
            Migration {
                version: 4,
                sql: include_str!("../migrations/0004_accounts.sql"),
            },
            Migration {
                version: 5,
                sql: include_str!("../migrations/0005_alike.sql"),
            },
            Migration {
                version: 6,
                sql: include_str!("../migrations/0006_presets.sql"),
            },
        ]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[RUN]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    /// Settled in the production, whatever is locked.
    fn unlocked(&self) -> &'static [&'static str] {
        &[IMPORTS]
    }

    /// Nothing but the files that wait, and what became of their rows.
    fn derived(&self) -> &'static [&'static str] {
        &[
            "imports.runs",
            "imports.rows",
            "imports.keys",
            "imports.looks",
        ]
    }

    fn bringing(&self) -> &'static [&'static str] {
        objects::BRINGING
    }

    /// Nothing waits for them: a preset that they have can be deleted.
    fn uses<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(presets::users(tx, setting))
    }

    fn go_on<'a>(&'a self, db: &'a Db, ctx: &'a Context) -> BoxFuture<'a, Result<CalledOut>> {
        Box::pin(work::go_on(db, self.tables, ctx))
    }

    fn forget<'a>(&'a self, tx: &'a mut TenantTx, person: &'a Person) -> BoxFuture<'a, Result<()>> {
        Box::pin(work::forget_person(tx, person))
    }

    fn routes(&self) -> Router<Db> {
        routes::routes(self.tables)
    }

    fn published(&self) -> Option<Router<Db>> {
        Some(published::routes(self.tables))
    }
}

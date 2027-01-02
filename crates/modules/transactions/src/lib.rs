//! What the modules of the tenant do with the messages that other programs send: they
//! write them in their own tables, all or nothing.
//!
//! - A **transaction** is a setting of a module, for one method of a service. A method has
//!   one at most: a message is then either done or not.
//! - Its **steps** are done in order. Each one writes in a table of the module, an object
//!   or a table linked to one, or in the accounts, the contacts and what goes with them
//!   ([`base`]), what its script gives: a record, or a list of them. The
//!   script reads the message in `$.event`, and what each step before gave, with the id of
//!   its record, in `$.step_1`, `$.step_2`…
//! - The **key** of a step tells which record is meant. What a script does not give is
//!   left as it is, and what it gives as `null` is emptied. Without a key, a record is the one
//!   that the duplicate rules find, those of its linked tables too: see [`same`].
//! - A step can also **delete**: a record is archived, a row of a linked table is removed.
//!   The rows that a record has and that its message does not give are kept, unless the step
//!   says otherwise ([`model::Missing`]).
//! - The rows of a linked table go to the record of the last step before on its object.
//!
//! Before it is saved, a transaction can be tried with a message, that leaves nothing: see
//! [`trial`].
//!
//! When a service gets a new version of its contract, its transactions are copied for it:
//! see [`review`] for what someone has to look at there. Another service with the same
//! contract can get a copy of them too: see [`copying`].
//!
//! Nothing waits for a script inside a transaction of the database: see [`playing`]. What
//! is written goes the same way as on the screens: same norms, same lists, same events,
//! same history.

mod base;
mod completing;
mod copying;
mod model;
mod objects;
mod playing;
mod reason;
mod review;
mod routes;
mod rows;
mod same;
mod store;
mod trial;

use axum::Router;
use crm_kernel::elements::{self, Element, Kind, Row};
use crm_kernel::events::{BoxFuture, Expected, Known, ObjectType, Processing, Received};
use crm_kernel::structure::Block;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{
    Context, Db, Migration, Module, Result, SettingsState, SettingsTable, TenantTx, Whole,
};
use crm_schemas::Table;
use crm_webhooks::{Adopting, Copied, Offering, VersionUses};
use uuid::Uuid;

pub use base::{Along, Base};
pub use completing::{Completed, Wanted, complete};
pub use playing::{Unwritten, put, put_base, take_turn};
pub use reason::Reason;
pub use rows::{LinkedTable, Rows, TABLES, add_rows, apart, known, row_field};

/// Kind of a transaction among the settings that rely on others.
pub const TRANSACTION: &str = "transaction";

const TRANSACTIONS: &str = "transactions.transactions";

pub struct Transactions {
    /// Those of the program that tenants can extend.
    pub tables: &'static [Table],
}

/// What becomes of the transactions when a service gets a new version of its contract, or
/// loses one, or when another service starts with what it has.
pub struct Versions {
    /// Those of the program that tenants can extend.
    pub tables: &'static [Table],
}

impl VersionUses for Versions {
    fn copy<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        service: Uuid,
        versions: (&'a str, &'a str),
        methods: &'a [(String, String)],
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(store::copy(tx, service, versions, methods))
    }

    fn take_away<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        service: Uuid,
        version: &'a str,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(store::forget(tx, service, version))
    }

    fn offered<'a>(
        &'a self,
        db: &'a Db,
        ctx: &'a Context,
        offering: Offering<'a>,
    ) -> BoxFuture<'a, Result<Vec<Copied>>> {
        Box::pin(copying::offered(db, ctx, self.tables, offering))
    }

    fn adopt<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        copied: &'a [Copied],
        adopting: Adopting<'a>,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(copying::adopt(tx, self.tables, copied, adopting))
    }
}

impl Module for Transactions {
    fn name(&self) -> &'static str {
        "transactions"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &[
            "schemas", "webhooks", "records", "linked", "accounts", "contacts",
        ]
    }

    fn migrations(&self) -> &'static [Migration] {
        &[
            Migration {
                version: 1,
                sql: include_str!("../migrations/0001_transactions.sql"),
            },
            Migration {
                version: 2,
                sql: include_str!("../migrations/0002_copies.sql"),
            },
        ]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn settings(&self) -> &'static [SettingsTable] {
        const {
            &[SettingsTable::new(TRANSACTIONS)
                .named_by(&["service_id", "contract_version", "method"])
                .in_modules(|all| crm_schemas::rows_told(all, TRANSACTIONS, "module"))]
        }
    }

    fn upgrade_settings(&self, state: &mut SettingsState) {
        store::upgrade(state);
    }

    fn check_closing<'a>(&'a self, db: &'a Db, ctx: &'a Context) -> BoxFuture<'a, Result<()>> {
        Box::pin(review::check_closing(db, ctx))
    }

    fn take_away(&self, state: &mut SettingsState, whole: &Whole) {
        store::take_away(state, whole);
    }

    fn check_settings(&self, settings: &SettingsState, _: &[Block]) -> Result<()> {
        store::check_settings(settings)
    }

    fn unsound<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(store::unsound(tx, self.tables))
    }

    fn uses<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(store::relying_on(tx, setting))
    }

    fn expects<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        service: Uuid,
        message: &'a Known,
    ) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async move {
            let Known { version, method } = message;
            let found = store::of_method(tx, service, version, method).await?;
            Ok(found.is_some())
        })
    }

    fn all_expected<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Expected>>> {
        Box::pin(store::expected(tx))
    }

    fn receive_message<'a>(
        &'a self,
        db: &'a Db,
        message: &'a Received,
    ) -> BoxFuture<'a, Result<Processing>> {
        Box::pin(playing::receive(db, self.tables, message))
    }

    fn elements<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Element>>> {
        Box::pin(elements::rows(
            tx,
            Kind::Transaction,
            TRANSACTIONS,
            Row {
                key: "method",
                // Nobody translates it.
                labels: "jsonb_build_object('en', method)",
                ..elements::IN_A_MODULE
            },
        ))
    }

    fn routes(&self) -> Router<Db> {
        routes::routes(self.tables)
    }
}

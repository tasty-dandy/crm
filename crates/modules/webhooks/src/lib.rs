//! What other programs send to the tenant: who they are, and what their messages look
//! like. Nothing is received yet.
//!
//! - A **service** is a source of messages, that an administrator declares.
//! - Its **contract** tells what it sends: an OpenAPI 3.1 document, whose section
//!   `webhooks` is read. It is published by the other program, or put in the space
//!   « Contrats entrants ». Either way, the CRM works with its own copy: whatever
//!   changes elsewhere changes nothing here.
//! - A **method** is one kind of message. Only those that are exposed exist for the
//!   modules: see [`exposed`].
//! - A **model** is an object that the contract describes. What is about people is
//!   marked there, once for all the methods that have this model. The marks are kept
//!   next to the contract, never in it: it belongs to someone else.
//!
//! A contract is not trusted: its size, its depth, what it repeats and where it leads
//! are limited. See `document` for how it is read, `contract` for what it says, and
//! `reading` for the files that it leads to.
//!
//! What uses a service tells it in [`Module::uses`], for a setting of the kind
//! [`SERVICE`] whose key is its id: it is not deleted meanwhile.

mod contract;
mod document;
mod objects;
mod reading;
mod reason;
mod routes;
mod store;

use axum::Router;
use crm_kernel::events::{BoxFuture, ObjectType};
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{Db, Migration, Module, Result, SettingsTable, TenantTx};

pub use contract::{Contract, Field, Kind, Method, Model, Shape, Wrap};
pub use reason::Reason;
pub use store::{Exposed, Marks, exposed};

/// Kind of a service among the settings that others use.
pub const SERVICE: &str = "webhook_service";
/// The same for a contract.
pub const CONTRACT: &str = "webhook_contract";

const SERVICES: &str = "webhooks.services";
const CONTRACTS: &str = "webhooks.contracts";

pub struct Webhooks;

impl Module for Webhooks {
    fn name(&self) -> &'static str {
        "webhooks"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas"]
    }

    fn migrations(&self) -> &'static [Migration] {
        &[Migration {
            version: 1,
            sql: include_str!("../migrations/0001_webhooks.sql"),
        }]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn settings(&self) -> &'static [SettingsTable] {
        const { &[SettingsTable::new(CONTRACTS), SettingsTable::new(SERVICES)] }
    }

    fn uses<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(store::relying_on(tx, setting))
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

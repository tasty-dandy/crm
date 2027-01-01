//! What other programs send to the tenant: who they are, and what their messages look
//! like. See `receiving` for what happens to a message.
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
//! - An **identifier** tells what a message is about, such as an order: a script of the
//!   tenant works it out. See `identifiers` for its settings.
//!
//! A contract is not trusted: its size, its depth, what it repeats and where it leads
//! are limited. See `document` for how it is read, `contract` for what it says, and
//! `reading` for the files that it leads to.
//!
//! What uses a service tells it in [`Module::uses`], for a setting of the kind
//! [`SERVICE`] whose key is its id: it is not deleted meanwhile. The same for a method, of
//! the kind [`METHOD`]: it stays exposed.

mod changing;
mod compare;
mod contract;
mod document;
mod gate;
mod identifiers;
mod keys;
mod objects;
mod proof;
mod reading;
mod reason;
mod receiving;
mod routes;
mod store;
mod versions;

use axum::Router;
use crm_kernel::events::{BoxFuture, Checked, Former, ObjectType};
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{Context, Db, Migration, Module, Result, SettingsState, SettingsTable, TenantTx};
use uuid::Uuid;

pub use compare::{Fate, fate, is_same};
pub use contract::{Contract, Field, Kind, Method, Model, Shape, Wrap};
pub use proof::Proof;
pub use reason::{Reason, Refusal};
pub use receiving::{MAX_BODY as MAX_MESSAGE, Rehearsal, Rehearsed};
pub use store::{
    Exposed, Marks, Methods, Successive, exposed, in_every_language, methods, methods_in,
    successive, version_within,
};

/// Kind of a service among the settings that others use.
pub const SERVICE: &str = "webhook_service";
/// The same for a version of its contract.
pub const VERSION: &str = "webhook_version";
/// The same for one of its exposed methods, within its version: see [`version_within`].
pub const METHOD: &str = "webhook_method";
/// The same for a contract.
pub const CONTRACT: &str = "webhook_contract";

const SERVICES: &str = "webhooks.services";
const VERSIONS: &str = "webhooks.versions";
const CONTRACTS: &str = "webhooks.contracts";
const FORMER_KEYS: &str = "webhooks.former_keys";

/// What does something with the messages of a service, for each version of its contract. It
/// is asked when someone adds a version, or takes one away.
pub trait VersionUses: Send + Sync {
    /// Does with methods of a version what it does with those of another one: a copy, that
    /// lives its own life. `methods`: each one with the one that it goes to.
    fn copy<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        service: Uuid,
        versions: (&'a str, &'a str),
        methods: &'a [(String, String)],
    ) -> BoxFuture<'a, Result<()>>;

    /// Does nothing more with the messages of this version.
    fn take_away<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        service: Uuid,
        version: &'a str,
    ) -> BoxFuture<'a, Result<()>>;
}

pub struct Webhooks {
    pub uses: &'static [&'static dyn VersionUses],
}

impl Module for Webhooks {
    fn name(&self) -> &'static str {
        "webhooks"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas"]
    }

    fn migrations(&self) -> &'static [Migration] {
        &[
            Migration {
                version: 1,
                sql: include_str!("../migrations/0001_webhooks.sql"),
            },
            Migration {
                version: 2,
                sql: include_str!("../migrations/0002_receiving.sql"),
            },
            Migration {
                version: 3,
                sql: include_str!("../migrations/0003_identifiers.sql"),
            },
            Migration {
                version: 4,
                sql: include_str!("../migrations/0004_versions.sql"),
            },
        ]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn settings(&self) -> &'static [SettingsTable] {
        const {
            &[
                SettingsTable::new(CONTRACTS),
                SettingsTable::new(SERVICES),
                SettingsTable::new(VERSIONS).named_by(&["service_id", "name"]),
                SettingsTable::new(FORMER_KEYS),
            ]
        }
    }

    fn upgrade_settings(&self, state: &mut SettingsState) {
        keys::upgrade(state);
    }

    fn receivers(&self, settings: &SettingsState) -> Vec<Uuid> {
        let services = settings.get(SERVICES).into_iter().flatten();
        let id = |service: &serde_json::Value| service["id"].as_str()?.parse().ok();
        services.filter_map(id).collect()
    }

    fn check_again<'a>(
        &'a self,
        db: &'a Db,
        ctx: &'a Context,
        message: &'a Former,
    ) -> BoxFuture<'a, Result<Option<Checked>>> {
        Box::pin(receiving::check_again(db, ctx, message))
    }

    fn public_routes(&self) -> Option<Router<Db>> {
        Some(receiving::routes())
    }

    fn uses<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(store::relying_on(tx, setting))
    }

    fn routes(&self) -> Router<Db> {
        routes::routes(self.uses)
    }
}

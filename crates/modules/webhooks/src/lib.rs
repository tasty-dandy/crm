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
//! A contract is not trusted: see [`crm_openapi`] for how it is read.
//!
//! What a message has about people goes at a date: see `retention`.
//!
//! What uses a service tells it in [`Module::uses`], for a setting of the kind
//! [`SERVICE`] whose key is its id: it is not deleted meanwhile. The same for a method, of
//! the kind [`METHOD`]: it stays exposed.

mod changing;
mod copying;
mod gate;
mod identifiers;
mod keys;
mod objects;
mod people;
mod proof;
mod reason;
mod receiving;
mod retention;
mod routes;
mod store;
mod versions;

use axum::Router;
use crm_kernel::culture::Labels;
use crm_kernel::events::{BoxFuture, Checked, Former, MessagesTouched, ObjectType};
use crm_kernel::people::Person;
use crm_kernel::structure::Block;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{Context, Db, Migration, Module, Result, SettingsState, SettingsTable, TenantTx};
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

pub use crm_openapi::compare::{Fate, fate, is_same};
pub use crm_openapi::{Contract, Field, Kind, Method, Model, Shape, Wrap};
pub use proof::Proof;
pub use reason::{Reason, Refusal};
pub use receiving::{MAX_BODY as MAX_MESSAGE, Rehearsal, Rehearsed};
pub use retention::usual_days;
pub use store::{
    Exposed, Marks, Methods, Successive, exposed, methods, methods_in, successive, version_within,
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
const LIMITS: &str = "webhooks.limits";
const FORMER_KEYS: &str = "webhooks.former_keys";

/// The field of a message that tells who sent it.
pub const SENDER: &str = "_sender";

/// What is done with the messages of a method, that another service can get a copy of.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "WebhookCopied")]
pub struct Copied {
    #[serde(skip)]
    pub id: Uuid,
    /// As it was read.
    #[serde(skip)]
    pub version: i32,
    pub method: String,
    /// The module that does it, for both services.
    pub module: String,
    pub module_names: Labels,
    /// The steps where nothing tells the records of a sender from those of another one.
    pub loose: Vec<Loose>,
}

/// A step that finds its record by a key that does not tell who sends it.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "WebhookLooseKey")]
pub struct Loose {
    /// The first one is 1.
    pub step: usize,
    /// Where it writes.
    pub table: Labels,
    /// The fields of its key.
    pub key: Vec<Labels>,
    /// How to add the sender to it. `null`: someone has to do it, as the script is not one
    /// that the CRM can change.
    pub sender: Option<SenderField>,
}

/// The field that has the sender, in the key of a step.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "WebhookSenderField")]
pub struct SenderField {
    pub names: Labels,
    /// The table does not have it yet.
    pub new: bool,
    #[serde(skip)]
    pub key: String,
    /// The script, that gives it.
    #[serde(skip)]
    pub script: String,
}

/// What another service can get.
#[derive(Clone, Copy)]
pub struct Offering<'a> {
    /// The one that has it, and the version of its contract.
    pub service: Uuid,
    pub version: &'a str,
    pub methods: &'a [String],
    /// Those whose identifier tells who sends the message.
    pub told_apart: &'a [String],
    /// The version that gets it, if it is there already: what it has stays.
    pub to: Option<(Uuid, &'a str)>,
}

/// Where a copy goes.
#[derive(Clone, Copy)]
pub struct Adopting<'a> {
    pub service: Uuid,
    pub version: &'a str,
    /// Its contract is not the same: someone looks at the copies.
    pub other_contract: bool,
    /// The keys that do not tell who sends a message get it, where the CRM can do it.
    pub with_sender: bool,
}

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

    /// What it does with the messages of a service, that another one can get.
    fn offered<'a>(
        &'a self,
        db: &'a Db,
        ctx: &'a Context,
        offering: Offering<'a>,
    ) -> BoxFuture<'a, Result<Vec<Copied>>>;

    /// Does the same with the messages of another service, as it was offered: a copy, that
    /// lives its own life.
    fn adopt<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        copied: &'a [Copied],
        adopting: Adopting<'a>,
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
            Migration {
                version: 5,
                sql: include_str!("../migrations/0005_retention.sql"),
            },
            Migration {
                version: 6,
                sql: include_str!("../migrations/0006_copies.sql"),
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
                SettingsTable::new(LIMITS),
            ]
        }
    }

    fn upgrade_settings(&self, state: &mut SettingsState) {
        keys::upgrade(state);
    }

    fn check_settings(&self, settings: &SettingsState, _: &[Block]) -> Result<()> {
        retention::check_settings(settings)
    }

    fn work<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<bool>> {
        Box::pin(retention::keep_messages(tx))
    }

    fn keep_messages<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<bool>> {
        Box::pin(retention::keep_messages(tx))
    }

    fn touched_messages<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        before: &'a SettingsState,
        after: &'a SettingsState,
    ) -> BoxFuture<'a, Result<MessagesTouched>> {
        Box::pin(retention::touched_by_settings(tx, before, after))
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

    fn forget<'a>(&'a self, tx: &'a mut TenantTx, person: &'a Person) -> BoxFuture<'a, Result<()>> {
        Box::pin(people::forget(tx, person))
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

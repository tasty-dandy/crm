//! Services: what the CRM or a module of the tenant proposes to do for whatever calls it,
//! an action of a workflow or anything else. All of them have the same base, that callers
//! know alone: see `base`. The CRM proposes some on its records: see `native`.
//!
//! A module proposes outside services. Each has a type, that tells how it is made. The
//! only one, OpenAPI, calls a method of a contract: one script writes what is sent, and
//! another one chooses what is kept of the answer.
//!
//! - What can be asked of a site is told by its contract, that a module has: see
//!   `contracts`. The CRM works with its own copy. What it is for is a category that
//!   the whole company shares: see `categories`.
//! - Where to ask, with which verb, and where the key goes: the contract says it, each
//!   time. See `way`.
//! - A service is a setting: which method, and its scripts. It goes with its module, and is
//!   changed in a copy only.
//! - What its scripts write is compared with the contract. Nothing else leaves.
//! - Its key is not: each environment has its own. See [`crm_kernel::services`], which
//!   is also the only way out.
//! - What it sends is accepted like code is, when it reaches a production: see
//!   [`crm_kernel::Sends`]. Until then it is never called there.
//! - Nobody calls a service for itself: they call it with something that they may use.
//!   Here, a table whose new rows it fills in (`fills`); elsewhere, a form that says
//!   that it needs it.
//!
//! It also proposes services written in Rust, from the registries of packages that the CRM
//! allows: see `rust`. They only compute, in the transaction of whoever calls.
//!
//! No transaction is ever open while a site is waited for.

mod addresses;
mod base;
mod building;
mod call;
mod categories;
mod contracts;
mod fills;
mod lasting;
mod model;
mod native;
mod objects;
mod reason;
mod records;
mod routes;
mod rust;
mod scripts;
mod sending;
mod store;
mod way;
mod words;

use axum::Router;
use crm_kernel::building::{Ahead, Built, Came, Form, Site};
use crm_kernel::culture::Labels;
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{self, Detail, Element, Kind, Row};
use crm_kernel::events::{BoxFuture, ObjectType};
use crm_kernel::registries;
use crm_kernel::structure::Block;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{
    Code, Context, Db, Migration, Module, Result, SettingsState, SettingsTable, TenantTx, Whole,
};
use crm_schemas::Table;
use rust::RUST_SERVICES;
use serde_json::{Map, Value};

pub use base::{
    Call, Choice, Expected, Field, Given, Kind as FieldKind, Offer, check, find, offers,
};
pub use call::{Answer, Inputs, MAX_INPUT, call};
pub use lasting::{Asks, time as wait_of};
pub use model::{Found, Service, name_of};
pub use reason::Reason;
pub use records::{Giving, Reading, check as check_read};
pub use rust::{
    INPUT as RUST_INPUT, INPUT_CHOICE as RUST_INPUT_CHOICE, OUTPUT as RUST_OUTPUT, RUST,
    RustContent, RustKind, RustService, is_rust, name_of as rust_name_of,
    store::{all as rust_services, kept as rust_kept, named as rust_named},
};
pub use sending::EVENT;
pub use store::{all, check_reach, kept, named, out_of_reach, relies};

/// Kind of a service among the settings that others use.
pub const SERVICE: &str = "service";
const FILL: &str = "service_fill";

/// The same for a contract of another program, within its module.
pub const CONTRACT: &str = "service_contract";

/// The same for a category of contracts.
pub const CATEGORY: &str = "service_category";

const CATEGORIES: &str = "services.categories";
const CONTRACTS: &str = "services.contracts";
const SERVICES: &str = "services.services";
const FILLS: &str = "services.fills";

pub struct Services {
    /// What can be filled, in the order shown to people.
    pub tables: &'static [Table],
}

impl Module for Services {
    fn name(&self) -> &'static str {
        "services"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas", "presets"]
    }

    fn migrations(&self) -> &'static [Migration] {
        &[
            Migration {
                version: 1,
                sql: include_str!("../migrations/0001_services.sql"),
            },
            Migration {
                version: 2,
                sql: include_str!("../migrations/0002_contracts.sql"),
            },
            Migration {
                version: 3,
                sql: include_str!("../migrations/0003_categories.sql"),
            },
            Migration {
                version: 4,
                sql: include_str!("../migrations/0004_types.sql"),
            },
            Migration {
                version: 5,
                sql: include_str!("../migrations/0005_programs.sql"),
            },
            Migration {
                version: 6,
                sql: include_str!("../migrations/0006_addresses.sql"),
            },
            Migration {
                version: 7,
                sql: include_str!("../migrations/0007_rust.sql"),
            },
        ]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn settings(&self) -> &'static [SettingsTable] {
        const {
            &[
                SettingsTable::new(CATEGORIES).named_by(&["key"]),
                SettingsTable::new(CONTRACTS)
                    .named_by(&["module", "key"])
                    .in_modules(|all| crm_schemas::rows_told(all, CONTRACTS, "module")),
                SettingsTable::new(SERVICES)
                    .named_by(&["module", "key"])
                    .in_modules(|all| crm_schemas::rows_told(all, SERVICES, "module")),
                SettingsTable::new(RUST_SERVICES)
                    .named_by(&["module", "key"])
                    .in_modules(|all| crm_schemas::rows_told(all, RUST_SERVICES, "module")),
                SettingsTable::new(FILLS)
                    .named_by(&["target"])
                    .in_modules(fills::in_modules),
            ]
        }
    }

    fn upgrade_settings(&self, state: &mut SettingsState) {
        store::upgrade(state);
    }

    fn complete_settings(&self, state: &mut SettingsState, from: i64) {
        fills::complete(state, from);
    }

    fn take_away(&self, state: &mut SettingsState, whole: &Whole) {
        let text =
            |row: &serde_json::Value, key: &str| row[key].as_str().unwrap_or_default().to_owned();
        for table in [CONTRACTS, SERVICES, RUST_SERVICES] {
            if let Some(rows) = state.get_mut(table) {
                rows.retain(|row| !whole.is_module(&text(row, "module")));
            }
        }
        if let Some(rows) = state.get_mut(FILLS) {
            rows.retain(|row| {
                !whole.has(&text(row, "target")) && !whole.has(&text(row, "service"))
            });
        }
    }

    fn unsound<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(async {
            let mut unsound = store::unsound(tx).await?;
            unsound.extend(rust::store::unsound(tx).await?);
            unsound.extend(fills::unsound(tx, self.tables).await?);
            Ok(unsound)
        })
    }

    fn check_settings(&self, settings: &SettingsState, _: &[Block]) -> Result<()> {
        contracts::check_settings(settings)?;
        store::check_settings(settings)?;
        rust::store::check_settings(settings)?;
        fills::check_settings(settings)
    }

    fn packages<'a>(
        &'a self,
        tx: &'a mut TenantTx,
    ) -> BoxFuture<'a, Result<Vec<registries::PackageUse>>> {
        Box::pin(rust::store::packages(tx))
    }

    fn code(&self, settings: &SettingsState) -> Result<Vec<Code>> {
        store::code(settings)
    }

    fn uses<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(async {
            if setting.kind == CATEGORY {
                return categories::relying_on(tx, setting.key).await;
            }
            let mut uses = store::relying_on(tx, setting).await?;
            uses.extend(fills::relying_on(tx, self.tables, setting).await?);
            Ok(uses)
        })
    }

    fn elements<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Element>>> {
        Box::pin(async {
            let contract = Row {
                // Nobody translates it.
                labels: "jsonb_build_object('en', name)",
                ..elements::IN_A_MODULE
            };
            let category = Row {
                module: "NULL::text",
                archived_at: "NULL::timestamptz",
                ..elements::IN_A_MODULE
            };
            let mut all = elements::rows(tx, Kind::Contract, CONTRACTS, contract).await?;
            all.extend(elements::rows(tx, Kind::Service, SERVICES, elements::IN_A_MODULE).await?);
            let in_rust = elements::rows(tx, Kind::Service, RUST_SERVICES, elements::IN_A_MODULE);
            all.extend(in_rust.await?);
            all.extend(elements::rows(tx, Kind::ServiceCategory, CATEGORIES, category).await?);
            Ok(all)
        })
    }

    fn element<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        element: &'a Element,
    ) -> BoxFuture<'a, Result<Option<Detail>>> {
        Box::pin(building::detail(tx, element))
    }

    fn build_deeds<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
    ) -> BoxFuture<'a, Result<Vec<Deed>>> {
        Box::pin(building::deeds(tx, site))
    }

    fn build_form<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
        given: &'a Map<String, Value>,
    ) -> BoxFuture<'a, Result<Option<Form>>> {
        Box::pin(building::form(tx, site, (key, given)))
    }

    fn build_confirmation<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
    ) -> BoxFuture<'a, Result<Option<Labels>>> {
        Box::pin(building::confirmation(tx, site, key))
    }

    fn build<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
        values: &'a Map<String, Value>,
    ) -> BoxFuture<'a, Result<Option<Built>>> {
        Box::pin(building::build(tx, self.tables, site, (key, values)))
    }

    fn build_ahead<'a>(&'a self, asked: Ahead<'a>) -> BoxFuture<'a, Result<Option<Came>>> {
        Box::pin(building::ahead(asked))
    }

    fn built<'a>(
        &'a self,
        db: &'a Db,
        ctx: &'a Context,
        site: &'a Site,
        key: &'a str,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(building::built(db, ctx, site, key))
    }

    fn routes(&self) -> Router<Db> {
        routes::routes(self.tables)
    }
}

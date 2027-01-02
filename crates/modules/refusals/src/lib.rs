//! « Refuse an action »: what each company keeps people from doing to some of its records.
//!
//! - A rule is a setting of a type of record: an action, the guard of the records that it
//!   refuses, and what people are told. See [`model`].
//! - Whoever writes a record tells it first, through [`crm_kernel::acts`]: a screen, a
//!   program, a message or a workflow are refused alike. This module knows none of them.
//! - The guard looks at all the records, even those that the person does not see. They are
//!   only told the message. See [`refusing`].
//! - Some roles can go on anyway, once and by saying why: see [`crm_kernel::Context::overrides`].
//!   The history of the record tells it. An administrator is not one of them by nature.

mod asked;
mod model;
mod objects;
mod reason;
mod refusing;
mod routes;
mod store;

use axum::Router;
use crm_kernel::acts::Act;
use crm_kernel::elements::{self, Element, Kind, Row};
use crm_kernel::events::{BoxFuture, ObjectType};
use crm_kernel::merging::Holding;
use crm_kernel::people::Person;
use crm_kernel::structure::Block;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{
    Db, Follower, Migration, Module, Result, SettingsState, SettingsTable, TenantTx, Whole,
};

pub use reason::{Reason, RefusedBy};

const RULE: &str = "refusal_rule";
const RULES: &str = "refusals.rules";
const OVERRIDE: &str = "refusal_override";
const OVERRIDES: &str = "refusals.overrides";

pub struct Refusals;

impl Module for Refusals {
    fn name(&self) -> &'static str {
        "refusals"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas", "guards"]
    }

    fn holdings(&self) -> &'static [Holding] {
        const {
            &[Holding::stays(
                "refusals.overrides",
                "record_id",
                "it tells who went on in spite of a rule",
            )]
        }
    }

    fn migrations(&self) -> &'static [Migration] {
        &[Migration {
            version: 1,
            sql: include_str!("../migrations/0001_refusals.sql"),
        }]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn followers(&self) -> &'static [Follower] {
        &[Follower {
            object: OVERRIDE,
            table: OVERRIDES,
            to: &[("object", "record_id")],
        }]
    }

    fn settings(&self) -> &'static [SettingsTable] {
        const {
            &[SettingsTable::new(RULES)
                .named_by(&["object", "key"])
                .also_in_modules(|all| crm_schemas::rows_in_modules(all, RULES, "object"))]
        }
    }

    fn take_away(&self, state: &mut SettingsState, whole: &Whole) {
        if let Some(rules) = state.get_mut(RULES) {
            rules.retain(|rule| !rule["object"].as_str().is_some_and(|name| whole.has(name)));
        }
    }

    fn check_settings(&self, settings: &SettingsState, _: &[Block]) -> Result<()> {
        store::check_settings(settings)
    }

    fn unsound<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(store::unsound(tx))
    }

    fn uses<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(store::relying_on(tx, setting))
    }

    fn check_act<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        act: &'a Act<'a>,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(refusing::check(tx, act))
    }

    fn forget<'a>(&'a self, tx: &'a mut TenantTx, person: &'a Person) -> BoxFuture<'a, Result<()>> {
        Box::pin(refusing::forget(tx, person))
    }

    fn elements<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Element>>> {
        let row = Row {
            module: "substring(object FROM '^m_([a-z0-9_]+)[.]')",
            archived_at: "schemas.archived_at(object)",
            ..elements::IN_A_MODULE
        };
        Box::pin(elements::rows(tx, Kind::RefusalRule, RULES, row))
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

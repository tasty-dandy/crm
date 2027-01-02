//! Events that leave at a date of the records: « 30 days before the end of the contract ».
//!
//! - A rule is a setting of an event that the tenant made: which records, which date,
//!   how long before or after, at what time and where, and what the event says of the
//!   record. See `rule`.
//! - What waits is in `kernel.reminders`, sorted by date: nothing ever goes through the
//!   records to look for dates. An event about a record moves what it has there, and the
//!   records that were there before a rule are looked at once. See `departures`.
//! - The guard and the values are read when the event leaves, never before.

mod building;
mod building_words;
mod choices;
mod coming;
mod departures;
mod objects;
mod reason;
mod routes;
mod rule;
mod store;

use std::sync::Arc;

use axum::Router;
use crm_kernel::building::{Built, Form, Site};
use crm_kernel::culture::Labels;
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{Detail, Element};
use crm_kernel::events::{BoxFuture, Coming, Due, Listener, ObjectType, Told};
use crm_kernel::merging::Holding;
use crm_kernel::records::Values;
use crm_kernel::structure::Block;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{Db, Migration, Module, Result, SettingsState, SettingsTable, TenantTx, Whole};

pub use reason::Reason;
use uuid::Uuid;

/// Kind of a rule among the settings that use others.
pub const RULE: &str = "date_rule";

const RULES: &str = "agenda.rules";

pub struct Agenda;

impl Module for Agenda {
    fn name(&self) -> &'static str {
        "agenda"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas", "guards", "presets"]
    }

    fn holdings(&self) -> &'static [Holding] {
        const {
            &[Holding::stays(
                "agenda.departures",
                "object_id",
                "the event left about this record",
            )]
        }
    }

    fn migrations(&self) -> &'static [Migration] {
        &[
            Migration {
                version: 1,
                sql: include_str!("../migrations/0001_agenda.sql"),
            },
            Migration {
                version: 2,
                sql: include_str!("../migrations/0002_coming.sql"),
            },
        ]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn settings(&self) -> &'static [SettingsTable] {
        const {
            &[SettingsTable::new(RULES)
                .in_modules(|all| crm_schemas::rows_told(all, RULES, "module"))]
        }
    }

    /// A copy works them out for its own records: see `departures::fill`.
    fn derived(&self) -> &'static [&'static str] {
        &["agenda.departures", "agenda.fills"]
    }

    fn work<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<bool>> {
        Box::pin(departures::fill(tx))
    }

    fn depart<'a>(&'a self, tx: &'a mut TenantTx, due: &'a Due) -> BoxFuture<'a, Result<bool>> {
        Box::pin(departures::depart(tx, due))
    }

    fn coming<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        planned: &'a [Coming],
    ) -> BoxFuture<'a, Result<Vec<Told>>> {
        Box::pin(coming::told(tx, planned))
    }

    fn take_away(&self, state: &mut SettingsState, whole: &Whole) {
        store::take_away(state, whole);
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

    fn listeners(&self) -> Vec<Arc<dyn Listener>> {
        departures::listeners()
    }

    fn inner_element<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        id: Uuid,
    ) -> BoxFuture<'a, Result<Option<Element>>> {
        Box::pin(building::element(tx, id))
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
        given: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Form>>> {
        Box::pin(building::form(tx, site, key, given))
    }

    fn build_confirmation<'a>(
        &'a self,
        _: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
    ) -> BoxFuture<'a, Result<Option<Labels>>> {
        Box::pin(async move { Ok(building::confirmation(site, key)) })
    }

    fn build<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
        values: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Built>>> {
        Box::pin(building::build(tx, site, key, values))
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

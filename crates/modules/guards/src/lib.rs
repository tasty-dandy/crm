//! Guards: « only if… », the same way everywhere.
//!
//! A guard is a setting of the tenant: conditions on a type of record, under a
//! name. The other modules use it by its key, and never keep conditions of
//! their own. This one knows none of them: it finds the types of record, their
//! information and their relations in what each module declares.
//!
//! To use guards, a module:
//! - keeps the key of a guard in its settings, after [`check`];
//! - asks [`is_met`] about a record, saved or being typed, and [`filter`] for a
//!   condition to put in its own queries;
//! - tells which of its settings use a guard in [`crm_kernel::Module::uses`],
//!   for a setting of the kind [`GUARD`].
//!
//! Both answers come from the same SQL, so they always agree: see `query.rs`.
//!
//! A module that this one is made on names a guard through
//! [`crm_kernel::conditions`]: the fields that lead to a record do.
//!
//! What a module does with several guards at once goes through [`Conditions`]. The
//! [`Catalogue`] tells what every type of record says and leads to: the widgets
//! read it too, for nothing to be declared twice.

mod building;
mod building_words;
mod check;
mod information;
mod model;
mod objects;
mod query;
mod reason;
mod routes;
mod store;

use axum::Router;
use crm_kernel::building::{Built, Form, Site};
use crm_kernel::conditions::{Asked, Condition};
use crm_kernel::culture::Labels;
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{self, Detail, Element, Row};
use crm_kernel::events::{BoxFuture, ObjectType};
use crm_kernel::records::Values;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{
    Db, Migration, Module, Permission, Result, SettingsState, SettingsTable, TenantTx, Whole,
};

pub use check::check_value;
pub use information::{
    Catalogue, Information, Kind, Link, Place, Property, SentType, Via, find, read, way_back_from,
};
pub use model::Guard;
pub use query::{Filter, Subject};
pub use reason::Reason;
pub use store::{
    Conditions, Narrowing, all, check, check_all, filter, is_met, is_met_among, measured, names,
    object_of, unsuited,
};

/// Kind of a guard among the settings that others use.
pub const GUARD: &str = "guard";

/// To make guards, change them and remove them. All the members read them.
pub const WRITE: Permission = Permission::new("guards.write");

const TABLE: &str = "guards.guards";

pub struct Guards;

impl Module for Guards {
    fn name(&self) -> &'static str {
        "guards"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas"]
    }

    fn migrations(&self) -> &'static [Migration] {
        &[
            Migration {
                version: 1,
                sql: include_str!("../migrations/0001_guards.sql"),
            },
            Migration {
                version: 2,
                sql: include_str!("../migrations/0002_accents.sql"),
            },
        ]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[WRITE]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn settings(&self) -> &'static [SettingsTable] {
        const {
            &[SettingsTable::new(TABLE)
                .named_by(&["key"])
                .also_in_modules(|all| crm_schemas::rows_in_modules(all, TABLE, "object"))]
        }
    }

    fn take_away(&self, state: &mut SettingsState, whole: &Whole) {
        if let Some(guards) = state.get_mut(TABLE) {
            guards.retain(|guard| !guard["object"].as_str().is_some_and(|name| whole.has(name)));
        }
    }

    fn unsound<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(store::unsound(tx))
    }

    fn condition<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        asked: &'a Asked<'a>,
    ) -> BoxFuture<'a, Result<Option<Condition>>> {
        Box::pin(async { store::condition(tx, asked).await.map(Some) })
    }

    fn conditions_about<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
    ) -> BoxFuture<'a, Result<Vec<(String, Labels)>>> {
        Box::pin(async move {
            let mut all = store::all(tx).await?;
            all.retain(|guard| guard.object == object && guard.other.is_none());
            Ok(all.into_iter().map(|one| (one.key, one.labels)).collect())
        })
    }

    fn uses<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(store::relying_on(tx, setting))
    }

    fn elements<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Element>>> {
        Box::pin(elements::rows(
            tx,
            elements::Kind::Guard,
            TABLE,
            Row {
                module: "NULL::text",
                archived_at: "schemas.archived_at(object)",
                ..elements::IN_A_MODULE
            },
        ))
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
        values: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Built>>> {
        Box::pin(building::build(tx, site, key, values))
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

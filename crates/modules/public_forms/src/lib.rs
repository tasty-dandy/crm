//! Public forms: people who have no account answer some questions, and their answers make a
//! record or complete the one that is there.
//!
//! - A form is a setting of a module of the tenant: which record, which exact duplicate rule
//!   finds it, what is asked, what is given without being asked. See `form` and `store`.
//! - It fills in what is empty and replaces nothing, then sends an event of its own with
//!   every answer. Whatever is to be done next is for the automations and the workflows,
//!   which listen to this event: there are no rules here. See `depositing`.
//! - Whether it is open, and on which sites, belongs to each environment. So does its
//!   address. See `receiving` for what anyone can send there.

mod answers;
mod asking;
mod building;
mod depositing;
mod form;
mod gate;
mod objects;
mod reason;
mod receiving;
mod routes;
mod store;
mod words;

use axum::Router;
use crm_kernel::building::{Built, Form, Site};
use crm_kernel::culture::Labels;
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{self, Detail, Element, Kind};
use crm_kernel::events::{
    BoxFuture, Checked, Expected, Former, Known, ObjectType, Processing, Received,
};
use crm_kernel::merging::{Holding, Merge, Moved};
use crm_kernel::records::Values;
use crm_kernel::structure::Block;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{
    Context, Db, Migration, Module, Result, SettingsState, SettingsTable, TenantTx, Whole,
};
use crm_schemas::Table;
use uuid::Uuid;

pub use reason::Reason;
pub use receiving::sites;

/// Kind of a form among the settings that use others.
pub const FORM: &str = "public_form";
const OPENING: &str = "public_form_opening";

const FORMS: &str = "public_forms.forms";
const OPENINGS: &str = "public_forms.openings";
const DEPOSITS: &str = "public_forms.deposits";
const RECORD: &str = "record_id";

pub struct PublicForms {
    /// The tables that tenants can extend.
    pub tables: &'static [Table],
}

impl Module for PublicForms {
    fn name(&self) -> &'static str {
        "public_forms"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas", "webhooks", "transactions"]
    }

    fn migrations(&self) -> &'static [Migration] {
        &[Migration {
            version: 1,
            sql: include_str!("../migrations/0001_public_forms.sql"),
        }]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn settings(&self) -> &'static [SettingsTable] {
        const {
            &[SettingsTable::new(FORMS)
                .in_modules(|all| crm_schemas::rows_told(all, FORMS, "module"))]
        }
    }

    /// A form is closed at once wherever it is.
    fn unlocked(&self) -> &'static [&'static str] {
        &[OPENINGS]
    }

    /// What came is told by the page of its form.
    fn derived(&self) -> &'static [&'static str] {
        &[DEPOSITS, "public_forms.pages"]
    }

    fn holdings(&self) -> &'static [Holding] {
        const { &[Holding::follows(DEPOSITS, RECORD)] }
    }

    /// Nothing is told: the history of the record already has what each form brought.
    fn merge<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        merge: &'a Merge<'a>,
    ) -> BoxFuture<'a, Result<Vec<Moved>>> {
        Box::pin(async {
            merge.follow(tx, DEPOSITS, RECORD).await?;
            Ok(Vec::new())
        })
    }

    fn work<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<bool>> {
        Box::pin(depositing::keep_messages(tx))
    }

    fn keep_messages<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<bool>> {
        Box::pin(depositing::keep_messages(tx))
    }

    fn expects<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        service: Uuid,
        message: &'a Known,
    ) -> BoxFuture<'a, Result<bool>> {
        Box::pin(depositing::expects(tx, service, message))
    }

    fn all_expected<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Expected>>> {
        Box::pin(depositing::all_expected(tx))
    }

    fn check_again<'a>(
        &'a self,
        db: &'a Db,
        ctx: &'a Context,
        message: &'a Former,
    ) -> BoxFuture<'a, Result<Option<Checked>>> {
        Box::pin(depositing::check_again(db, ctx, message))
    }

    fn receive_message<'a>(
        &'a self,
        db: &'a Db,
        message: &'a Received,
    ) -> BoxFuture<'a, Result<Processing>> {
        Box::pin(depositing::receive(db, message))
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

    fn receivers(&self, settings: &SettingsState) -> Vec<Uuid> {
        let forms = settings.get(FORMS).into_iter().flatten();
        let ids = forms.filter_map(|form| form["id"].as_str()?.parse().ok());
        ids.collect()
    }

    fn elements<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Element>>> {
        Box::pin(elements::rows(
            tx,
            Kind::PublicForm,
            FORMS,
            elements::IN_A_MODULE,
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
        Box::pin(building::build(tx, self.tables, site, key, values))
    }

    fn public_routes(&self) -> Option<Router<Db>> {
        Some(receiving::routes())
    }

    fn routes(&self) -> Router<Db> {
        routes::routes(self.tables)
    }
}

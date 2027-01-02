//! Records of the objects that each tenant makes in its modules, all of them
//! the same way: as those of `accounts`. Their tables are made by `schemas`.
//!
//! An object is found among those of the tenant before anything else: its table
//! and its permissions come from there, never from what was asked.
//!
//! Another module that writes some does it with [`add_values`], [`change_values`] and
//! [`set_archived`]: with the same checks, the same events and the same history.

mod anonymising;
mod deeds;
mod model;
mod routes;
mod store;
mod views;

use axum::Router;
use crm_kernel::deeds::{Asks, Deed, Done, Place};
use crm_kernel::events::BoxFuture;
use crm_kernel::people::Anonymised;
use crm_kernel::records::Values;
use crm_kernel::retention::leaving::Kept;
use crm_kernel::views::{Asked, Lines, Listing, Sheet};
use crm_kernel::{Db, Migration, Module, Result, TenantTx};
use uuid::Uuid;

pub use model::Record;
pub use store::{add_values, change_values, get, set_archived};

pub struct Records;

impl Module for Records {
    fn name(&self) -> &'static str {
        "records"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas", "guards"]
    }

    /// It has no table of its own.
    fn migrations(&self) -> &'static [Migration] {
        &[]
    }

    fn write_record<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
        id: Option<Uuid>,
        values: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Uuid>>> {
        Box::pin(async move {
            let Some(own) = store::named(tx, object).await? else {
                return Ok(None);
            };
            store::write_values(tx, own, id, values).await.map(Some)
        })
    }

    fn archive_record<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
        id: Uuid,
        archived: bool,
    ) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async move {
            let Some(own) = store::named(tx, object).await? else {
                return Ok(false);
            };
            store::set_archived(tx, own, id, archived).await?;
            Ok(true)
        })
    }

    fn is_closed<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
        id: Uuid,
    ) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async move {
            let Some(own) = store::named(tx, object).await? else {
                return Ok(false);
            };
            Ok(store::get(tx, own, id).await?.anonymised_at.is_some())
        })
    }

    fn kept<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Kept>>> {
        Box::pin(crm_schemas::kept_objects(tx))
    }

    fn leave<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        kept: &'a Kept,
        id: Uuid,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(anonymising::leave(tx, kept, id))
    }

    fn anonymise_again<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        done: &'a Anonymised,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(anonymising::again(tx, done))
    }

    fn deeds<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
    ) -> BoxFuture<'a, Result<Vec<Deed>>> {
        Box::pin(deeds::at(tx, place))
    }

    fn deed_asks<'a>(
        &'a self,
        _: &'a mut TenantTx,
        place: &'a Place,
        key: &'a str,
        _: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Asks>>> {
        Box::pin(async move { Ok(deeds::asks(place, key)) })
    }

    fn act<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
        key: &'a str,
        _: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Done>>> {
        Box::pin(deeds::act(tx, place, key))
    }

    fn listing<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
    ) -> BoxFuture<'a, Result<Option<Listing>>> {
        Box::pin(async move {
            let Some(own) = store::named(tx, object).await? else {
                return Ok(None);
            };
            views::listing(tx, own).await.map(Some)
        })
    }

    fn lines<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
        asked: &'a Asked,
    ) -> BoxFuture<'a, Result<Option<Lines>>> {
        Box::pin(async move {
            let Some(own) = store::named(tx, object).await? else {
                return Ok(None);
            };
            views::lines(tx, own, asked).await.map(Some)
        })
    }

    fn sheet<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
        id: Uuid,
    ) -> BoxFuture<'a, Result<Option<Sheet>>> {
        Box::pin(async move {
            let Some(own) = store::named(tx, object).await? else {
                return Ok(None);
            };
            views::sheet(tx, own, id).await.map(Some)
        })
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

//! What is in the menu, for the programs that work for someone: the same lists, the same
//! columns and the same pages as on the screens, with the rights of this person.
//!
//! Nothing is written here for a type of record. Each module tells how its own are listed
//! and what their page is made of ([`crm_kernel::views`]), and the screens read the same.

mod batch;
mod broken;
mod calls;
mod changes;
mod contract;
mod deeds;
mod listing;
mod mcp;
mod menu;
mod modules;
mod openapi;
mod reason;
mod requests;
mod routes;
mod sheet;
mod teller;
mod telling;

use axum::Router;
use crm_kernel::events::BoxFuture;
use crm_kernel::{BrokenView, Db, Migration, Module, Permission, Result, SettingsState, TenantTx};
use crm_schemas::Table;
use crm_widgets::Component;

pub struct Views {
    /// Those of the program that widgets can be made with.
    pub components: &'static [Component],
    /// Those that presets fill.
    pub tables: &'static [Table],
}

/// What is known when the program starts.
#[derive(Clone, Copy)]
struct Program {
    components: &'static [Component],
    tables: &'static [Table],
}

impl Views {
    fn program(&self) -> Program {
        Program {
            components: self.components,
            tables: self.tables,
        }
    }
}

impl Module for Views {
    fn name(&self) -> &'static str {
        "views"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas", "presets", "services", "widgets"]
    }

    fn migrations(&self) -> &'static [Migration] {
        &[Migration {
            version: 1,
            sql: include_str!("../migrations/0001_requests.sql"),
        }]
    }

    /// What was asked in an environment says nothing in another.
    fn derived(&self) -> &'static [&'static str] {
        &["views.requests"]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[]
    }

    fn broken_views<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        before: &'a SettingsState,
        after: &'a SettingsState,
    ) -> BoxFuture<'a, Result<Vec<BrokenView>>> {
        Box::pin(broken::views(tx, before, after))
    }

    fn routes(&self) -> Router<Db> {
        routes::for_screens()
    }

    fn published(&self) -> Option<Router<Db>> {
        Some(routes::for_programs(self.program()))
    }

    fn contract(&self) -> Option<Router<Db>> {
        Some(openapi::routes())
    }
}

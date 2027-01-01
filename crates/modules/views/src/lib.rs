//! What is in the menu, for the programs that work for someone: the same lists, the same
//! columns and the same pages as on the screens, with the rights of this person.
//!
//! Nothing is written here for a type of record. Each module tells how its own are listed
//! and what their page is made of ([`crm_kernel::views`]), and the screens read the same.

mod calls;
mod changes;
mod contract;
mod listing;
mod mcp;
mod menu;
mod openapi;
mod reason;
mod routes;
mod sheet;
mod teller;

use axum::Router;
use crm_kernel::{Db, Migration, Module, Permission};
use crm_widgets::Component;

pub struct Views {
    /// Those of the program that widgets can be made with.
    pub components: &'static [Component],
}

impl Module for Views {
    fn name(&self) -> &'static str {
        "views"
    }

    fn migrations(&self) -> &'static [Migration] {
        &[]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[]
    }

    fn routes(&self) -> Router<Db> {
        routes::for_screens()
    }

    fn published(&self) -> Option<Router<Db>> {
        Some(routes::for_programs(self.components))
    }

    fn contract(&self) -> Option<Router<Db>> {
        Some(openapi::routes())
    }
}

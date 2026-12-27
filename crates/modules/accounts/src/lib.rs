//! Accounts: the companies a tenant does business with.
//!
//! Other modules plug in through [`find`], inside their own transaction, and
//! by reading the `account.*` events. They store the account id, nothing else.

mod model;
mod routes;
mod store;

use axum::Router;
use crm_kernel::{Db, Migration, Module};

pub use model::{Account, Status};
pub use store::find;

pub struct Accounts;

impl Module for Accounts {
    fn name(&self) -> &'static str {
        "accounts"
    }

    fn migrations(&self) -> &'static [Migration] {
        &[Migration {
            version: 1,
            sql: include_str!("../migrations/0001_accounts.sql"),
        }]
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

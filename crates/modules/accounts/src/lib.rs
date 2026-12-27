//! Accounts: the companies a tenant does business with.
//!
//! Other modules plug in through [`find`], inside their own transaction, and
//! by reading the `account.*` events. They store the account id, nothing else.
//!
//! Custom properties are defined in the `schemas` module; their values live in
//! `accounts.account_extended_values`.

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

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas"]
    }

    fn migrations(&self) -> &'static [Migration] {
        &[
            Migration {
                version: 1,
                sql: include_str!("../migrations/0001_accounts.sql"),
            },
            Migration {
                version: 2,
                sql: include_str!("../migrations/0002_extended_values.sql"),
            },
            Migration {
                version: 3,
                sql: include_str!("../migrations/0003_tracking_and_single_schema.sql"),
            },
        ]
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

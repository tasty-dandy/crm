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
use crm_kernel::{Db, Migration, Module, Permission};

pub use model::{Account, Status};
pub use store::find;

pub const READ: Permission = Permission::new("accounts.read", "Voir les sociétés");
pub const WRITE: Permission = Permission::new("accounts.write", "Créer et modifier les sociétés");
pub const ARCHIVE: Permission =
    Permission::new("accounts.archive", "Archiver et restaurer les sociétés");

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
            Migration {
                version: 4,
                sql: include_str!("../migrations/0004_assigned_user.sql"),
            },
        ]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[READ, WRITE, ARCHIVE]
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

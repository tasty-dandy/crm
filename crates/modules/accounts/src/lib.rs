//! Accounts: the companies a tenant does business with.
//!
//! Other modules plug in through [`find`], inside their own transaction, and
//! by reading the `account.*` events. They store the account id, nothing else.
//!
//! Custom properties are defined in the `schemas` module; their values live in
//! `accounts.account_extended_values`.

mod address_types;
mod model;
mod routes;
mod store;

use axum::Router;
use crm_kernel::{Db, Migration, Module, Permission};
use crm_schemas::Table;

pub use model::{Account, Status};
pub use store::{find, names};

pub const READ: Permission = Permission::new("accounts.read", "Voir les comptes");
pub const WRITE: Permission = Permission::new("accounts.write", "Créer et modifier les comptes");
pub const ARCHIVE: Permission =
    Permission::new("accounts.archive", "Archiver et restaurer les comptes");

/// What tenants can extend with their own properties.
pub const TABLE: Table = Table {
    target: "accounts",
    name: "Comptes",
    columns: &[
        "Nom",
        "Statut",
        "Responsable",
        "Secteur",
        "Site web",
        "SIREN",
        "Numéro de TVA",
        "Groupe",
        "Adresses",
    ],
    values: "accounts.account_extended_values",
    owner: "account_id",
};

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
            Migration {
                version: 5,
                sql: include_str!("../migrations/0005_address_types.sql"),
            },
            Migration {
                version: 6,
                sql: include_str!("../migrations/0006_no_phone.sql"),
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

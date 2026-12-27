//! Contacts: the people a tenant talks to, and the accounts they work with.
//!
//! Plugs into `accounts` with its public functions only, and keeps nothing of
//! an account but its id. The accounts of a contact are only shown to people
//! who may see accounts.

mod model;
mod routes;
mod store;

use axum::Router;
use crm_kernel::{Db, Migration, Module, Permission};
use crm_schemas::Table;

pub const READ: Permission = Permission::new("contacts.read", "Voir les contacts");
pub const WRITE: Permission = Permission::new("contacts.write", "Créer et modifier les contacts");
pub const ARCHIVE: Permission =
    Permission::new("contacts.archive", "Archiver et restaurer les contacts");

/// What tenants can extend with their own properties.
pub const TABLE: Table = Table {
    target: "contacts",
    name: "Contacts",
    columns: &[
        "Prénom",
        "Nom",
        "E-mail",
        "Téléphone",
        "Mobile",
        "Comptes",
        "Fonction",
    ],
    values: "contacts.extended_values",
    owner: "contact_id",
};

pub struct Contacts;

impl Module for Contacts {
    fn name(&self) -> &'static str {
        "contacts"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas", "accounts"]
    }

    fn migrations(&self) -> &'static [Migration] {
        &[Migration {
            version: 1,
            sql: include_str!("../migrations/0001_contacts.sql"),
        }]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[READ, WRITE, ARCHIVE]
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

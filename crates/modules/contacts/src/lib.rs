//! Contacts: the people a tenant talks to, and the accounts they work with.
//!
//! Plugs into `accounts` with its public functions only, and keeps nothing of
//! an account but its id. The accounts of a contact are only shown to people
//! who may see accounts.

mod model;
mod objects;
mod reach;
mod reason;
mod routes;
mod store;

use axum::Router;
use crm_kernel::culture::Names;
use crm_kernel::events::{Column, ObjectType};
use crm_kernel::{Db, Migration, Module, Permission, SettingsTable};
use crm_schemas::Table;

pub use reason::Reason;

pub const READ: Permission = Permission::new("contacts.read");
pub const WRITE: Permission = Permission::needing("contacts.write", READ);
pub const ARCHIVE: Permission = Permission::needing("contacts.archive", READ);

/// What tenants can extend with their own properties.
pub const TABLE: Table = Table {
    target: "contacts",
    names: Names {
        fr: "Contacts",
        en: "Contacts",
        es: "Contactos",
        de: "Kontakte",
        it: "Contatti",
    },
    columns: &[
        Column {
            key: "first_name",
            names: Names {
                fr: "Prénom",
                en: "First name",
                es: "Nombre",
                de: "Vorname",
                it: "Nome",
            },
        },
        Column {
            key: "last_name",
            names: Names {
                fr: "Nom",
                en: "Last name",
                es: "Apellidos",
                de: "Nachname",
                it: "Cognome",
            },
        },
        Column {
            key: "emails",
            names: Names {
                fr: "E-mails",
                en: "Emails",
                es: "Correos electrónicos",
                de: "E-Mails",
                it: "E-mail",
            },
        },
        Column {
            key: "phones",
            names: Names {
                fr: "Téléphones",
                en: "Phones",
                es: "Teléfonos",
                de: "Telefonnummern",
                it: "Telefoni",
            },
        },
        Column {
            key: "accounts",
            names: Names {
                fr: "Comptes",
                en: "Accounts",
                es: "Cuentas",
                de: "Firmen",
                it: "Aziende",
            },
        },
        Column {
            key: "job_title",
            names: Names {
                fr: "Fonction",
                en: "Job title",
                es: "Cargo",
                de: "Funktion",
                it: "Ruolo",
            },
        },
    ],
    name: "contacts.contacts",
};

pub struct Contacts;

const SETTINGS: [SettingsTable; 2] = [
    SettingsTable::new("contacts.email_types"),
    SettingsTable::new("contacts.phone_types"),
];

impl Module for Contacts {
    fn name(&self) -> &'static str {
        "contacts"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas", "accounts"]
    }

    fn migrations(&self) -> &'static [Migration] {
        &[
            Migration {
                version: 1,
                sql: include_str!("../migrations/0001_contacts.sql"),
            },
            Migration {
                version: 2,
                sql: include_str!("../migrations/0002_member_role.sql"),
            },
            Migration {
                version: 3,
                sql: include_str!("../migrations/0003_deferrable.sql"),
            },
        ]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[READ, WRITE, ARCHIVE]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn settings(&self) -> &'static [SettingsTable] {
        &SETTINGS
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

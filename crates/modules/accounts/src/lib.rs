//! Accounts: the companies a tenant does business with.
//!
//! Other modules plug in through [`find`], inside their own transaction, and
//! by reading the `account.*` events. They store the account id, nothing else.
//!
//! Custom properties are defined in the `schemas` module; their values live in
//! `accounts.account_extended_values`.

mod industries;
mod model;
mod objects;
mod reason;
mod routes;
mod store;

use axum::Router;
use crm_kernel::culture::Names;
use crm_kernel::events::{Column, ObjectType};
use crm_kernel::{Db, Migration, Module, Permission};
use crm_schemas::{Table, TypeList, type_events};

pub use model::{Account, Status};
pub use reason::Reason;
pub use store::{find, names};

pub const READ: Permission = Permission::new("accounts.read");
pub const WRITE: Permission = Permission::new("accounts.write");
pub const ARCHIVE: Permission = Permission::new("accounts.archive");

/// What addresses are used for.
static ADDRESS_TYPES: TypeList = TypeList {
    table: "accounts.address_types",
    used_by: "accounts.addresses",
    events: type_events!("address_type"),
    read: READ,
};

/// What tenants can extend with their own properties.
pub const TABLE: Table = Table {
    target: "accounts",
    names: Names {
        fr: "Comptes",
        en: "Accounts",
        es: "Cuentas",
        de: "Firmen",
        it: "Aziende",
    },
    columns: &[
        Column {
            key: "name",
            names: Names {
                fr: "Nom",
                en: "Name",
                es: "Nombre",
                de: "Name",
                it: "Nome",
            },
        },
        Column {
            key: "status",
            names: Names {
                fr: "Statut",
                en: "Status",
                es: "Estado",
                de: "Status",
                it: "Stato",
            },
        },
        Column {
            key: "assigned_user_id",
            names: Names {
                fr: "Responsable",
                en: "Owner",
                es: "Responsable",
                de: "Verantwortlich",
                it: "Responsabile",
            },
        },
        Column {
            key: "industry_id",
            names: Names {
                fr: "Secteur",
                en: "Industry",
                es: "Sector",
                de: "Branche",
                it: "Settore",
            },
        },
        Column {
            key: "website",
            names: Names {
                fr: "Site web",
                en: "Website",
                es: "Sitio web",
                de: "Website",
                it: "Sito web",
            },
        },
        Column {
            key: "registration_number",
            names: Names {
                fr: "SIREN",
                en: "Company number",
                es: "Número de registro",
                de: "Registernummer",
                it: "Numero di registro",
            },
        },
        Column {
            key: "vat_number",
            names: Names {
                fr: "Numéro de TVA",
                en: "VAT number",
                es: "NIF-IVA",
                de: "USt-IdNr.",
                it: "Partita IVA",
            },
        },
        Column {
            key: "parent_id",
            names: Names {
                fr: "Groupe",
                en: "Group",
                es: "Grupo",
                de: "Konzern",
                it: "Gruppo",
            },
        },
        Column {
            key: "addresses",
            names: Names {
                fr: "Adresses",
                en: "Addresses",
                es: "Direcciones",
                de: "Adressen",
                it: "Indirizzi",
            },
        },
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
            Migration {
                version: 7,
                sql: include_str!("../migrations/0007_names_per_language.sql"),
            },
            Migration {
                version: 8,
                sql: include_str!("../migrations/0008_industries.sql"),
            },
            Migration {
                version: 9,
                sql: include_str!("../migrations/0009_known_countries.sql"),
            },
        ]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[READ, WRITE, ARCHIVE]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

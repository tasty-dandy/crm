//! Accounts: the companies a tenant does business with.
//!
//! Other modules plug in through [`find`], inside their own transaction, and
//! by reading the `account.*` events. They store the account id, nothing else.
//!
//! Custom properties are defined in the `schemas` module; each is a
//! column of `accounts.accounts`, or a table of its own.

mod model;
mod objects;
mod reason;
mod routes;
mod store;
mod structure;

use axum::Router;
use crm_kernel::culture::Names;
use crm_kernel::events::{Column, ObjectType};
use crm_kernel::structure::Structure;
use crm_kernel::{
    Assignment, CopiedTable, Db, Held, Mask, Migration, Module, Permission, Removal, SettingsState,
};
use crm_schemas::{Table, ValueList, value_events};

pub use model::{Account, Status};
pub use reason::Reason;
pub use store::{find, names};
pub use structure::BASE;

pub const READ: Permission = Permission::new("accounts.read");
pub const WRITE: Permission = Permission::needing("accounts.write", READ);
pub const ARCHIVE: Permission = Permission::needing("accounts.archive", READ);

/// What addresses are used for.
static ADDRESS_TYPES: ValueList = ValueList {
    list: "accounts.address_types",
    column: "kind",
    never_empty: true,
    events: value_events!("address_type"),
    read: READ,
};

/// The industries: a tree, whose names are those of the tenant.
static INDUSTRIES: ValueList = ValueList {
    list: "accounts.industries",
    column: "industry",
    never_empty: false,
    events: objects::INDUSTRY_EVENTS,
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
            key: "industry",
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
    name: "accounts.accounts",
    read: READ,
};

/// The accounts that a copy of a tenant has: the latest ones, never without
/// those they belong to. Gives their ids.
///
/// Whole groups are taken one after the other, each account after its parent:
/// wherever the list is cut, the parents of those taken are there.
pub const COPIED: &str = "\
    WITH RECURSIVE tree (id, path) AS (
        SELECT a.id, ARRAY[-extract(epoch FROM a.created_at)]
        FROM accounts.accounts a WHERE a.parent_id IS NULL
        UNION ALL
        SELECT a.id, t.path || -extract(epoch FROM a.created_at)
        FROM accounts.accounts a JOIN tree t ON a.parent_id = t.id
    )
    SELECT id FROM (SELECT id FROM tree ORDER BY path, id LIMIT 1000) chosen";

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
                sql: include_str!("../migrations/0002_member_role.sql"),
            },
            Migration {
                version: 3,
                sql: include_str!("../migrations/0003_records_lock.sql"),
            },
            Migration {
                version: 4,
                sql: include_str!("../migrations/0004_inner_tables.sql"),
            },
            Migration {
                version: 5,
                sql: include_str!("../migrations/0005_industry_key.sql"),
            },
        ]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[READ, WRITE, ARCHIVE]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn structure(&self) -> Option<Structure> {
        Some(structure::STRUCTURE)
    }

    fn assignments(&self) -> &'static [Assignment] {
        &[Assignment {
            object: "account",
            table: TABLE.name,
            column: "assigned_user_id",
            changed: objects::ACCOUNT_UPDATED,
        }]
    }

    fn removals(&self, before: &SettingsState, after: &SettingsState) -> Vec<Removal> {
        let mut removals = ADDRESS_TYPES.removals(
            Held::Part,
            |key| {
                format!(
                    "SELECT count(DISTINCT account_id) FROM accounts.addresses WHERE kind = {key}"
                )
            },
            |key| format!("DELETE FROM accounts.addresses WHERE kind = {key};"),
            before,
            after,
        );
        removals.extend(INDUSTRIES.removals(
            Held::Value,
            |key| format!("SELECT count(*) FROM accounts.accounts WHERE industry = {key}"),
            |key| {
                format!(
                    "UPDATE accounts.accounts
                     SET industry = NULL, version = version + 1, updated_at = now()
                     WHERE industry = {key};"
                )
            },
            before,
            after,
        ));
        removals
    }

    /// Nobody is in charge there: the copy has its own members.
    fn copied(&self, settings: &SettingsState) -> Vec<CopiedTable> {
        let mut tables = vec![
            CopiedTable::new("accounts.accounts")
                .only(format!("accounts.accounts.id IN ({COPIED})"))
                .mask(Mask::Empty("assigned_user_id".to_owned())),
            CopiedTable::new("accounts.addresses"),
        ];
        let inner = TABLE.inner_tables(settings).into_iter();
        tables.extend(inner.map(|inner| CopiedTable::new(inner.name)));
        tables
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

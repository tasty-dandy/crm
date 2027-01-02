//! Contacts: the people a tenant talks to, and the accounts they work with.
//!
//! Plugs into `accounts` with its public functions only, and keeps nothing of
//! an account but its id. The accounts of a contact are only shown to people
//! who may see accounts.

mod anonymising;
mod deeds;
mod merging;
mod model;
mod objects;
mod reach;
mod reason;
mod retention;
mod routes;
mod store;
mod structure;
mod views;

use axum::Router;
use crm_kernel::culture::Names;
use crm_kernel::deeds::{Asks, Deed, Done, Place};
use crm_kernel::events::{BoxFuture, Change, Column, ObjectType};
use crm_kernel::merging::{Holding, Merge, Moved};
use crm_kernel::people::Anonymised;
use crm_kernel::records::{Relation, Values};
use crm_kernel::retention::leaving::Kept;
use crm_kernel::screens::{Screen, Supplied};
use crm_kernel::structure::Structure;
use crm_kernel::views::{Asked, Lines, Listing, Page, Part, Sheet};
use crm_kernel::{
    Assignment, CopiedTable, Db, IN_CHARGE, Mask, Migration, Module, Permission, Removal, Result,
    SettingsState, TenantTx,
};
use crm_schemas::Table;
use uuid::Uuid;

pub use model::{ContactInput, LinkInput, LinkUpdate, NewContact};
pub use reach::{Channel, EMAILS, PHONES, ReachInput};
pub use reason::Reason;
// Whoever writes with these checked that the person may.
pub use store::{create_as, get, link_as, set_archived, unlink, update_link, write};

pub const READ: Permission = Permission::new("contacts.read");
pub const WRITE: Permission = Permission::needing("contacts.write", READ);
pub const ARCHIVE: Permission = Permission::needing("contacts.archive", READ);
pub const MERGE: Permission = Permission::needing("contacts.merge", READ);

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
    one: CONTACT,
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
        IN_CHARGE,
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
    object: "contacts.contacts",
    read: READ,
    owner: None,
    people: true,
};

const CONTACT: Names = Names::new("Contact", "Contact", "Contacto", "Kontakt", "Contatto");

/// The e-mails of a contact.
pub const EMAIL_TABLE: Table = Table {
    target: "contacts.emails",
    names: Names::new(
        "E-mails",
        "Emails",
        "Correos electrónicos",
        "E-Mails",
        "E-mail",
    ),
    one: Names::new("E-mail", "Email", "Correo electrónico", "E-Mail", "E-mail"),
    columns: &[
        Column {
            key: "kind",
            names: Names::new("Type", "Type", "Tipo", "Art", "Tipo"),
        },
        Column {
            key: "value",
            names: Names::new("Adresse", "Address", "Dirección", "Adresse", "Indirizzo"),
        },
    ],
    name: "contacts.emails",
    object: "contacts.contacts",
    read: READ,
    owner: Some(Column {
        key: "contact_id",
        names: CONTACT,
    }),
    people: true,
};

/// Their phones.
pub const PHONE_TABLE: Table = Table {
    target: "contacts.phones",
    names: Names::new(
        "Téléphones",
        "Phones",
        "Teléfonos",
        "Telefonnummern",
        "Telefoni",
    ),
    one: Names::new("Téléphone", "Phone", "Teléfono", "Telefon", "Telefono"),
    columns: &[
        Column {
            key: "kind",
            names: Names::new("Type", "Type", "Tipo", "Art", "Tipo"),
        },
        Column {
            key: "value",
            names: Names::new("Numéro", "Number", "Número", "Nummer", "Numero"),
        },
    ],
    name: "contacts.phones",
    object: "contacts.contacts",
    read: READ,
    owner: Some(Column {
        key: "contact_id",
        names: CONTACT,
    }),
    people: true,
};

/// The accounts they work with. Only shown to people who may see accounts too.
pub const LINKS: Table = Table {
    target: "contacts.links",
    names: Names::new(
        "Liens avec un compte",
        "Links to an account",
        "Vínculos con una cuenta",
        "Verknüpfungen mit einer Firma",
        "Legami con un'azienda",
    ),
    one: Names::new(
        "Lien avec un compte",
        "Link to an account",
        "Vínculo con una cuenta",
        "Verknüpfung mit einer Firma",
        "Legame con un'azienda",
    ),
    columns: &[
        Column {
            key: "account_id",
            names: Names::new("Compte", "Account", "Cuenta", "Firma", "Azienda"),
        },
        Column {
            key: "job_title",
            names: Names::new("Fonction", "Job title", "Cargo", "Funktion", "Ruolo"),
        },
    ],
    name: "contacts.links",
    object: "contacts.contacts",
    read: READ,
    owner: Some(Column {
        key: "contact_id",
        names: CONTACT,
    }),
    people: true,
};

/// What a contact is for the events.
pub fn object() -> &'static ObjectType {
    &objects::OBJECTS[0]
}

pub struct Contacts;

impl Module for Contacts {
    fn name(&self) -> &'static str {
        "contacts"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas", "guards", "accounts"]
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
                sql: include_str!("../migrations/0003_records_lock.sql"),
            },
            Migration {
                version: 4,
                sql: include_str!("../migrations/0004_inner_tables.sql"),
            },
            Migration {
                version: 5,
                sql: include_str!("../migrations/0005_in_charge.sql"),
            },
            Migration {
                version: 6,
                sql: include_str!("../migrations/0006_linked_properties.sql"),
            },
            Migration {
                version: 7,
                sql: include_str!("../migrations/0007_anonymised.sql"),
            },
            Migration {
                version: 8,
                sql: include_str!("../migrations/0008_retention.sql"),
            },
            Migration {
                version: 9,
                sql: include_str!("../migrations/0009_leaving.sql"),
            },
        ]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[READ, WRITE, ARCHIVE, MERGE]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn structure(&self) -> Option<Structure> {
        Some(structure::STRUCTURE)
    }

    fn relations(&self) -> &'static [Relation] {
        structure::RELATIONS
    }

    fn holdings(&self) -> &'static [Holding] {
        merging::HOLDINGS
    }

    fn merge<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        merge: &'a Merge<'a>,
    ) -> BoxFuture<'a, Result<Vec<Moved>>> {
        Box::pin(merging::merge(tx, merge))
    }

    fn write_record<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
        id: Option<Uuid>,
        values: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Uuid>>> {
        Box::pin(async move {
            if object != "contact" {
                return Ok(None);
            }
            store::write(tx, id, values).await.map(Some)
        })
    }

    /// Someone anonymised stays so.
    fn is_closed<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
        id: Uuid,
    ) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async move {
            Ok(object == "contact" && store::get(tx, id).await?.anonymised_at.is_some())
        })
    }

    fn deeds<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
    ) -> BoxFuture<'a, Result<Vec<Deed>>> {
        Box::pin(deeds::at(tx, place))
    }

    fn deed_asks<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
        key: &'a str,
        given: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Asks>>> {
        Box::pin(deeds::asks(tx, place, key, given))
    }

    fn act<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
        key: &'a str,
        values: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Done>>> {
        Box::pin(deeds::act(tx, place, key, values))
    }

    fn archive_record<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
        id: Uuid,
        archived: bool,
    ) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async move {
            if object != "contact" {
                return Ok(false);
            }
            store::set_archived(tx, id, archived).await?;
            Ok(true)
        })
    }

    fn anonymise_again<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        done: &'a Anonymised,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(anonymising::again(tx, done))
    }

    fn kept<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Kept>>> {
        Box::pin(async { Ok(vec![retention::kept(tx).await?]) })
    }

    fn leave<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        _kept: &'a Kept,
        id: Uuid,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(anonymising::for_good(tx, id))
    }

    fn in_menu(&self) -> &'static [&'static str] {
        &["contact"]
    }

    fn listing<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
    ) -> BoxFuture<'a, Result<Option<Listing>>> {
        Box::pin(async move {
            match object {
                "contact" => views::listing(tx).await.map(Some),
                _ => Ok(None),
            }
        })
    }

    fn lines<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
        asked: &'a Asked,
    ) -> BoxFuture<'a, Result<Option<Lines>>> {
        Box::pin(async move {
            match object {
                "contact" => views::lines(tx, asked).await.map(Some),
                _ => Ok(None),
            }
        })
    }

    fn sheet<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
        id: Uuid,
    ) -> BoxFuture<'a, Result<Option<Sheet>>> {
        Box::pin(async move {
            match object {
                "contact" => views::sheet(tx, id).await.map(Some),
                _ => Ok(None),
            }
        })
    }

    fn part<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        key: &'a str,
        object: &'a str,
        id: Uuid,
        page: Page,
    ) -> BoxFuture<'a, Result<Option<Part>>> {
        let _ = object;
        Box::pin(views::part(tx, key, id, page))
    }

    fn screens(&self) -> &'static [Screen] {
        structure::SCREENS
    }

    fn supplied(&self) -> &'static [Supplied] {
        structure::SUPPLIED
    }

    fn assignments(&self) -> &'static [Assignment] {
        &[Assignment {
            object: "contact",
            table: TABLE.name,
            column: IN_CHARGE.key,
            changed: objects::CONTACT_UPDATED,
            read: READ,
            write: WRITE,
        }]
    }

    fn removals(&self, before: &SettingsState, after: &SettingsState) -> Vec<Removal> {
        [&EMAILS, &PHONES]
            .into_iter()
            .flat_map(|channel| channel.removals(before, after))
            .collect()
    }

    /// Those of the accounts copied. Nobody can be recognised, and nothing can
    /// be sent to them. Nobody is in charge there: the copy has its own members.
    fn copied(&self, settings: &SettingsState) -> Vec<CopiedTable> {
        // Anything can be written in some properties.
        let emptied = |mut copied: CopiedTable, table: &Table| {
            for column in table.free_columns(settings) {
                copied = copied.mask(Mask::Empty(column));
            }
            copied
        };
        let contacts = CopiedTable::new(TABLE.name)
            // Only those that something leads to.
            .records("SELECT id FROM contacts.contacts WHERE false")
            .mask(Mask::Person {
                first_name: "first_name",
                last_name: "last_name",
            })
            .mask(Mask::Empty(IN_CHARGE.key.to_owned()));
        let links = CopiedTable::new(LINKS.name)
            .part_of("account_id", crm_accounts::TABLE.name)
            .leads("contact_id", TABLE.name);
        let emails = CopiedTable::new(EMAIL_TABLE.name).mask(Mask::Email("value"));
        let phones = CopiedTable::new(PHONE_TABLE.name).mask(Mask::Phone("value"));
        let mut tables = vec![
            emptied(contacts, &TABLE),
            emptied(links, &LINKS),
            emptied(emails, &EMAIL_TABLE),
            emptied(phones, &PHONE_TABLE),
        ];
        let inner = [TABLE, LINKS, EMAIL_TABLE, PHONE_TABLE]
            .into_iter()
            .flat_map(|table| table.inner_tables(settings))
            .filter(|inner| !inner.free);
        tables.extend(inner.map(|inner| CopiedTable::new(inner.name)));
        tables
    }

    /// The accounts that someone is linked to are only told to who sees them.
    fn hide_changes<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        changes: &'a mut Vec<Change>,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(store::hide_links(tx, changes))
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

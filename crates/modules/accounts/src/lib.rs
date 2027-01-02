//! Accounts: the companies a tenant does business with.
//!
//! Other modules plug in through [`find`], inside their own transaction, and
//! by reading the `account.*` events. They store the account id, nothing else.
//!
//! Custom properties are defined in the `schemas` module; each is a
//! column of `accounts.accounts` or of `accounts.addresses`, or a table of its
//! own.

mod deeds;
mod merging;
mod model;
mod objects;
mod reason;
mod routes;
mod store;
mod structure;
mod views;

use axum::Router;
use crm_kernel::culture::Names;
use crm_kernel::deeds::{Asks, Deed, Done, Place};
use crm_kernel::events::{BoxFuture, Column, ObjectType};
use crm_kernel::merging::{Holding, Merge, Moved};
use crm_kernel::records::{Relation, Values};
use crm_kernel::screens::{Screen, Supplied};
use crm_kernel::structure::Structure;
use crm_kernel::timezone::Located;
use crm_kernel::views::{Asked, Lines, Listing, Page, Part, Sheet};
use crm_kernel::{
    Assignment, CopiedTable, Db, Held, IN_CHARGE, Mask, Migration, Module, Permission, Removal,
    Result, SettingsState, TenantTx,
};
use crm_schemas::{Table, ValueList, value_events};
use uuid::Uuid;

pub use model::{Account, AccountInput, AddressInput, Status};
pub use reason::Reason;
// Whoever writes with these checked that the person may.
pub use store::{
    add_address_as, create_as, find, get, names, remove_address, set_archived, update_address,
    write,
};
pub use structure::BASE;

pub const READ: Permission = Permission::new("accounts.read");
pub const WRITE: Permission = Permission::needing("accounts.write", READ);
pub const ARCHIVE: Permission = Permission::needing("accounts.archive", READ);
pub const MERGE: Permission = Permission::needing("accounts.merge", READ);

/// What addresses are used for.
static ADDRESS_TYPES: ValueList = ValueList {
    list: "accounts.address_types",
    column: "kind",
    never_empty: true,
    events: value_events!("address_type"),
    read: READ,
};

/// The words that the duplicate rules can ignore in the names of companies. No record has one.
static LEGAL_FORMS: ValueList = ValueList {
    list: "accounts.legal_forms",
    column: "",
    never_empty: false,
    events: value_events!("legal_form"),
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
    one: ACCOUNT,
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
        IN_CHARGE,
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
            key: "country",
            names: COUNTRY,
        },
        // The screens call it as the country of the account does: SIREN, NIF.
        Column {
            key: "registration_number",
            names: Names {
                fr: "Numéro d'entreprise",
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
                fr: "Compte parent",
                en: "Parent account",
                es: "Cuenta principal",
                de: "Übergeordnete Firma",
                it: "Azienda madre",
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
    object: "accounts.accounts",
    read: READ,
    owner: None,
    people: false,
};

const COUNTRY: Names = Names::new("Pays", "Country", "País", "Land", "Paese");
const ACCOUNT: Names = Names::new("Compte", "Account", "Cuenta", "Firma", "Azienda");

/// The addresses of an account.
pub const ADDRESSES: Table = Table {
    target: "accounts.addresses",
    names: Names::new(
        "Adresses",
        "Addresses",
        "Direcciones",
        "Adressen",
        "Indirizzi",
    ),
    one: Names::new("Adresse", "Address", "Dirección", "Adresse", "Indirizzo"),
    columns: &[
        Column {
            key: "kind",
            names: Names::new("Type", "Type", "Tipo", "Art", "Tipo"),
        },
        Column {
            key: "line1",
            names: Names::new("Rue", "Street", "Calle", "Straße", "Via"),
        },
        Column {
            key: "line2",
            names: Names::new(
                "Complément",
                "Second line",
                "Complemento",
                "Adresszusatz",
                "Complemento",
            ),
        },
        Column {
            key: "postal_code",
            names: Names::new(
                "Code postal",
                "Postal code",
                "Código postal",
                "Postleitzahl",
                "CAP",
            ),
        },
        Column {
            key: "city",
            names: Names::new("Ville", "City", "Ciudad", "Ort", "Città"),
        },
        Column {
            key: "country",
            names: COUNTRY,
        },
        Column {
            key: "is_primary",
            names: Names::new(
                "Adresse principale",
                "Main address",
                "Dirección principal",
                "Hauptadresse",
                "Indirizzo principale",
            ),
        },
        Column {
            key: "is_verified",
            names: Names::new(
                "Adresse vérifiée",
                "Verified address",
                "Dirección verificada",
                "Geprüfte Adresse",
                "Indirizzo verificato",
            ),
        },
        Column {
            key: "latitude",
            names: Names::new(
                "Latitude",
                "Latitude",
                "Latitud",
                "Breitengrad",
                "Latitudine",
            ),
        },
        Column {
            key: "longitude",
            names: Names::new(
                "Longitude",
                "Longitude",
                "Longitud",
                "Längengrad",
                "Longitudine",
            ),
        },
        Column {
            key: "is_position_outdated",
            names: Names::new(
                "Position à revoir",
                "Position to review",
                "Posición por revisar",
                "Position zu prüfen",
                "Posizione da rivedere",
            ),
        },
    ],
    name: "accounts.addresses",
    object: "accounts.accounts",
    read: READ,
    owner: Some(Column {
        key: "account_id",
        names: ACCOUNT,
    }),
    people: false,
};

/// The accounts that a copy of a tenant has: the latest ones, never without
/// those they belong to. Gives their ids.
///
/// Whole groups are taken one after the other, each account after its parent:
/// wherever the list is cut, the parents of those taken are there.
const COPIED: &str = "\
    WITH RECURSIVE tree (id, path) AS (
        SELECT a.id, ARRAY[-extract(epoch FROM a.created_at)]
        FROM accounts.accounts a WHERE a.parent_id IS NULL
        UNION ALL
        SELECT a.id, t.path || -extract(epoch FROM a.created_at)
        FROM accounts.accounts a JOIN tree t ON a.parent_id = t.id
    )
    SELECT id FROM (SELECT id FROM tree ORDER BY path, id LIMIT 1000) chosen";

/// What an account is for the events.
pub fn object() -> &'static ObjectType {
    &objects::OBJECTS[0]
}

pub struct Accounts;

impl Module for Accounts {
    fn name(&self) -> &'static str {
        "accounts"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas", "guards"]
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
            Migration {
                version: 6,
                sql: include_str!("../migrations/0006_address_properties.sql"),
            },
            Migration {
                version: 7,
                sql: include_str!("../migrations/0007_country.sql"),
            },
            Migration {
                version: 8,
                sql: include_str!("../migrations/0008_primary_address.sql"),
            },
            Migration {
                version: 9,
                sql: include_str!("../migrations/0009_legal_forms.sql"),
            },
            Migration {
                version: 10,
                sql: include_str!("../migrations/0010_verified_addresses.sql"),
            },
            Migration {
                version: 11,
                sql: include_str!("../migrations/0011_position_by_hand.sql"),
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

    /// Where its main address is.
    fn located(&self) -> &'static [Located] {
        &[Located {
            object: "account",
            table: ADDRESSES.name,
            owner: "account_id",
            country: "country",
            postal_code: "postal_code",
            is_main: "is_primary",
            position: Some(("latitude", "longitude")),
        }]
    }

    fn holdings(&self) -> &'static [Holding] {
        merging::HOLDINGS
    }

    fn merge<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        merge: &'a Merge<'a>,
    ) -> BoxFuture<'a, Result<Vec<Moved>>> {
        Box::pin(async move {
            match merge.object() {
                "account" => merging::merge(tx, merge).await,
                _ => Ok(Vec::new()),
            }
        })
    }

    fn write_record<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
        id: Option<Uuid>,
        values: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Uuid>>> {
        Box::pin(async move {
            if object != "account" {
                return Ok(None);
            }
            store::write(tx, id, values).await.map(Some)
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
            if object != "account" {
                return Ok(false);
            }
            store::set_archived(tx, id, archived).await?;
            Ok(true)
        })
    }

    fn in_menu(&self) -> &'static [&'static str] {
        &["account"]
    }

    fn listing<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
    ) -> BoxFuture<'a, Result<Option<Listing>>> {
        Box::pin(async move {
            match object {
                "account" => views::listing(tx).await.map(Some),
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
                "account" => views::lines(tx, asked).await.map(Some),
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
                "account" => views::sheet(tx, id).await.map(Some),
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
            object: "account",
            table: TABLE.name,
            column: IN_CHARGE.key,
            changed: objects::ACCOUNT_UPDATED,
            read: READ,
            write: WRITE,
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
                .records(COPIED)
                .leads("parent_id", TABLE.name)
                .mask(Mask::Empty(IN_CHARGE.key.to_owned())),
            CopiedTable::new(ADDRESSES.name),
        ];
        let inner = [TABLE, ADDRESSES]
            .into_iter()
            .flat_map(|table| table.inner_tables(settings))
            .filter(|inner| !inner.people);
        tables.extend(inner.map(|inner| CopiedTable::new(inner.name)));
        tables
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}

//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{ARCHIVED, CREATED, DELETED, REORDERED, RESTORED, UPDATED};
use crm_kernel::events::{Column, ObjectType, Part};

use crm_schemas::VALUES;

use crate::{ADDRESS_TYPES, TABLE, industries};

crm_kernel::declare_events! { ACCOUNT_EVENTS:
    ACCOUNT_CREATED = "account.created", CREATED;
    ACCOUNT_UPDATED = "account.updated", UPDATED;
    ACCOUNT_ARCHIVED = "account.archived", ARCHIVED;
    ACCOUNT_RESTORED = "account.restored", RESTORED;
    ADDRESS_ADDED = "account.address_added", Names::new("Ajout d'une adresse", "Address added", "Dirección añadida", "Adresse hinzugefügt", "Indirizzo aggiunto");
    ADDRESS_UPDATED = "account.address_updated", Names::new("Modification d'une adresse", "Address changed", "Dirección modificada", "Adresse geändert", "Indirizzo modificato");
    ADDRESS_REMOVED = "account.address_removed", Names::new("Retrait d'une adresse", "Address removed", "Dirección retirada", "Adresse entfernt", "Indirizzo rimosso");
}

crm_kernel::declare_events! { INDUSTRY_EVENTS:
    INDUSTRY_ADDED = "industry.added", CREATED;
    INDUSTRY_UPDATED = "industry.updated", UPDATED;
    INDUSTRY_REORDERED = "industry.reordered", REORDERED;
    INDUSTRY_ARCHIVED = "industry.archived", ARCHIVED;
    INDUSTRY_RESTORED = "industry.restored", RESTORED;
    INDUSTRY_DELETED = "industry.deleted", DELETED;
}

pub static OBJECTS: [ObjectType; 3] = [
    ObjectType {
        name: "account",
        names: Names::new("Compte", "Account", "Cuenta", "Firma", "Azienda"),
        table: "accounts.accounts",
        list: None,
        id: "id",
        title: &["name"],
        links: &[
            ("assigned_user_id", "user"),
            ("industry_id", "industry"),
            ("parent_id", "account"),
        ],
        fields: TABLE.columns,
        archivable: true,
        parts: &[Part {
            field: "addresses",
            names: Names::new("Adresse", "Address", "Dirección", "Adresse", "Indirizzo"),
            table: "accounts.addresses",
            owner: "account_id",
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
                    names: Names::new("Pays", "Country", "País", "Land", "Paese"),
                },
            ],
            links: &[("kind", "address_type")],
        }],
        properties: Some(TABLE.properties()),
        events: ACCOUNT_EVENTS,
    },
    ObjectType {
        name: "industry",
        names: Names::new(
            "Secteur d'activité",
            "Industry",
            "Sector de actividad",
            "Branche",
            "Settore di attività",
        ),
        table: VALUES,
        list: Some(industries::LIST),
        id: "id",
        title: &["labels"],
        links: &[("parent_id", "industry")],
        fields: &[
            Column {
                key: "key",
                names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
            },
            Column {
                key: "labels",
                names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
            },
            Column {
                key: "parent_id",
                names: Names::new(
                    "Secteur qui le contient",
                    "Industry above",
                    "Sector superior",
                    "Übergeordnete Branche",
                    "Settore superiore",
                ),
            },
            Column {
                key: "position",
                names: Names::new("Rang", "Position", "Posición", "Position", "Posizione"),
            },
        ],
        archivable: true,
        parts: &[],
        properties: None,
        events: INDUSTRY_EVENTS,
    },
    ADDRESS_TYPES.object(
        "address_type",
        Names::new(
            "Type d'adresse",
            "Address type",
            "Tipo de dirección",
            "Adresstyp",
            "Tipo di indirizzo",
        ),
    ),
];

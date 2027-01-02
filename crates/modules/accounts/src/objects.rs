//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{
    ARCHIVED, CREATED, DELETED, MERGED, PUT_BACK, REORDERED, RESTORED, UPDATED, WITHDRAWN,
};
use crm_kernel::events::{Column, EventType, ObjectType, Part};
use crm_schemas::{ValueEvents, WITHDRAWN_ON};

use crate::{ACCOUNT, ADDRESS_TYPES, ADDRESSES, INDUSTRIES, LEGAL_FORMS, TABLE};

crm_kernel::declare_events! { ACCOUNT_EVENTS:
    ACCOUNT_CREATED = "account.created", CREATED;
    ACCOUNT_UPDATED = "account.updated", UPDATED;
    ACCOUNT_ARCHIVED = "account.archived", ARCHIVED;
    ACCOUNT_RESTORED = "account.restored", RESTORED;
    ACCOUNT_MERGED = "account.merged", MERGED;
    ADDRESS_ADDED = "account.address_added", Names::new("Ajout d'une adresse", "Address added", "Dirección añadida", "Adresse hinzugefügt", "Indirizzo aggiunto");
    ADDRESS_UPDATED = "account.address_updated", Names::new("Modification d'une adresse", "Address changed", "Dirección modificada", "Adresse geändert", "Indirizzo modificato");
    ADDRESS_REMOVED = "account.address_removed", Names::new("Retrait d'une adresse", "Address removed", "Dirección retirada", "Adresse entfernt", "Indirizzo rimosso");
}

pub const INDUSTRY_EVENTS: ValueEvents = [
    EventType::declared("industry.added", CREATED, &[]),
    EventType::declared("industry.updated", UPDATED, &[]),
    EventType::declared("industry.reordered", REORDERED, &[]),
    EventType::declared("industry.archived", WITHDRAWN, &[]),
    EventType::declared("industry.restored", PUT_BACK, &[]),
    EventType::declared("industry.deleted", DELETED, &[]),
];

pub static OBJECTS: [ObjectType; 4] = [
    ObjectType {
        name: "account",
        names: ACCOUNT,
        table: "accounts.accounts",
        list: None,
        id: "id",
        title: &["name"],
        links: &[
            ("assigned_user_id", "user"),
            ("industry", "industry"),
            ("parent_id", "account"),
        ],
        fields: TABLE.columns,
        archivable: true,
        parts: &[Part {
            field: "addresses",
            names: Names::new("Adresse", "Address", "Dirección", "Adresse", "Indirizzo"),
            table: ADDRESSES.name,
            owner: "account_id",
            columns: ADDRESSES.columns,
            links: &[("kind", "address_type")],
            properties: Some(ADDRESSES.properties()),
        }],
        properties: Some(TABLE.properties()),
        events: ACCOUNT_EVENTS,
    },
    ObjectType {
        links: &[("parent_id", "industry")],
        fields: INDUSTRY,
        ..INDUSTRIES.object(
            "industry",
            Names::new(
                "Secteur d'activité",
                "Industry",
                "Sector de actividad",
                "Branche",
                "Settore di attività",
            ),
        )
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
    LEGAL_FORMS.object(
        "legal_form",
        Names::new(
            "Forme juridique",
            "Legal form",
            "Forma jurídica",
            "Rechtsform",
            "Forma giuridica",
        ),
    ),
];

const INDUSTRY: &[Column] = &[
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
    WITHDRAWN_ON,
];

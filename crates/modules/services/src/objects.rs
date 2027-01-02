//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::events::{Column, ObjectType};
use crm_kernel::structure::MODULE;

use crate::rust::{RUST, RUST_SERVICES};
use crate::{CATEGORIES, CATEGORY, CONTRACT, CONTRACTS, FILL, FILLS, SERVICE, SERVICES};

crm_kernel::declare_events! { CATEGORY_EVENTS:
    CATEGORY_CREATED = "service_category.created", CREATED;
    CATEGORY_UPDATED = "service_category.updated", UPDATED;
    CATEGORY_DELETED = "service_category.deleted", DELETED;
}

crm_kernel::declare_events! { CONTRACT_EVENTS:
    CONTRACT_CREATED = "service_contract.created", CREATED;
    CONTRACT_UPDATED = "service_contract.updated", UPDATED;
    CONTRACT_DELETED = "service_contract.deleted", DELETED;
}

crm_kernel::declare_events! { SERVICE_EVENTS:
    SERVICE_CREATED = "service.created", CREATED;
    SERVICE_UPDATED = "service.updated", UPDATED;
    SERVICE_DELETED = "service.deleted", DELETED;
}

crm_kernel::declare_events! { RUST_EVENTS:
    RUST_CREATED = "rust_service.created", CREATED;
    RUST_UPDATED = "rust_service.updated", UPDATED;
    RUST_DELETED = "rust_service.deleted", DELETED;
}

crm_kernel::declare_events! { FILL_EVENTS:
    FILL_CREATED = "service_fill.created", CREATED;
    FILL_UPDATED = "service_fill.updated", UPDATED;
    FILL_DELETED = "service_fill.deleted", DELETED;
}

pub static OBJECTS: [ObjectType; 5] = [
    ObjectType {
        name: CATEGORY,
        names: Names::new(
            "Catégorie de services",
            "Service category",
            "Categoría de servicios",
            "Dienstkategorie",
            "Categoria di servizi",
        ),
        table: CATEGORIES,
        list: None,
        id: "id",
        title: &["labels"],
        links: &[],
        fields: &[
            Column {
                key: "key",
                names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
            },
            Column {
                key: "labels",
                names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: CATEGORY_EVENTS,
    },
    // Its files are not told: they can be long. The date when they were read says enough.
    ObjectType {
        name: CONTRACT,
        names: Names::new(
            "Contrat externe",
            "External contract",
            "Contrato externo",
            "Externer Vertrag",
            "Contratto esterno",
        ),
        table: CONTRACTS,
        list: None,
        id: "id",
        title: &["name"],
        links: &[("module", MODULE)],
        fields: &[
            Column {
                key: "module",
                names: Names::new("Module", "Module", "Módulo", "Modul", "Modulo"),
            },
            Column {
                key: "key",
                names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
            },
            Column {
                key: "name",
                names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
            },
            Column {
                key: "category",
                names: Names::new(
                    "Catégorie",
                    "Category",
                    "Categoría",
                    "Kategorie",
                    "Categoria",
                ),
            },
            Column {
                key: "url",
                names: Names::new("Adresse", "Address", "Dirección", "Adresse", "Indirizzo"),
            },
            Column {
                key: "site",
                names: Names::new(
                    "Site appelé",
                    "Site called",
                    "Sitio llamado",
                    "Aufgerufene Website",
                    "Sito chiamato",
                ),
            },
            Column {
                key: "program",
                names: Names::new(
                    "Agent qui l'a ajouté",
                    "Agent that added it",
                    "Agente que lo añadió",
                    "Agent, der ihn hinzugefügt hat",
                    "Agente che lo ha aggiunto",
                ),
            },
            Column {
                key: "read_at",
                names: Names::new("Lu le", "Read on", "Leído el", "Gelesen am", "Letto il"),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: CONTRACT_EVENTS,
    },
    ObjectType {
        name: SERVICE,
        names: Names::new(
            "Service extérieur",
            "Outside service",
            "Servicio externo",
            "Externer Dienst",
            "Servizio esterno",
        ),
        table: SERVICES,
        list: None,
        id: "id",
        title: &["labels"],
        links: &[("module", MODULE)],
        fields: &[
            Column {
                key: "module",
                names: Names::new("Module", "Module", "Módulo", "Modul", "Modulo"),
            },
            Column {
                key: "key",
                names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
            },
            Column {
                key: "labels",
                names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
            },
            Column {
                key: "definition",
                names: Names::new(
                    "Réglage",
                    "Settings",
                    "Ajustes",
                    "Einstellung",
                    "Impostazione",
                ),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: SERVICE_EVENTS,
    },
    ObjectType {
        name: RUST,
        names: Names::new(
            "Service en Rust",
            "Service in Rust",
            "Servicio en Rust",
            "Dienst in Rust",
            "Servizio in Rust",
        ),
        table: RUST_SERVICES,
        list: None,
        id: "id",
        title: &["labels"],
        links: &[("module", MODULE)],
        fields: &[
            Column {
                key: "module",
                names: Names::new("Module", "Module", "Módulo", "Modul", "Modulo"),
            },
            Column {
                key: "key",
                names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
            },
            Column {
                key: "labels",
                names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
            },
            Column {
                key: "definition",
                names: Names::new(
                    "Réglage",
                    "Settings",
                    "Ajustes",
                    "Einstellung",
                    "Impostazione",
                ),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: RUST_EVENTS,
    },
    ObjectType {
        name: FILL,
        names: Names::new(
            "Remplissage avec un service",
            "Filling with a service",
            "Relleno con un servicio",
            "Ausfüllen mit einem Dienst",
            "Compilazione con un servizio",
        ),
        table: FILLS,
        list: None,
        id: "id",
        title: &["target"],
        links: &[],
        fields: &[
            Column {
                key: "target",
                names: Names::new("Table", "Table", "Tabla", "Tabelle", "Tabella"),
            },
            Column {
                key: "service",
                names: Names::new("Service", "Service", "Servicio", "Dienst", "Servizio"),
            },
            Column {
                key: "fields",
                names: Names::new(
                    "Champs remplis",
                    "Fields filled",
                    "Campos rellenados",
                    "Ausgefüllte Felder",
                    "Campi compilati",
                ),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: FILL_EVENTS,
    },
];

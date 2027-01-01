//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::events::{Column, ObjectType};

use crate::{CONTRACT, CONTRACTS, SERVICE, SERVICES};

crm_kernel::declare_events! { SERVICE_EVENTS:
    SERVICE_CREATED = "webhook_service.created", CREATED;
    SERVICE_UPDATED = "webhook_service.updated", UPDATED;
    SERVICE_DELETED = "webhook_service.deleted", DELETED;
}

crm_kernel::declare_events! { CONTRACT_EVENTS:
    CONTRACT_CREATED = "webhook_contract.created", CREATED;
    CONTRACT_DELETED = "webhook_contract.deleted", DELETED;
}

pub static OBJECTS: [ObjectType; 2] = [
    ObjectType {
        name: SERVICE,
        names: Names::new(
            "Service webhook",
            "Webhook service",
            "Servicio webhook",
            "Webhook-Dienst",
            "Servizio webhook",
        ),
        table: SERVICES,
        list: None,
        id: "id",
        title: &["name"],
        links: &[("contract_id", CONTRACT)],
        fields: &[
            Column {
                key: "name",
                names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
            },
            Column {
                key: "contract_id",
                names: Names::new("Contrat", "Contract", "Contrato", "Vertrag", "Contratto"),
            },
            Column {
                key: "exposed",
                names: Names::new(
                    "Méthodes exposées",
                    "Exposed methods",
                    "Métodos expuestos",
                    "Bereitgestellte Methoden",
                    "Metodi esposti",
                ),
            },
            Column {
                key: "personal",
                names: Names::new(
                    "Données personnelles",
                    "Personal data",
                    "Datos personales",
                    "Personenbezogene Daten",
                    "Dati personali",
                ),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: SERVICE_EVENTS,
    },
    // Its files are not told: they never change, and can be long.
    ObjectType {
        name: CONTRACT,
        names: Names::new(
            "Contrat entrant",
            "Incoming contract",
            "Contrato entrante",
            "Eingehender Vertrag",
            "Contratto in entrata",
        ),
        table: CONTRACTS,
        list: None,
        id: "id",
        title: &["name", "url"],
        links: &[],
        fields: &[
            Column {
                key: "name",
                names: Names::new("Fichier", "File", "Archivo", "Datei", "File"),
            },
            Column {
                key: "url",
                names: Names::new("Adresse", "Address", "Dirección", "Adresse", "Indirizzo"),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: CONTRACT_EVENTS,
    },
];

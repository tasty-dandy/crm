//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::events::{Column, ObjectType};

use crate::{CONTRACT, CONTRACTS, FORMER_KEYS, SERVICE, SERVICES};

crm_kernel::declare_events! { SERVICE_EVENTS:
    SERVICE_CREATED = "webhook_service.created", CREATED;
    SERVICE_UPDATED = "webhook_service.updated", UPDATED;
    SERVICE_DELETED = "webhook_service.deleted", DELETED;
}

crm_kernel::declare_events! { CONTRACT_EVENTS:
    CONTRACT_CREATED = "webhook_contract.created", CREATED;
    CONTRACT_DELETED = "webhook_contract.deleted", DELETED;
}

crm_kernel::declare_events! { KEY_EVENTS:
    KEY_KEPT = "webhook_key.kept", Names::new(
        "Identifiant mis de côté",
        "Identifier put aside",
        "Identificador apartado",
        "Kennung zurückgelegt",
        "Identificativo messo da parte",
    );
    KEY_GIVEN_BACK = "webhook_key.given_back", Names::new(
        "Identifiant rendu à son service",
        "Identifier given back to its service",
        "Identificador devuelto a su servicio",
        "Kennung an ihren Dienst zurückgegeben",
        "Identificativo restituito al suo servizio",
    );
}

pub static OBJECTS: [ObjectType; 3] = [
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
            Column {
                key: "sender",
                names: Names::new("Expéditeur", "Sender", "Remitente", "Absender", "Mittente"),
            },
            Column {
                key: "contract_key",
                names: Names::new(
                    "Identifiant du contrat",
                    "Contract identifier",
                    "Identificador del contrato",
                    "Kennung des Vertrags",
                    "Identificativo del contratto",
                ),
            },
            Column {
                key: "method_source",
                names: Names::new(
                    "Méthode lue dans",
                    "Method read in",
                    "Método leído en",
                    "Methode gelesen in",
                    "Metodo letto in",
                ),
            },
            Column {
                key: "method_name",
                names: Names::new(
                    "Nom du champ ou de l'en-tête de la méthode",
                    "Name of the field or header of the method",
                    "Nombre del campo o encabezado del método",
                    "Name des Feldes oder Headers der Methode",
                    "Nome del campo o dell'intestazione del metodo",
                ),
            },
            Column {
                key: "proof",
                names: Names::new(
                    "Preuve d'identité",
                    "Proof of identity",
                    "Prueba de identidad",
                    "Identitätsnachweis",
                    "Prova d'identità",
                ),
            },
            Column {
                key: "identifiers",
                names: Names::new(
                    "Identifiants calculés",
                    "Computed identifiers",
                    "Identificadores calculados",
                    "Berechnete Kennungen",
                    "Identificativi calcolati",
                ),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: SERVICE_EVENTS,
    },
    ObjectType {
        name: "webhook_key",
        names: Names::new(
            "Ancien identifiant d'un service webhook",
            "Former identifier of a webhook service",
            "Antiguo identificador de un servicio webhook",
            "Frühere Kennung eines Webhook-Dienstes",
            "Vecchio identificativo di un servizio webhook",
        ),
        table: FORMER_KEYS,
        list: None,
        id: "id",
        title: &["key"],
        links: &[],
        fields: &[Column {
            key: "key",
            names: Names::new(
                "Identifiant",
                "Identifier",
                "Identificador",
                "Kennung",
                "Identificativo",
            ),
        }],
        archivable: false,
        parts: &[],
        properties: None,
        events: KEY_EVENTS,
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

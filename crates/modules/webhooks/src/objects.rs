//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::events::{Column, ObjectType};

use crate::{CONTRACT, CONTRACTS, FORMER_KEYS, LIMITS, SERVICE, SERVICES, VERSION, VERSIONS};

crm_kernel::declare_events! { SERVICE_EVENTS:
    SERVICE_CREATED = "webhook_service.created", CREATED;
    SERVICE_UPDATED = "webhook_service.updated", UPDATED;
    SERVICE_DELETED = "webhook_service.deleted", DELETED;
}

crm_kernel::declare_events! { CONTRACT_EVENTS:
    CONTRACT_CREATED = "webhook_contract.created", CREATED;
    CONTRACT_DELETED = "webhook_contract.deleted", DELETED;
}

crm_kernel::declare_events! { VERSION_EVENTS:
    VERSION_CREATED = "webhook_version.created", CREATED;
    VERSION_UPDATED = "webhook_version.updated", UPDATED;
    VERSION_REMOVED = "webhook_version.removed", Names::new(
        "Version retirée",
        "Version removed",
        "Versión retirada",
        "Version entfernt",
        "Versione ritirata",
    );
    VERSION_DELETED = "webhook_version.deleted", DELETED;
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

crm_kernel::declare_events! { LIMIT_EVENTS:
    LIMIT_CREATED = "webhook_limit.created", CREATED;
    LIMIT_UPDATED = "webhook_limit.updated", UPDATED;
    LIMIT_DELETED = "webhook_limit.deleted", DELETED;
}

pub static OBJECTS: [ObjectType; 5] = [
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
        links: &[],
        fields: &[
            Column {
                key: "name",
                names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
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
                key: "version_source",
                names: Names::new(
                    "Version lue dans",
                    "Version read in",
                    "Versión leída en",
                    "Version gelesen in",
                    "Versione letta in",
                ),
            },
            Column {
                key: "version_name",
                names: Names::new(
                    "Nom du champ ou de l'en-tête de la version",
                    "Name of the field or header of the version",
                    "Nombre del campo o encabezado de la versión",
                    "Name des Feldes oder Headers der Version",
                    "Nome del campo o dell'intestazione della versione",
                ),
            },
            Column {
                key: "unknown_version",
                names: Names::new(
                    "Si la version est inconnue",
                    "If the version is unknown",
                    "Si se desconoce la versión",
                    "Wenn die Version unbekannt ist",
                    "Se la versione è sconosciuta",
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
                key: "retention_days",
                names: Names::new(
                    "Jours de conservation des messages",
                    "Days that messages are kept",
                    "Días de conservación de los mensajes",
                    "Aufbewahrungstage der Nachrichten",
                    "Giorni di conservazione dei messaggi",
                ),
            },
            Column {
                key: "retention_action",
                names: Names::new(
                    "À la fin de cette durée",
                    "At the end of this time",
                    "Al final de esta duración",
                    "Am Ende dieser Dauer",
                    "Alla fine di questa durata",
                ),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: SERVICE_EVENTS,
    },
    ObjectType {
        name: "webhook_limit",
        names: Names::new(
            "Durée maximale de conservation des messages",
            "Longest time that messages are kept",
            "Duración máxima de conservación de los mensajes",
            "Höchste Aufbewahrungsdauer der Nachrichten",
            "Durata massima di conservazione dei messaggi",
        ),
        table: LIMITS,
        list: None,
        id: "id",
        title: &[],
        links: &[],
        fields: &[Column {
            key: "max_days",
            names: Names::new("Jours", "Days", "Días", "Tage", "Giorni"),
        }],
        archivable: false,
        parts: &[],
        properties: None,
        events: LIMIT_EVENTS,
    },
    ObjectType {
        name: VERSION,
        names: Names::new(
            "Version du contrat d'un service webhook",
            "Version of the contract of a webhook service",
            "Versión del contrato de un servicio webhook",
            "Vertragsversion eines Webhook-Dienstes",
            "Versione del contratto di un servizio webhook",
        ),
        table: VERSIONS,
        list: None,
        id: "id",
        title: &["name"],
        links: &[
            ("service_id", SERVICE),
            ("contract_id", CONTRACT),
            ("transactions_from", SERVICE),
            ("copied_contract", CONTRACT),
        ],
        fields: &[
            Column {
                key: "service_id",
                names: Names::new("Service", "Service", "Servicio", "Dienst", "Servizio"),
            },
            Column {
                key: "name",
                names: Names::new("Version", "Version", "Versión", "Version", "Versione"),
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
                key: "identifiers",
                names: Names::new(
                    "Identifiants calculés",
                    "Computed identifiers",
                    "Identificadores calculados",
                    "Berechnete Kennungen",
                    "Identificativi calcolati",
                ),
            },
            Column {
                key: "removed",
                names: Names::new("Retirée", "Removed", "Retirada", "Entfernt", "Ritirata"),
            },
            Column {
                key: "transactions_from",
                names: Names::new(
                    "Service dont les transactions restent à copier",
                    "Service whose transactions are still to be copied",
                    "Servicio cuyas transacciones quedan por copiar",
                    "Dienst, dessen Transaktionen noch zu kopieren sind",
                    "Servizio le cui transazioni sono ancora da copiare",
                ),
            },
            Column {
                key: "copied_contract",
                names: Names::new(
                    "Contrat d'origine des transactions copiées",
                    "Original contract of the copied transactions",
                    "Contrato de origen de las transacciones copiadas",
                    "Ursprünglicher Vertrag der kopierten Transaktionen",
                    "Contratto di origine delle transazioni copiate",
                ),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: VERSION_EVENTS,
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

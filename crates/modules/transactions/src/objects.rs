//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::events::{Column, ObjectType};
use crm_kernel::structure::MODULE;

use crate::{TRANSACTION, TRANSACTIONS};

crm_kernel::declare_events! { EVENTS:
    TRANSACTION_CREATED = "transaction.created", CREATED;
    TRANSACTION_UPDATED = "transaction.updated", UPDATED;
    TRANSACTION_DELETED = "transaction.deleted", DELETED;
}

pub static OBJECTS: [ObjectType; 1] = [ObjectType {
    name: TRANSACTION,
    names: Names::new(
        "Transaction",
        "Transaction",
        "Transacción",
        "Transaktion",
        "Transazione",
    ),
    table: TRANSACTIONS,
    list: None,
    id: "id",
    title: &["method"],
    links: &[("module", MODULE), ("service_id", crm_webhooks::SERVICE)],
    fields: &[
        Column {
            key: "module",
            names: Names::new("Module", "Module", "Módulo", "Modul", "Modulo"),
        },
        Column {
            key: "service_id",
            names: Names::new("Service", "Service", "Servicio", "Dienst", "Servizio"),
        },
        Column {
            key: "contract_version",
            names: Names::new(
                "Version du contrat",
                "Version of the contract",
                "Versión del contrato",
                "Version des Vertrags",
                "Versione del contratto",
            ),
        },
        Column {
            key: "method",
            names: Names::new("Méthode", "Method", "Método", "Methode", "Metodo"),
        },
        Column {
            key: "version",
            names: Names::new("Version", "Version", "Versión", "Version", "Versione"),
        },
        Column {
            key: "copied_from",
            names: Names::new(
                "Copiée de la méthode",
                "Copied from the method",
                "Copiada del método",
                "Kopiert von der Methode",
                "Copiata dal metodo",
            ),
        },
        Column {
            key: "steps",
            names: Names::new("Étapes", "Steps", "Etapas", "Schritte", "Fasi"),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: EVENTS,
}];

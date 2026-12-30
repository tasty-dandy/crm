//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::events::{Column, ObjectType};

use crate::{GUARD, TABLE};

crm_kernel::declare_events! { EVENTS:
    GUARD_CREATED = "guard.created", CREATED;
    GUARD_UPDATED = "guard.updated", UPDATED;
    GUARD_DELETED = "guard.deleted", DELETED;
}

pub static OBJECTS: [ObjectType; 1] = [ObjectType {
    name: GUARD,
    names: Names::new("Guard", "Guard", "Guard", "Guard", "Guard"),
    table: TABLE,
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
        Column {
            key: "object",
            names: Names::new(
                "Type de fiche",
                "Type of record",
                "Tipo de ficha",
                "Art des Datensatzes",
                "Tipo di scheda",
            ),
        },
        Column {
            key: "other",
            names: Names::new(
                "Comparé à",
                "Compared with",
                "Comparado con",
                "Verglichen mit",
                "Confrontato con",
            ),
        },
        Column {
            key: "definition",
            names: Names::new(
                "Conditions",
                "Conditions",
                "Condiciones",
                "Bedingungen",
                "Condizioni",
            ),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: EVENTS,
}];

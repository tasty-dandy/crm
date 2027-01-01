//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::elements::REFUSAL;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::events::{Column, ObjectType};

use crate::{OVERRIDE, OVERRIDES, RULE, RULES, asked};

crm_kernel::declare_events! { RULE_EVENTS:
    RULE_CREATED = "refusal_rule.created", CREATED;
    RULE_UPDATED = "refusal_rule.updated", UPDATED;
    RULE_DELETED = "refusal_rule.deleted", DELETED;
}

crm_kernel::declare_events! { OVERRIDE_EVENTS:
    OVERRIDDEN = "refusal_override.created", Names::new(
        "Règle outrepassée",
        "Rule overridden",
        "Regla omitida",
        "Regel übergangen",
        "Regola ignorata",
    );
}

const fn column(key: &'static str, names: Names) -> Column {
    Column { key, names }
}

const KEY: Column = column(
    "key",
    Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
);
const NAME: Names = Names::new("Nom", "Name", "Nombre", "Name", "Nome");
const RECORDS: Column = column(
    "object",
    Names::new(
        "Type de fiche",
        "Type of record",
        "Tipo de ficha",
        "Art des Datensatzes",
        "Tipo di scheda",
    ),
);

pub static OBJECTS: [ObjectType; 2] = [
    ObjectType {
        name: RULE,
        names: REFUSAL,
        table: RULES,
        list: None,
        id: "id",
        title: &["labels"],
        links: &[],
        fields: &[
            RECORDS,
            KEY,
            column("labels", NAME),
            column("action", asked::ACTION),
            column("fields", asked::FIELDS),
            column("guard", asked::REFUSED_IF),
            column("message", asked::MESSAGE),
            column("roles", asked::ROLES),
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: RULE_EVENTS,
    },
    ObjectType {
        name: OVERRIDE,
        names: Names::new(
            "Règle outrepassée",
            "Overridden rule",
            "Regla omitida",
            "Übergangene Regel",
            "Regola ignorata",
        ),
        table: OVERRIDES,
        list: None,
        id: "id",
        title: &["labels"],
        links: &[],
        fields: &[
            RECORDS,
            column(
                "rule",
                Names::new("Règle", "Rule", "Regla", "Regel", "Regola"),
            ),
            column("labels", NAME),
            column("action", asked::ACTION),
            column(
                "reason",
                Names::new("Motif", "Reason", "Motivo", "Grund", "Motivo"),
            ),
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: OVERRIDE_EVENTS,
    },
];

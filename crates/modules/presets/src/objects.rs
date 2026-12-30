//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::events::{Column, ObjectType, Part};

use crate::{OF_PROFILES, PRESET, TABLE};

crm_kernel::declare_events! { EVENTS:
    PRESET_CREATED = "preset.created", CREATED;
    PRESET_UPDATED = "preset.updated", UPDATED;
    PRESET_DELETED = "preset.deleted", DELETED;
}

pub static OBJECTS: [ObjectType; 1] = [ObjectType {
    name: PRESET,
    names: Names::new("Preset", "Preset", "Preset", "Preset", "Preset"),
    table: TABLE,
    list: None,
    id: "id",
    title: &["labels"],
    links: &[],
    fields: &[
        Column {
            key: "labels",
            names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
        },
        Column {
            key: "target",
            names: Names::new("Objet", "Object", "Objeto", "Objekt", "Oggetto"),
        },
        Column {
            key: "fields",
            names: Names::new("Valeurs", "Values", "Valores", "Werte", "Valori"),
        },
        Column {
            key: "extended",
            names: Names::new(
                "Valeurs des champs ajoutés",
                "Values of the added fields",
                "Valores de los campos añadidos",
                "Werte der hinzugefügten Felder",
                "Valori dei campi aggiunti",
            ),
        },
    ],
    archivable: false,
    parts: &[Part {
        field: "profiles",
        names: Names::new("Profil", "Profile", "Perfil", "Profil", "Profilo"),
        table: OF_PROFILES,
        owner: "preset_id",
        columns: &[
            Column {
                key: "profile_id",
                names: Names::new("Profil", "Profile", "Perfil", "Profil", "Profilo"),
            },
            Column {
                key: "is_default",
                names: Names::new(
                    "Par défaut",
                    "By default",
                    "Por defecto",
                    "Standardmäßig",
                    "Predefinito",
                ),
            },
        ],
        links: &[("profile_id", "profile")],
        properties: None,
    }],
    properties: None,
    events: EVENTS,
}];

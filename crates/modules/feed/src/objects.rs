//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::events::{Column, ObjectType};

use crate::{EXPOSED, EXPOSURE};

crm_kernel::declare_events! { EXPOSURE_EVENTS:
    EXPOSURE_CREATED = "data_exposure.created", CREATED;
    EXPOSURE_UPDATED = "data_exposure.updated", UPDATED;
    EXPOSURE_DELETED = "data_exposure.deleted", DELETED;
}

pub static OBJECTS: [ObjectType; 1] = [ObjectType {
    name: EXPOSURE,
    names: Names::new(
        "Données exposées aux rapports",
        "Data exposed to reports",
        "Datos expuestos a los informes",
        "Für Berichte freigegebene Daten",
        "Dati esposti ai report",
    ),
    table: EXPOSED,
    list: None,
    id: "id",
    title: &["object"],
    links: &[],
    fields: &[
        Column {
            key: "object",
            names: Names::new("Objet", "Object", "Objeto", "Objekt", "Oggetto"),
        },
        Column {
            key: "included",
            names: Names::new(
                "Colonnes cochées",
                "Checked columns",
                "Columnas marcadas",
                "Ausgewählte Spalten",
                "Colonne selezionate",
            ),
        },
        Column {
            key: "excluded",
            names: Names::new(
                "Colonnes décochées",
                "Unchecked columns",
                "Columnas desmarcadas",
                "Abgewählte Spalten",
                "Colonne deselezionate",
            ),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: EXPOSURE_EVENTS,
}];

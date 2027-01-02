//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::events::{Column, ObjectType};

use crate::{EXPOSED, EXPOSURE, VIEW, VIEWS};

crm_kernel::declare_events! { EXPOSURE_EVENTS:
    EXPOSURE_CREATED = "data_exposure.created", CREATED;
    EXPOSURE_UPDATED = "data_exposure.updated", UPDATED;
    EXPOSURE_DELETED = "data_exposure.deleted", DELETED;
}

crm_kernel::declare_events! { VIEW_EVENTS:
    VIEW_CREATED = "report_view.created", CREATED;
    VIEW_UPDATED = "report_view.updated", UPDATED;
    VIEW_DELETED = "report_view.deleted", DELETED;
}

const OBJECT: Column = Column {
    key: "object",
    names: Names::new("Objet", "Object", "Objeto", "Objekt", "Oggetto"),
};

pub static OBJECTS: [ObjectType; 2] = [EXPOSED_OBJECT, PREPARED_VIEW];

const PREPARED_VIEW: ObjectType = ObjectType {
    name: VIEW,
    names: Names::new(
        "Vue préparée pour les rapports",
        "View prepared for reports",
        "Vista preparada para los informes",
        "Vorbereitete Ansicht für Berichte",
        "Vista preparata per i report",
    ),
    table: VIEWS,
    list: None,
    id: "id",
    title: &["labels"],
    links: &[],
    fields: &[
        Column {
            key: "key",
            names: Names::new(
                "Nom technique",
                "Technical name",
                "Nombre técnico",
                "Technischer Name",
                "Nome tecnico",
            ),
        },
        Column {
            key: "labels",
            names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
        },
        OBJECT,
        Column {
            key: "guard",
            names: Names::new("Guard", "Guard", "Guard", "Guard", "Guard"),
        },
        Column {
            key: "columns",
            names: Names::new("Colonnes", "Columns", "Columnas", "Spalten", "Colonne"),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: VIEW_EVENTS,
};

const EXPOSED_OBJECT: ObjectType = ObjectType {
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
        OBJECT,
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
};

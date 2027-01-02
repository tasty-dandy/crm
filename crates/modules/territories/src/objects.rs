//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::events::{Column, ObjectType};

use crate::GRID;

crm_kernel::declare_events! { GRID_EVENTS:
    GRID_UPDATED = "territory_grid.updated", UPDATED;
}

crm_kernel::declare_events! { ZONE_SET_EVENTS:
    ZONE_SET_CREATED = "zone_set.created", CREATED;
    ZONE_SET_UPDATED = "zone_set.updated", UPDATED;
    ZONE_SET_DELETED = "zone_set.deleted", DELETED;
}

const GRID_TYPE: ObjectType = ObjectType {
    name: "territory_grid",
    names: Names::new(
        "Taille des cases",
        "Cell sizes",
        "Tamaño de las celdas",
        "Zellengrößen",
        "Dimensione delle celle",
    ),
    table: GRID,
    list: None,
    id: "id",
    title: &[],
    links: &[],
    fields: &[
        Column {
            key: "largest",
            names: Names::new(
                "La plus grande",
                "Largest",
                "La más grande",
                "Größte",
                "La più grande",
            ),
        },
        Column {
            key: "smallest",
            names: Names::new(
                "La plus petite",
                "Smallest",
                "La más pequeña",
                "Kleinste",
                "La più piccola",
            ),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: GRID_EVENTS,
};

const ZONE_SET_TYPE: ObjectType = ObjectType {
    name: "zone_set",
    names: Names::new(
        "Référentiel de zones",
        "Zone set",
        "Conjunto de zonas",
        "Zonenverzeichnis",
        "Insieme di zone",
    ),
    table: "territories.zone_sets",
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
            key: "file_name",
            names: Names::new("Fichier", "File", "Archivo", "Datei", "File"),
        },
        Column {
            key: "zones",
            names: Names::new("Zones", "Zones", "Zonas", "Zonen", "Zone"),
        },
        Column {
            key: "columns",
            names: Names::new(
                "Propriétés",
                "Properties",
                "Propiedades",
                "Eigenschaften",
                "Proprietà",
            ),
        },
        Column {
            key: "source",
            names: Names::new("Source", "Source", "Fuente", "Quelle", "Fonte"),
        },
        Column {
            key: "notice",
            names: Names::new(
                "Mention obligatoire",
                "Required notice",
                "Mención obligatoria",
                "Pflichtangabe",
                "Dicitura obbligatoria",
            ),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: ZONE_SET_EVENTS,
};

pub static OBJECTS: [ObjectType; 2] = [GRID_TYPE, ZONE_SET_TYPE];

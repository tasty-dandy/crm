//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::events::{Column, ObjectType};

use crate::{LAYOUTS, WIDGET, WIDGETS};

/// Kind of a layout among what uses a setting.
pub const SCREEN_LAYOUT: &str = "screen_layout";

crm_kernel::declare_events! { WIDGET_EVENTS:
    WIDGET_CREATED = "widget.created", CREATED;
    WIDGET_UPDATED = "widget.updated", UPDATED;
    WIDGET_DELETED = "widget.deleted", DELETED;
}

crm_kernel::declare_events! { LAYOUT_EVENTS:
    LAYOUT_CHANGED = "screen_layout.changed", UPDATED;
    LAYOUT_RESET = "screen_layout.reset", Names::new(
        "Retour à la disposition de départ",
        "Back to the original layout",
        "Vuelta a la disposición inicial",
        "Zurück zur ursprünglichen Anordnung",
        "Ritorno alla disposizione iniziale",
    );
}

pub static OBJECTS: [ObjectType; 2] = [
    ObjectType {
        name: WIDGET,
        names: Names::new("Widget", "Widget", "Widget", "Widget", "Widget"),
        table: WIDGETS,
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
                names: Names::new("Titre", "Title", "Título", "Titel", "Titolo"),
            },
            Column {
                key: "component",
                names: Names::new(
                    "Composant",
                    "Component",
                    "Componente",
                    "Komponente",
                    "Componente",
                ),
            },
            Column {
                key: "object",
                names: Names::new("Objet", "Object", "Objeto", "Objekt", "Oggetto"),
            },
            Column {
                key: "definition",
                names: Names::new("Contenu", "Content", "Contenido", "Inhalt", "Contenuto"),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: WIDGET_EVENTS,
    },
    ObjectType {
        name: SCREEN_LAYOUT,
        names: Names::new(
            "Disposition d'un écran",
            "Layout of a screen",
            "Disposición de una pantalla",
            "Anordnung eines Bildschirms",
            "Disposizione di una schermata",
        ),
        table: LAYOUTS,
        list: None,
        id: "id",
        title: &["screen"],
        links: &[],
        fields: &[
            Column {
                key: "screen",
                names: Names::new("Écran", "Screen", "Pantalla", "Bildschirm", "Schermata"),
            },
            Column {
                key: "definition",
                names: Names::new("Contenu", "Content", "Contenido", "Inhalt", "Contenuto"),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: LAYOUT_EVENTS,
    },
];

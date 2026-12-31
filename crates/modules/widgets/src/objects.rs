//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::events::{Column, ObjectType};
use crm_kernel::structure::MODULE;

use crate::{FORM, FORMS, LAYOUTS, PAGES, WIDGET, WIDGETS};

/// Kind of a layout among what uses a setting.
pub const SCREEN_LAYOUT: &str = "screen_layout";

/// Kind of a page that a tenant made.
pub const PAGE: &str = "page";

crm_kernel::declare_events! { PAGE_EVENTS:
    PAGE_CREATED = "page.created", CREATED;
    PAGE_UPDATED = "page.updated", UPDATED;
    PAGE_DELETED = "page.deleted", DELETED;
}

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

crm_kernel::declare_events! { FORM_EVENTS:
    FORM_CREATED = "form.created", CREATED;
    FORM_UPDATED = "form.updated", UPDATED;
    FORM_DELETED = "form.deleted", DELETED;
}

pub static OBJECTS: [ObjectType; 4] = [
    ObjectType {
        name: FORM,
        names: Names::new(
            "Forme de widget",
            "Widget form",
            "Forma de widget",
            "Widget-Form",
            "Forma di widget",
        ),
        table: FORMS,
        list: None,
        id: "id",
        title: &["labels"],
        links: &[("module", MODULE)],
        fields: &[
            Column {
                key: "module",
                names: Names::new("Module", "Module", "Módulo", "Modul", "Modulo"),
            },
            Column {
                key: "key",
                names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
            },
            Column {
                key: "labels",
                names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
            },
            Column {
                key: "places",
                names: Names::new("Places", "Places", "Huecos", "Plätze", "Posti"),
            },
            Column {
                key: "rights",
                names: Names::new(
                    "Ce qu'elle a le droit de faire",
                    "What it may do",
                    "Lo que puede hacer",
                    "Was sie tun darf",
                    "Cosa può fare",
                ),
            },
            // The code itself is in the git repository, and shown when accepting it.
            Column {
                key: "fingerprint",
                names: Names::new(
                    "Empreinte du code",
                    "Fingerprint of the code",
                    "Huella del código",
                    "Fingerabdruck des Codes",
                    "Impronta del codice",
                ),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: FORM_EVENTS,
    },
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
    ObjectType {
        name: PAGE,
        names: Names::new("Page", "Page", "Página", "Seite", "Pagina"),
        table: PAGES,
        list: None,
        id: "id",
        title: &["labels"],
        links: &[("module", MODULE)],
        fields: &[
            Column {
                key: "module",
                names: Names::new("Module", "Module", "Módulo", "Modul", "Modulo"),
            },
            Column {
                key: "key",
                names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
            },
            Column {
                key: "labels",
                names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
            },
            Column {
                key: "kind",
                names: Names::new(
                    "Ce qu'elle montre",
                    "What it shows",
                    "Lo que muestra",
                    "Was sie zeigt",
                    "Cosa mostra",
                ),
            },
            Column {
                key: "object",
                names: Names::new(
                    "Fiches de la liste",
                    "Records of the list",
                    "Fichas de la lista",
                    "Datensätze der Liste",
                    "Schede dell'elenco",
                ),
            },
            Column {
                key: "in_menu",
                names: Names::new(
                    "Dans le menu",
                    "In the menu",
                    "En el menú",
                    "Im Menü",
                    "Nel menu",
                ),
            },
            Column {
                key: "under",
                names: Names::new(
                    "Placée sous",
                    "Placed under",
                    "Situada bajo",
                    "Platziert unter",
                    "Posizionata sotto",
                ),
            },
            Column {
                key: "follows",
                names: Names::new(
                    "Placée après",
                    "Placed after",
                    "Situada después de",
                    "Platziert nach",
                    "Posizionata dopo",
                ),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: PAGE_EVENTS,
    },
];

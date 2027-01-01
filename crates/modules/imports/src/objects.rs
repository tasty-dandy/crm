//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{ARCHIVED, CREATED, UPDATED};
use crm_kernel::events::{Column, ObjectType};

use crate::{IMPORT, IMPORTS};

crm_kernel::declare_events! { EVENTS:
    IMPORT_CREATED = "import.created", CREATED;
    IMPORT_UPDATED = "import.updated", UPDATED;
    IMPORT_ARCHIVED = "import.archived", ARCHIVED;
    IMPORT_STARTED = "import.started", Names::new("Import d'un fichier", "File imported", "Importación de un archivo", "Import einer Datei", "Importazione di un file");
    IMPORT_UNDONE = "import.undone", Names::new("Annulation d'un import", "Import undone", "Anulación de una importación", "Import rückgängig gemacht", "Annullamento di un'importazione");
}

/// Those that the records written by a file, or by its undoing, come from.
pub const BRINGING: &[&str] = &["import.started", "import.undone"];

pub static OBJECTS: [ObjectType; 1] = [ObjectType {
    name: IMPORT,
    names: Names::new("Import", "Import", "Importación", "Import", "Importazione"),
    table: IMPORTS,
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
            key: "object",
            names: Names::new("Remplit", "Fills", "Rellena", "Füllt", "Compila"),
        },
        Column {
            key: "sheet",
            names: Names::new("Feuille", "Sheet", "Hoja", "Blatt", "Foglio"),
        },
        Column {
            key: "on_existing",
            names: Names::new(
                "La fiche existe déjà",
                "The record already exists",
                "La ficha ya existe",
                "Der Datensatz existiert bereits",
                "La scheda esiste già",
            ),
        },
        Column {
            key: "columns",
            names: Names::new("Colonnes", "Columns", "Columnas", "Spalten", "Colonne"),
        },
    ],
    archivable: true,
    parts: &[],
    properties: None,
    events: EVENTS,
}];

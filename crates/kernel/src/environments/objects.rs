//! What the events of the environments are about.

use crate::culture::Names;
use crate::events::names::UPDATED;
use crate::events::{Column, ObjectType};

crate::declare_events! { REPOSITORY_EVENTS:
    REPOSITORY_LINKED = "git_repository.linked", Names::new(
        "Dépôt relié",
        "Repository linked",
        "Repositorio vinculado",
        "Repository verbunden",
        "Repository collegato",
    );
    REPOSITORY_UPDATED = "git_repository.updated", UPDATED;
    REPOSITORY_CHECKED = "git_repository.checked", Names::new(
        "Vérification",
        "Check",
        "Comprobación",
        "Prüfung",
        "Verifica",
    );
}

crate::declare_events! { VERSION_EVENTS:
    VERSION_RECORDED = "settings_version.recorded", Names::new(
        "Version enregistrée",
        "Version recorded",
        "Versión registrada",
        "Version gespeichert",
        "Versione registrata",
    );
}

crate::declare_events! { BATCH_EVENTS:
    BATCH_OPENED = "settings_batch.opened", Names::new(
        "Début",
        "Start",
        "Inicio",
        "Beginn",
        "Inizio",
    );
    BATCH_CLOSED = "settings_batch.closed", Names::new(
        "Fin",
        "End",
        "Fin",
        "Ende",
        "Fine",
    );
    BATCH_ABANDONED = "settings_batch.abandoned", Names::new(
        "Abandon",
        "Given up",
        "Abandono",
        "Abbruch",
        "Abbandono",
    );
}

const BATCH: ObjectType = ObjectType {
    name: "settings_batch",
    names: Names::new(
        "Modification des réglages d'une copie",
        "Changes to the settings of a copy",
        "Modificación de los ajustes de una copia",
        "Änderung der Einstellungen einer Kopie",
        "Modifica delle impostazioni di una copia",
    ),
    table: "system.settings_batches",
    id: "id",
    title: &["environment"],
    links: &[],
    fields: &[],
    archivable: false,
    parts: &[],
    properties: None,
    events: BATCH_EVENTS,
};

const VERSION: ObjectType = ObjectType {
    name: "settings_version",
    names: Names::new(
        "Version des réglages",
        "Version of the settings",
        "Versión de los ajustes",
        "Version der Einstellungen",
        "Versione delle impostazioni",
    ),
    table: "system.settings_versions",
    id: "id",
    title: &["number"],
    links: &[],
    fields: &[Column {
        key: "name",
        names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
    }],
    archivable: false,
    parts: &[],
    properties: None,
    events: VERSION_EVENTS,
};

pub(crate) static OBJECTS: [ObjectType; 3] = [
    VERSION,
    BATCH,
    ObjectType {
        name: "git_repository",
        names: Names::new(
            "Dépôt git",
            "Git repository",
            "Repositorio git",
            "Git-Repository",
            "Repository git",
        ),
        table: "system.git_repositories",
        id: "id",
        title: &["url"],
        links: &[],
        fields: &[
            Column {
                key: "url",
                names: Names::new("Adresse", "Address", "Dirección", "Adresse", "Indirizzo"),
            },
            Column {
                key: "username",
                names: Names::new(
                    "Nom d'utilisateur",
                    "User name",
                    "Nombre de usuario",
                    "Benutzername",
                    "Nome utente",
                ),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: REPOSITORY_EVENTS,
    },
];

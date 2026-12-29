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

crate::declare_events! { UPDATE_EVENTS:
    UPDATE_STARTED = "settings_update.started", Names::new(
        "Début",
        "Start",
        "Inicio",
        "Beginn",
        "Inizio",
    );
    UPDATE_BACKED_UP = "settings_update.backed_up", Names::new(
        "Sauvegarde",
        "Backup",
        "Copia de seguridad",
        "Sicherung",
        "Backup",
    );
    UPDATE_APPLIED = "settings_update.applied", Names::new(
        "Fin",
        "End",
        "Fin",
        "Ende",
        "Fine",
    );
    UPDATE_FAILED = "settings_update.failed", Names::new(
        "Échec, rien n'a changé",
        "Failure, nothing changed",
        "Error, nada ha cambiado",
        "Fehler, nichts wurde geändert",
        "Errore, nulla è cambiato",
    );
}

const UPDATE: ObjectType = ObjectType {
    name: "settings_update",
    names: Names::new(
        "Mise en production de réglages",
        "Settings put in production",
        "Puesta en producción de ajustes",
        "Übernahme von Einstellungen in die Produktion",
        "Messa in produzione delle impostazioni",
    ),
    table: "system.settings_updates",
    list: None,
    id: "id",
    title: &["source"],
    links: &[],
    fields: &[],
    archivable: false,
    parts: &[],
    properties: None,
    events: UPDATE_EVENTS,
};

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
    list: None,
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
    list: None,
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

pub(crate) static OBJECTS: [ObjectType; 4] = [
    VERSION,
    BATCH,
    UPDATE,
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
        list: None,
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

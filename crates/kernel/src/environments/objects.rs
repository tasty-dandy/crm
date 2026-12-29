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

pub(crate) static OBJECTS: [ObjectType; 1] = [ObjectType {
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
}];

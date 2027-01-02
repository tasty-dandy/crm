//! What the events of the environments are about.

use crate::culture::Names;
use crate::events::names::{CREATED, DELETED, UPDATED};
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

crate::declare_events! { CODE_EVENTS:
    CODE_ACCEPTED = "accepted_code.accepted", Names::new(
        "Accord pour la production",
        "Accepted for production",
        "Aceptado para producción",
        "Für die Produktion akzeptiert",
        "Accettato per la produzione",
    );
}

crate::declare_events! { SERVICE_EVENTS:
    SERVICE_KEY_GIVEN = "service_access.key_given", Names::new(
        "Clé d'accès enregistrée",
        "Access key saved",
        "Clave de acceso guardada",
        "Zugriffsschlüssel gespeichert",
        "Chiave di accesso salvata",
    );
    SERVICE_CHANGED = "service_access.updated", UPDATED;
    SERVICE_FORGOTTEN = "service_access.forgotten", Names::new(
        "Accès supprimé",
        "Access deleted",
        "Acceso eliminado",
        "Zugriff gelöscht",
        "Accesso eliminato",
    );
}

crate::declare_events! { SITE_EVENTS:
    SITE_APPROVED = "approved_site.created", Names::new(
        "Site validé",
        "Site approved",
        "Sitio validado",
        "Website freigegeben",
        "Sito convalidato",
    );
    SITE_WITHDRAWN = "approved_site.withdrawn", Names::new(
        "Validation retirée",
        "Approval withdrawn",
        "Validación retirada",
        "Freigabe zurückgezogen",
        "Convalida ritirata",
    );
}

crate::declare_events! { RECEIVER_EVENTS:
    RECEIVER_CREATED = "receiver.created", CREATED;
    RECEIVER_SECRET_GIVEN = "receiver.secret_given", Names::new(
        "Secret enregistré",
        "Secret saved",
        "Secreto guardado",
        "Geheimnis gespeichert",
        "Segreto salvato",
    );
    RECEIVER_FORGOTTEN = "receiver.forgotten", DELETED;
}

crate::declare_events! { SNOWFLAKE_EVENTS:
    SNOWFLAKE_LINKED = "snowflake.linked", Names::new(
        "Snowflake relié",
        "Snowflake linked",
        "Snowflake vinculado",
        "Snowflake verbunden",
        "Snowflake collegato",
    );
    SNOWFLAKE_UPDATED = "snowflake.updated", UPDATED;
    SNOWFLAKE_UNLINKED = "snowflake.unlinked", Names::new(
        "Envoi arrêté",
        "Sending stopped",
        "Envío detenido",
        "Übertragung beendet",
        "Invio interrotto",
    );
}

/// Never the key itself: it is in a table that nothing follows.
const SNOWFLAKE: ObjectType = ObjectType {
    name: "snowflake",
    names: Names::new(
        "Envoi vers Snowflake",
        "Sending to Snowflake",
        "Envío a Snowflake",
        "Übertragung an Snowflake",
        "Invio a Snowflake",
    ),
    table: "system.snowflake",
    list: None,
    id: "id",
    title: &["account"],
    links: &[],
    fields: &[
        Column {
            key: "account",
            names: Names::new("Compte", "Account", "Cuenta", "Konto", "Account"),
        },
        Column {
            key: "username",
            names: Names::new("Utilisateur", "User", "Usuario", "Benutzer", "Utente"),
        },
        Column {
            key: "role",
            names: Names::new("Rôle", "Role", "Rol", "Rolle", "Ruolo"),
        },
        Column {
            key: "warehouse",
            names: Names::new(
                "Entrepôt de calcul",
                "Warehouse",
                "Almacén de cálculo",
                "Warehouse",
                "Warehouse",
            ),
        },
        Column {
            key: "database",
            names: Names::new("Base", "Database", "Base de datos", "Datenbank", "Database"),
        },
        Column {
            key: "schema",
            names: Names::new("Schéma", "Schema", "Esquema", "Schema", "Schema"),
        },
        Column {
            key: "hour",
            names: Names::new("Heure", "Hour", "Hora", "Uhrzeit", "Ora"),
        },
        Column {
            key: "timezone",
            names: Names::new(
                "Fuseau horaire",
                "Timezone",
                "Zona horaria",
                "Zeitzone",
                "Fuso orario",
            ),
        },
        Column {
            key: "public_key",
            names: Names::new(
                "Clé publique",
                "Public key",
                "Clave pública",
                "Öffentlicher Schlüssel",
                "Chiave pubblica",
            ),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: SNOWFLAKE_EVENTS,
};

/// Neither the address nor the secret: they are in a table that nothing follows.
const RECEIVER: ObjectType = ObjectType {
    name: "receiver",
    names: Names::new(
        "Adresse de réception",
        "Receiving address",
        "Dirección de recepción",
        "Empfangsadresse",
        "Indirizzo di ricezione",
    ),
    table: "system.receivers",
    list: None,
    id: "id",
    title: &["name"],
    links: &[],
    fields: &[Column {
        key: "given_at",
        names: Names::new(
            "Secret enregistré le",
            "Secret saved on",
            "Secreto guardado el",
            "Geheimnis gespeichert am",
            "Segreto salvato il",
        ),
    }],
    archivable: false,
    parts: &[],
    properties: None,
    events: RECEIVER_EVENTS,
};

/// Never the key itself: it is in a table that nothing follows.
const SERVICE: ObjectType = ObjectType {
    name: "service_access",
    names: Names::new(
        "Accès à un service extérieur",
        "Access to an outside service",
        "Acceso a un servicio externo",
        "Zugriff auf einen externen Dienst",
        "Accesso a un servizio esterno",
    ),
    table: "system.service_access",
    list: None,
    id: "id",
    title: &["labels"],
    links: &[],
    fields: &[
        Column {
            key: "site",
            names: Names::new("Site", "Site", "Sitio", "Website", "Sito"),
        },
        Column {
            key: "key_at",
            names: Names::new(
                "Clé enregistrée le",
                "Key saved on",
                "Clave guardada el",
                "Schlüssel gespeichert am",
                "Chiave salvata il",
            ),
        },
        Column {
            key: "live",
            names: Names::new(
                "Vrais appels depuis le test",
                "Real calls from the test",
                "Llamadas reales desde la prueba",
                "Echte Aufrufe aus dem Test",
                "Chiamate reali dal test",
            ),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: SERVICE_EVENTS,
};

const SITE: ObjectType = ObjectType {
    name: "approved_site",
    names: Names::new(
        "Site validé d'un contrat externe",
        "Approved site of an external contract",
        "Sitio validado de un contrato externo",
        "Freigegebene Website eines externen Vertrags",
        "Sito convalidato di un contratto esterno",
    ),
    table: "system.approved_sites",
    list: None,
    id: "id",
    title: &["labels"],
    links: &[],
    fields: &[Column {
        key: "site",
        names: Names::new("Site", "Site", "Sitio", "Website", "Sito"),
    }],
    archivable: false,
    parts: &[],
    properties: None,
    events: SITE_EVENTS,
};

const CODE: ObjectType = ObjectType {
    name: "accepted_code",
    names: Names::new(
        "Code d'un module",
        "Code of a module",
        "Código de un módulo",
        "Code eines Moduls",
        "Codice di un modulo",
    ),
    table: "system.accepted_code",
    list: None,
    id: "id",
    title: &["labels"],
    links: &[("version_id", "settings_version")],
    fields: &[
        Column {
            key: "version_id",
            names: Names::new("Version", "Version", "Versión", "Version", "Versione"),
        },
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
        Column {
            key: "rights",
            names: Names::new(
                "Ce qu'il peut faire",
                "What it may do",
                "Lo que puede hacer",
                "Was er tun darf",
                "Cosa può fare",
            ),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: CODE_EVENTS,
};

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

pub(crate) static OBJECTS: [ObjectType; 9] = [
    VERSION,
    SNOWFLAKE,
    CODE,
    SERVICE,
    SITE,
    RECEIVER,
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
            Column {
                key: "key_expires_on",
                names: Names::new(
                    "Expiration de la clé",
                    "Key expiry",
                    "Caducidad de la clave",
                    "Ablauf des Schlüssels",
                    "Scadenza della chiave",
                ),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: REPOSITORY_EVENTS,
    },
];

//! What the events of the kernel are about.

use crate::culture::Names;
use crate::events::names::{CREATED, DELETED, RENAMED, UPDATED};
use crate::events::{Column, ObjectType, Part};

const REVOKED: Names = Names::new(
    "Annulation",
    "Revocation",
    "Anulación",
    "Widerruf",
    "Revoca",
);

crate::declare_events! { USER_EVENTS:
    USER_JOINED = "user.joined", Names::new(
        "Arrivée",
        "Arrival",
        "Incorporación",
        "Beitritt",
        "Ingresso",
    );
    USER_LET_IN = "user.let_in", Names::new(
        "Accès pris par un administrateur du compte client",
        "Access taken by an administrator of the customer account",
        "Acceso tomado por un administrador de la cuenta de cliente",
        "Zugriff durch einen Administrator des Kundenkontos",
        "Accesso ottenuto da un amministratore dell'account cliente",
    );
    USER_UPDATED = "user.updated", UPDATED;
    USER_CULTURE_CHOSEN = "user.culture_chosen", Names::new(
        "Choix de la langue",
        "Choice of language",
        "Elección del idioma",
        "Sprachauswahl",
        "Scelta della lingua",
    );
    USER_ABSENCE_CHANGED = "user.absence_changed", Names::new(
        "Réception de nouvelles fiches",
        "Receiving new records",
        "Recepción de fichas nuevas",
        "Erhalt neuer Einträge",
        "Ricezione di nuove schede",
    );
}

crate::declare_events! { SETTINGS_EVENTS:
    SETTINGS_CREATED = "settings.created", CREATED;
    SETTINGS_CULTURES_CHANGED = "settings.cultures_changed", Names::new(
        "Changement de langues",
        "Change of languages",
        "Cambio de idiomas",
        "Änderung der Sprachen",
        "Cambio di lingue",
    );
    SETTINGS_TIMEZONE_CHANGED = "settings.timezone_changed", Names::new(
        "Changement de fuseau horaire",
        "Change of time zone",
        "Cambio de zona horaria",
        "Änderung der Zeitzone",
        "Cambio di fuso orario",
    );
    SETTINGS_CURRENCIES_CHANGED = "settings.currencies_changed", Names::new(
        "Changement de devises",
        "Change of currencies",
        "Cambio de monedas",
        "Änderung der Währungen",
        "Cambio di valute",
    );
    // Written by the files of the versions.
    _SETTINGS_APPLIED = "settings.applied", Names::new(
        "Version des réglages appliquée",
        "Version of the settings applied",
        "Versión de los ajustes aplicada",
        "Version der Einstellungen angewendet",
        "Versione delle impostazioni applicata",
    );
    SETTINGS_RESTORED = "settings.restored", Names::new(
        "Retour à une sauvegarde",
        "Return to a backup",
        "Vuelta a una copia de seguridad",
        "Rückkehr zu einer Sicherung",
        "Ritorno a un backup",
    );
}

crate::declare_events! { TENANT_EVENTS:
    TENANT_CREATED = "tenant.created", CREATED;
    TENANT_OPENED = "tenant.opened", Names::new(
        "Ouverture",
        "Opening",
        "Apertura",
        "Eröffnung",
        "Apertura",
    );
    TENANT_ABANDONED = "tenant.abandoned", Names::new(
        "Création abandonnée",
        "Creation given up",
        "Creación abandonada",
        "Erstellung abgebrochen",
        "Creazione abbandonata",
    );
    TENANT_CLOSED = "tenant.closed", Names::new(
        "Suppression demandée",
        "Deletion requested",
        "Eliminación solicitada",
        "Löschung angefordert",
        "Eliminazione richiesta",
    );
    TENANT_DELETED = "tenant.deleted", DELETED;
    TENANT_MOVED = "tenant.moved", Names::new(
        "Changement de base de données",
        "Change of database",
        "Cambio de base de datos",
        "Wechsel der Datenbank",
        "Cambio di database",
    );
    TENANT_ATTACHED = "tenant.attached", Names::new(
        "Rattachement à un compte client",
        "Attachment to a customer account",
        "Vinculación a una cuenta de cliente",
        "Zuordnung zu einem Kundenkonto",
        "Collegamento a un account cliente",
    );
    TENANT_RENAMED = "tenant.renamed", RENAMED;
    TENANT_VERSION_CHANGED = "tenant.version_changed", Names::new(
        "Nouvelle version des réglages",
        "New version of the settings",
        "Nueva versión de los ajustes",
        "Neue Version der Einstellungen",
        "Nuova versione delle impostazioni",
    );
    TENANT_SLUG_CHANGED = "tenant.slug_changed", Names::new(
        "Changement d'adresse",
        "Change of address",
        "Cambio de dirección",
        "Adressänderung",
        "Cambio di indirizzo",
    );
    TENANT_COUNTRY_CHANGED = "tenant.country_changed", Names::new(
        "Changement de pays",
        "Change of country",
        "Cambio de país",
        "Wechsel des Landes",
        "Cambio di paese",
    );
    TENANT_ENTRANCE_CHANGED = "tenant.entrance_changed", Names::new(
        "Changement des règles de connexion",
        "Change of the sign-in rules",
        "Cambio de las reglas de conexión",
        "Änderung der Anmelderegeln",
        "Cambio delle regole di accesso",
    );
    TENANT_RETENTION_CHANGED = "tenant.retention_changed", Names::new(
        "Changement de la durée de conservation",
        "Change of how long people are kept",
        "Cambio del plazo de conservación",
        "Änderung der Aufbewahrungsdauer",
        "Cambio della durata di conservazione",
    );
}

crate::declare_events! { ACCESS_EVENTS:
    ACCESS_GRANTED = "access.granted", Names::new(
        "Ouverture",
        "Opening",
        "Apertura",
        "Freigabe",
        "Apertura",
    );
    ACCESS_WITHDRAWN = "access.withdrawn", Names::new(
        "Retrait",
        "Withdrawal",
        "Retirada",
        "Entzug",
        "Ritiro",
    );
    ACCESS_IDENTITY_LINKED = "access.identity_linked", Names::new(
        "Ajout d'un service de connexion",
        "Sign-in service added",
        "Servicio de conexión añadido",
        "Anmeldedienst hinzugefügt",
        "Servizio di accesso aggiunto",
    );
    ACCESS_RESCUED = "access.rescued", Names::new(
        "Entrée de secours, avec mot de passe et code",
        "Emergency entry, with password and code",
        "Entrada de emergencia, con contraseña y código",
        "Notzugang mit Passwort und Code",
        "Accesso di emergenza, con password e codice",
    );
}

crate::declare_events! { ROLE_EVENTS:
    ROLE_CREATED = "role.created", CREATED;
    ROLE_UPDATED = "role.updated", UPDATED;
    ROLE_DELETED = "role.deleted", DELETED;
}

crate::declare_events! { PROFILE_EVENTS:
    PROFILE_CREATED = "profile.created", CREATED;
    PROFILE_UPDATED = "profile.updated", UPDATED;
    PROFILE_DELETED = "profile.deleted", DELETED;
}

crate::declare_events! { TEAM_EVENTS:
    TEAM_CREATED = "team.created", CREATED;
    TEAM_UPDATED = "team.updated", UPDATED;
    TEAM_DELETED = "team.deleted", DELETED;
}

crate::declare_events! { ACCESS_PROFILE_EVENTS:
    ACCESS_PROFILE_CREATED = "access_profile.created", CREATED;
    ACCESS_PROFILE_UPDATED = "access_profile.updated", UPDATED;
    ACCESS_PROFILE_DELETED = "access_profile.deleted", DELETED;
}

crate::declare_events! { CONNECTION_EVENTS:
    CONNECTION_CREATED = "connection.created", CREATED;
    CONNECTION_UPDATED = "connection.updated", UPDATED;
    CONNECTION_CUT = "connection.cut", Names::new(
        "Coupure",
        "Cut off",
        "Corte",
        "Trennung",
        "Interruzione",
    );
}

crate::declare_events! { API_LIMIT_EVENTS:
    API_LIMIT_UPDATED = "api_limit.updated", UPDATED;
}

crate::declare_events! { INVITATION_EVENTS:
    INVITATION_CREATED = "invitation.created", CREATED;
    INVITATION_UPDATED = "invitation.updated", UPDATED;
    INVITATION_REVOKED = "invitation.revoked", REVOKED;
}

crate::declare_events! { TOKEN_EVENTS:
    TOKEN_CREATED = "token.created", CREATED;
    TOKEN_REVOKED = "token.revoked", REVOKED;
}

crate::declare_events! { EMAIL_TEXT_EVENTS:
    EMAIL_TEXT_CREATED = "email_text.created", CREATED;
    EMAIL_TEXT_UPDATED = "email_text.updated", UPDATED;
    EMAIL_TEXT_DELETED = "email_text.deleted", Names::new(
        "Retour au texte du CRM",
        "Back to the text of the CRM",
        "Vuelta al texto del CRM",
        "Zurück zum Text des CRM",
        "Ritorno al testo del CRM",
    );
}

crate::declare_events! { EMAIL_LOOK_EVENTS:
    EMAIL_LOOK_UPDATED = "email_look.updated", UPDATED;
}

crate::declare_events! { PROVIDER_EVENTS:
    PROVIDER_CREATED = "oidc_provider.created", CREATED;
    PROVIDER_UPDATED = "oidc_provider.updated", UPDATED;
    PROVIDER_TESTED = "oidc_provider.tested", Names::new(
        "Test réussi",
        "Test passed",
        "Prueba superada",
        "Test bestanden",
        "Test riuscito",
    );
}

const NAME: Column = Column {
    key: "name",
    names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
};
const CULTURE: Column = Column {
    key: "culture",
    names: Names::new("Langue", "Language", "Idioma", "Sprache", "Lingua"),
};
const AWAY_UNTIL: Column = Column {
    key: "away_until",
    names: Names::new(
        "Pas de nouvelle fiche jusqu'au",
        "No new record until",
        "Sin fichas nuevas hasta el",
        "Keine neuen Einträge bis",
        "Nessuna nuova scheda fino al",
    ),
};
const CULTURES: Column = Column {
    key: "cultures",
    names: Names::new("Langues", "Languages", "Idiomas", "Sprachen", "Lingue"),
};
const CURRENCIES: Column = Column {
    key: "currencies",
    names: Names::new(
        "Devises acceptées",
        "Accepted currencies",
        "Monedas aceptadas",
        "Akzeptierte Währungen",
        "Valute accettate",
    ),
};
const CURRENCY: Column = Column {
    key: "currency",
    names: Names::new(
        "Devise de référence",
        "Reference currency",
        "Moneda de referencia",
        "Referenzwährung",
        "Valuta di riferimento",
    ),
};
const TIMEZONE: Column = Column {
    key: "timezone",
    names: Names::new(
        "Fuseau horaire",
        "Time zone",
        "Zona horaria",
        "Zeitzone",
        "Fuso orario",
    ),
};
const SLUG: Column = Column {
    key: "slug",
    names: Names::new("Adresse", "Address", "Dirección", "Adresse", "Indirizzo"),
};
const COUNTRY: Column = Column {
    key: "country",
    names: Names::new("Pays", "Country", "País", "Land", "Paese"),
};
const REQUIRES_CODE: Column = Column {
    key: "requires_code",
    names: Names::new(
        "Code exigé",
        "Code required",
        "Código obligatorio",
        "Code erforderlich",
        "Codice obbligatorio",
    ),
};
const RETENTION: Column = Column {
    key: "retention_years",
    names: Names::new(
        "Années sans activité avant d'anonymiser un contact",
        "Years without activity before a contact is anonymised",
        "Años sin actividad antes de anonimizar un contacto",
        "Jahre ohne Aktivität, bevor ein Kontakt anonymisiert wird",
        "Anni senza attività prima di anonimizzare un contatto",
    ),
};
const ONLY_PROVIDER: Column = Column {
    key: "only_provider_id",
    names: Names::new(
        "Seul service de connexion",
        "Only sign-in service",
        "Único servicio de conexión",
        "Einziger Anmeldedienst",
        "Unico servizio di accesso",
    ),
};
const ACTIVE: Column = Column {
    key: "active",
    names: Names::new("Actif", "Active", "Activo", "Aktiv", "Attivo"),
};
const ROLE: Column = Column {
    key: "role_id",
    names: Names::new("Rôle", "Role", "Rol", "Rolle", "Ruolo"),
};
const PROFILE: Column = Column {
    key: "profile_id",
    names: Names::new("Profil", "Profile", "Perfil", "Profil", "Profilo"),
};
const TEAM: Column = Column {
    key: "team_id",
    names: Names::new("Équipe", "Team", "Equipo", "Team", "Team"),
};
const OWNER: Column = Column {
    key: "user_id",
    names: Names::new(
        "Propriétaire",
        "Owner",
        "Propietario",
        "Eigentümer",
        "Proprietario",
    ),
};
const ACCESS_PROFILE: Column = Column {
    key: "access_profile_id",
    names: Names::new(
        "Profil d'accès",
        "Access profile",
        "Perfil de acceso",
        "Zugriffsprofil",
        "Profilo di accesso",
    ),
};
const LAST_DAY: Column = Column {
    key: "last_day",
    names: Names::new("Fin", "End", "Fin", "Ende", "Fine"),
};
const CUT_AT: Column = Column {
    key: "cut_at",
    names: Names::new(
        "Coupée le",
        "Cut off on",
        "Cortada el",
        "Getrennt am",
        "Interrotta il",
    ),
};
const CALLS_PER_MINUTE: Column = Column {
    key: "calls_per_minute",
    names: Names::new(
        "Appels par minute",
        "Calls per minute",
        "Llamadas por minuto",
        "Aufrufe pro Minute",
        "Chiamate al minuto",
    ),
};
const PERMISSIONS: Column = Column {
    key: "permissions",
    names: Names::new("Droits", "Permissions", "Permisos", "Rechte", "Permessi"),
};
const SCOPES: Column = Column {
    key: "scopes",
    names: Names::new(
        "Fiches vues",
        "Records seen",
        "Fichas visibles",
        "Sichtbare Einträge",
        "Schede visibili",
    ),
};
const EMAIL: Column = Column {
    key: "email",
    names: Names::new("E-mail", "Email", "Correo electrónico", "E-Mail", "E-mail"),
};
const LABEL: Column = Column {
    key: "label",
    names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
};
const ISSUER: Column = Column {
    key: "issuer",
    names: Names::new(
        "Adresse du service",
        "Address of the service",
        "Dirección del servicio",
        "Adresse des Dienstes",
        "Indirizzo del servizio",
    ),
};
const CLIENT_ID: Column = Column {
    key: "client_id",
    names: Names::new(
        "Identifiant client",
        "Client ID",
        "Identificador de cliente",
        "Client-ID",
        "ID client",
    ),
};
const LANGUAGE: Column = Column {
    key: "language",
    names: Names::new("Langue", "Language", "Idioma", "Sprache", "Lingua"),
};
const SUBJECT: Column = Column {
    key: "subject",
    names: Names::new("Objet", "Subject", "Asunto", "Betreff", "Oggetto"),
};
const BODY: Column = Column {
    key: "body",
    names: Names::new("Texte", "Text", "Texto", "Text", "Testo"),
};
const BUTTON: Column = Column {
    key: "button",
    names: Names::new(
        "Texte du bouton",
        "Button text",
        "Texto del botón",
        "Text der Schaltfläche",
        "Testo del pulsante",
    ),
};
const COLOR: Column = Column {
    key: "color",
    names: Names::new("Couleur", "Color", "Color", "Farbe", "Colore"),
};
const LOGO: Column = Column {
    key: "logo_id",
    names: Names::new("Logo", "Logo", "Logotipo", "Logo", "Logo"),
};
const IDENTITIES: Column = Column {
    key: "identities",
    names: Names::new(
        "Services de connexion",
        "Sign-in services",
        "Servicios de conexión",
        "Anmeldedienste",
        "Servizi di accesso",
    ),
};
const REVOKED_AT: Column = Column {
    key: "revoked_at",
    names: Names::new(
        "Annulé le",
        "Revoked on",
        "Anulado el",
        "Widerrufen am",
        "Revocato il",
    ),
};

/// The first ones are in the database of each tenant, the others in the system
/// one.
pub(crate) static OBJECTS: [ObjectType; 15] = [
    ObjectType {
        name: "user",
        names: Names::new("Membre", "Member", "Miembro", "Mitglied", "Membro"),
        table: "kernel.members",
        list: None,
        id: "user_id",
        title: &["name"],
        // They had a role of their own before the profiles: it is in the history.
        links: &[("profile_id", "profile"), ("role_id", "role")],
        fields: &[NAME, PROFILE, ROLE, ACTIVE, CULTURE, AWAY_UNTIL],
        archivable: false,
        parts: &[],
        properties: None,
        events: USER_EVENTS,
    },
    ObjectType {
        name: "settings",
        names: Names::new(
            "Réglages",
            "Settings",
            "Ajustes",
            "Einstellungen",
            "Impostazioni",
        ),
        table: "kernel.settings",
        list: None,
        id: "id",
        title: &[],
        links: &[],
        fields: &[CULTURE, CULTURES, TIMEZONE, CURRENCIES, CURRENCY],
        archivable: false,
        parts: &[],
        properties: None,
        events: SETTINGS_EVENTS,
    },
    ObjectType {
        name: "role",
        names: Names::new("Rôle", "Role", "Rol", "Rolle", "Ruolo"),
        table: "kernel.roles",
        list: None,
        id: "id",
        title: &["name"],
        links: &[],
        fields: &[NAME, PERMISSIONS, SCOPES],
        archivable: false,
        parts: &[],
        properties: None,
        events: ROLE_EVENTS,
    },
    ObjectType {
        name: "profile",
        names: Names::new("Profil", "Profile", "Perfil", "Profil", "Profilo"),
        table: "kernel.profiles",
        list: None,
        id: "id",
        title: &["name"],
        links: &[("role_id", "role"), ("team_id", "team")],
        fields: &[NAME, ROLE, TEAM],
        archivable: false,
        parts: &[],
        properties: None,
        events: PROFILE_EVENTS,
    },
    ObjectType {
        name: "team",
        names: Names::new("Équipe", "Team", "Equipo", "Team", "Team"),
        table: "kernel.teams",
        list: None,
        id: "id",
        title: &["name"],
        links: &[],
        fields: &[NAME],
        archivable: false,
        parts: &[],
        properties: None,
        events: TEAM_EVENTS,
    },
    // What an application may do for a person, not what a member gets: not a profile.
    ObjectType {
        name: "access_profile",
        names: Names::new(
            "Profil d'accès",
            "Access profile",
            "Perfil de acceso",
            "Zugriffsprofil",
            "Profilo di accesso",
        ),
        table: "kernel.access_profiles",
        list: None,
        id: "id",
        title: &["name"],
        links: &[("user_id", "user")],
        fields: &[NAME, OWNER, PERMISSIONS],
        archivable: false,
        parts: &[],
        properties: None,
        events: ACCESS_PROFILE_EVENTS,
    },
    ObjectType {
        name: "connection",
        names: Names::new(
            "Connexion API",
            "API connection",
            "Conexión API",
            "API-Verbindung",
            "Connessione API",
        ),
        table: "kernel.connections",
        list: None,
        id: "id",
        title: &["name"],
        links: &[("user_id", "user"), ("access_profile_id", "access_profile")],
        fields: &[NAME, OWNER, ACCESS_PROFILE, LAST_DAY, CUT_AT],
        archivable: false,
        parts: &[],
        properties: None,
        events: CONNECTION_EVENTS,
    },
    ObjectType {
        name: "api_limit",
        names: Names::new(
            "Seuil d'appels API",
            "API call limit",
            "Límite de llamadas API",
            "Grenze der API-Aufrufe",
            "Limite di chiamate API",
        ),
        table: "kernel.api_limit",
        list: None,
        id: "id",
        title: &[],
        links: &[],
        fields: &[CALLS_PER_MINUTE],
        archivable: false,
        parts: &[],
        properties: None,
        events: API_LIMIT_EVENTS,
    },
    ObjectType {
        name: "tenant",
        names: Names::new("Entreprise", "Company", "Empresa", "Unternehmen", "Azienda"),
        table: "system.tenants",
        list: None,
        id: "id",
        title: &["name"],
        links: &[("only_provider_id", "oidc_provider")],
        fields: &[NAME, SLUG, COUNTRY, REQUIRES_CODE, ONLY_PROVIDER, RETENTION],
        archivable: false,
        parts: &[],
        properties: None,
        events: TENANT_EVENTS,
    },
    ObjectType {
        name: "access",
        names: Names::new("Accès", "Access", "Acceso", "Zugang", "Accesso"),
        table: "system.accesses",
        list: None,
        id: "user_id",
        title: &["user_id"],
        links: &[("user_id", "user")],
        fields: &[IDENTITIES],
        archivable: false,
        parts: &[Part {
            field: "identities",
            names: Names::new("Identité", "Identity", "Identidad", "Identität", "Identità"),
            table: "system.user_identities",
            owner: "user_id",
            columns: &[Column {
                key: "provider_id",
                names: Names::new("Service", "Service", "Servicio", "Dienst", "Servizio"),
            }],
            links: &[("provider_id", "oidc_provider")],
            properties: None,
        }],
        properties: None,
        events: ACCESS_EVENTS,
    },
    ObjectType {
        name: "invitation",
        names: Names::new(
            "Invitation",
            "Invitation",
            "Invitación",
            "Einladung",
            "Invito",
        ),
        table: "system.invitations",
        list: None,
        id: "id",
        title: &["email"],
        // As for the members.
        links: &[("profile_id", "profile"), ("role_id", "role")],
        fields: &[EMAIL, PROFILE, ROLE, REVOKED_AT],
        archivable: false,
        parts: &[],
        properties: None,
        events: INVITATION_EVENTS,
    },
    ObjectType {
        name: "token",
        names: Names::new(
            "Jeton d'accès",
            "Access token",
            "Token de acceso",
            "Zugriffstoken",
            "Token di accesso",
        ),
        table: "system.api_tokens",
        list: None,
        id: "id",
        title: &["label"],
        links: &[],
        fields: &[LABEL, REVOKED_AT],
        archivable: false,
        parts: &[],
        properties: None,
        events: TOKEN_EVENTS,
    },
    ObjectType {
        name: "email_text",
        names: Names::new(
            "Texte d'un e-mail",
            "Text of an email",
            "Texto de un correo",
            "Text einer E-Mail",
            "Testo di un'e-mail",
        ),
        table: "system.email_texts",
        list: None,
        id: "id",
        title: &["subject"],
        links: &[],
        fields: &[LANGUAGE, SUBJECT, BODY, BUTTON],
        archivable: false,
        parts: &[],
        properties: None,
        events: EMAIL_TEXT_EVENTS,
    },
    ObjectType {
        name: "email_look",
        names: Names::new(
            "Apparence des e-mails",
            "Look of the emails",
            "Apariencia de los correos",
            "Aussehen der E-Mails",
            "Aspetto delle e-mail",
        ),
        table: "system.email_looks",
        list: None,
        id: "id",
        title: &[],
        links: &[],
        fields: &[COLOR, LOGO],
        archivable: false,
        parts: &[],
        properties: None,
        events: EMAIL_LOOK_EVENTS,
    },
    ObjectType {
        name: "oidc_provider",
        names: Names::new(
            "Service de connexion",
            "Sign-in service",
            "Servicio de conexión",
            "Anmeldedienst",
            "Servizio di accesso",
        ),
        table: "system.oidc_providers",
        list: None,
        id: "id",
        title: &["name"],
        links: &[],
        fields: &[NAME, ISSUER, CLIENT_ID, ACTIVE],
        archivable: false,
        parts: &[],
        properties: None,
        events: PROVIDER_EVENTS,
    },
];

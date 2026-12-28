//! What the events of the kernel are about.

use crate::culture::Names;
use crate::events::names::{CREATED, RENAMED, UPDATED};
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
    USER_UPDATED = "user.updated", UPDATED;
    USER_CULTURE_CHOSEN = "user.culture_chosen", Names::new(
        "Choix de la langue",
        "Choice of language",
        "Elección del idioma",
        "Sprachauswahl",
        "Scelta della lingua",
    );
    USER_IDENTITY_LINKED = "user.identity_linked", Names::new(
        "Ajout d'un service de connexion",
        "Sign-in service added",
        "Servicio de conexión añadido",
        "Anmeldedienst hinzugefügt",
        "Servizio di accesso aggiunto",
    );
}

crate::declare_events! { TENANT_EVENTS:
    TENANT_CREATED = "tenant.created", CREATED;
    TENANT_RENAMED = "tenant.renamed", RENAMED;
    TENANT_SLUG_CHANGED = "tenant.slug_changed", Names::new(
        "Changement d'adresse",
        "Change of address",
        "Cambio de dirección",
        "Adressänderung",
        "Cambio di indirizzo",
    );
    TENANT_CULTURES_CHANGED = "tenant.cultures_changed", Names::new(
        "Changement de langues",
        "Change of languages",
        "Cambio de idiomas",
        "Änderung der Sprachen",
        "Cambio di lingue",
    );
}

crate::declare_events! { ROLE_EVENTS:
    ROLE_CREATED = "role.created", CREATED;
    ROLE_UPDATED = "role.updated", UPDATED;
}

crate::declare_events! { INVITATION_EVENTS:
    INVITATION_CREATED = "invitation.created", CREATED;
    INVITATION_REVOKED = "invitation.revoked", REVOKED;
}

crate::declare_events! { TOKEN_EVENTS:
    TOKEN_CREATED = "token.created", CREATED;
    TOKEN_REVOKED = "token.revoked", REVOKED;
}

crate::declare_events! { PROVIDER_EVENTS:
    PROVIDER_CREATED = "oidc_provider.created", CREATED;
    PROVIDER_UPDATED = "oidc_provider.updated", UPDATED;
}

const NAME: Column = Column {
    key: "name",
    names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
};
const CULTURE: Column = Column {
    key: "culture",
    names: Names::new("Langue", "Language", "Idioma", "Sprache", "Lingua"),
};
const CULTURES: Column = Column {
    key: "cultures",
    names: Names::new("Langues", "Languages", "Idiomas", "Sprachen", "Lingue"),
};
const SLUG: Column = Column {
    key: "slug",
    names: Names::new("Adresse", "Address", "Dirección", "Adresse", "Indirizzo"),
};
const ACTIVE: Column = Column {
    key: "active",
    names: Names::new("Actif", "Active", "Activo", "Aktiv", "Attivo"),
};
const ROLE: Column = Column {
    key: "role_id",
    names: Names::new("Rôle", "Role", "Rol", "Rolle", "Ruolo"),
};
const PERMISSIONS: Column = Column {
    key: "permissions",
    names: Names::new("Droits", "Permissions", "Permisos", "Rechte", "Permessi"),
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

pub(crate) static OBJECTS: [ObjectType; 6] = [
    ObjectType {
        name: "user",
        names: Names::new("Membre", "Member", "Miembro", "Mitglied", "Membro"),
        table: "kernel.memberships",
        id: "user_id",
        fields: &[ROLE, ACTIVE, CULTURE, IDENTITIES],
        archivable: false,
        parts: &[Part {
            field: "identities",
            table: "kernel.user_identities",
            owner: "user_id",
            columns: &["provider_id"],
        }],
        properties: None,
        events: USER_EVENTS,
    },
    ObjectType {
        name: "tenant",
        names: Names::new("Entreprise", "Company", "Empresa", "Unternehmen", "Azienda"),
        table: "kernel.tenants",
        id: "id",
        fields: &[NAME, SLUG, CULTURE, CULTURES],
        archivable: false,
        parts: &[],
        properties: None,
        events: TENANT_EVENTS,
    },
    ObjectType {
        name: "role",
        names: Names::new("Rôle", "Role", "Rol", "Rolle", "Ruolo"),
        table: "kernel.roles",
        id: "id",
        fields: &[NAME, PERMISSIONS],
        archivable: false,
        parts: &[],
        properties: None,
        events: ROLE_EVENTS,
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
        table: "kernel.invitations",
        id: "id",
        fields: &[EMAIL, ROLE, REVOKED_AT],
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
        table: "kernel.api_tokens",
        id: "id",
        fields: &[LABEL, REVOKED_AT],
        archivable: false,
        parts: &[],
        properties: None,
        events: TOKEN_EVENTS,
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
        table: "kernel.oidc_providers",
        id: "id",
        fields: &[NAME, ISSUER, CLIENT_ID, ACTIVE],
        archivable: false,
        parts: &[],
        properties: None,
        events: PROVIDER_EVENTS,
    },
];

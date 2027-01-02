//! What the events of this module are about.

use crm_kernel::IN_CHARGE;
use crm_kernel::culture::Names;
use crm_kernel::events::names::{ARCHIVED, CREATED, MERGED, RESTORED, UPDATED};
use crm_kernel::events::{ObjectType, Part};

use crate::reach::{EMAILS, PHONES};
use crate::{CONTACT, EMAIL_TABLE, LINKS, PHONE_TABLE, TABLE};

crm_kernel::declare_events! { CONTACT_EVENTS:
    CONTACT_CREATED = "contact.created", CREATED, about "account";
    CONTACT_UPDATED = "contact.updated", UPDATED;
    CONTACT_ARCHIVED = "contact.archived", ARCHIVED;
    CONTACT_RESTORED = "contact.restored", RESTORED;
    CONTACT_MERGED = "contact.merged", MERGED;
    CONTACT_ANONYMISED = "contact.anonymised", Names::new("Anonymisation", "Anonymised", "Anonimización", "Anonymisierung", "Anonimizzazione");
    CONTACT_KEPT = "contact.kept", Names::new("Conservation prolongée", "Kept for longer", "Conservación prolongada", "Länger aufbewahrt", "Conservazione prolungata");
    ACCOUNT_ADDED = "contact.account_added", Names::new("Ajout d'un compte", "Account added", "Cuenta añadida", "Firma hinzugefügt", "Azienda aggiunta"), about "account";
    ACCOUNT_UPDATED = "contact.account_updated", Names::new("Modification du lien avec un compte", "Link to an account changed", "Vínculo con una cuenta modificado", "Verknüpfung mit einer Firma geändert", "Legame con un'azienda modificato"), about "account";
    ACCOUNT_REMOVED = "contact.account_removed", Names::new("Retrait d'un compte", "Account removed", "Cuenta retirada", "Firma entfernt", "Azienda rimossa"), about "account";
    EMAIL_ADDED = "contact.email_added", Names::new("Ajout d'un e-mail", "Email added", "Correo electrónico añadido", "E-Mail hinzugefügt", "E-mail aggiunta");
    EMAIL_UPDATED = "contact.email_updated", Names::new("Modification d'un e-mail", "Email changed", "Correo electrónico modificado", "E-Mail geändert", "E-mail modificata");
    EMAIL_REMOVED = "contact.email_removed", Names::new("Retrait d'un e-mail", "Email removed", "Correo electrónico retirado", "E-Mail entfernt", "E-mail rimossa");
    PHONE_ADDED = "contact.phone_added", Names::new("Ajout d'un téléphone", "Phone added", "Teléfono añadido", "Telefonnummer hinzugefügt", "Telefono aggiunto");
    PHONE_UPDATED = "contact.phone_updated", Names::new("Modification d'un téléphone", "Phone changed", "Teléfono modificado", "Telefonnummer geändert", "Telefono modificato");
    PHONE_REMOVED = "contact.phone_removed", Names::new("Retrait d'un téléphone", "Phone removed", "Teléfono retirado", "Telefonnummer entfernt", "Telefono rimosso");
}

pub static OBJECTS: [ObjectType; 3] = [
    ObjectType {
        name: "contact",
        names: CONTACT,
        table: "contacts.contacts",
        list: None,
        id: "id",
        title: &["first_name", "last_name"],
        links: &[(IN_CHARGE.key, "user")],
        fields: TABLE.columns,
        archivable: true,
        parts: &[
            Part {
                field: "emails",
                names: Names::new(
                    "Adresse e-mail",
                    "E-mail address",
                    "Dirección de correo",
                    "E-Mail-Adresse",
                    "Indirizzo e-mail",
                ),
                table: EMAIL_TABLE.name,
                owner: "contact_id",
                columns: EMAIL_TABLE.columns,
                links: &[("kind", "email_type")],
                properties: Some(EMAIL_TABLE.properties()),
            },
            Part {
                field: "phones",
                names: Names::new(
                    "Téléphone",
                    "Phone number",
                    "Teléfono",
                    "Telefonnummer",
                    "Telefono",
                ),
                table: PHONE_TABLE.name,
                owner: "contact_id",
                columns: PHONE_TABLE.columns,
                links: &[("kind", "phone_type")],
                properties: Some(PHONE_TABLE.properties()),
            },
            Part {
                field: "accounts",
                names: Names::new(
                    "Lien avec un compte",
                    "Link to an account",
                    "Vínculo con una cuenta",
                    "Verknüpfung mit einer Firma",
                    "Legame con un'azienda",
                ),
                table: LINKS.name,
                owner: "contact_id",
                columns: LINKS.columns,
                links: &[("account_id", "account")],
                properties: Some(LINKS.properties()),
            },
        ],
        properties: Some(TABLE.properties()),
        events: CONTACT_EVENTS,
    },
    EMAILS.types.object(
        "email_type",
        Names::new(
            "Type d'e-mail",
            "Email type",
            "Tipo de correo electrónico",
            "E-Mail-Typ",
            "Tipo di e-mail",
        ),
    ),
    PHONES.types.object(
        "phone_type",
        Names::new(
            "Type de téléphone",
            "Phone type",
            "Tipo de teléfono",
            "Telefontyp",
            "Tipo di telefono",
        ),
    ),
];

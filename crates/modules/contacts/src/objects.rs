//! What the events of this module are about.

use crm_kernel::IN_CHARGE;
use crm_kernel::culture::Names;
use crm_kernel::events::names::{ARCHIVED, CREATED, RESTORED, UPDATED};
use crm_kernel::events::{Column, ObjectType, Part};

use crate::TABLE;
use crate::reach::{EMAILS, PHONES};

crm_kernel::declare_events! { CONTACT_EVENTS:
    CONTACT_CREATED = "contact.created", CREATED, about "account";
    CONTACT_UPDATED = "contact.updated", UPDATED;
    CONTACT_ARCHIVED = "contact.archived", ARCHIVED;
    CONTACT_RESTORED = "contact.restored", RESTORED;
    ACCOUNT_ADDED = "contact.account_added", Names::new("Ajout d'un compte", "Account added", "Cuenta añadida", "Firma hinzugefügt", "Azienda aggiunta"), about "account";
    ACCOUNT_UPDATED = "contact.account_updated", Names::new("Changement de fonction dans un compte", "Job title changed in an account", "Cargo modificado en una cuenta", "Funktion in einer Firma geändert", "Ruolo modificato in un'azienda"), about "account";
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
        names: Names::new("Contact", "Contact", "Contacto", "Kontakt", "Contatto"),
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
                table: "contacts.emails",
                owner: "contact_id",
                columns: &[
                    Column {
                        key: "kind",
                        names: Names::new("Type", "Type", "Tipo", "Art", "Tipo"),
                    },
                    Column {
                        key: "value",
                        names: Names::new(
                            "Adresse",
                            "Address",
                            "Dirección",
                            "Adresse",
                            "Indirizzo",
                        ),
                    },
                ],
                links: &[("kind", "email_type")],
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
                table: "contacts.phones",
                owner: "contact_id",
                columns: &[
                    Column {
                        key: "kind",
                        names: Names::new("Type", "Type", "Tipo", "Art", "Tipo"),
                    },
                    Column {
                        key: "value",
                        names: Names::new("Numéro", "Number", "Número", "Nummer", "Numero"),
                    },
                ],
                links: &[("kind", "phone_type")],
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
                table: "contacts.links",
                owner: "contact_id",
                columns: &[
                    Column {
                        key: "account_id",
                        names: Names::new("Compte", "Account", "Cuenta", "Firma", "Azienda"),
                    },
                    Column {
                        key: "job_title",
                        names: Names::new("Fonction", "Job title", "Cargo", "Funktion", "Ruolo"),
                    },
                ],
                links: &[("account_id", "account")],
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

//! How the objects of this module are shown to those who add fields to them.

use crm_accounts::BASE;
use crm_kernel::IN_CHARGE;
use crm_kernel::culture::Names;
use crm_kernel::records::{Relation, Way};
use crm_kernel::screens::{Screen, Supplied};
use crm_kernel::structure::{ObjectTable, PartLook, PartTable, Shown, Structure, Values};
use crm_kernel::views::Shows;

use crate::{EMAIL_TABLE, LINKS, PHONE_TABLE, READ, TABLE};

/// E-mails and phones are alike.
const REACH: &[Shown] = &[
    Shown::link("kind").required(),
    Shown::text("value").required().personal(),
];

/// The values of a list of types.
const TYPE: &[Shown] = &[Shown::text("labels").required()];

/// The two directions of the same table.
pub const RELATIONS: &[Relation] = &[
    Relation {
        key: "contacts",
        from: "account",
        to: "contact",
        names: TABLE.names,
        many: true,
        way: Way::Table {
            name: "contacts.links",
            from: "account_id",
            to: "contact_id",
        },
    },
    Relation {
        key: "accounts",
        from: "contact",
        to: "account",
        names: crm_accounts::TABLE.names,
        many: true,
        way: Way::Table {
            name: "contacts.links",
            from: "contact_id",
            to: "account_id",
        },
    },
];

/// The page of a contact.
pub const SCREENS: &[Screen] = &[Screen {
    key: "contact",
    names: Names::new(
        "Fiche d'un contact",
        "Page of a contact",
        "Ficha de un contacto",
        "Seite eines Kontakts",
        "Scheda di un contatto",
    ),
    object: Some("contact"),
}];

/// On the page of a contact.
const fn own(key: &'static str, names: Names) -> Supplied {
    Supplied {
        key,
        names,
        screen: "contact",
        read: None,
        aside: false,
        past: true,
        shows: Shows::Part,
        fields: None,
    }
}

pub const SUPPLIED: &[Supplied] = &[
    // On the page of an account.
    Supplied {
        key: "contacts.contacts",
        names: TABLE.names,
        screen: "account",
        read: Some(READ),
        aside: false,
        // Only known as they are now.
        past: false,
        shows: Shows::Part,
        fields: None,
    },
    own(
        "contacts.reaches",
        Names::new(
            "Coordonnées",
            "Contact details",
            "Datos de contacto",
            "Kontaktdaten",
            "Recapiti",
        ),
    ),
    Supplied {
        read: Some(crm_accounts::READ),
        ..own("contacts.accounts", crm_accounts::TABLE.names)
    },
    Supplied {
        shows: Shows::Properties,
        fields: Some(TABLE.target),
        ..own(
            "contacts.properties",
            Names::new(
                "Champs ajoutés",
                "Added fields",
                "Campos añadidos",
                "Hinzugefügte Felder",
                "Campi aggiunti",
            ),
        )
    },
    Supplied {
        shows: Shows::Owner,
        ..own("contacts.owner", IN_CHARGE.names)
    },
    Supplied {
        aside: true,
        shows: Shows::History,
        ..own(
            "contacts.history",
            Names::new(
                "Historique",
                "History",
                "Historial",
                "Verlauf",
                "Cronologia",
            ),
        )
    },
];

pub const STRUCTURE: Structure = Structure {
    block: BASE,
    tables: &[
        ObjectTable {
            object: "contact",
            names: TABLE.names,
            adds: Some(Names::new(
                "Nouveau contact",
                "New contact",
                "Nuevo contacto",
                "Neuer Kontakt",
                "Nuovo contatto",
            )),
            read: READ,
            fields: &[
                Shown::text("first_name").asked().personal(),
                Shown::text("last_name").required().asked().personal(),
                Shown::link("assigned_user_id").asked(),
            ],
            values: None,
            parts: &[
                PartTable {
                    field: "emails",
                    fields: REACH,
                    look: PartLook::Table(EMAIL_TABLE.names),
                },
                PartTable {
                    field: "phones",
                    fields: REACH,
                    look: PartLook::Table(PHONE_TABLE.names),
                },
                PartTable {
                    field: "accounts",
                    fields: &[Shown::text("job_title")],
                    look: PartLook::Relation {
                        to: "account_id",
                        names: LINKS.names,
                    },
                },
            ],
        },
        ObjectTable {
            object: "email_type",
            names: Names::new(
                "Types d'e-mail",
                "Email types",
                "Tipos de correo electrónico",
                "E-Mail-Typen",
                "Tipi di e-mail",
            ),
            adds: None,
            read: READ,
            fields: TYPE,
            values: Some(Values {
                path: "/contacts/email-types",
                tree: false,
            }),
            parts: &[],
        },
        ObjectTable {
            object: "phone_type",
            names: Names::new(
                "Types de téléphone",
                "Phone types",
                "Tipos de teléfono",
                "Telefontypen",
                "Tipi di telefono",
            ),
            adds: None,
            read: READ,
            fields: TYPE,
            values: Some(Values {
                path: "/contacts/phone-types",
                tree: false,
            }),
            parts: &[],
        },
    ],
};

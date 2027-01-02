//! How the objects of this module are shown to those who add fields to them.

use crm_kernel::IN_CHARGE;
use crm_kernel::culture::Names;
use crm_kernel::records::{Relation, Way};
use crm_kernel::screens::{Screen, Supplied};
use crm_kernel::structure::{
    Block, Choice, FieldKind, ObjectTable, PartLook, PartTable, Shown, Structure, Values,
};
use crm_kernel::views::Shows;

use crate::{ADDRESSES, READ, TABLE};

/// What every tenant starts with. For people, the contacts are a part of it.
pub const BASE: Block = Block {
    key: "base",
    names: Names::new(
        "Module de base",
        "Base module",
        "Módulo básico",
        "Basismodul",
        "Modulo di base",
    ),
};

/// Those of [`crate::Status`].
const STATUSES: &[Choice] = &[
    Choice {
        key: "prospect",
        names: Names::new(
            "Prospect",
            "Prospect",
            "Cliente potencial",
            "Interessent",
            "Potenziale cliente",
        ),
    },
    Choice {
        key: "customer",
        names: Names::new("Client", "Customer", "Cliente", "Kunde", "Cliente"),
    },
    Choice {
        key: "inactive",
        names: Names::new("Inactif", "Inactive", "Inactivo", "Inaktiv", "Inattivo"),
    },
];

pub const RELATIONS: &[Relation] = &[
    Relation {
        key: "parent",
        from: "account",
        to: "account",
        names: Names::new(
            "Compte parent",
            "Parent account",
            "Cuenta principal",
            "Übergeordnete Firma",
            "Azienda madre",
        ),
        many: false,
        way: Way::Column("parent_id"),
    },
    Relation {
        key: "children",
        from: "account",
        to: "account",
        names: Names::new(
            "Comptes rattachés",
            "Child accounts",
            "Cuentas dependientes",
            "Untergeordnete Firmen",
            "Aziende collegate",
        ),
        many: true,
        way: Way::Back("parent_id"),
    },
];

/// The page of an account.
pub const SCREENS: &[Screen] = &[Screen {
    key: "account",
    names: Names::new(
        "Fiche d'un compte",
        "Page of an account",
        "Ficha de una cuenta",
        "Seite einer Firma",
        "Scheda di un'azienda",
    ),
    object: Some("account"),
}];

pub const SUPPLIED: &[Supplied] = &[
    Supplied {
        key: "accounts.properties",
        names: Names::new(
            "Champs ajoutés",
            "Added fields",
            "Campos añadidos",
            "Hinzugefügte Felder",
            "Campi aggiunti",
        ),
        screen: "account",
        read: None,
        aside: false,
        past: true,
        shows: Shows::Properties,
        fields: Some(TABLE.target),
    },
    Supplied {
        key: "accounts.addresses",
        names: ADDRESSES.names,
        screen: "account",
        read: None,
        aside: false,
        past: true,
        shows: Shows::Part,
        fields: None,
    },
    Supplied {
        key: "accounts.owner",
        names: IN_CHARGE.names,
        screen: "account",
        read: None,
        aside: false,
        past: true,
        shows: Shows::Owner,
        fields: None,
    },
    Supplied {
        key: "accounts.history",
        names: Names::new(
            "Historique",
            "History",
            "Historial",
            "Verlauf",
            "Cronologia",
        ),
        screen: "account",
        read: None,
        aside: true,
        past: true,
        shows: Shows::History,
        fields: None,
    },
];

pub const STRUCTURE: Structure = Structure {
    block: BASE,
    tables: &[
        ObjectTable {
            object: "account",
            names: TABLE.names,
            adds: Some(Names::new(
                "Nouveau compte",
                "New account",
                "Nueva cuenta",
                "Neue Firma",
                "Nuova azienda",
            )),
            read: READ,
            fields: &[
                Shown::text("name").required().asked(),
                Shown::choice("status", STATUSES)
                    .required()
                    .asked()
                    .usually("prospect"),
                Shown::link("assigned_user_id").asked(),
                Shown::link("industry"),
                Shown::new("website", FieldKind::Url),
                Shown::new("country", FieldKind::Country).asked(),
                Shown::text("registration_number"),
                Shown::text("vat_number"),
                Shown::link("parent_id"),
            ],
            values: None,
            parts: &[PartTable {
                field: "addresses",
                fields: &[
                    Shown::link("kind").required(),
                    Shown::text("line1").required(),
                    Shown::text("line2"),
                    Shown::text("postal_code"),
                    Shown::text("city").required(),
                    Shown::new("country", FieldKind::Country).required(),
                    Shown::new("is_primary", FieldKind::Boolean).required(),
                    Shown::new("is_verified", FieldKind::Boolean)
                        .required()
                        .found(),
                    Shown::new("latitude", FieldKind::Number).found(),
                    Shown::new("longitude", FieldKind::Number).found(),
                ],
                look: PartLook::Table(ADDRESSES.names),
            }],
        },
        ObjectTable {
            object: "address_type",
            names: Names::new(
                "Types d'adresse",
                "Address types",
                "Tipos de dirección",
                "Adresstypen",
                "Tipi di indirizzo",
            ),
            adds: None,
            read: READ,
            fields: &[Shown::text("labels").required()],
            values: Some(Values {
                path: "/accounts/address-types",
                tree: false,
            }),
            parts: &[],
        },
        ObjectTable {
            object: "legal_form",
            names: Names::new(
                "Formes juridiques",
                "Legal forms",
                "Formas jurídicas",
                "Rechtsformen",
                "Forme giuridiche",
            ),
            adds: None,
            read: READ,
            fields: &[Shown::text("labels").required()],
            values: Some(Values {
                path: "/accounts/legal-forms",
                tree: false,
            }),
            parts: &[],
        },
        ObjectTable {
            object: "industry",
            names: Names::new(
                "Secteurs d'activité",
                "Industries",
                "Sectores de actividad",
                "Branchen",
                "Settori di attività",
            ),
            adds: None,
            read: READ,
            fields: &[Shown::text("labels").required(), Shown::link("parent_id")],
            values: Some(Values {
                path: "/accounts/industries",
                tree: true,
            }),
            parts: &[],
        },
    ],
};

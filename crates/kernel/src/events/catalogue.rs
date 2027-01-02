//! What can happen: the types of object of each module, and their events.

use std::collections::HashMap;
use std::pin::Pin;

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::culture::Names;
use crate::structure::Block;
use crate::{Result, TenantTx, own};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Something that happens to a type of object, e.g. `account.updated`. Only
/// [`declare_events!`](crate::declare_events) makes one, so that none is
/// recorded without being in the catalogue.
#[derive(Clone, Copy, Debug)]
pub struct EventType {
    pub(crate) name: &'static str,
    pub(crate) names: Names,
    pub(crate) related: &'static [&'static str],
    pub(crate) version: i32,
}

impl EventType {
    #[doc(hidden)]
    pub const fn declared(
        name: &'static str,
        names: Names,
        related: &'static [&'static str],
    ) -> Self {
        Self {
            name,
            names,
            related,
            version: 1,
        }
    }

    /// To raise when the data given with the event changes of form: a field
    /// removed, or whose meaning is not the same. Not for a new one.
    pub const fn version(mut self, version: i32) -> Self {
        self.version = version;
        self
    }

    pub const fn name(&self) -> &'static str {
        self.name
    }

    pub const fn names(&self) -> Names {
        self.names
    }

    /// Types of the other objects given with it.
    pub const fn related(&self) -> &'static [&'static str] {
        self.related
    }
}

/// Declares the events of a type of object: a constant for each, and the list
/// of all for its [`ObjectType`]. After `about`, the types of the other objects given with
/// the event.
///
/// ```
/// use crm_kernel::events::names;
///
/// crm_kernel::declare_events! { INVOICE_EVENTS:
///     INVOICE_CREATED = "invoice.created", names::CREATED, about "account";
///     INVOICE_PAID = "invoice.paid", names::UPDATED;
/// }
/// assert_eq!(INVOICE_EVENTS.len(), 2);
/// ```
#[macro_export]
macro_rules! declare_events {
    ($all:ident: $($constant:ident = $name:literal, $names:expr $(, about $($related:literal),+)?;)*) => {
        $(
            pub(crate) const $constant: $crate::events::EventType =
                $crate::events::EventType::declared($name, $names, &[$($($related),+)?]);
        )*
        pub(crate) const $all: &[$crate::events::EventType] = &[$($constant),*];
    };
}

/// Names shared by the events of many types of object. They follow the name of
/// the object: "Account: creation".
pub mod names {
    use crate::culture::Names;

    pub const CREATED: Names = Names {
        fr: "Création",
        en: "Creation",
        es: "Creación",
        de: "Erstellung",
        it: "Creazione",
    };
    pub const UPDATED: Names = Names {
        fr: "Modification",
        en: "Change",
        es: "Modificación",
        de: "Änderung",
        it: "Modifica",
    };
    pub const RENAMED: Names = Names {
        fr: "Changement de nom",
        en: "Change of name",
        es: "Cambio de nombre",
        de: "Umbenennung",
        it: "Cambio di nome",
    };
    pub const ARCHIVED: Names = Names {
        fr: "Archivage",
        en: "Archiving",
        es: "Archivado",
        de: "Archivierung",
        it: "Archiviazione",
    };
    pub const RESTORED: Names = Names {
        fr: "Restauration",
        en: "Restoration",
        es: "Restauración",
        de: "Wiederherstellung",
        it: "Ripristino",
    };
    /// Of a record with another one: both tell it.
    pub const MERGED: Names = Names {
        fr: "Fusion",
        en: "Merge",
        es: "Fusión",
        de: "Zusammenführung",
        it: "Unione",
    };
    /// Of what is no longer offered, and stays where it is chosen.
    pub const WITHDRAWN: Names = Names {
        fr: "Retrait",
        en: "Withdrawal",
        es: "Retirada",
        de: "Zurückziehung",
        it: "Ritiro",
    };
    pub const PUT_BACK: Names = Names {
        fr: "Remise en place",
        en: "Putting back",
        es: "Reposición",
        de: "Wiederaufnahme",
        it: "Reinserimento",
    };
    pub const DELETED: Names = Names {
        fr: "Suppression",
        en: "Deletion",
        es: "Eliminación",
        de: "Löschung",
        it: "Eliminazione",
    };
    pub const REORDERED: Names = Names {
        fr: "Changement d'ordre",
        en: "Change of order",
        es: "Cambio de orden",
        de: "Neue Reihenfolge",
        it: "Cambio di ordine",
    };
}

/// Something that every object of a type has.
#[derive(Clone, Copy, Debug, Serialize, TS)]
#[ts(export, rename = "TableColumn")]
pub struct Column {
    pub key: &'static str,
    /// As shown to people.
    pub names: Names,
}

const ARCHIVED_AT: Column = Column {
    key: "archived_at",
    names: Names {
        fr: "Archivé le",
        en: "Archived on",
        es: "Archivado el",
        de: "Archiviert am",
        it: "Archiviato il",
    },
};

pub type Links = &'static [(&'static str, &'static str)];

/// Type of the object that a column leads to.
pub(crate) fn link_of(links: Links, column: &str) -> Option<&'static str> {
    let link = links.iter().find(|(key, _)| *key == column);
    link.map(|(_, object)| *object)
}

/// The lists that a type of value is in. The column `list` of each one has the
/// key of its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKey {
    /// A list of a module, whose name starts the key: `accounts.industries`.
    Of(&'static str),
    /// All those that the tenant made: there is no dot in their keys.
    Own,
}

impl ListKey {
    pub fn is(self, key: &str) -> bool {
        match self {
            Self::Of(list) => list == key,
            Self::Own => !key.contains('.'),
        }
    }
}

/// A type of object that events are about, owned by one module.
#[derive(Clone, Copy, Debug)]
pub struct ObjectType {
    /// Start of the name of its events, e.g. `account`.
    pub name: &'static str,
    /// One of them, as shown to people.
    pub names: Names,
    /// Full name of its table, which is tracked.
    pub table: &'static str,
    /// Which ones, when they are values in a table that holds several lists.
    pub list: Option<ListKey>,
    /// Column of the table that holds the id given to [`super::record`].
    pub id: &'static str,
    /// Columns that make its name, for those who read the journal. Texts are put
    /// together. A name in several languages, or a link, is alone.
    pub title: &'static [&'static str],
    /// Columns that hold the id or the key of an object, and its type.
    pub links: Links,
    /// What its events tell about it: columns of the table, and [`Part`]s.
    /// Anything else, a secret for instance, is never given.
    pub fields: &'static [Column],
    /// Its events tell its `archived_at` too.
    pub archivable: bool,
    pub parts: &'static [Part],
    pub properties: Option<Properties>,
    pub events: &'static [EventType],
}

/// Rows of another table of the same module that belong to an object.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    /// Where its events tell them, e.g. `addresses`.
    pub field: &'static str,
    /// One of them, as shown to people.
    pub names: Names,
    /// Full name of the table, which is tracked.
    pub table: &'static str,
    /// Its column pointing to the object, given to `kernel.track_table`.
    pub owner: &'static str,
    /// What is told of each row, besides its `id`.
    pub columns: &'static [Column],
    /// See [`ObjectType::links`].
    pub links: Links,
    /// Those of each row.
    pub properties: Option<Properties>,
}

/// Custom properties of an object or of a [`Part`], told under `extended`. Each
/// is a column of its table.
#[derive(Clone, Copy, Debug)]
pub struct Properties {
    /// Name of the table for the module that manages them, e.g. `accounts`.
    pub target: &'static str,
    /// Keys of the properties of this target at a past time, by column.
    pub columns: PropertyColumns,
}

pub type PropertyColumns = for<'a> fn(
    &'a mut TenantTx,
    &'static str,
    DateTime<Utc>,
) -> BoxFuture<'a, Result<HashMap<String, String>>>;

impl ObjectType {
    /// Whether it is in the system database. Nothing can react to its events.
    pub(crate) fn is_common(&self) -> bool {
        self.table.starts_with("system.")
    }

    /// Whether a row of its table is one of these objects.
    pub(crate) fn has(&self, row: &Value) -> bool {
        self.list
            .is_none_or(|list| row["list"].as_str().is_some_and(|key| list.is(key)))
    }

    pub(crate) fn all_fields(&self) -> impl Iterator<Item = &Column> {
        self.fields
            .iter()
            .chain(self.archivable.then_some(&ARCHIVED_AT))
    }
}

/// Every type of object of the installed modules, and these modules as people
/// know them.
#[derive(Clone, Debug, Default)]
pub struct Catalogue {
    objects: Vec<&'static ObjectType>,
    blocks: Vec<Block>,
}

impl Catalogue {
    pub(crate) fn new(objects: Vec<&'static ObjectType>, blocks: Vec<Block>) -> Self {
        Self { objects, blocks }
    }

    /// With the types of record of a tenant, and what it linked to any of them.
    pub(crate) async fn of(&self, tx: &mut TenantTx) -> Result<Self> {
        let mut all = self.clone();
        let own = own::all(tx).await?.into_iter();
        all.objects.extend(own.map(|own| &own.object));
        let parts = own::parts(tx).await?;
        if !parts.is_empty() {
            for object in &mut all.objects {
                *object = own::object_with(object, &parts);
            }
        }
        Ok(all)
    }

    /// The same, with those that the tenant no longer has: what happened to them
    /// stays in the journal.
    pub(crate) async fn with_former(&self, tx: &mut TenantTx) -> Result<Self> {
        let mut all = self.of(tx).await?;
        for former in own::former(tx).await? {
            if all.object(former.name).is_none() {
                all.objects.push(former);
            }
        }
        Ok(all)
    }

    pub(crate) fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    pub(crate) fn objects(&self) -> impl Iterator<Item = &'static ObjectType> {
        self.objects.iter().copied()
    }

    /// Those whose events something can react to.
    fn choices(&self) -> impl Iterator<Item = &'static ObjectType> {
        self.objects().filter(|object| !object.is_common())
    }

    /// Names of all the events that something can react to.
    pub fn event_names(&self) -> Vec<&'static str> {
        self.choices()
            .flat_map(|object| object.events.iter().map(|event| event.name))
            .collect()
    }

    pub(crate) fn object(&self, name: &str) -> Option<&'static ObjectType> {
        self.objects().find(|object| object.name == name)
    }

    pub(crate) fn event(&self, name: &str) -> Option<&'static EventType> {
        let (object, _) = name.split_once('.')?;
        self.object(object)?.events.iter().find(|e| e.name == name)
    }
}

/// A type of object, as told to people. Its names are not
/// tied to the code: tenants have types of their own.
#[derive(Serialize, TS)]
#[ts(export, rename = "EventObject")]
pub(super) struct ObjectView {
    name: String,
    names: Names,
    /// Something can react to its events. Those of the others only show in the
    /// journal.
    reacts: bool,
    fields: Vec<Column>,
    /// Name of its table in the schemas, when tenants give it properties.
    extended: Option<String>,
    events: Vec<EventView>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "EventChoice")]
pub(super) struct EventView {
    name: String,
    names: Names,
    /// Types of the other objects given with it.
    related: Vec<String>,
}

impl From<&'static ObjectType> for ObjectView {
    fn from(object: &'static ObjectType) -> Self {
        let events = object.events.iter().map(|event| EventView {
            name: event.name.to_owned(),
            names: event.names,
            related: event.related.iter().map(|&name| name.to_owned()).collect(),
        });
        Self {
            name: object.name.to_owned(),
            names: object.names,
            reacts: !object.is_common(),
            fields: object.all_fields().copied().collect(),
            extended: object.properties.as_ref().map(|p| p.target.to_owned()),
            events: events.collect(),
        }
    }
}

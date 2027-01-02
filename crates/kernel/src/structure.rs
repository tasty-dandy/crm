//! How the data is arranged, for the screen where each tenant makes its objects
//! its own: tables, fields, and what links them.
//!
//! Modules only tell what [`ObjectType`] does not: names, columns and links
//! come from there.

use std::sync::Arc;

use serde::Serialize;
use ts_rs::TS;

use crate::culture::{Labels, Names};
use crate::events::{Catalogue, Column, Links, ListKey, ObjectType, Part, link_of};
use crate::records::RecordType;
use crate::{OWN_PREFIX, OwnObject, OwnPart, Permission, RegistryError};

/// A module as people know it. Several modules of the program can make one.
#[derive(Clone, Copy, Debug, Serialize, TS)]
#[ts(export, rename = "BlockNames")]
pub struct Block {
    pub key: &'static str,
    pub names: Names,
}

/// Type of object of the modules that tenants make. A link to one has its key, or
/// that of a [`Block`].
pub const MODULE: &str = "module";

/// The tables of a module, in the order shown.
pub struct Structure {
    pub block: Block,
    pub tables: &'static [ObjectTable],
}

/// Where the values of an object live: its table, and its parts. A table of
/// records shown here follows the standard « Objet »; its parts follow the
/// standard « Table liée ».
#[derive(Clone, Copy, Debug)]
pub struct ObjectTable {
    /// Name of its [`ObjectType`].
    pub object: &'static str,
    /// Several of them, as shown to people.
    pub names: Names,
    /// The button that adds one: « Nouveau compte ». Any record has a usual one.
    pub adds: Option<Names>,
    /// Needed to see them.
    pub read: Permission,
    pub fields: &'static [Shown],
    /// For a list of values.
    pub values: Option<Values>,
    pub parts: &'static [PartTable],
}

/// Where to read and change the values of a list.
#[derive(Clone, Copy, Debug, Serialize, TS)]
#[ts(export, rename = "ValuesPlace")]
pub struct Values {
    /// Under `/api`.
    pub path: &'static str,
    /// Each value can be a part of another.
    pub tree: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct PartTable {
    /// Of the [`Part`](crate::events::Part).
    pub field: &'static str,
    pub fields: &'static [Shown],
    pub look: PartLook,
}

#[derive(Clone, Copy, Debug)]
pub enum PartLook {
    /// A table of its own, with the name of several of its rows.
    Table(Names),
    /// The same with one row at most for each record: what only some of them have.
    Specialization(Names),
    /// The same for the rows of another part of the object: what only some of them have.
    /// `host` is the full name of their table, and `column` the one that leads to them.
    RowSpecialization {
        host: &'static str,
        column: &'static str,
        names: Names,
    },
    /// A link: the column `to` leads to another object, and there can be any
    /// number on each side.
    Relation { to: &'static str, names: Names },
}

impl PartLook {
    pub const fn names(self) -> Names {
        match self {
            Self::Table(names)
            | Self::Specialization(names)
            | Self::RowSpecialization { names, .. }
            | Self::Relation { names, .. } => names,
        }
    }

    /// The table whose rows have it, when it is not for the records.
    pub const fn host(self) -> Option<&'static str> {
        match self {
            Self::RowSpecialization { host, .. } => Some(host),
            _ => None,
        }
    }
}

/// A column of a table, and what it holds.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub key: &'static str,
    pub kind: FieldKind,
    required: bool,
    /// Whether someone who adds a record is asked for it. The others are filled in later,
    /// on its page.
    asked: bool,
    /// What it has then, until the person says something else.
    usual: Option<&'static str>,
    /// It tells who someone is. Tenants can say it of others, and never take this away.
    personal: bool,
    /// It comes with what a service found: no preset gives it, and nobody is asked for it.
    found: bool,
    /// For a [`FieldKind::Choice`]: what the column can have.
    pub choices: &'static [Choice],
}

/// A value among those of the program.
#[derive(Clone, Copy, Debug)]
pub struct Choice {
    pub key: &'static str,
    pub names: Names,
}

/// What a value is among: those of the program, or some that the settings of the tenant make,
/// such as the steps of a workflow.
#[derive(Clone, Debug)]
pub enum Choices {
    Program(&'static [Choice]),
    Tenant(Arc<[(String, Labels)]>),
}

impl Choices {
    pub const NONE: Self = Self::Program(&[]);

    /// The key and the name of each one, in order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, Labels)> {
        let (program, tenant) = match self {
            Self::Program(choices) => (*choices, &[][..]),
            Self::Tenant(choices) => (&[][..], &**choices),
        };
        let program = program.iter().map(|one| (one.key, one.names.into()));
        program.chain(
            tenant
                .iter()
                .map(|(key, labels)| (key.as_str(), labels.clone())),
        )
    }

    /// What the one with this key is called.
    pub fn name(&self, key: &str) -> Option<Labels> {
        self.iter()
            .find(|(one, _)| *one == key)
            .map(|(_, labels)| labels)
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.iter().map(|(key, _)| key)
    }

    pub fn is_empty(&self) -> bool {
        self.keys().next().is_none()
    }
}

impl From<&'static [Choice]> for Choices {
    fn from(choices: &'static [Choice]) -> Self {
        Self::Program(choices)
    }
}

impl<const N: usize> From<&'static [Choice; N]> for Choices {
    fn from(choices: &'static [Choice; N]) -> Self {
        Self::Program(choices)
    }
}

impl Shown {
    pub const fn new(key: &'static str, kind: FieldKind) -> Self {
        Self {
            key,
            kind,
            required: false,
            asked: false,
            usual: None,
            personal: false,
            found: false,
            choices: &[],
        }
    }

    pub const fn choice(key: &'static str, choices: &'static [Choice]) -> Self {
        Self {
            choices,
            ..Self::new(key, FieldKind::Choice)
        }
    }

    pub const fn text(key: &'static str) -> Self {
        Self::new(key, FieldKind::Text)
    }

    /// One of the `links` of the type of object.
    pub const fn link(key: &'static str) -> Self {
        Self::new(key, FieldKind::Object)
    }

    pub const fn required(mut self) -> Self {
        self.required = true;
        self
    }

    pub const fn is_required(&self) -> bool {
        self.required
    }

    pub const fn asked(mut self) -> Self {
        self.asked = true;
        self
    }

    pub const fn is_asked(&self) -> bool {
        self.asked
    }

    pub const fn personal(mut self) -> Self {
        self.personal = true;
        self
    }

    pub const fn is_personal(&self) -> bool {
        self.personal
    }

    pub const fn found(mut self) -> Self {
        self.found = true;
        self
    }

    pub const fn is_found(&self) -> bool {
        self.found
    }

    pub const fn usually(mut self, value: &'static str) -> Self {
        self.usual = Some(value);
        self
    }

    pub const fn usual(&self) -> Option<&'static str> {
        self.usual
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, rename = "NativeKind")]
pub enum FieldKind {
    Text,
    Number,
    Boolean,
    Date,
    /// Among those of the program.
    Choice,
    Url,
    Country,
    /// Leads to an object.
    Object,
    /// Leads to a value of a list.
    Value,
}

#[derive(Clone, Serialize, TS)]
#[ts(export, rename = "Structure")]
pub struct View {
    pub blocks: Vec<Block>,
    pub tables: Vec<TableView>,
    pub links: Vec<LinkView>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum TableKind {
    /// The standard of what exists on its own.
    Object,
    /// The standard of what is always inside a record.
    Part,
    /// The same, shown as a link between two objects: see [`LinkKind::Relation`].
    Relation,
    /// Values, that follow no standard.
    List,
}

#[derive(Clone, Serialize, TS)]
#[ts(export, rename = "StructureTable")]
pub struct TableView {
    /// Never changes: the key of a list, or the full name of a table.
    pub key: &'static str,
    pub kind: TableKind,
    /// Key of its block.
    pub block: &'static str,
    /// Type of object that it holds, or that its rows belong to.
    pub object: &'static str,
    pub names: Names,
    /// One of its rows.
    pub one: Names,
    /// Permission needed to see its rows.
    pub read: &'static str,
    /// Its name in the schemas, when tenants add fields to it.
    pub target: Option<&'static str>,
    pub values: Option<Values>,
    pub fields: Vec<FieldView>,
}

#[derive(Clone, Serialize, TS)]
#[ts(export, rename = "NativeField")]
pub struct FieldView {
    pub key: &'static str,
    pub names: Names,
    pub kind: FieldKind,
    pub required: bool,
    /// One of what it leads to.
    pub target: Option<Names>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LinkKind {
    /// Each row has one at most of the other table.
    Column,
    /// Each row belongs to one of the other table.
    Part,
    /// The same, and there is one at most.
    Specialization,
    /// Any number on both sides. The table with the same key has what it holds.
    Relation,
}

#[derive(Clone, Serialize, TS)]
#[ts(export, rename = "StructureLink")]
pub struct LinkView {
    pub key: String,
    pub kind: LinkKind,
    /// Keys of the tables.
    pub from: &'static str,
    pub to: &'static str,
    /// Column of the first one. None for a relation.
    pub field: Option<&'static str>,
    pub required: bool,
}

fn key_of(object: &ObjectType) -> &'static str {
    match object.list {
        Some(ListKey::Of(list)) => list,
        _ => object.table,
    }
}

/// Adds up what the modules tell, each with the names of its objects.
pub(crate) fn view(
    modules: &[(Structure, &'static [ObjectType])],
    catalogue: &Catalogue,
) -> Result<View, RegistryError> {
    let mut view = View {
        blocks: Vec::new(),
        tables: Vec::new(),
        links: Vec::new(),
    };
    for (Structure { block, tables }, objects) in modules {
        if !view.blocks.iter().any(|known| known.key == block.key) {
            view.blocks.push(*block);
        }
        for table in *tables {
            let object = objects.iter().find(|object| object.name == table.object);
            let object = object.ok_or(RegistryError::UnknownShown {
                object: table.object,
                what: "",
            })?;
            view.add(block.key, table, object, catalogue)?;
        }
    }
    // Members, for instance, are not in a table shown here.
    let known: Vec<_> = view.tables.iter().map(|table| table.key).collect();
    view.links.retain(|link| known.contains(&link.to));
    Ok(view)
}

/// What the CRM supplies to every object besides what it holds. Those of the
/// program do not say it either: nobody fills them.
const DATES: [Column; 2] = [
    Column {
        key: "created_at",
        names: Names::new(
            "Date de création",
            "Creation date",
            "Fecha de creación",
            "Erstellungsdatum",
            "Data di creazione",
        ),
    },
    Column {
        key: "updated_at",
        names: Names::new(
            "Date de modification",
            "Date of last change",
            "Fecha de modificación",
            "Änderungsdatum",
            "Data di modifica",
        ),
    },
];

/// A field that the CRM supplies, as [`View`] shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Supplied {
    /// Full name of its table.
    pub table: &'static str,
    pub key: &'static str,
    /// The code says that it tells who someone is.
    pub personal: bool,
}

/// All those of a type of record and of the tables linked to it, as they are shown.
pub fn supplied(record: &RecordType) -> Vec<Supplied> {
    let of = |table, shown: &'static [Shown]| {
        let each = move |one: &Shown| Supplied {
            table,
            key: one.key,
            personal: one.personal,
        };
        shown.iter().map(each)
    };
    let plain = |table, key| Supplied {
        table,
        key,
        personal: false,
    };
    let (object, table) = (record.object, record.table);
    let mut all: Vec<_> = of(object.table, table.fields).collect();
    if object.name.starts_with(OWN_PREFIX) {
        all.extend(DATES.map(|date| plain(object.table, date.key)));
    }
    for described in table.parts {
        let mut parts = object.parts.iter();
        if let Some(part) = parts.find(|part| part.field == described.field) {
            if matches!(
                described.look,
                PartLook::Table(_)
                    | PartLook::Specialization(_)
                    | PartLook::RowSpecialization { .. }
            ) {
                all.push(plain(part.table, part.owner));
            }
            all.extend(of(part.table, described.fields));
        }
    }
    all
}

impl View {
    /// With the objects that a tenant made, which its own modules arrange, and
    /// the tables that these modules link to any object.
    pub(crate) fn with(
        &self,
        own: &[&'static OwnObject],
        parts: &[&'static OwnPart],
        catalogue: &Catalogue,
    ) -> crate::Result<Self> {
        let failed = |error: RegistryError| crate::Error::Internal(error.to_string());
        let mut view = self.clone();
        for one in own {
            view.add(one.module, &one.table, &one.object, catalogue)
                .map_err(failed)?;
            if let Some(table) = view.tables.last_mut() {
                table.fields.extend(DATES.map(|date| FieldView {
                    key: date.key,
                    names: date.names,
                    kind: FieldKind::Date,
                    required: true,
                    target: None,
                }));
            }
        }
        for one in parts {
            let mut tables = view.tables.iter();
            let object = tables.find(|t| t.kind == TableKind::Object && t.key == one.to);
            let Some(object) = object.cloned() else {
                continue;
            };
            let module = TableView {
                block: one.module,
                ..object
            };
            view.add_part(&module, &one.part, &one.table, catalogue)
                .map_err(failed)?;
        }
        let known: Vec<_> = view.tables.iter().map(|table| table.key).collect();
        view.links.retain(|link| known.contains(&link.to));
        Ok(view)
    }

    fn add(
        &mut self,
        block: &'static str,
        table: &ObjectTable,
        object: &'static ObjectType,
        catalogue: &Catalogue,
    ) -> Result<(), RegistryError> {
        let key = key_of(object);
        let shown = |what: &'static str| RegistryError::UnknownShown {
            object: object.name,
            what,
        };
        let one = TableView {
            key,
            kind: if object.list.is_some() {
                TableKind::List
            } else {
                TableKind::Object
            },
            block,
            object: object.name,
            names: table.names,
            one: object.names,
            read: table.read.name(),
            target: object.properties.as_ref().map(|p| p.target),
            values: table.values,
            fields: Vec::new(),
        };
        let fields = self.fields(key, table.fields, object.fields, object.links, catalogue);
        self.tables.push(TableView {
            fields: fields.map_err(shown)?,
            ..one.clone()
        });
        for described in table.parts {
            let part = object.parts.iter().find(|p| p.field == described.field);
            let part = part.ok_or(shown(described.field))?;
            self.add_part(&one, part, described, catalogue)?;
        }
        Ok(())
    }

    /// Adds the rows that each record of `one` has in another table.
    fn add_part(
        &mut self,
        one: &TableView,
        part: &'static Part,
        described: &PartTable,
        catalogue: &Catalogue,
    ) -> Result<(), RegistryError> {
        let shown = |what: &'static str| RegistryError::UnknownShown {
            object: one.object,
            what,
        };
        let whole = TableView {
            key: part.table,
            kind: TableKind::Part,
            one: part.names,
            target: part.properties.as_ref().map(|p| p.target),
            values: None,
            fields: Vec::new(),
            ..one.clone()
        };
        let (names, link, field, to) = match described.look {
            PartLook::Table(names) => (names, LinkKind::Part, part.owner, one.key),
            PartLook::Specialization(names) => {
                (names, LinkKind::Specialization, part.owner, one.key)
            }
            PartLook::RowSpecialization {
                host,
                column,
                names,
            } => (names, LinkKind::Specialization, column, host),
            PartLook::Relation { to: column, names } => {
                let other = link_of(part.links, column).and_then(|name| catalogue.object(name));
                let fields = self.fields(
                    one.key,
                    described.fields,
                    part.columns,
                    part.links,
                    catalogue,
                );
                self.links.push(LinkView {
                    key: part.table.to_owned(),
                    kind: LinkKind::Relation,
                    from: one.key,
                    to: key_of(other.ok_or(shown(column))?),
                    field: None,
                    required: false,
                });
                self.tables.push(TableView {
                    kind: TableKind::Relation,
                    names,
                    fields: fields.map_err(shown)?,
                    ..whole
                });
                return Ok(());
            }
        };
        self.links.push(LinkView {
            key: format!("{}.{field}", part.table),
            kind: link,
            from: part.table,
            to,
            field: Some(field),
            required: true,
        });
        // A row of the host, which comes before what only some of its rows have.
        let about = self.tables.iter().find(|table| table.key == to);
        let about = about.map_or(one.one, |table| table.one);
        let mut fields = vec![FieldView {
            key: field,
            names: about,
            kind: FieldKind::Object,
            required: true,
            target: Some(about),
        }];
        let own = self.fields(
            part.table,
            described.fields,
            part.columns,
            part.links,
            catalogue,
        );
        fields.extend(own.map_err(shown)?);
        self.tables.push(TableView {
            names,
            fields,
            ..whole
        });
        Ok(())
    }

    /// The fields shown, and their links to other tables. Fails with the key of
    /// the one that is not declared.
    fn fields(
        &mut self,
        table: &'static str,
        shown: &[Shown],
        columns: &[Column],
        links: Links,
        catalogue: &Catalogue,
    ) -> Result<Vec<FieldView>, &'static str> {
        let mut fields = Vec::with_capacity(shown.len());
        for &Shown {
            key,
            mut kind,
            required,
            ..
        } in shown
        {
            let column = columns.iter().find(|c| c.key == key).ok_or(key)?;
            let target = link_of(links, key).and_then(|name| catalogue.object(name));
            if target.is_some() != (kind == FieldKind::Object) {
                return Err(key);
            }
            if let Some(object) = target {
                if object.list.is_some() {
                    kind = FieldKind::Value;
                }
                self.links.push(LinkView {
                    key: format!("{table}.{key}"),
                    kind: LinkKind::Column,
                    from: table,
                    to: key_of(object),
                    field: Some(key),
                    required,
                });
            }
            fields.push(FieldView {
                key,
                names: column.names,
                kind,
                required,
                target: target.map(|object| object.names),
            });
        }
        Ok(fields)
    }
}

//! The types of record of all the modules, and the ways between them, for what
//! works with any of them without knowing any: guards, for instance.

use std::sync::Arc;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::assignment::Assignment;
use crate::culture::Names;
use crate::events::{ListKey, ObjectType, link_of};
use crate::structure::{ObjectTable, PartLook};
use crate::{Error, Module, Permission, RegistryError, TenantTx, merging};

/// Kind of a relation among the settings that others use: it is a part of the type
/// of record that it starts from.
pub const RELATION: &str = "relation";

/// A way from each record of a type to others.
#[derive(Debug)]
pub struct Relation {
    /// Among those of the same type of record. Never changes: settings name it.
    pub key: &'static str,
    /// Type of object that it starts from.
    pub from: &'static str,
    /// Type of object that it leads to, maybe the same.
    pub to: &'static str,
    /// What is found there: « Contacts », or « Groupe » if there is only one.
    pub names: Names,
    /// There can be several.
    pub many: bool,
    pub way: Way,
}

/// How the tables tell a relation.
#[derive(Clone, Copy, Debug)]
pub enum Way {
    /// This column of the first record holds the id of the other.
    Column(&'static str),
    /// This column of the others holds the id of the first one.
    Back(&'static str),
    /// Each row of a table of the module links two records, whose ids are in
    /// these columns.
    Table {
        name: &'static str,
        from: &'static str,
        to: &'static str,
    },
}

/// What a module tells of a type of record.
#[derive(Clone, Debug)]
pub struct RecordType {
    pub object: &'static ObjectType,
    /// Its fields, and the permission to see it.
    pub table: &'static ObjectTable,
    /// The permission to add some and change them, that of the module whose name ends
    /// in `.write`. `None` if nothing tells it.
    pub write: Option<Permission>,
    /// The same to archive them and to restore them, whose name ends in `.archive`.
    pub archive: Option<Permission>,
    /// The same to merge two of them, whose name ends in `.merge`. It never comes with the
    /// others: a merge cannot be undone.
    pub merge: Option<Permission>,
    /// The columns of its table, and of those linked to it, that hold the key of
    /// a value of a list: the table, the column and the list.
    pub lists: Vec<(&'static str, &'static str, &'static str)>,
    /// Who is in charge of each one, which can limit who sees it: see
    /// [`TenantTx::owners_seen`](crate::TenantTx::owners_seen).
    pub in_charge: Option<&'static Assignment>,
    /// Those that start from it, whichever modules tell them.
    pub relations: Vec<&'static Relation>,
}

/// Gathers the types of record, and refuses a relation that does not hold.
pub(crate) fn of(modules: &[Arc<dyn Module>]) -> Result<Arc<[RecordType]>, RegistryError> {
    let mut records: Vec<RecordType> = Vec::new();
    let list_of = |object: &str| {
        let mut objects = modules.iter().flat_map(|module| module.objects());
        match objects.find(|other| other.name == object)?.list {
            Some(ListKey::Of(list)) => Some(list),
            _ => None,
        }
    };
    for module in modules {
        let shown = module.structure().map_or(&[][..], |told| told.tables);
        let permission = |end: &str| {
            let mut permissions = module.permissions().iter().copied();
            permissions.find(|permission| permission.name().ends_with(end))
        };
        let (write, archive) = (permission(".write"), permission(".archive"));
        let merge = permission(merging::PERMISSION);
        for object in module.objects().iter().filter(|o| o.list.is_none()) {
            if let Some(table) = shown.iter().find(|table| table.object == object.name) {
                records.push(RecordType {
                    object,
                    table,
                    write,
                    archive,
                    merge,
                    lists: (object.parts.iter())
                        .map(|part| (part.table, part.links))
                        .chain([(object.table, object.links)])
                        .flat_map(|(table, links)| links.iter().map(move |link| (table, link)))
                        .filter_map(|(table, &(column, to))| Some((table, column, list_of(to)?)))
                        .collect(),
                    in_charge: (module.assignments().iter())
                        .find(|assignment| assignment.table == object.table),
                    relations: Vec::new(),
                });
            }
        }
    }
    for module in modules {
        for relation in module.relations() {
            let refused = |why| RegistryError::InvalidRelation {
                object: relation.from,
                relation: relation.key,
                why,
            };
            let place = |name| records.iter().position(|r| r.object.name == name);
            let from = place(relation.from).ok_or(refused("starts from an unknown object"))?;
            let to = place(relation.to).ok_or(refused("leads to an unknown object"))?;
            let holds = match relation.way {
                Way::Column(column) => {
                    link_of(records[from].object.links, column) == Some(relation.to)
                }
                Way::Back(column) => {
                    link_of(records[to].object.links, column) == Some(relation.from)
                }
                // A module only tells of its own tables.
                Way::Table { name, .. } => {
                    name.split_once('.').map(|(schema, _)| schema) == Some(module.name())
                }
            };
            if !holds {
                return Err(refused("goes through something that its module lacks"));
            }
            // Linked tables are reached under their own name.
            let mut parts = records[from].table.parts.iter();
            let part = parts.any(|part| {
                part.field == relation.key && !matches!(part.look, PartLook::Relation { .. })
            });
            let known = &mut records[from].relations;
            if part || known.iter().any(|other| other.key == relation.key) {
                return Err(refused("is told twice"));
            }
            known.push(relation);
        }
    }
    Ok(records.into())
}

/// Some fields of a record: its own by their keys, then its properties by theirs in
/// `extended`, as the API of its module takes them.
pub type Values = Map<String, Value>;

/// Where the properties are among the [`Values`].
pub const EXTENDED: &str = "extended";

/// Where the values of each specialization are among the [`Values`], by its key then by the
/// key of each property.
pub const SPECIALIZATIONS: &str = "specializations";

/// Adds a record of any type, the way that its module does. Gives its id. Whoever calls
/// this checked that the person may, and undoes the transaction if it fails.
pub async fn create(tx: &mut TenantTx, object: &str, values: &Values) -> crate::Result<Uuid> {
    write(tx, object, None, values).await
}

/// The same for some fields of a record: the others stay as they are.
pub async fn change(
    tx: &mut TenantTx,
    object: &str,
    id: Uuid,
    values: &Values,
) -> crate::Result<()> {
    write(tx, object, Some(id), values).await?;
    Ok(())
}

/// Archives a record of any type, or restores it. Does nothing if it is already so.
pub async fn set_archived(
    tx: &mut TenantTx,
    object: &str,
    id: Uuid,
    archived: bool,
) -> crate::Result<()> {
    let settings = tx.settings();
    for module in settings.modules() {
        if module.archive_record(tx, object, id, archived).await? {
            return Ok(());
        }
    }
    Err(Error::Internal(format!("no module archives {object}")))
}

async fn write(
    tx: &mut TenantTx,
    object: &str,
    id: Option<Uuid>,
    values: &Values,
) -> crate::Result<Uuid> {
    let settings = tx.settings();
    for module in settings.modules() {
        if let Some(id) = module.write_record(tx, object, id, values).await? {
            return Ok(id);
        }
    }
    Err(Error::Internal(format!("no module writes {object}")))
}

/// What a module saves for a new record: these fields, and nothing in the others.
pub fn input<T: DeserializeOwned>(values: &Values) -> crate::Result<T> {
    Ok(serde_json::from_value(Value::Object(values.clone()))?)
}

/// The same for one that has these fields already.
pub fn input_over<T: Serialize + DeserializeOwned>(
    current: &T,
    values: &Values,
) -> crate::Result<T> {
    let mut merged = serde_json::to_value(current)?;
    for (key, value) in values {
        match (value, merged[key].as_object_mut()) {
            (Value::Object(given), Some(there)) if key == EXTENDED => {
                there.extend(given.clone());
            }
            (Value::Object(given), Some(there)) if key == SPECIALIZATIONS => {
                for (one, values) in given {
                    match (values, there.get_mut(one).and_then(Value::as_object_mut)) {
                        (Value::Object(values), Some(there)) => there.extend(values.clone()),
                        _ => drop(there.insert(one.clone(), values.clone())),
                    }
                }
            }
            _ => merged[key] = value.clone(),
        }
    }
    Ok(serde_json::from_value(merged)?)
}

//! A module of the tenant, or one of its objects or linked tables, as one: what
//! goes away with it, and what is put aside until someone wants it back. The
//! settings are marked, never moved: their tables and their keys stay theirs.

use std::collections::BTreeSet;

use crm_kernel::culture::Labels;
use crm_kernel::{Emptied, Held, HeldRows, Kept, OWN_PREFIX, Removal, SettingsState, Whole};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::business::EVENTS;
use crate::duplicates::RULES;
use crate::linked::{LINKED, Linked};
use crate::lists::{self, LISTS, VALUES};
use crate::modules::MODULES;
use crate::own::{OBJECTS, Object};
use crate::personal::PERSONAL;
use crate::reference::REFERENCE;
use crate::searchable::SEARCHABLE;
use crate::structure::{FIELDS, Properties, SCHEMAS};
use crate::{norms, own, reach};

/// Columns of what is put aside.
const MARK: [&str; 3] = ["archived_at", "archived_by", "held"];

pub fn rows<'a>(state: &'a SettingsState, table: &str) -> &'a [Value] {
    state.get(table).map_or(&[], Vec::as_slice)
}

fn text<'a>(row: &'a Value, column: &str) -> &'a str {
    row[column].as_str().unwrap_or_default()
}

fn has(rows: &[Value], id: &Value) -> bool {
    rows.iter().any(|row| row["id"] == *id)
}

pub fn is_archived(row: &Value) -> bool {
    !row["archived_at"].is_null()
}

fn table_of_object(row: &Value) -> Option<String> {
    Object::deserialize(row).ok()?.table()
}

fn table_of_linked(row: &Value) -> Option<String> {
    Linked::deserialize(row).ok()?.table()
}

/// The tables linked to an object of the tenant, whose name is that of its table.
fn linked_to<'a>(state: &'a SettingsState, table: &'a str) -> impl Iterator<Item = &'a Value> {
    let linked = rows(state, LINKED).iter();
    linked.filter(move |row| text(row, "object") == table)
}

/// Those that are about the rows of this linked table.
fn about_rows_of<'a>(state: &'a SettingsState, table: &'a str) -> impl Iterator<Item = &'a Value> {
    let linked = rows(state, LINKED).iter();
    linked.filter(move |row| text(row, "host") == table)
}

/// The linked table of this row, with what is about its rows.
fn linked(state: &SettingsState, row: &Value) -> Option<Whole> {
    let table = table_of_linked(row)?;
    let about = about_rows_of(state, &table);
    let mut tables: Vec<_> = about.filter_map(table_of_linked).collect();
    tables.push(table);
    Some(Whole::tables(text(row, "module"), tables))
}

/// The object of this row, with the tables linked to it.
fn object(state: &SettingsState, row: &Value) -> Option<Whole> {
    let table = table_of_object(row)?;
    let mut tables: Vec<_> = linked_to(state, &table)
        .filter_map(table_of_linked)
        .collect();
    tables.push(table);
    Some(Whole::tables(text(row, "module"), tables))
}

/// What the row of a module, of an object or of a linked table stands for.
pub fn whole(state: &SettingsState, table: &str, row: &Value) -> Option<Whole> {
    match table {
        MODULES => Some(Whole::module(text(row, "key"))),
        OBJECTS => object(state, row),
        _ => linked(state, row),
    }
}

/// Takes all of it out of the settings of this module.
pub fn take_away(state: &mut SettingsState, whole: &Whole) {
    let properties = Properties::of(state);
    let lists = reach::lists_in(state);
    // The groups that only it has go too, like the fields that had them.
    let (mut gone, mut left) = (BTreeSet::new(), BTreeSet::new());
    for root in &properties.schemas {
        if let Some(target) = &root.target {
            let within = reach::within(&properties, root.id);
            match whole.has(target) {
                true => gone.extend(within),
                false => left.extend(within),
            }
        }
    }
    let gone: BTreeSet<String> = gone.difference(&left).map(Uuid::to_string).collect();
    let is_gone = |row: &Value, column: &str| gone.contains(text(row, column));

    let objects = rows(state, OBJECTS).iter();
    let objects = objects.filter(|row| table_of_object(row).is_some_and(|table| whole.has(&table)));
    let objects: Vec<Value> = objects.map(|row| row["id"].clone()).collect();
    let of_module = |row: &Value, column: &str| whole.is_module(text(row, column));
    let mut keep = |table: &str, stays: &dyn Fn(&Value) -> bool| {
        if let Some(rows) = state.get_mut(table) {
            rows.retain(stays);
        }
    };
    keep(MODULES, &|row| !of_module(row, "key"));
    keep(EVENTS, &|row| !of_module(row, "module"));
    keep(OBJECTS, &|row| !objects.contains(&row["id"]));
    keep(LINKED, &|row| {
        !table_of_linked(row).is_some_and(|table| whole.has(&table))
    });
    keep(RULES, &|row| !whole.has(text(row, "target")));
    keep(PERSONAL, &|row| !whole.has(text(row, "table_name")));
    keep(SEARCHABLE, &|row| !whole.has(text(row, "table_name")));
    keep(REFERENCE, &|row| !objects.contains(&row["object_id"]));
    keep(SCHEMAS, &|row| !is_gone(row, "id"));
    keep(FIELDS, &|row| !is_gone(row, "schema_id"));
    keep(LISTS, &|row| !of_module(row, "own_module"));
    keep(VALUES, &|row| {
        let list = lists.get(text(row, "list"));
        !list.is_some_and(|module| whole.is_module(module))
    });
}

/// All that is put aside in these settings.
pub fn archived(state: &SettingsState) -> Vec<Whole> {
    let of = |table| {
        let archived = rows(state, table).iter().filter(|row| is_archived(row));
        archived.filter_map(move |row| whole(state, table, row))
    };
    [MODULES, OBJECTS, LINKED]
        .into_iter()
        .flat_map(of)
        .collect()
}

/// These settings without what is put aside, for what only looks at the rest.
pub fn present(state: &SettingsState) -> SettingsState {
    let mut present = state.clone();
    for whole in archived(state) {
        take_away(&mut present, &whole);
    }
    present
}

/// Names of the modules of these settings, by key.
pub fn modules_in(state: &SettingsState) -> Vec<(String, Labels)> {
    let named = |row: &Value| {
        let labels = Labels::deserialize(&row["labels"]).unwrap_or_default();
        (text(row, "key").to_owned(), labels)
    };
    rows(state, MODULES).iter().map(named).collect()
}

/// What these settings call an object of a module, by its name.
pub fn object_in(state: &SettingsState, name: &str) -> Option<Labels> {
    let table = name.replacen(':', ".", 1);
    let mut objects = rows(state, OBJECTS).iter();
    let object = objects.find(|row| table_of_object(row).as_ref() == Some(&table))?;
    Labels::deserialize(&object["labels"]).ok()
}

/// Keys of the properties that an object of the tenant has in these settings, by its name,
/// without the archived ones.
pub fn properties_in(state: &SettingsState, object: &str) -> Vec<String> {
    let target = object.replacen(':', ".", 1);
    let all = Properties::of(state);
    let mut schemas = all.schemas.iter();
    let Some(root) = schemas.find(|schema| schema.target.as_ref() == Some(&target)) else {
        return Vec::new();
    };
    let fields = all.fields.into_iter();
    let fields = fields.filter(|field| field.schema_id == root.id && field.archived_at.is_none());
    fields.map(|field| field.key).collect()
}

/// The objects of some settings, even put aside: the id of each one, and its name.
pub fn objects_in(state: &SettingsState) -> Vec<(String, String)> {
    let rows = rows(state, OBJECTS).iter();
    let named = rows.filter_map(|row| {
        let table = table_of_object(row)?;
        Some((text(row, "id").to_owned(), table.replacen('.', ":", 1)))
    });
    named.collect()
}

/// A table that a module of the tenant has among some settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableIn {
    /// Its full name: `m_sales.order`.
    pub name: String,
    /// Key of the module.
    pub module: String,
    /// Name in the schemas of the object that it is linked to, if it is.
    pub object: Option<String>,
}

/// Its objects and its linked tables, even put aside.
pub fn tables_in(state: &SettingsState) -> Vec<TableIn> {
    let objects = rows(state, OBJECTS).iter().filter_map(|row| {
        Some(TableIn {
            name: table_of_object(row)?,
            module: text(row, "module").to_owned(),
            object: None,
        })
    });
    let linked = rows(state, LINKED).iter().filter_map(|row| {
        Some(TableIn {
            name: table_of_linked(row)?,
            module: text(row, "module").to_owned(),
            object: Some(text(row, "object").to_owned()),
        })
    });
    objects.chain(linked).collect()
}

/// The settings `before` without the objects and the tables that others with the
/// same keys replace in `after`: they are not the same, and neither are their
/// records. `None` if there are none.
pub fn without_replaced(before: &SettingsState, after: &SettingsState) -> Option<SettingsState> {
    let mut left: Option<SettingsState> = None;
    for table in [OBJECTS, LINKED] {
        let name = match table {
            OBJECTS => table_of_object,
            _ => table_of_linked,
        };
        for row in rows(before, table) {
            let mut now = rows(after, table).iter();
            let replaced = !has(rows(after, table), &row["id"])
                && now.any(|other| name(other).is_some() && name(other) == name(row));
            if let Some(whole) = whole(before, table, row).filter(|_| replaced) {
                take_away(left.get_or_insert_with(|| before.clone()), &whole);
            }
        }
    }
    left
}

/// The tables of the records that go away with it.
fn emptied(state: &SettingsState, whole: &Whole) -> Vec<Emptied> {
    let mut all = Vec::new();
    let mut add = |table: Option<String>, labels: &Value, one: &Value, apart: bool| {
        if let Some(table) = table.filter(|table| whole.has(table)) {
            let labels = Labels::deserialize(labels).unwrap_or_default();
            all.push(Emptied {
                table,
                labels,
                one: Labels::deserialize(one).ok(),
                apart,
            });
        }
    };
    let mut apart = BTreeSet::new();
    for row in rows(state, OBJECTS) {
        let table = table_of_object(row);
        if is_archived(row) {
            apart.extend(table.clone());
        }
        add(table, &row["plurals"], &row["labels"], is_archived(row));
    }
    for row in rows(state, LINKED).iter().filter(|row| is_archived(row)) {
        apart.extend(table_of_linked(row));
    }
    for row in rows(state, LINKED) {
        let with_object = apart.contains(text(row, "object")) || apart.contains(text(row, "host"));
        add(
            table_of_linked(row),
            &row["labels"],
            &Value::Null,
            is_archived(row) || with_object,
        );
    }
    all
}

/// The modules, the objects and the linked tables that go away while there may be
/// records. Each is one choice, with all that is in it.
pub fn removals(before: &SettingsState, after: &SettingsState) -> Vec<Removal> {
    let mut taken: Vec<Whole> = Vec::new();
    let mut removals = Vec::new();
    for table in [MODULES, OBJECTS, LINKED] {
        let gone = rows(before, table).iter();
        for row in gone.filter(|row| !has(rows(after, table), &row["id"])) {
            let name = match table {
                OBJECTS => table_of_object(row),
                LINKED => table_of_linked(row),
                _ => None,
            };
            // With its module or its object, they say it all.
            if name.is_some_and(|name| taken.iter().any(|whole| whole.has(&name))) {
                continue;
            }
            let (Some(whole), Some(removal)) =
                (whole(before, table, row), Removal::new(row, Held::Records))
            else {
                continue;
            };
            let mut tables = emptied(before, &whole);
            if is_archived(row) {
                tables.iter_mut().for_each(|table| table.apart = false);
            }
            let needed = needed(before, after, &whole);
            taken.push(whole.clone());
            let removal = removal.whole(whole, tables).keeping(needed);
            // It goes alone: the records stay, with what they say there.
            let specialization = table == LINKED && row["kind"] == "specialization";
            removals.push(removal.never_erased(specialization));
        }
    }
    removals
}

/// What its fields need to stay, if it goes away too: the lists and the norms of
/// everyone.
fn needed(before: &SettingsState, after: &SettingsState, whole: &Whole) -> Vec<Kept> {
    let mut without = before.clone();
    take_away(&mut without, whole);
    let left = rows(&without, FIELDS);
    let fields = rows(before, FIELDS).iter();
    let own = reach::lists_in(before);
    let mut needed = Vec::new();
    let mut lists = BTreeSet::new();
    for field in fields.filter(|row| !has(left, &row["id"])) {
        needed.extend(norms::kept(&field["norm"], before, after));
        if let Some(list) = field["list"].as_str()
            && !own.get(list).is_some_and(|module| whole.is_module(module))
            && lists.insert(list)
        {
            needed.extend(lists::kept(&field["list"], before, after));
            let values = lists::gone(list, before, after).into_iter();
            needed.extend(values.filter_map(|(_, kept)| kept).flatten());
        }
    }
    needed
}

/// The schemas in the database of the modules that go away: nothing is left there.
pub fn emptied_schemas(before: &SettingsState, after: &SettingsState) -> Vec<String> {
    let left = rows(after, MODULES);
    let gone = rows(before, MODULES).iter();
    let gone = gone.filter(|row| !left.iter().any(|other| other["key"] == row["key"]));
    gone.filter(|row| own::name_of_table(text(row, "key"), "any").is_some())
        .map(|row| format!("DROP SCHEMA IF EXISTS {OWN_PREFIX}{};", text(row, "key")))
        .collect()
}

/// Nothing was put aside before the migration 0015.
pub fn upgrade(state: &mut SettingsState) {
    for table in [MODULES, OBJECTS, LINKED] {
        let rows = state.get_mut(table).into_iter().flatten();
        for row in rows.filter_map(Value::as_object_mut) {
            for column in MARK {
                row.entry(column).or_insert(Value::Null);
            }
        }
    }
}

/// Something that is to come back.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Root {
    /// Its table of settings, and the `id` of its row there.
    pub table: &'static str,
    pub id: String,
}

/// All that has to come back for this to: what it needs may be put aside too. It
/// comes first.
pub fn with_needed(state: &SettingsState, root: Root) -> Vec<Root> {
    let mut all = Vec::new();
    let mut left = vec![root];
    while let Some(root) = left.pop() {
        if all.contains(&root) {
            continue;
        }
        if let Some(row) = row(state, &root) {
            left.extend(needs_back(state, root.table, row));
        }
        all.push(root);
    }
    all
}

pub fn row<'a>(state: &'a SettingsState, root: &Root) -> Option<&'a Value> {
    let mut rows = rows(state, root.table).iter();
    rows.find(|row| row["id"] == root.id.as_str())
}

/// What is put aside among what it leads to.
fn needs_back(state: &SettingsState, table: &str, row: &Value) -> Vec<Root> {
    let found = |table: &'static str, is: &dyn Fn(&Value) -> bool| {
        let rows = rows(state, table).iter();
        let rows = rows.filter(|row| is_archived(row) && is(row));
        let root = |row: &Value| Root {
            table,
            id: text(row, "id").to_owned(),
        };
        rows.map(root).collect::<Vec<_>>()
    };
    let mut needed = Vec::new();
    if table == MODULES {
        let needs = row["needs"].as_array().cloned().unwrap_or_default();
        needed.extend(found(MODULES, &|other| needs.contains(&other["key"])));
    }
    let Some(whole) = whole(state, table, row) else {
        return needed;
    };
    // What stays aside in it needs nothing.
    let mut all = state.clone();
    if table == MODULES {
        for table in [OBJECTS, LINKED] {
            for row in rows(state, table).iter().filter(|row| is_archived(row)) {
                if let Some(apart) = self::whole(state, table, row) {
                    take_away(&mut all, &apart);
                }
            }
        }
    }
    let mut without = all.clone();
    take_away(&mut without, &whole);
    let targets: BTreeSet<&str> = rows(&all, FIELDS)
        .iter()
        .filter(|field| !has(rows(&without, FIELDS), &field["id"]))
        .filter_map(|field| field["target"].as_str())
        .chain((table == LINKED).then(|| text(row, "object")))
        .filter(|target| !whole.has(target))
        .collect();
    needed.extend(found(OBJECTS, &|other| {
        table_of_object(other).is_some_and(|table| targets.contains(table.as_str()))
    }));
    if table == LINKED {
        let host = text(row, "host");
        needed.extend(found(LINKED, &|other| {
            table_of_linked(other).is_some_and(|table| table == host)
        }));
    }
    needed
}

/// Takes the mark off: what is in it was only hidden.
pub fn bring_back(state: &mut SettingsState, roots: &[Root]) {
    for root in roots {
        let rows = state.get_mut(root.table).into_iter().flatten();
        for row in rows.filter(|row| row["id"] == root.id.as_str()) {
            for column in MARK {
                row[column] = json!(null);
            }
        }
    }
}

/// What it held on the day that it was put aside.
pub fn held(row: &Value) -> Vec<HeldRows> {
    Vec::deserialize(&row["held"]).unwrap_or_default()
}

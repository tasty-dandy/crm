//! Where the values of the properties are. One that has a single value is a
//! column of its table. One with several values has an inner table, with a row
//! for each, and so does a group of fields, with a column for each field.
//!
//! The key of a value of a list goes with that of the list, in a column that
//! never changes: a foreign key has the database check them.
//!
//! All of this only depends on the properties as they are now, never on what
//! they were: [`changes`] is the only way to it, for a property that someone
//! changes as for a version of the settings.

use std::collections::{BTreeSet, HashSet};
use std::fmt::Write;

use crm_kernel::{Correction, Held, Kept, Removal, SettingsState, quoted};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::business::{EVENTS, is_event};
use crate::lists::{LISTS, VALUES};
use crate::model::{Field, FieldType, Schema};
use crate::reference::REFERENCE;
use crate::table::Inner;
use crate::{Table, duplicates, linked, lists, named, norms, numbers, one, own, retention, wholes};

pub const SCHEMAS: &str = "schemas.schemas";
pub const FIELDS: &str = "schemas.fields";

/// Longest name in PostgreSQL. All those made here are ASCII.
const MAX_NAME: usize = 63;

/// Every property, with the tables and the groups that they are in.
#[derive(Clone, Default)]
pub struct Properties {
    pub schemas: Vec<Schema>,
    pub fields: Vec<Field>,
}

impl Properties {
    pub fn of(state: &SettingsState) -> Self {
        Self {
            schemas: read(state, SCHEMAS),
            fields: read(state, FIELDS),
        }
    }

    /// In an order that does not depend on when they were added.
    pub fn fields_of(&self, schema: Uuid) -> Vec<&Field> {
        let fields = self.fields.iter();
        let mut fields: Vec<_> = fields.filter(|field| field.schema_id == schema).collect();
        fields.sort_by(|a, b| a.key.cmp(&b.key));
        fields
    }

    fn field(&self, id: Uuid) -> Option<&Field> {
        self.fields.iter().find(|field| field.id == id)
    }

    /// The table itself, if it has properties.
    pub fn root(&self, table: &Table) -> Option<Holder> {
        let mut schemas = self.schemas.iter();
        let schema = schemas.find(|schema| schema.target.as_deref() == Some(table.target))?;
        Some(Holder::new(table, schema.id))
    }

    /// The table, and those of its groups at any depth.
    fn holders(&self, table: &Table) -> Vec<Holder> {
        let mut holders: Vec<_> = self.root(table).into_iter().collect();
        let mut done = 0;
        while let Some(holder) = holders.get(done) {
            let fields = self.fields_of(holder.schema).into_iter();
            let groups: Vec<_> = fields.filter_map(|field| holder.group(field)).collect();
            holders.extend(groups);
            done += 1;
        }
        holders
    }

    /// Where the values of a property are: several places if its group is used
    /// more than once.
    pub fn places(&self, table: &Table, id: Uuid) -> Vec<Place> {
        let Some(field) = self.field(id) else {
            return Vec::new();
        };
        let holders = self.holders(table).into_iter();
        holders
            .filter(|holder| holder.schema == field.schema_id)
            .filter_map(|holder| holder.place(field))
            .collect()
    }

    /// Queries for every text that the rows of this table have, `v`, each with the id of the
    /// record, `record_id`.
    pub fn texts(&self, table: &Table) -> Vec<String> {
        let owner = table.owner.as_ref().map(|owner| owner.key);
        let holders = self.holders(table).into_iter();
        let places = holders.flat_map(|holder| {
            let fields = self.fields_of(holder.schema).into_iter();
            let texts = fields.filter(|field| field.field_type == FieldType::Text);
            let places: Vec<_> = texts.filter_map(|field| holder.place(field)).collect();
            places
        });
        places
            .map(|place| {
                let column = place.column.as_deref().unwrap_or("value");
                let texts = place.select(&format!(", t0.\"{column}\""), &place.filled("t0"));
                match owner {
                    None => format!("SELECT id AS record_id, v FROM ({texts}) said (id, v)"),
                    Some(owner) => format!(
                        "SELECT r.\"{owner}\" AS record_id, v FROM ({texts}) said (id, v)
                         JOIN {} r ON r.id = said.id",
                        table.name
                    ),
                }
            })
            .collect()
    }

    /// How many records of this table have several values for a property. `None`
    /// if none can.
    pub fn several(&self, table: &Table, id: Uuid) -> Option<String> {
        let places = self.places(table, id).into_iter();
        distinct(
            table,
            places.map(|place| {
                place.records(&format!(
                    "EXISTS (SELECT FROM {} other WHERE other.parent_id = t0.parent_id
                                                AND other.position <> t0.position)",
                    place.table()
                ))
            }),
        )
    }

    /// The statements that only leave their first value of a property to the records of this
    /// table.
    fn only_first(&self, table: &Table, id: Uuid) -> Vec<String> {
        let places = self.places(table, id).into_iter();
        places
            .map(|place| {
                let table = place.table();
                format!(
                    "DELETE FROM {table} t
                     WHERE EXISTS (SELECT FROM {table} other WHERE other.parent_id = t.parent_id
                                                        AND other.position < t.position);"
                )
            })
            .collect()
    }

    /// The values of a property, each with the id of the object that has it. $1
    /// tells whether they are the archived objects.
    pub fn values(&self, table: &Table, id: Uuid) -> Option<String> {
        let places = self.places(table, id).into_iter();
        let values: Vec<_> = places
            .map(|place| {
                let column = place.column.as_deref().unwrap_or("value");
                let value = format!("to_jsonb(t0.\"{column}\")");
                place.select(&format!(", {value} AS value"), &place.filled("t0"))
            })
            .collect();
        let owner = table.owner.as_ref().map_or("id", |owner| owner.key);
        (!values.is_empty()).then(|| {
            format!(
                "SELECT o.id, v.value FROM ({}) v (id, value) JOIN {} r ON r.id = v.id
                 JOIN {} o ON o.id = r.{owner} WHERE (o.archived_at IS NOT NULL) = $1",
                values.join(" UNION ALL "),
                table.name,
                table.object
            )
        })
    }

    /// Where the values of a list are, for all the properties that have it.
    fn chosen(&self, table: &Table, list: &str) -> Vec<Place> {
        let fields = self.fields.iter();
        let fields = fields.filter(|field| field.list.as_deref() == Some(list));
        fields
            .flat_map(|field| self.places(table, field.id))
            .collect()
    }

    pub fn filled(&self, table: &Table, id: Uuid) -> Option<String> {
        let places = self.places(table, id).into_iter();
        distinct(
            table,
            places.map(|place| place.records(&place.filled("t0"))),
        )
    }
}

/// How many records these queries find together. The rows of a linked table are
/// a part of a record: people open this one.
fn distinct(table: &Table, records: impl Iterator<Item = String>) -> Option<String> {
    let records: Vec<_> = records.collect();
    if records.is_empty() {
        return None;
    }
    let found = records.join(" UNION ALL ");
    Some(match &table.owner {
        Some(owner) => format!(
            "SELECT count(DISTINCT r.{}) FROM {} r WHERE r.id IN ({found})",
            owner.key, table.name
        ),
        None => format!("SELECT count(DISTINCT id) FROM ({found}) records (id)"),
    })
}

/// How the values of a property are kept.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Storage {
    Column,
    /// One row for each value.
    Values,
    /// One row for each group.
    Group,
}

impl Storage {
    pub fn of(field: &Field) -> Self {
        match (field.field_type, field.multiple) {
            (FieldType::Object, _) => Self::Group,
            (_, true) => Self::Values,
            (_, false) => Self::Column,
        }
    }
}

/// Type of the column that has the value of a property.
pub fn type_of(field: &Field) -> &'static str {
    match field.field_type {
        FieldType::Text | FieldType::List => "text",
        FieldType::Number => "numeric",
        FieldType::Boolean => "boolean",
        FieldType::Link | FieldType::File => "uuid",
        FieldType::Date => "date",
        FieldType::Object => unreachable!("a group has a column for each of its fields"),
    }
}

/// A table that has properties: that of the records, or that of a group.
#[derive(Clone)]
pub struct Holder {
    record: &'static str,
    /// That of the group, then those of the groups around it. None for the
    /// table of the records.
    inner: Vec<String>,
    /// The first property on the way, then the keys of the others.
    path: Vec<String>,
    pub schema: Uuid,
}

impl Holder {
    pub fn new(table: &Table, schema: Uuid) -> Self {
        Self::of(table.name, schema)
    }

    /// `record` is the full name of the table.
    pub fn of(record: &'static str, schema: Uuid) -> Self {
        Self {
            record,
            inner: Vec::new(),
            path: Vec::new(),
            schema,
        }
    }

    /// Full name.
    pub fn name(&self) -> &str {
        self.inner.first().map_or(self.record, String::as_str)
    }

    /// Column of a property with a single value.
    pub fn column(&self, field: &Field) -> Option<String> {
        if self.inner.is_empty() {
            field.column_name.clone()
        } else {
            Some(short(format!("x_{}", field.key), &field.key, false))
        }
    }

    /// The table of a property that is not a column.
    pub fn table(&self, field: &Field) -> Option<Self> {
        let first = self.inner.is_empty();
        let step = if first {
            field.column_name.clone()?
        } else {
            field.key.clone()
        };
        let path = [&self.path[..], &[step]].concat();
        let name = if first {
            path[0].clone()
        } else {
            // Two different ways could look the same.
            let unsure = path.iter().any(|step| step.contains("__"));
            short(path.join("__"), &path.join("."), unsure)
        };
        let (module, _) = self.record.split_once('.')?;
        Some(Self {
            record: self.record,
            inner: [&[format!("{module}.{name}")], &self.inner[..]].concat(),
            path,
            schema: field.nested_schema_id.unwrap_or_default(),
        })
    }

    fn group(&self, field: &Field) -> Option<Self> {
        let group = Storage::of(field) == Storage::Group;
        group.then(|| self.table(field)).flatten()
    }

    fn place(&self, field: &Field) -> Option<Place> {
        Some(match Storage::of(field) {
            Storage::Column => Place {
                holder: self.clone(),
                column: Some(self.column(field)?),
            },
            _ => Place {
                holder: self.table(field)?,
                column: None,
            },
        })
    }
}

/// A name that is not too long, nor the same as that of something else.
fn short(name: String, whole: &str, unsure: bool) -> String {
    if name.len() <= MAX_NAME && !unsure {
        return name;
    }
    let mut mark = String::new();
    for byte in &Sha256::digest(whole)[..4] {
        let _ = write!(mark, "{byte:02x}");
    }
    let start = name.len().min(MAX_NAME - mark.len() - 1);
    format!("{}_{mark}", &name[..start])
}

/// Where the values of a property are in one of the tables.
pub struct Place {
    /// The table that they are in.
    holder: Holder,
    /// None if they have it all.
    column: Option<String>,
}

impl Place {
    pub fn table(&self) -> &str {
        self.holder.name()
    }

    /// The condition for a row, under this name, to have a value.
    pub fn filled(&self, row: &str) -> String {
        match &self.column {
            Some(column) => format!("{row}.\"{column}\" IS NOT NULL"),
            None => "true".to_owned(),
        }
    }

    /// Ids of the records that have such a row, called `t0`.
    fn records(&self, condition: &str) -> String {
        self.select("", condition)
    }

    /// The same with other columns.
    fn select(&self, columns: &str, condition: &str) -> String {
        let Some((first, others)) = self.holder.inner.split_first() else {
            let record = self.holder.record;
            return format!("SELECT t0.id{columns} FROM {record} t0 WHERE {condition}");
        };
        let mut from = format!("{first} t0");
        for (i, table) in others.iter().enumerate() {
            let _ = write!(
                from,
                " JOIN {table} t{0} ON t{0}.id = t{i}.parent_id",
                i + 1
            );
        }
        let last = others.len();
        format!("SELECT t{last}.parent_id{columns} FROM {from} WHERE {condition}")
    }

    /// The condition for a row, under this name, to have this value of a list.
    fn has(&self, row: &str, key: &str) -> String {
        let column = self.column.as_deref().unwrap_or("value");
        format!("{row}.\"{column}\" = {key}")
    }

    /// Takes this value of a list away from everything that has it.
    fn erase(&self, key: &str) -> String {
        let (table, condition) = (self.table(), self.has("t", key));
        match &self.column {
            Some(column) => format!("UPDATE {table} t SET \"{column}\" = NULL WHERE {condition};"),
            None => format!("DELETE FROM {table} t WHERE {condition};"),
        }
    }

    /// The query for its values, each as a text after the id of the row that has it.
    pub fn texts(&self) -> String {
        let column = self.column.as_deref().unwrap_or("value");
        self.select(&format!(", t0.\"{column}\"::text"), &self.filled("t0"))
    }

    /// Whether each record can only have one.
    pub fn is_column(&self) -> bool {
        self.column.is_some()
    }
}

/// What to do, in this order.
#[derive(Default)]
struct Steps {
    /// Makes room for something else with the same name.
    room: Vec<String>,
    added: Vec<String>,
    /// With the new structure in place, and the former one still there.
    moved: Vec<String>,
    gone: Vec<String>,
    /// Ties the values to their lists. A table with checks left for the end of
    /// the transaction can no longer change.
    tied: Vec<String>,
}

/// The SQL statements that lead from the tables for some properties to those
/// for others, values included.
pub fn changes(tables: &[&Table], before: &Properties, after: &Properties) -> Vec<String> {
    let mut all = Vec::new();
    for table in tables {
        let mut steps = Steps::default();
        let (old, new) = (before.root(table), after.root(table));
        let Some(holder) = new.as_ref().or(old.as_ref()) else {
            continue;
        };
        let schema = |holder: &Option<Holder>| holder.as_ref().map(|holder| holder.schema);
        steps.compare(holder, (before, schema(&old)), (after, schema(&new)));
        let Steps {
            room,
            added,
            moved,
            gone,
            tied,
        } = steps;
        let fields = |all: &'_ Properties, schema: Option<Uuid>| -> Vec<Field> {
            let fields = schema.map_or(Vec::new(), |schema| all.fields_of(schema));
            fields.into_iter().cloned().collect()
        };
        let was = fields(before, schema(&old));
        let now = fields(after, schema(&new));
        let (mut off, mut on) = one::changes(table, &was, &now);
        let (no_more, numbered) = numbers::changes(table, &was, &now);
        off.extend(no_more);
        on.extend(numbered);
        // Nothing else comes alone.
        if [&room, &added, &gone, &off, &on]
            .iter()
            .all(|s| s.is_empty())
        {
            continue;
        }
        let name = table.name;
        // Whoever reads the records reads the properties first, then waits here.
        // By itself, this statement would be refused in the file of a version.
        all.push(format!(
            "DO 'BEGIN LOCK TABLE {name} IN ACCESS EXCLUSIVE MODE; END';"
        ));
        all.extend(off);
        all.extend(room);
        all.extend(added);
        let values = quoted(&values(holder, schema(&new), after));
        all.push(format!(
            "CREATE OR REPLACE FUNCTION {name}_inner(uuid) RETURNS jsonb LANGUAGE sql STABLE
             AS {values};"
        ));
        all.extend(moved);
        all.extend(gone);
        all.extend(on);
        all.extend(tied);
    }
    // Once all the tables of the records are there.
    for table in tables.iter().filter(|table| table.owner.is_none()) {
        let now = named::open(table, tables, after);
        if now != named::open(table, tables, before) {
            all.push(format!(
                "CREATE OR REPLACE FUNCTION {}_open() RETURNS SETOF uuid LANGUAGE sql STABLE
             AS {};",
                table.name,
                quoted(&now)
            ));
        }
    }
    all
}

/// The same from the settings of a version to those of another, with the tables
/// of the objects that the tenant makes.
pub fn restructure(
    tables: &'static [Table],
    before: &SettingsState,
    after: &SettingsState,
) -> Vec<String> {
    if let Some(left) = wholes::without_replaced(before, after) {
        let mut all = restructure(tables, before, &left);
        all.extend(restructure(tables, &left, after));
        return all;
    }
    let (gone, new) = duplicates::changes(tables, before, after);
    let mut all = gone;
    all.extend(own::made(before, after));
    all.extend(linked::made(tables, before, after));
    let tables = own::tables_in(tables, &[before, after]);
    all.extend(changes(
        &tables,
        &Properties::of(before),
        &Properties::of(after),
    ));
    all.extend(linked::gone(before, after));
    all.extend(own::gone(before, after));
    all.extend(wholes::emptied_schemas(before, after));
    all.extend(new);
    all
}

/// Whether a property is there on both sides, with the same values.
pub fn stays(was: &Field, now: &Field) -> bool {
    was.id == now.id && was.keeps_values(now)
}

type Side<'a> = (&'a Properties, Option<Uuid>);

impl Steps {
    fn compare(&mut self, holder: &Holder, (before, old): Side, (after, new): Side) {
        let old = old.map_or(Vec::new(), |schema| before.fields_of(schema));
        let new = new.map_or(Vec::new(), |schema| after.fields_of(schema));
        for field in &old {
            // One of another type is a new one.
            if new.iter().any(|now| stays(field, now)) {
                continue;
            }
            let column = holder.column(field);
            let mut others = new.iter();
            if others.any(|other| holder.column(other) == column) {
                self.room.extend(drop(holder, field, before));
                continue;
            }
            // The history of a record tells what goes away inside a group. A
            // whole property goes with nothing left to tell it.
            if let Some(place) = holder.place(field).filter(|_| !holder.inner.is_empty()) {
                let table = place.table();
                self.moved.push(match &place.column {
                    Some(column) => format!(
                        "UPDATE {table} SET \"{column}\" = NULL WHERE \"{column}\" IS NOT NULL;"
                    ),
                    None => format!("DELETE FROM {table};"),
                });
            }
            self.gone.extend(drop(holder, field, before));
        }
        for field in new {
            match old.iter().find(|was| stays(was, field)) {
                None => self.create(holder, field, after),
                Some(was) => {
                    if was.multiple != field.multiple {
                        self.switch(holder, was, field, after);
                    }
                    if let Some(group) = holder.group(field) {
                        let schema = field.nested_schema_id;
                        self.compare(&group, (before, schema), (after, schema));
                    }
                }
            }
        }
    }

    /// From a single value to several ones, or back.
    fn switch(&mut self, holder: &Holder, was: &Field, field: &Field, after: &Properties) {
        let (Some(inner), Some(column)) = (holder.table(field), holder.column(field)) else {
            return;
        };
        let (table, inner) = (holder.name(), inner.name());
        match (Storage::of(field), field.multiple) {
            (Storage::Group, true) => {
                self.added
                    .push(format!("ALTER TABLE {inner} DROP CONSTRAINT one_row;"));
            }
            // Fails if something has several: that was to be checked before.
            (Storage::Group, false) => {
                self.added
                    .push(format!("ALTER TABLE {inner} ADD {ONE_ROW};"));
            }
            (_, true) => {
                self.create(holder, field, after);
                self.moved.push(format!(
                    "INSERT INTO {inner} (parent_id, position, value)
                     SELECT id, 1, \"{column}\" FROM {table} WHERE \"{column}\" IS NOT NULL;"
                ));
                self.gone.extend(drop(holder, was, after));
            }
            (_, false) => {
                // The same. The one left may not be the first.
                self.added
                    .push(format!("ALTER TABLE {inner} ADD UNIQUE (parent_id);"));
                self.create(holder, field, after);
                self.moved.push(format!(
                    "UPDATE {table} t SET \"{column}\" = i.value
                     FROM {inner} i WHERE i.parent_id = t.id;"
                ));
                self.gone.extend(drop(holder, was, after));
            }
        }
    }

    fn create(&mut self, holder: &Holder, field: &Field, properties: &Properties) {
        let table = holder.name();
        if Storage::of(field) == Storage::Column {
            let Some(column) = holder.column(field) else {
                return;
            };
            let mut add = format!("ADD COLUMN \"{column}\" {}", type_of(field));
            if let Some(list) = &field.list {
                let of = list_column(&column);
                let _ = write!(add, ", ADD COLUMN {}", constant(&of, list));
                self.tie(table, &of, &column);
            }
            self.added.push(format!("ALTER TABLE {table} {add};"));
            // What leads to a record is found from it.
            if field.field_type == FieldType::Link {
                self.added
                    .push(format!("CREATE INDEX ON {table} (\"{column}\");"));
            }
            return;
        }
        let Some(inner) = holder.table(field) else {
            return;
        };
        let parent = format!(
            "parent_id uuid NOT NULL REFERENCES {table} (id) ON DELETE CASCADE,
             position int NOT NULL CHECK (position > 0)"
        );
        let name = inner.name();
        let columns = if Storage::of(field) == Storage::Values {
            let mut columns = format!(
                "{parent},\n value {} NOT NULL,\n PRIMARY KEY (parent_id, position)",
                type_of(field)
            );
            if let Some(list) = &field.list {
                let of = list_column("value");
                // Changing their order can go through the same one twice.
                let _ = write!(
                    columns,
                    ",\n {},\n UNIQUE (parent_id, value) DEFERRABLE",
                    constant(&of, list)
                );
                self.tie(name, &of, "value");
            }
            columns
        } else {
            let one_row = if field.multiple {
                String::new()
            } else {
                format!(",\n {ONE_ROW}")
            };
            format!(
                "id uuid PRIMARY KEY DEFAULT gen_random_uuid(),\n {parent},
                 UNIQUE (parent_id, position){one_row}"
            )
        };
        let owners: Vec<_> = std::iter::once(holder.record)
            .chain(inner.inner[1..].iter().map(String::as_str))
            .map(quoted)
            .collect();
        self.added
            .push(format!("CREATE TABLE {name} (\n {columns}\n);"));
        self.added.push(format!(
            "SELECT kernel.add_inner({}, {});",
            quoted(name),
            owners.join(", ")
        ));
        if field.field_type == FieldType::Link {
            self.added.push(format!("CREATE INDEX ON {name} (value);"));
        }
        if Storage::of(field) == Storage::Group {
            for field in properties.fields_of(inner.schema) {
                self.create(&inner, field, properties);
            }
        }
    }

    /// Has the database check that `column` is in the list.
    fn tie(&mut self, table: &str, list: &str, column: &str) {
        self.tied.push(format!(
            "ALTER TABLE {table} ADD FOREIGN KEY (\"{list}\", \"{column}\")
             REFERENCES {VALUES} (list, key) DEFERRABLE;"
        ));
    }
}

/// The column that has the list of the value in this one: `l_` instead of `x_`.
fn list_column(column: &str) -> String {
    match column.strip_prefix("x_") {
        Some(name) => format!("l_{name}"),
        None => format!("{column}_list"),
    }
}

/// A column that always has this value.
fn constant(column: &str, value: &str) -> String {
    let value = quoted(value);
    format!("\"{column}\" text NOT NULL DEFAULT {value} CHECK (\"{column}\" = {value})")
}

/// Of the table of a group that has a single value.
const ONE_ROW: &str = "CONSTRAINT one_row CHECK (position = 1)";

fn drop(holder: &Holder, field: &Field, properties: &Properties) -> Vec<String> {
    let mut steps = Vec::new();
    let Some(place) = holder.place(field) else {
        return steps;
    };
    let table = place.table();
    if let Some(column) = &place.column {
        let of = field.list.as_ref().map(|_| list_column(column));
        let of = of.map_or(String::new(), |of| format!(", DROP COLUMN \"{of}\""));
        steps.push(format!("ALTER TABLE {table} DROP COLUMN \"{column}\"{of};"));
        return steps;
    }
    if let Some(group) = holder.group(field) {
        let fields = properties.fields_of(group.schema).into_iter();
        let fields = fields.filter(|field| Storage::of(field) != Storage::Column);
        steps.extend(fields.flat_map(|field| drop(&group, field, properties)));
    }
    steps.push(format!("DROP TABLE {table};"));
    steps
}

/// The query for the values of a record, whose id is $1, that are not in its
/// own columns: what it has for each one, as people see it.
fn values(holder: &Holder, schema: Option<Uuid>, properties: &Properties) -> String {
    let fields = schema.map_or(Vec::new(), |schema| properties.fields_of(schema));
    let items: Vec<_> = fields
        .into_iter()
        .filter_map(|field| {
            let value = inner_value(holder, field, properties, "$1", 1)?;
            Some(format!("{value} AS \"{}\"", field.column_name.as_ref()?))
        })
        .collect();
    if items.is_empty() {
        return "SELECT '{}'::jsonb".to_owned();
    }
    format!(
        "SELECT jsonb_strip_nulls(to_jsonb(r)) FROM (SELECT {}) r",
        items.join(",\n ")
    )
}

/// `parent` is the id of the row that has it. None for a column.
fn inner_value(
    holder: &Holder,
    field: &Field,
    properties: &Properties,
    parent: &str,
    depth: usize,
) -> Option<String> {
    let storage = Storage::of(field);
    if storage == Storage::Column {
        return None;
    }
    let inner = holder.table(field)?;
    let (table, row) = (inner.name(), format!("t{depth}"));
    let (value, from) = if storage == Storage::Values {
        (format!("{row}.value"), format!("{table} {row}"))
    } else {
        let fields = properties.fields_of(inner.schema).into_iter();
        let items = fields.filter_map(|field| {
            let id = format!("{row}.id");
            let value = match inner_value(&inner, field, properties, &id, depth + 1) {
                Some(value) => value,
                None => format!("{row}.\"{}\"", inner.column(field)?),
            };
            Some(format!("{value} AS \"{}\"", field.key))
        });
        let items: Vec<_> = items.collect();
        let items = items.join(", ");
        (
            format!("to_jsonb(r{depth})"),
            format!("{table} {row}, LATERAL (SELECT {items}) r{depth}"),
        )
    };
    let value = if field.multiple {
        format!("jsonb_agg({value} ORDER BY {row}.position)")
    } else {
        value
    };
    Some(format!(
        "(SELECT {value} FROM {from} WHERE {row}.parent_id = {parent})"
    ))
}

/// Columns of the records where anything can be written: a number that the CRM gave is not what
/// someone wrote.
pub fn free_columns(table: &Table, settings: &SettingsState) -> Vec<String> {
    let properties = Properties::of(settings);
    let Some(root) = properties.root(table) else {
        return Vec::new();
    };
    let fields = properties.fields_of(root.schema).into_iter();
    fields
        .filter(|field| Storage::of(field) == Storage::Column)
        .filter(|field| field.field_type == FieldType::Text && !field.is_numbered())
        .filter_map(|field| root.column(field))
        .collect()
}

/// The columns of the records that lead to others, each with the name of the
/// object that it leads to.
pub fn links(table: &Table, settings: &SettingsState) -> Vec<(String, String)> {
    let properties = Properties::of(settings);
    let Some(root) = properties.root(table) else {
        return Vec::new();
    };
    let fields = properties.fields_of(root.schema).into_iter();
    fields
        .filter(|field| Storage::of(field) == Storage::Column)
        .filter_map(|field| Some((root.column(field)?, field.target.clone()?)))
        .collect()
}

/// The inner tables of the records, each one after the one it belongs to.
pub fn inner_tables(table: &Table, settings: &SettingsState) -> Vec<Inner> {
    let properties = Properties::of(settings);
    let mut tables = Vec::new();
    for holder in properties.holders(table) {
        for field in properties.fields_of(holder.schema) {
            if Storage::of(field) == Storage::Column {
                continue;
            }
            let grouped = !holder.inner.is_empty();
            // Nothing tells a copy which records the rows of a linked table lead to.
            let stays = field.names().is_some()
                || (field.field_type == FieldType::Link && table.owner.is_some());
            tables.extend(holder.table(field).map(|inner| Inner {
                name: inner.name().to_owned(),
                people: stays,
                target: field.target.clone(),
                free: grouped
                    || stays
                    || matches!(field.field_type, FieldType::Text | FieldType::Object),
            }));
        }
    }
    tables
}

/// The properties that go away while records may have a value for them.
pub fn removals(
    tables: &'static [Table],
    before: &SettingsState,
    after: &SettingsState,
) -> Vec<Removal> {
    // The records of an object that goes away do too, whatever they have.
    let tables = own::tables_in(tables, &[after]);
    let (old, new) = (Properties::of(before), Properties::of(after));
    let rows = before.get(FIELDS).map_or(&[][..], Vec::as_slice);
    let mut removals = wholes::removals(before, after);
    for field in &old.fields {
        if new.field(field.id).is_some_and(|now| stays(field, now)) {
            continue;
        }
        let staying = |table: &&&Table| {
            // What is inside a group goes with it.
            let holders = new.holders(table).into_iter();
            let mut schemas = holders.map(|holder| holder.schema);
            let root = old.root(table).map(|root| root.schema);
            root == Some(field.schema_id) || schemas.any(|schema| schema == field.schema_id)
        };
        let used: Vec<_> = tables
            .iter()
            .filter(staying)
            .filter_map(|table| old.filled(table, field.id))
            .collect();
        if used.is_empty() {
            continue;
        }
        // Its values go with its column, or its table.
        let removal = row(rows, field.id).and_then(|row| Removal::new(row, Held::Value));
        let Some(removal) = removal else { continue };
        let removal = used.into_iter().fold(removal, Removal::used);
        removals.push(match kept(before, after, field.id) {
            Some(rows) => removal.keeping(rows),
            None => removal,
        });
    }
    removals.extend(values_gone(&tables, (before, &old), (after, &new)));
    removals
}

/// The values of lists that go away while records may have them.
fn values_gone(
    tables: &[&Table],
    (before, old): (&SettingsState, &Properties),
    (after, new): (&SettingsState, &Properties),
) -> Vec<Removal> {
    let lists = old.fields.iter().filter_map(|field| field.list.as_deref());
    let lists: BTreeSet<&str> = lists.collect();
    let mut removals = Vec::new();
    for list in lists {
        let places = |properties: &Properties| -> Vec<(&Table, Place)> {
            let of = |table| {
                let places = properties.chosen(table, list).into_iter();
                places.map(move |place| (table, place))
            };
            tables.iter().copied().flat_map(of).collect()
        };
        let (from, to) = (places(old), places(new));
        if from.is_empty() {
            continue;
        }
        for (row, kept) in lists::gone(list, before, after) {
            let Some(key) = row["key"].as_str().map(quoted) else {
                continue;
            };
            let Some(mut removal) = Removal::new(&row, Held::Value) else {
                continue;
            };
            for (table, place) in &from {
                let records = place.records(&place.has("t0", &key));
                if let Some(count) = distinct(table, std::iter::once(records)) {
                    removal = removal.used(count);
                }
            }
            for (_, place) in &to {
                removal = removal.erase(place.erase(&key));
            }
            removals.push(match kept {
                Some(rows) => removal.keeping(rows),
                None => removal,
            });
        }
    }
    removals
}

/// Ids of the schemas whose fields tell who someone is until someone says otherwise: see
/// [`Field::personal`].
fn about_people(tables: &'static [Table], state: &SettingsState) -> HashSet<String> {
    let objects = own::objects(tables, state);
    let linked = linked::told(state, &objects).into_iter();
    let tables = tables.iter().chain(linked.map(|own| &own.table));
    let people: HashSet<&str> = tables
        .filter(|table| table.people)
        .map(|table| table.target)
        .collect();
    let schemas = wholes::rows(state, SCHEMAS).iter();
    schemas
        .filter(|schema| {
            let target = schema["target"].as_str();
            target.is_some_and(|target| people.contains(target)) || is_event(target)
        })
        .filter_map(|schema| Some(schema["id"].as_str()?.to_owned()))
        .collect()
}

/// Gives the settings of a former version the form that the migrations 0005,
/// 0008, 0011, 0013, 0014, 0015, 0016, 0019, 0020 and 0021 gave to the tables.
pub fn upgrade(tables: &'static [Table], state: &mut SettingsState) {
    wholes::upgrade(state);
    for row in state.get_mut(EVENTS).into_iter().flatten() {
        if let Some(event) = row.as_object_mut() {
            event.entry("roles").or_insert(Value::Array(Vec::new()));
        }
    }
    let about_people = about_people(tables, state);
    for row in state.get_mut(FIELDS).into_iter().flatten() {
        let Some(field) = row.as_object_mut() else {
            continue;
        };
        if field.remove("options").is_some() {
            field.insert("list".to_owned(), Value::Null);
            if field["type"] == "choice" {
                field.insert("type".to_owned(), "text".into());
            }
        }
        for column in [
            "norm",
            "minimum",
            "maximum",
            "target",
            "guard",
            "search_guard",
            "accepts",
            "max_size",
            "numbering",
        ] {
            field.entry(column).or_insert(Value::Null);
        }
        let usual = match field["type"] == "text" {
            true => "single_line".into(),
            false => Value::Null,
        };
        field.entry("format").or_insert(usual);
        let schema = field["schema_id"].as_str();
        let usual = schema.is_some_and(|schema| about_people.contains(schema));
        let personal = field.entry("personal").or_insert(usual.into());
        // For a while, there was no answer where nobody can be.
        if personal.is_null() {
            *personal = false.into();
        }
        field.entry("masked").or_insert(false.into());
        field.entry("searchable").or_insert(false.into());
        let usual = crate::model::visible_characters();
        field.entry("visible_characters").or_insert(usual.into());
        field.entry("seen_by").or_insert(Value::Array(Vec::new()));
        field.entry("needs_approval").or_insert(false.into());
        let nobody = Value::Array(Vec::new());
        field.entry("approvers").or_insert(nobody);
        field.entry("among_team").or_insert(Value::Null);
        field.entry("opens_record").or_insert(false.into());
        field.entry("tells_history").or_insert(false.into());
        field.entry("only_one").or_insert(false.into());
        field.entry("always_one").or_insert(false.into());
    }
    for row in state.get_mut(linked::LINKED).into_iter().flatten() {
        if let Some(linked) = row.as_object_mut() {
            linked.entry("kind").or_insert("lines".into());
            linked.entry("guard").or_insert(Value::Null);
            linked.entry("host").or_insert(Value::Null);
        }
    }
    for row in state.get_mut(own::OBJECTS).into_iter().flatten() {
        if let Some(object) = row.as_object_mut() {
            object.entry(retention::YEARS_KEY).or_insert(Value::Null);
            object.entry(retention::FROM_KEY).or_insert(Value::Null);
        }
    }
    for row in state.get_mut(REFERENCE).into_iter().flatten() {
        if let Some(reference) = row.as_object_mut() {
            let linked = reference.entry("linked");
            linked.or_insert_with(|| Value::Object(Map::new()));
        }
    }
    for row in state.get_mut(LISTS).into_iter().flatten() {
        if let Some(list) = row.as_object_mut() {
            list.entry("own_module").or_insert(Value::Null);
        }
    }
    for row in state.get_mut(VALUES).into_iter().flatten() {
        if let Some(value) = row.as_object_mut() {
            value.entry("archived_by").or_insert(Value::Null);
        }
    }
}

/// The properties that are to have a single value.
pub fn corrections(
    tables: &'static [Table],
    before: &SettingsState,
    after: &SettingsState,
) -> Vec<Correction> {
    let tables = own::tables_in(tables, &[after]);
    let (old, new) = (Properties::of(before), Properties::of(after));
    let single = |field: &&Field| {
        let after = new.field(field.id);
        field.multiple && after.is_some_and(|after| !after.multiple && stays(field, after))
    };
    let fields = old.fields.iter().filter(single);
    fields
        .map(|field| {
            let counts = tables
                .iter()
                .filter_map(|table| old.several(table, field.id));
            let first = tables
                .iter()
                .flat_map(|table| old.only_first(table, field.id));
            Correction::several_values(field.id, counts.collect()).erase(first.collect())
        })
        .collect()
}

fn row(rows: &[Value], id: Uuid) -> Option<&Value> {
    let id = id.to_string();
    rows.iter().find(|row| row["id"].as_str() == Some(&id))
}

/// The rows that a property needs to stay: its own, and those of its schema
/// and of the structures inside it that go away too. `None` if a new one has
/// its name.
fn kept(before: &SettingsState, after: &SettingsState, id: Uuid) -> Option<Vec<Kept>> {
    fn rows<'a>(state: &'a SettingsState, table: &str) -> &'a [Value] {
        state.get(table).map_or(&[], Vec::as_slice)
    }
    let (fields, new) = (rows(before, FIELDS), rows(after, FIELDS));
    let field = row(fields, id)?;
    let taken = |other: &Value| {
        other["schema_id"] == field["schema_id"]
            && (other["key"] == field["key"]
                || (!field["column_name"].is_null()
                    && other["column_name"] == field["column_name"]))
    };
    if new.iter().any(taken) {
        return None;
    }
    let mut kept = vec![Kept::archived(FIELDS, field.clone())];
    kept.extend(lists::kept(&field["list"], before, after));
    kept.extend(norms::kept(&field["norm"], before, after));
    let mut left = vec![(field["schema_id"].clone(), false)];
    left.push((field["nested_schema_id"].clone(), true));
    let mut seen = Vec::new();
    while let Some((id, whole)) = left.pop() {
        if id.is_null() || seen.contains(&id) {
            continue;
        }
        let schema = rows(before, SCHEMAS).iter().find(|row| row["id"] == id)?;
        if rows(after, SCHEMAS).iter().any(|row| row["id"] == id) {
            continue;
        }
        let target = &schema["target"];
        let same = |other: &Value| !target.is_null() && other["target"] == *target;
        if rows(after, SCHEMAS).iter().any(same) {
            return None;
        }
        kept.push(Kept::as_it_was(SCHEMAS, schema.clone()));
        if whole {
            for inner in fields.iter().filter(|field| field["schema_id"] == id) {
                kept.push(Kept::as_it_was(FIELDS, inner.clone()));
                kept.extend(lists::kept(&inner["list"], before, after));
                kept.extend(norms::kept(&inner["norm"], before, after));
                left.push((inner["nested_schema_id"].clone(), true));
            }
        }
        seen.push(id);
    }
    Some(kept)
}

fn read<T: DeserializeOwned>(state: &SettingsState, table: &str) -> Vec<T> {
    let rows = state.get(table).map_or(&[][..], Vec::as_slice);
    let read = |row: &Value| T::deserialize(row).ok();
    rows.iter().filter_map(read).collect()
}

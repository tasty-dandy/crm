//! Where the values of the properties are. One that has a single value is a
//! column of its table. One with several values has an inner table, with a row
//! for each, and so does a group of fields, with a column for each field.
//!
//! All of this only depends on the properties as they are now, never on what
//! they were: [`changes`] is the only way to it, for a property that someone
//! changes as for a version of the settings.

use std::fmt::Write;

use crm_kernel::{Correction, Held, Kept, Removal, SettingsState, quoted};
use serde::de::DeserializeOwned;
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::Table;
use crate::model::{Field, FieldType, Schema};
use crate::table::Inner;

const SCHEMAS: &str = "schemas.schemas";
const FIELDS: &str = "schemas.fields";

/// Longest name in PostgreSQL. All those made here are ASCII.
const MAX_NAME: usize = 63;

/// Every property, with the tables and the groups that they are in.
#[derive(Default)]
pub struct Properties {
    pub schemas: Vec<Schema>,
    pub fields: Vec<Field>,
}

impl Properties {
    fn of(state: &SettingsState) -> Self {
        Self {
            schemas: read(state, SCHEMAS),
            fields: read(state, FIELDS),
        }
    }

    /// In an order that does not depend on when they were added.
    fn fields_of(&self, schema: Uuid) -> Vec<&Field> {
        let fields = self.fields.iter();
        let mut fields: Vec<_> = fields.filter(|field| field.schema_id == schema).collect();
        fields.sort_by(|a, b| a.key.cmp(&b.key));
        fields
    }

    fn field(&self, id: Uuid) -> Option<&Field> {
        self.fields.iter().find(|field| field.id == id)
    }

    /// The table itself, if it has properties.
    fn root(&self, table: &Table) -> Option<Holder> {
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

    /// How many records of this table have several values for a property. `None`
    /// if none can.
    pub fn several(&self, table: &Table, id: Uuid) -> Option<String> {
        let places = self.places(table, id).into_iter();
        // Their places are 1, 2 and so on.
        distinct(places.map(|place| place.records("t0.position > 1")))
    }

    fn filled(&self, table: &Table, id: Uuid) -> Option<String> {
        let places = self.places(table, id).into_iter();
        distinct(places.map(|place| place.records(&place.filled("t0"))))
    }
}

/// How many records these queries find together.
fn distinct(records: impl Iterator<Item = String>) -> Option<String> {
    let records: Vec<_> = records.collect();
    (!records.is_empty()).then(|| {
        format!(
            "SELECT count(DISTINCT id) FROM ({}) records (id)",
            records.join(" UNION ALL ")
        )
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
        FieldType::Text | FieldType::Choice => "text",
        FieldType::Number => "numeric",
        FieldType::Boolean => "boolean",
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
    schema: Uuid,
}

impl Holder {
    pub fn new(table: &Table, schema: Uuid) -> Self {
        Self {
            record: table.name,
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
        let Some((first, others)) = self.holder.inner.split_first() else {
            let record = self.holder.record;
            return format!("SELECT t0.id FROM {record} t0 WHERE {condition}");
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
        format!("SELECT t{last}.parent_id FROM {from} WHERE {condition}")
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
}

/// The SQL statements that lead from the tables for some properties to those
/// for others, values included.
pub fn changes(tables: &[Table], before: &Properties, after: &Properties) -> Vec<String> {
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
        } = steps;
        if [&room, &added, &moved, &gone].iter().all(|s| s.is_empty()) {
            continue;
        }
        let name = table.name;
        // Whoever reads the records reads the properties first, then waits here.
        // By itself, this statement would be refused in the file of a version.
        all.push(format!(
            "DO 'BEGIN LOCK TABLE {name} IN ACCESS EXCLUSIVE MODE; END';"
        ));
        all.extend(room);
        all.extend(added);
        let values = quoted(&values(holder, schema(&new), after));
        all.push(format!(
            "CREATE OR REPLACE FUNCTION {name}_inner(uuid) RETURNS jsonb LANGUAGE sql STABLE
             AS {values};"
        ));
        all.extend(moved);
        all.extend(gone);
    }
    all
}

/// The same from the settings of a version to those of another.
pub fn restructure(tables: &[Table], before: &SettingsState, after: &SettingsState) -> Vec<String> {
    changes(tables, &Properties::of(before), &Properties::of(after))
}

type Side<'a> = (&'a Properties, Option<Uuid>);

impl Steps {
    fn compare(&mut self, holder: &Holder, (before, old): Side, (after, new): Side) {
        let old = old.map_or(Vec::new(), |schema| before.fields_of(schema));
        let new = new.map_or(Vec::new(), |schema| after.fields_of(schema));
        for field in &old {
            if new.iter().any(|other| other.id == field.id) {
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
            match old.iter().find(|other| other.id == field.id) {
                None => self.added.extend(create(holder, field, after)),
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
        let one_row = format!("ALTER TABLE {inner} ADD {ONE_ROW};");
        match (Storage::of(field), field.multiple) {
            (Storage::Group, true) => {
                self.added
                    .push(format!("ALTER TABLE {inner} DROP CONSTRAINT one_row;"));
            }
            // Fails if something has several: that was to be checked before.
            (Storage::Group, false) => self.added.push(one_row),
            (_, true) => {
                self.added.extend(create(holder, field, after));
                self.moved.push(format!(
                    "INSERT INTO {inner} (parent_id, position, value)
                     SELECT id, 1, \"{column}\" FROM {table} WHERE \"{column}\" IS NOT NULL;"
                ));
                self.gone.extend(drop(holder, was, after));
            }
            (_, false) => {
                self.added.push(one_row);
                self.added.extend(create(holder, field, after));
                self.moved.push(format!(
                    "UPDATE {table} t SET \"{column}\" = i.value
                     FROM {inner} i WHERE i.parent_id = t.id;"
                ));
                self.gone.extend(drop(holder, was, after));
            }
        }
    }
}

/// Of the table of a group that has a single value.
const ONE_ROW: &str = "CONSTRAINT one_row CHECK (position = 1)";

fn create(holder: &Holder, field: &Field, properties: &Properties) -> Vec<String> {
    let table = holder.name();
    if Storage::of(field) == Storage::Column {
        let column = holder.column(field);
        let add = |column| {
            let kind = type_of(field);
            format!("ALTER TABLE {table} ADD COLUMN \"{column}\" {kind};")
        };
        return column.map(add).into_iter().collect();
    }
    let Some(inner) = holder.table(field) else {
        return Vec::new();
    };
    let parent = format!(
        "parent_id uuid NOT NULL REFERENCES {table} (id) ON DELETE CASCADE,
         position int NOT NULL CHECK (position > 0)"
    );
    let (columns, others) = if Storage::of(field) == Storage::Values {
        let kind = type_of(field);
        let columns =
            format!("{parent},\n value {kind} NOT NULL,\n PRIMARY KEY (parent_id, position)");
        (columns, Vec::new())
    } else {
        let one_row = if field.multiple {
            String::new()
        } else {
            format!(",\n {ONE_ROW}")
        };
        let columns = format!(
            "id uuid PRIMARY KEY DEFAULT gen_random_uuid(),\n {parent},
             UNIQUE (parent_id, position){one_row}"
        );
        let fields = properties.fields_of(inner.schema).into_iter();
        let fields = fields.flat_map(|field| create(&inner, field, properties));
        (columns, fields.collect())
    };
    let owners: Vec<_> = std::iter::once(holder.record)
        .chain(inner.inner[1..].iter().map(String::as_str))
        .map(quoted)
        .collect();
    let (name, owners) = (inner.name(), owners.join(", "));
    let mut steps = vec![
        format!("CREATE TABLE {name} (\n {columns}\n);"),
        format!("SELECT kernel.add_inner({}, {owners});", quoted(name)),
    ];
    steps.extend(others);
    steps
}

fn drop(holder: &Holder, field: &Field, properties: &Properties) -> Vec<String> {
    let mut steps = Vec::new();
    let Some(place) = holder.place(field) else {
        return steps;
    };
    let table = place.table();
    if let Some(column) = &place.column {
        steps.push(format!("ALTER TABLE {table} DROP COLUMN \"{column}\";"));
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

/// Columns of the records where anything can be written.
pub fn free_columns(table: &Table, settings: &SettingsState) -> Vec<String> {
    let properties = Properties::of(settings);
    let Some(root) = properties.root(table) else {
        return Vec::new();
    };
    let fields = properties.fields_of(root.schema).into_iter();
    fields
        .filter(|field| Storage::of(field) == Storage::Column)
        .filter(|field| field.field_type == FieldType::Text)
        .filter_map(|field| root.column(field))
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
            tables.extend(holder.table(field).map(|inner| Inner {
                name: inner.name().to_owned(),
                free: grouped || matches!(field.field_type, FieldType::Text | FieldType::Object),
            }));
        }
    }
    tables
}

/// The properties that go away while records may have a value for them.
pub fn removals(tables: &[Table], before: &SettingsState, after: &SettingsState) -> Vec<Removal> {
    let (old, new) = (Properties::of(before), Properties::of(after));
    let rows = before.get(FIELDS).map_or(&[][..], Vec::as_slice);
    let mut removals = Vec::new();
    for field in &old.fields {
        if new.field(field.id).is_some() {
            continue;
        }
        let staying = |table: &&Table| {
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
    removals
}

/// The properties that are to have a single value.
pub fn corrections(
    tables: &[Table],
    before: &SettingsState,
    after: &SettingsState,
) -> Vec<Correction> {
    let (old, new) = (Properties::of(before), Properties::of(after));
    let single = |field: &&Field| {
        let after = new.field(field.id);
        field.multiple && after.is_some_and(|after| !after.multiple)
    };
    let fields = old.fields.iter().filter(single);
    fields
        .map(|field| {
            let counts = tables
                .iter()
                .filter_map(|table| old.several(table, field.id));
            Correction::several_values(field.id, counts.collect())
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

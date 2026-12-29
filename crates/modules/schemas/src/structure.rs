//! The columns that go with the properties of the tables, for the versions of
//! the settings.

use crm_kernel::{Held, Kept, Removal, SettingsState, quoted};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::Table;
use crate::model::FieldType;

#[derive(Deserialize)]
struct Schema {
    id: Uuid,
    target: Option<String>,
}

#[derive(Deserialize)]
struct Field {
    id: Uuid,
    schema_id: Uuid,
    key: String,
    column_name: Option<String>,
    #[serde(rename = "type")]
    field_type: FieldType,
    multiple: bool,
    nested_schema_id: Option<Uuid>,
}

const SCHEMAS: &str = "schemas.schemas";
const FIELDS: &str = "schemas.fields";

pub fn changes(tables: &[Table], before: &SettingsState, after: &SettingsState) -> Vec<String> {
    let (old, new) = (columns(tables, before), columns(tables, after));
    let gone = old
        .iter()
        .filter(|(table, column, _)| !new.iter().any(|(t, c, _)| t == table && c == column))
        .map(|(table, column, _)| format!("ALTER TABLE {table} DROP COLUMN \"{column}\";"));
    let added = new
        .iter()
        .filter(|(table, column, _)| !old.iter().any(|(t, c, _)| t == table && c == column))
        .map(|(table, column, kind)| {
            format!("ALTER TABLE {table} ADD COLUMN \"{column}\" {kind};")
        });
    gone.chain(added).collect()
}

pub fn free_columns(table: &Table, settings: &SettingsState) -> Vec<String> {
    let fields = extended(std::slice::from_ref(table), settings);
    let free = |field: &Field| matches!(field.field_type, FieldType::Text | FieldType::Object);
    let fields = fields.into_iter().map(|(_, field)| field).filter(free);
    fields.filter_map(|field| field.column_name).collect()
}

/// Table, name and type of each column.
fn columns(tables: &[Table], state: &SettingsState) -> Vec<(&'static str, String, String)> {
    let column = |(table, field): (&'static str, Field)| {
        let kind = crate::values::column_type(field.field_type, field.multiple);
        Some((table, field.column_name?, kind))
    };
    let fields = extended(tables, state);
    fields.into_iter().filter_map(column).collect()
}

/// The properties of these tables, with the name of the table.
fn extended(tables: &[Table], state: &SettingsState) -> Vec<(&'static str, Field)> {
    let schemas: Vec<Schema> = read(state, SCHEMAS);
    let fields: Vec<Field> = read(state, FIELDS);
    let owned = |field: Field| {
        let schema = schemas.iter().find(|schema| schema.id == field.schema_id)?;
        let target = schema.target.as_deref()?;
        let table = tables.iter().find(|table| table.target == target)?;
        Some((table.name, field))
    };
    fields.into_iter().filter_map(owned).collect()
}

/// The properties that go away while records may have a value for them.
pub fn removals(tables: &[Table], before: &SettingsState, after: &SettingsState) -> Vec<Removal> {
    let old: Vec<Field> = read(before, FIELDS);
    let new: Vec<Field> = read(after, FIELDS);
    let stays = |field: &Field| new.iter().any(|other| other.id == field.id);
    let rows = before.get(FIELDS).map_or(&[][..], Vec::as_slice);
    let mut removals = Vec::new();
    for (table, field) in extended(tables, before) {
        let Some(column) = field.column_name.clone() else {
            continue;
        };
        if !stays(&field) {
            // Its values go with its column.
            let removal = row(rows, field.id).and_then(|row| Removal::new(row, Held::Value));
            removals.extend(removal.map(|removal| {
                let count = format!("SELECT count(*) FROM {table} WHERE \"{column}\" IS NOT NULL");
                (field.id, removal.used(count))
            }));
            continue;
        }
        // What goes away inside a structure that stays.
        let mut left: Vec<(Vec<String>, Vec<Uuid>)> = field
            .nested_schema_id
            .map(|schema| (Vec::new(), vec![schema]))
            .into_iter()
            .collect();
        while let Some((path, schemas)) = left.pop() {
            for inner in old.iter().filter(|f| schemas.last() == Some(&f.schema_id)) {
                let path = [&path[..], std::slice::from_ref(&inner.key)].concat();
                if stays(inner) {
                    if let Some(next) = inner.nested_schema_id.filter(|s| !schemas.contains(s)) {
                        left.push((path, [&schemas[..], &[next]].concat()));
                    }
                    continue;
                }
                let place = removals.iter().position(|(id, _)| *id == inner.id);
                let place = place.or_else(|| {
                    let removal = Removal::new(row(rows, inner.id)?, Held::Value)?;
                    removals.push((inner.id, removal));
                    Some(removals.len() - 1)
                });
                let Some(place) = place else { continue };
                let (id, removal) = removals.swap_remove(place);
                removals.push((id, inside(removal, table, &column, &path)));
            }
        }
    }
    let keep = |(id, removal): (Uuid, Removal)| match kept(before, after, id) {
        Some(rows) => removal.keeping(rows),
        None => removal,
    };
    removals.into_iter().map(keep).collect()
}

fn inside(removal: Removal, table: &str, column: &str, path: &[String]) -> Removal {
    // Keys are in [a-z0-9_]. A list on the way is gone through.
    let place: String = path.iter().map(|key| format!(".\"{key}\"")).collect();
    let filled = format!(
        "jsonb_path_exists(\"{column}\", {})",
        quoted(&format!("${place}"))
    );
    let keys: Vec<_> = path.iter().map(|key| quoted(key)).collect();
    let keys = keys.join(", ");
    removal
        .used(format!("SELECT count(*) FROM {table} WHERE {filled}"))
        .erase(format!(
            "UPDATE {table} SET \"{column}\" = schemas.without(\"{column}\", ARRAY[{keys}])
             WHERE {filled};"
        ))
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

fn read<T: for<'a> Deserialize<'a>>(state: &SettingsState, table: &str) -> Vec<T> {
    let rows = state.get(table).map_or(&[][..], Vec::as_slice);
    let read = |row: &Value| T::deserialize(row).ok();
    rows.iter().filter_map(read).collect()
}

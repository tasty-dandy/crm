//! The columns that go with the properties of the tables, for the versions of
//! the settings.

use crm_kernel::SettingsState;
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
    schema_id: Uuid,
    column_name: Option<String>,
    #[serde(rename = "type")]
    field_type: FieldType,
    multiple: bool,
}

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
    let schemas: Vec<Schema> = read(state, "schemas.schemas");
    let fields: Vec<Field> = read(state, "schemas.fields");
    let owned = |field: Field| {
        let schema = schemas.iter().find(|schema| schema.id == field.schema_id)?;
        let target = schema.target.as_deref()?;
        let table = tables.iter().find(|table| table.target == target)?;
        Some((table.name, field))
    };
    fields.into_iter().filter_map(owned).collect()
}

fn read<T: for<'a> Deserialize<'a>>(state: &SettingsState, table: &str) -> Vec<T> {
    let rows = state.get(table).map_or(&[][..], Vec::as_slice);
    let read = |row: &Value| T::deserialize(row).ok();
    rows.iter().filter_map(read).collect()
}

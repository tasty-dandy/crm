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

/// Table, name and type of each column.
fn columns(tables: &[Table], state: &SettingsState) -> Vec<(&'static str, String, String)> {
    let schemas: Vec<Schema> = read(state, "schemas.schemas");
    let fields: Vec<Field> = read(state, "schemas.fields");
    let column = |field: Field| {
        let schema = schemas.iter().find(|schema| schema.id == field.schema_id)?;
        let target = schema.target.as_deref()?;
        let table = tables.iter().find(|table| table.target == target)?;
        let kind = crate::values::column_type(field.field_type, field.multiple);
        Some((table.name, field.column_name?, kind))
    };
    fields.into_iter().filter_map(column).collect()
}

fn read<T: for<'a> Deserialize<'a>>(state: &SettingsState, table: &str) -> Vec<T> {
    let rows = state.get(table).map_or(&[][..], Vec::as_slice);
    let read = |row: &Value| T::deserialize(row).ok();
    rows.iter().filter_map(read).collect()
}

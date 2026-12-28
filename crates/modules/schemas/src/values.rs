//! The values of the custom properties: each property is a column of the table
//! of the records, with a type of its own.

use chrono::{DateTime, Utc};
use crm_kernel::{Error, Result, TenantTx, history};
use serde_json::{Map, Value};
use sqlx::types::Json;
use sqlx::{AssertSqlSafe, Row};
use uuid::Uuid;

use crate::{Definition, Field, FieldType, Reason, Table, store};

// The name of a `Table` only comes from literals in the code. Keys and columns
// of the fields are made of [a-z0-9_]: see `FieldInput::validated`.
impl Table {
    /// The properties of these records, if the tenant defined some. None of
    /// their columns goes away until the end of the transaction.
    pub async fn definition(&self, tx: &mut TenantTx) -> Result<Option<Definition>> {
        sqlx::query(AssertSqlSafe(format!(
            "LOCK TABLE {} IN ACCESS SHARE MODE",
            self.name
        )))
        .execute(tx.conn())
        .await?;
        store::for_target(tx, self.target).await
    }

    /// Values of the active properties of a record, by property key.
    pub async fn read(
        &self,
        tx: &mut TenantTx,
        id: Uuid,
        definition: Option<&Definition>,
    ) -> Result<Map<String, Value>> {
        let columns: Vec<String> = columns(definition)
            .map(|(field, column)| format!("\"{column}\" AS \"{}\"", field.key))
            .collect();
        if columns.is_empty() {
            return Ok(Map::new());
        }
        let row = sqlx::query(AssertSqlSafe(format!(
            "SELECT to_jsonb(r) FROM (SELECT {} FROM {} WHERE id = $1) r",
            columns.join(", "),
            self.name
        )))
        .bind(id)
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)?;
        let Json(mut values): Json<Map<String, Value>> = row.try_get(0)?;
        values.retain(|_, value| !value.is_null());
        Ok(values)
    }

    /// The same at a past time, with the properties of that time.
    pub async fn read_at(
        &self,
        tx: &mut TenantTx,
        id: Uuid,
        at: DateTime<Utc>,
    ) -> Result<Map<String, Value>> {
        let keys = store::active_columns_at(tx, self.target, at).await?;
        let row: Option<Map<String, Value>> = history::row_at(tx, self.name, id, at).await?;
        let mut row = row.unwrap_or_default();
        Ok(keys
            .into_iter()
            .filter_map(|(column, key)| Some((key, row.remove(&column)?)))
            .filter(|(_, value)| !value.is_null())
            .collect())
    }

    /// Writes the values that differ from the current ones, and only those.
    /// Values of archived properties are left untouched, so that restoring a
    /// property brings them back.
    pub async fn save(
        &self,
        tx: &mut TenantTx,
        id: Uuid,
        definition: Option<&Definition>,
        extended: &Map<String, Value>,
        current: &Map<String, Value>,
    ) -> Result<()> {
        let changes: Vec<String> = columns(definition)
            .filter(|(field, _)| extended.get(&field.key) != current.get(&field.key))
            .map(|(field, column)| format!("\"{column}\" = {}", typed(field)))
            .collect();
        if changes.is_empty() {
            return Ok(());
        }
        sqlx::query(AssertSqlSafe(format!(
            "UPDATE {} SET {} WHERE id = $1",
            self.name,
            changes.join(", ")
        )))
        .bind(id)
        .bind(Json(extended))
        .execute(tx.conn())
        .await?;
        Ok(())
    }
}

/// The active properties, with their column.
fn columns(definition: Option<&Definition>) -> impl Iterator<Item = (&Field, &str)> {
    definition
        .into_iter()
        .flat_map(Definition::active_fields)
        .filter_map(|field| Some((field, field.column_name.as_deref()?)))
}

/// Type of the column of a property.
pub(crate) fn column_type(field_type: FieldType, multiple: bool) -> String {
    let list = if multiple && field_type != FieldType::Object {
        "[]"
    } else {
        ""
    };
    format!("{}{list}", base_type(field_type))
}

fn base_type(field_type: FieldType) -> &'static str {
    match field_type {
        FieldType::Text | FieldType::Choice => "text",
        FieldType::Number => "numeric",
        FieldType::Boolean => "boolean",
        FieldType::Date => "date",
        // A structure, or a list of them.
        FieldType::Object => "jsonb",
    }
}

/// Takes the value of a property from the JSON object $2, NULL without one.
fn typed(field: &Field) -> String {
    let (key, base) = (&field.key, base_type(field.field_type));
    if field.field_type == FieldType::Object {
        format!("$2::jsonb -> '{key}'")
    } else if field.multiple {
        format!(
            "(SELECT array_agg(item::{base} ORDER BY rank)
              FROM jsonb_array_elements_text($2::jsonb -> '{key}')
                  WITH ORDINALITY items (item, rank))"
        )
    } else {
        format!("($2::jsonb ->> '{key}')::{base}")
    }
}

/// Checks the values sent for a record: see [`Definition::validate`].
pub fn validate(
    definition: Option<&Definition>,
    values: &Map<String, Value>,
    current: &Map<String, Value>,
) -> Result<Map<String, Value>> {
    match definition {
        Some(definition) => definition.validate(values, current),
        None if values.is_empty() => Ok(Map::new()),
        None => Err(Error::invalid(Reason::NoCustomProperties).on("extended")),
    }
}

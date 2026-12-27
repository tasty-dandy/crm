//! The values of the custom properties, kept by each module in a table of its
//! own: one row per record and property.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use crm_kernel::{Error, Result, TenantTx, history};
use serde::Deserialize;
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::{Definition, Table, store};

// The names of a `Table` only come from literals in the code.
impl Table {
    /// The properties of these records, if the tenant defined some.
    pub async fn definition(&self, tx: &mut TenantTx) -> Result<Option<Definition>> {
        store::for_target(tx, self.target).await
    }

    /// Values of the active properties of a record, by property key.
    pub async fn read(
        &self,
        tx: &mut TenantTx,
        id: Uuid,
        definition: Option<&Definition>,
    ) -> Result<Map<String, Value>> {
        let Some(definition) = definition else {
            return Ok(Map::new());
        };
        let Self { values, owner, .. } = self;
        let rows: Vec<(Uuid, Value)> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT field_id, value FROM {values} WHERE {owner} = $1"
        )))
        .bind(id)
        .fetch_all(tx.conn())
        .await?;
        let mut values: HashMap<_, _> = rows.into_iter().collect();
        Ok(definition
            .active_fields()
            .filter_map(|field| Some((field.key.clone(), values.remove(&field.id)?)))
            .collect())
    }

    /// The same at a past time.
    pub async fn read_at(
        &self,
        tx: &mut TenantTx,
        id: Uuid,
        at: DateTime<Utc>,
    ) -> Result<Map<String, Value>> {
        #[derive(Deserialize)]
        struct PastValue {
            field_id: Uuid,
            value: Value,
        }
        let mut keys = store::active_keys_at(tx, self.target, at).await?;
        let values: Vec<PastValue> =
            history::children_at(tx, self.values, self.owner, id, at).await?;
        Ok(values
            .into_iter()
            .filter_map(|past| Some((keys.remove(&past.field_id)?, past.value)))
            .collect())
    }

    /// Writes the values that differ from the current ones, and only those:
    /// the history shows real changes. Values of archived properties are left
    /// untouched, so that restoring a property brings them back.
    pub async fn save(
        &self,
        tx: &mut TenantTx,
        id: Uuid,
        definition: Option<&Definition>,
        extended: &Map<String, Value>,
        current: &Map<String, Value>,
    ) -> Result<()> {
        let (mut removed, mut ids, mut values) = (Vec::new(), Vec::new(), Vec::new());
        for field in definition.iter().flat_map(|d| d.active_fields()) {
            match extended.get(&field.key) {
                value if value == current.get(&field.key) => {}
                Some(value) => {
                    ids.push(field.id);
                    values.push(value);
                }
                None => removed.push(field.id),
            }
        }
        let Self {
            values: table,
            owner,
            ..
        } = self;
        if !removed.is_empty() {
            sqlx::query(AssertSqlSafe(format!(
                "DELETE FROM {table} WHERE {owner} = $1 AND field_id = ANY($2)"
            )))
            .bind(id)
            .bind(removed)
            .execute(tx.conn())
            .await?;
        }
        if !ids.is_empty() {
            sqlx::query(AssertSqlSafe(format!(
                "INSERT INTO {table} ({owner}, field_id, value)
                 SELECT $1, * FROM unnest($2::uuid[], $3::jsonb[])
                 ON CONFLICT (tenant_id, {owner}, field_id) DO UPDATE SET value = EXCLUDED.value"
            )))
            .bind(id)
            .bind(ids)
            .bind(values)
            .execute(tx.conn())
            .await?;
        }
        Ok(())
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
        None => Err(Error::invalid(
            "extended : aucune propriété personnalisée n'est définie",
        )),
    }
}

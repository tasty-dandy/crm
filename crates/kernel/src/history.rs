//! Past states of the tables, as saved by the database at each change.

use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use serde_json::Value;
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::masks::Masks;
use crate::{Result, TenantTx};

/// A row as it was at the given time, or `None` if it did not exist. Some of its values are
/// only told in part: see [`crate::masks`].
///
/// `table` is a full name such as `accounts.accounts`. A column added to the
/// table since then is missing from the old state: `T` must accept it.
pub async fn row_at<T: DeserializeOwned>(
    tx: &mut TenantTx,
    table: &'static str,
    id: Uuid,
    at: DateTime<Utc>,
) -> Result<Option<T>> {
    let rows = select(tx, table, "h.row_id = $1::uuid", id, at).await?;
    let mut rows: Vec<T> = told(tx, table, rows).await?;
    Ok(rows.pop())
}

/// The same with its whole values, for what compares them and never tells them.
pub async fn whole_row_at(
    tx: &mut TenantTx,
    table: &'static str,
    id: Uuid,
    at: DateTime<Utc>,
) -> Result<Option<Value>> {
    let mut rows = select(tx, table, "h.row_id = $1::uuid", id, at).await?;
    Ok(rows.pop())
}

/// Rows that belonged to a record at the given time, sorted by id. `column` is
/// the parent column given to `kernel.track_table`.
pub async fn children_at<T: DeserializeOwned>(
    tx: &mut TenantTx,
    table: &'static str,
    column: &'static str,
    parent_id: Uuid,
    at: DateTime<Utc>,
) -> Result<Vec<T>> {
    let filter = format!("h.data ->> '{column}' = $1");
    let rows = select(tx, table, &filter, parent_id, at).await?;
    told(tx, table, rows).await
}

/// The same with their whole values, for what compares them and never tells them.
pub async fn whole_children_at(
    tx: &mut TenantTx,
    table: &'static str,
    column: &'static str,
    parent_id: Uuid,
    at: DateTime<Utc>,
) -> Result<Vec<Value>> {
    let filter = format!("h.data ->> '{column}' = $1");
    select(tx, table, &filter, parent_id, at).await
}

async fn told<T: DeserializeOwned>(
    tx: &mut TenantTx,
    table: &str,
    rows: Vec<Value>,
) -> Result<Vec<T>> {
    let masks = Masks::of(tx).await?;
    let rows = rows.into_iter().map(|mut row| {
        if let Value::Object(row) = &mut row {
            masks.hide(table, row);
        }
        Ok(serde_json::from_value(row)?)
    });
    rows.collect()
}

async fn select(
    tx: &mut TenantTx,
    table: &str,
    filter: &str,
    id: Uuid,
    at: DateTime<Utc>,
) -> Result<Vec<Value>> {
    // `table` and `filter` only come from literals in the code.
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT data FROM (
             SELECT DISTINCT ON (h.row_id) h.row_id, h.data, t.action
             FROM {table}_history h JOIN kernel.tracking t ON t.id = h.tracking_id
             WHERE {filter} AND t.occurred_at <= $2
             ORDER BY h.row_id, h.tracking_id DESC
         ) latest WHERE action <> 'delete' ORDER BY row_id"
    )))
    .bind(id.to_string())
    .bind(at)
    .fetch_all(tx.conn())
    .await?)
}

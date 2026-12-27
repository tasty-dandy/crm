//! Past states of the tables, as saved by the database at each change.

use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::{Result, TenantTx};

/// A row as it was at the given time, or `None` if it did not exist.
///
/// `table` is a full name such as `accounts.accounts`. A column added to the
/// table since then is missing from the old state: `T` must accept it.
pub async fn row_at<T: DeserializeOwned>(
    tx: &mut TenantTx,
    table: &'static str,
    id: Uuid,
    at: DateTime<Utc>,
) -> Result<Option<T>> {
    Ok(select(tx, table, "h.row_id = $1::uuid", id, at)
        .await?
        .into_iter()
        .next())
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
    select(tx, table, &filter, parent_id, at).await
}

async fn select<T: DeserializeOwned>(
    tx: &mut TenantTx,
    table: &str,
    filter: &str,
    id: Uuid,
    at: DateTime<Utc>,
) -> Result<Vec<T>> {
    // `table` and `filter` only come from literals in the code.
    let rows: Vec<serde_json::Value> = sqlx::query_scalar(AssertSqlSafe(format!(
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
    .await?;
    rows.into_iter()
        .map(|row| Ok(serde_json::from_value(row)?))
        .collect()
}

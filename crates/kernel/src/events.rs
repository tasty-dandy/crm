//! Journal of business facts ("account.created"...). It feeds the history of
//! each record, and is what future modules will react to.

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

use crate::{Result, TenantTx};

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Event {
    pub id: i64,
    pub occurred_at: DateTime<Utc>,
    pub actor: String,
    pub kind: String,
    pub entity_id: Uuid,
    pub payload: Value,
}

/// Records an event in the current transaction: it exists if and only if the
/// change it describes is committed.
pub async fn record(
    tx: &mut TenantTx,
    kind: &str,
    entity_id: Uuid,
    payload: &impl Serialize,
) -> Result<()> {
    let payload = serde_json::to_value(payload)?;
    let actor = tx.actor().to_owned();
    sqlx::query(
        "INSERT INTO kernel.events (actor, kind, entity_id, payload) VALUES ($1, $2, $3, $4)",
    )
    .bind(actor)
    .bind(kind)
    .bind(entity_id)
    .bind(payload)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Latest events of a record, newest first.
pub async fn history(tx: &mut TenantTx, entity_id: Uuid, limit: i64) -> Result<Vec<Event>> {
    Ok(sqlx::query_as(
        "SELECT id, occurred_at, actor, kind, entity_id, payload
         FROM kernel.events WHERE entity_id = $1 ORDER BY id DESC LIMIT $2",
    )
    .bind(entity_id)
    .bind(limit)
    .fetch_all(tx.conn())
    .await?)
}

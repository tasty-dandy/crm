//! Journal of business facts ("account.created"...). It feeds the history of
//! each record, and is what future modules will react to.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

use crate::{Result, TenantTx};

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Event {
    pub id: i64,
    pub operation_id: Uuid,
    pub occurred_at: DateTime<Utc>,
    pub actor: String,
    /// Name of the person, when the actor is one.
    pub actor_name: Option<String>,
    pub kind: String,
    /// Rows changed by the same operation, in order.
    #[sqlx(skip)]
    pub changes: Vec<Change>,
}

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Change {
    #[serde(skip)]
    operation_id: Uuid,
    pub table_name: String,
    pub row_id: Uuid,
    pub action: String,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

/// Records an event in the current transaction: it exists if and only if the
/// change it describes is committed. The content of the change needs not be
/// given: the database keeps it (see [`crate::history`]).
pub async fn record(tx: &mut TenantTx, kind: &str, entity_id: Uuid) -> Result<()> {
    sqlx::query(
        "INSERT INTO kernel.events (actor, kind, entity_id)
         VALUES (kernel.current_actor(), $1, $2)",
    )
    .bind(kind)
    .bind(entity_id)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Latest events of a record, newest first. `before` is the id of the last
/// event already read, to go further back.
pub async fn history(
    tx: &mut TenantTx,
    entity_id: Uuid,
    before: Option<i64>,
    limit: i64,
) -> Result<Vec<Event>> {
    let mut events: Vec<Event> = sqlx::query_as(
        "SELECT e.id, e.operation_id, e.occurred_at, e.actor, u.name AS actor_name, e.kind
         FROM kernel.events e LEFT JOIN kernel.users u ON e.actor = 'user:' || u.id
         WHERE e.entity_id = $1 AND ($2::bigint IS NULL OR e.id < $2)
         ORDER BY e.id DESC LIMIT $3",
    )
    .bind(entity_id)
    .bind(before)
    .bind(limit)
    .fetch_all(tx.conn())
    .await?;

    let operations: Vec<Uuid> = events.iter().map(|event| event.operation_id).collect();
    let changes: Vec<Change> = sqlx::query_as(
        "SELECT operation_id, table_name, row_id, action, before, after
         FROM kernel.changes($1) ORDER BY tracking_id",
    )
    .bind(operations)
    .fetch_all(tx.conn())
    .await?;
    let mut by_operation: HashMap<Uuid, Vec<Change>> = HashMap::new();
    for change in changes {
        by_operation
            .entry(change.operation_id)
            .or_default()
            .push(change);
    }
    for event in &mut events {
        event.changes = by_operation.remove(&event.operation_id).unwrap_or_default();
    }
    Ok(events)
}

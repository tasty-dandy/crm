//! What happened to a record, as shown to people.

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
    /// Who was at the origin, when the actor is the system: it reacted to what
    /// they did.
    pub origin: Option<String>,
    pub origin_name: Option<String>,
    pub kind: String,
    /// What the same operation changed in the record: its row and those of its
    /// parts, in order.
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

/// Latest events of a record, newest first. `before` is the id of the last
/// event already read, to go further back.
pub async fn history(
    tx: &mut TenantTx,
    entity_id: Uuid,
    before: Option<i64>,
    limit: i64,
) -> Result<Vec<Event>> {
    let mut events: Vec<Event> = sqlx::query_as(
        "SELECT e.id, e.operation_id, e.occurred_at, e.actor, u.name AS actor_name, e.kind,
                e.root_actor AS origin, o.name AS origin_name
         FROM kernel.events e
             LEFT JOIN kernel.members u ON e.actor = 'user:' || u.user_id
             LEFT JOIN kernel.members o ON e.root_actor = 'user:' || o.user_id
         WHERE e.entity_id = $1 AND ($2::bigint IS NULL OR e.id < $2)
         ORDER BY e.id DESC LIMIT $3",
    )
    .bind(entity_id)
    .bind(before)
    .bind(limit)
    .fetch_all(tx.conn())
    .await?;

    let operations: Vec<Uuid> = events.iter().map(|event| event.operation_id).collect();
    let changes = changes_of(tx, &operations).await?;
    let mut by_operation: HashMap<Uuid, Vec<Change>> = HashMap::new();
    for change in changes {
        by_operation
            .entry(change.operation_id)
            .or_default()
            .push(change);
    }
    for event in &mut events {
        let changes = by_operation.remove(&event.operation_id).unwrap_or_default();
        event.changes = about(entity_id, changes);
    }
    Ok(events)
}

/// Those of a record. One operation may change many of them, of other types
/// too, such as when all those of someone get another person in charge: whoever
/// reads one of them may not be allowed to see the others.
fn about(record: Uuid, changes: Vec<Change>) -> Vec<Change> {
    let own = changes.iter().find(|change| change.row_id == record);
    let table = own.map(|change| change.table_name.clone());
    let id = Value::String(record.to_string());
    let is_part = |change: &Change| {
        let rows = [&change.before, &change.after];
        let mut rows = rows.into_iter().flatten().filter_map(Value::as_object);
        // Another record of the same table may name it too.
        Some(&change.table_name) != table.as_ref() && rows.any(|row| row.values().any(|v| *v == id))
    };
    changes
        .into_iter()
        .filter(|change| change.row_id == record || is_part(change))
        .collect()
}

/// Rows changed by some operations, in order.
pub(super) async fn changes_of(tx: &mut TenantTx, operations: &[Uuid]) -> Result<Vec<Change>> {
    Ok(sqlx::query_as(
        "SELECT operation_id, table_name, row_id, action, before, after
         FROM kernel.changes($1) ORDER BY tracking_id",
    )
    .bind(operations)
    .fetch_all(tx.conn())
    .await?)
}

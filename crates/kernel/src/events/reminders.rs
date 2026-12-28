//! Events asked for later: "in 3 days, if nothing moved".

use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

use super::{EventType, SYSTEM, lock_object};
use crate::{Result, TenantTx};

/// Asks for an event at a date, provided the current transaction is committed.
/// Returns what [`cancel_reminder`] needs, which is also the id of the event.
///
/// `data` is given back with the event. It stays in the journal, which nobody
/// can change: put ids there, never personal data.
pub async fn remind(
    tx: &mut TenantTx,
    event: EventType,
    object_id: Uuid,
    due_at: DateTime<Utc>,
    data: Value,
) -> Result<Uuid> {
    let id = Uuid::now_v7();
    // A real wait breaks a chain: something asked again every week is not two
    // processes answering each other. An immediate reminder does not.
    sqlx::query(
        "INSERT INTO kernel.reminders (id, due_at, kind, version, object_id, data,
                                       cause_id, root_id, depth, root_actor)
         SELECT $1, $2, $3, $4, $5, $6, c.uid, COALESCE(c.root_id, c.uid),
                CASE WHEN $2 < now() + interval '1 minute' THEN COALESCE(c.depth + 1, 0) ELSE 0 END,
                COALESCE(c.root_actor, c.actor, kernel.current_actor())
         FROM (SELECT) one LEFT JOIN kernel.events c ON c.uid = kernel.current_cause()",
    )
    .bind(id)
    .bind(due_at)
    .bind(event.name)
    .bind(event.version)
    .bind(object_id)
    .bind(data)
    .execute(tx.conn())
    .await?;
    Ok(id)
}

/// Does nothing if the reminder is already gone or cancelled.
pub async fn cancel_reminder(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    sqlx::query("DELETE FROM kernel.reminders WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Records the event of the oldest reminder due. Returns whether there was one.
pub(super) async fn fire_next(tx: &mut TenantTx) -> Result<bool> {
    // One at a time, or two programs could swap those of a same object.
    let free: bool = sqlx::query_scalar(
        "SELECT pg_try_advisory_xact_lock(hashtextextended('kernel.reminders:' || $1, 0))",
    )
    .bind(tx.tenant_id().to_string())
    .fetch_one(tx.conn())
    .await?;
    if !free {
        return Ok(false);
    }
    let next: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, object_id FROM kernel.reminders WHERE due_at <= now()
         ORDER BY due_at, id LIMIT 1 FOR UPDATE SKIP LOCKED",
    )
    .fetch_optional(tx.conn())
    .await?;
    let Some((id, object_id)) = next else {
        return Ok(false);
    };
    lock_object(tx, object_id).await?;
    sqlx::query(
        "WITH due AS (DELETE FROM kernel.reminders WHERE id = $1 RETURNING *)
         INSERT INTO kernel.events (uid, actor, kind, entity_id, version, payload, tracking_id,
                                    cause_id, root_id, depth, root_actor)
         SELECT id, $2, kind, object_id, version, data,
                (SELECT last_value FROM kernel.tracking_id_seq),
                cause_id, root_id, depth, root_actor
         FROM due",
    )
    .bind(id)
    .bind(SYSTEM)
    .execute(tx.conn())
    .await?;
    Ok(true)
}

//! Events asked for later: "in 3 days, if nothing moved".

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use super::{BUSINESS, EventType, SYSTEM, SentEvent, lock_object};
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
        "INSERT INTO kernel.reminders (id, due_at, kind, version, object_id, object_type, data,
                                       cause_id, root_id, depth, root_actor)
         SELECT $1, $2, $3, $4, $5, split_part($3, '.', 1), $6, c.uid, COALESCE(c.root_id, c.uid),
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

/// What a rule asks for about a record.
#[derive(Clone, Copy, Debug)]
pub struct Planned<'a> {
    /// Id of the rule: a setting of a module.
    pub rule_id: Uuid,
    /// The record, and its type.
    pub record: (&'a str, Uuid),
    /// Key of the event of the tenant that leaves.
    pub event: &'a str,
}

/// Plans the event of a rule about a record, or moves it: there is one at most. Its
/// module decides whether it leaves when it is due: see [`crate::Module::depart`].
pub async fn plan(tx: &mut TenantTx, planned: &Planned<'_>, due_at: DateTime<Utc>) -> Result<()> {
    let kind = format!("{BUSINESS}.{}", planned.event);
    hold(tx, planned.rule_id, planned.record, &kind, due_at).await
}

/// Something that a module began about a record goes on at this date, unless [`unplan`]
/// takes it back. `record`: its type, and its id. `id`: what waits, that [`crate::Module::depart`] receives as the rule
/// when it is due. `kind` says what it is. No event is recorded.
pub async fn pause(
    tx: &mut TenantTx,
    id: Uuid,
    record: (&str, Uuid),
    kind: &str,
    due_at: DateTime<Utc>,
) -> Result<()> {
    hold(tx, id, record, kind, due_at).await
}

async fn hold(
    tx: &mut TenantTx,
    rule_id: Uuid,
    (object, object_id): (&str, Uuid),
    kind: &str,
    due_at: DateTime<Utc>,
) -> Result<()> {
    // Chains are told as in `remind`.
    sqlx::query(
        "INSERT INTO kernel.reminders AS r (id, due_at, kind, version, object_id, object_type, data,
                                            rule_id, cause_id, root_id, depth, root_actor)
         SELECT $1, $2, $3, 1, $4, $6, '{}', $5, c.uid, COALESCE(c.root_id, c.uid),
                CASE WHEN $2 < now() + interval '1 minute' THEN COALESCE(c.depth + 1, 0) ELSE 0 END,
                COALESCE(c.root_actor, c.actor, kernel.current_actor())
         FROM (SELECT) one LEFT JOIN kernel.events c ON c.uid = kernel.current_cause()
         ON CONFLICT (rule_id, object_id) WHERE rule_id IS NOT NULL DO UPDATE
             SET due_at = EXCLUDED.due_at, kind = EXCLUDED.kind,
                 object_type = EXCLUDED.object_type, cause_id = EXCLUDED.cause_id,
                 root_id = EXCLUDED.root_id, depth = EXCLUDED.depth,
                 root_actor = EXCLUDED.root_actor",
    )
    .bind(Uuid::now_v7())
    .bind(due_at)
    .bind(kind)
    .bind(object_id)
    .bind(rule_id)
    .bind(object)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Nothing leaves any more for this rule about this record.
pub async fn unplan(tx: &mut TenantTx, rule_id: Uuid, object_id: Uuid) -> Result<()> {
    sqlx::query("DELETE FROM kernel.reminders WHERE rule_id = $1 AND object_id = $2")
        .bind(rule_id)
        .bind(object_id)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// What these rules planned for a record is for another one from now on.
pub async fn plan_for(tx: &mut TenantTx, rules: &[Uuid], from: Uuid, to: Uuid) -> Result<()> {
    sqlx::query(
        "UPDATE kernel.reminders SET object_id = $3 WHERE rule_id = ANY ($1) AND object_id = $2",
    )
    .bind(rules)
    .bind(from)
    .bind(to)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// What a rule planned, now due.
#[derive(Clone, Copy, Debug)]
pub struct Due {
    /// Also the id of the event once it is sent.
    id: Uuid,
    pub rule_id: Uuid,
    pub object_id: Uuid,
}

/// Sends the event that was planned, about its record, whose type is given: it leaves the
/// agenda and enters the journal at once.
pub async fn depart(tx: &mut TenantTx, due: &Due, object: &str, content: &SentEvent) -> Result<()> {
    lock_object(tx, due.object_id).await?;
    let sent = sqlx::query(
        "WITH due AS (DELETE FROM kernel.reminders WHERE id = $1 RETURNING *)
         INSERT INTO kernel.events (uid, actor, kind, entity_id, entity_type, version, payload,
                                    tracking_id, cause_id, root_id, depth, root_actor)
         SELECT id, $2, kind, object_id, $3, version, $4,
                (SELECT last_value FROM kernel.tracking_id_seq),
                cause_id, root_id, depth, root_actor
         FROM due",
    )
    .bind(due.id)
    .bind(SYSTEM)
    .bind(object)
    .bind(serde_json::to_value(content)?)
    .execute(tx.conn())
    .await?;
    // It was planned again since: this one is not there any more.
    match sent.rows_affected() {
        0 => Err(crate::Error::NotFound),
        _ => Ok(()),
    }
}

/// While the settings change, the rules wait: the records are locked, and nothing could
/// follow from what would leave.
pub(super) const READY: &str = "(rule_id IS NULL OR NOT EXISTS (
    SELECT FROM kernel.settings_lock WHERE batch IS NOT NULL OR update_id IS NOT NULL))";

/// Whether the rules wait: see [`READY`].
pub(super) async fn is_held(tx: &mut TenantTx) -> Result<bool> {
    let sql = "SELECT EXISTS (SELECT FROM kernel.settings_lock
                              WHERE batch IS NOT NULL OR update_id IS NOT NULL)";
    Ok(sqlx::query_scalar(sql).fetch_one(tx.conn()).await?)
}

/// Whether the settings are being replaced.
pub(super) async fn is_paused(tx: &mut TenantTx) -> Result<bool> {
    Ok(
        sqlx::query_scalar("SELECT update_id IS NOT NULL FROM kernel.settings_lock")
            .fetch_one(tx.conn())
            .await?,
    )
}

/// The same, or someone is changing the settings of this copy: its records are locked.
pub(super) async fn is_changing(tx: &mut TenantTx) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT batch IS NOT NULL OR update_id IS NOT NULL FROM kernel.settings_lock",
    )
    .fetch_one(tx.conn())
    .await?)
}

/// Records the event of the oldest reminder due. Returns whether there was one.
pub(super) async fn fire_next(tx: &mut TenantTx) -> Result<bool> {
    // One at a time, or two programs could swap those of a same object.
    let free: bool = sqlx::query_scalar(
        "SELECT pg_try_advisory_xact_lock(hashtextextended('kernel.reminders', 0))",
    )
    .fetch_one(tx.conn())
    .await?;
    if !free {
        return Ok(false);
    }
    let next: Option<(Uuid, Uuid, Option<Uuid>)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT id, object_id, rule_id FROM kernel.reminders WHERE due_at <= now() AND {READY}
         ORDER BY due_at, id LIMIT 1"
    )))
    .fetch_optional(tx.conn())
    .await?;
    let Some((id, object_id, rule_id)) = next else {
        return Ok(false);
    };
    if let Some(rule_id) = rule_id {
        // Its row is not locked first: whoever moves it has the lock of the module already.
        let due = Due {
            id,
            rule_id,
            object_id,
        };
        follow_rule(tx, &due).await?;
        return Ok(true);
    }
    // Someone may be cancelling it.
    let locked = "SELECT id FROM kernel.reminders WHERE id = $1 FOR UPDATE SKIP LOCKED";
    let locked: Option<Uuid> = sqlx::query_scalar(locked)
        .bind(id)
        .fetch_optional(tx.conn())
        .await?;
    if locked.is_none() {
        return Ok(false);
    }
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

/// Has the module of a rule send its event, or not. One in trouble does not keep the
/// others waiting.
async fn follow_rule(tx: &mut TenantTx, due: &Due) -> Result<()> {
    sqlx::query("SAVEPOINT departure")
        .execute(tx.conn())
        .await?;
    match ask_modules(tx, due).await {
        Ok(()) => {
            // Whatever the module did, what was due is over.
            sqlx::query("DELETE FROM kernel.reminders WHERE id = $1 AND due_at <= now()")
                .bind(due.id)
                .execute(tx.conn())
                .await?;
        }
        Err(error) => {
            tracing::error!(?error, ?due, "a planned event did not leave");
            sqlx::query("ROLLBACK TO SAVEPOINT departure")
                .execute(tx.conn())
                .await?;
            sqlx::query(
                "UPDATE kernel.reminders SET due_at = now() + interval '10 minutes' WHERE id = $1",
            )
            .bind(due.id)
            .execute(tx.conn())
            .await?;
        }
    }
    Ok(())
}

async fn ask_modules(tx: &mut TenantTx, due: &Due) -> Result<()> {
    let settings = tx.settings();
    for module in settings.modules() {
        if module.depart(tx, due).await? {
            break;
        }
    }
    Ok(())
}

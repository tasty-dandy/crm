//! Journal of business facts (`account.created`...). It feeds the history of
//! each record, and is what modules react to.
//!
//! - A module declares what can happen in [`crate::Module::objects`], and
//!   calls [`record`] next to each change. The database refuses a change
//!   without an event.
//! - A module that wants to react declares a [`Listener`]: it receives each
//!   event once the change is saved, in a transaction of its own.
//! - An event can be asked for later: see [`remind`], and [`plan`] for the rules that a
//!   tenant sets.
//! - A tenant makes events of its own, with fields: see [`send`].
//! - What other programs send makes one too, that nothing reacts to: see [`receive`].

mod awaited;
mod blockages;
mod business;
mod catalogue;
mod coming;
mod dispatch;
mod failures;
mod history;
mod identifiers;
mod incoming;
mod journal;
mod looks;
mod occurrence;
mod processing;
mod queues;
mod reminders;
mod replaying;
mod retention;
mod versions;

use serde_json::{Value, json};
use uuid::Uuid;

use crate::acts::Acts;
use crate::db::SystemTx;
use crate::{Context, Error, Reason, Result, TenantTx};

pub use awaited::{awaited, check_sending};
pub use business::{BUSINESS, ModuleTold, Sent, SentEvent, SentField, is_sent, send, sent};
pub(crate) use catalogue::link_of;
pub use catalogue::{
    BoxFuture, Catalogue, Column, EventType, Links, ListKey, ObjectType, Part, Properties,
    PropertyColumns, names,
};
pub use coming::{Coming, Told};
pub(crate) use dispatch::register;
pub use dispatch::{CalledOut, Dispatcher, Listener, Running, is_waiting, retry_in};
pub(crate) use failures::routes;
pub use history::{
    Brought, ByProgram, Change, Event, Origin, Source, Together, by_program, changed_after,
    changed_apart, changes, happened_since, history, history_of, history_page, origins,
};
pub use identifiers::{
    Identifier, MAX_FULL_IDENTIFIER, MAX_IDENTIFIER, NotNow, identify, last_received,
    methods_received, rehearse,
};
pub use incoming::{
    FIELDS, FIELDS as MESSAGE_FIELDS, Fault, INCOMING, Identifying, IncomingError, Known, Message,
    OffVersion, StepFailure, StepSimilar, StepWarning, StepWarnings, VersionFrom, Wrong,
    is_unreadable, receive,
};
pub use journal::Title;
pub(crate) use journal::{FieldChange, Linked, Named, block_titles, title};
pub(crate) use looks::Looks;
pub use occurrence::{Occurrence, Related};
pub use processing::{Processing, Received};
pub use queues::Expected;
pub use reminders::{Due, Planned, cancel_reminder, depart, pause, plan, plan_for, remind, unplan};
pub use replaying::{Checked, Former};
pub use retention::{
    Judged, Keeping, MarksChange, MessageEnd, MessagesTouched, Methods, Personal, Place,
    RetentionDone, RetentionTold, Step, ToJudge, Touched, handle_due, judge, judge_dates,
    judge_left, sent as message_sent, take_care, to_judge, touched, versions_known,
};
pub(crate) use retention::{clean, forget};
pub use versions::{VersionReceived, versions_received};

/// Who does what no person asked for directly.
pub(crate) const SYSTEM: &str = "system";

/// Who changes what is worked out from other records. Workflows and other programs are told, but
/// the history of a record is not filled with it: it has the value, at any time.
pub const WORKED_OUT: &str = "system:worked_out";

/// Longest chain of events leading to one another. Beyond, the last one is set
/// aside: two processes are answering each other without end.
pub const MAX_CHAIN: i32 = 20;

/// What the events that name this object among others contain.
fn about(id: Uuid) -> Value {
    json!([{ "id": id }])
}

/// Records an event in the current transaction: it exists if and only if the
/// change it describes is committed. Does nothing if nothing changed.
///
/// The content of the change needs not be given: the database keeps it.
pub async fn record(tx: &mut TenantTx, event: EventType, object_id: Uuid) -> Result<()> {
    record_about(tx, event, object_id, &[]).await
}

/// The same with the other objects concerned, and their type.
pub async fn record_about(
    tx: &mut TenantTx,
    event: EventType,
    object_id: Uuid,
    related: &[(&str, Uuid)],
) -> Result<()> {
    lock_object(tx, object_id).await?;
    let related: Value = related
        .iter()
        .map(|(object_type, id)| json!({ "type": object_type, "id": id }))
        .collect();
    sqlx::query(
        "INSERT INTO kernel.events (actor, kind, entity_id, version, related, tracking_id,
                                    cause_id, root_id, depth, root_actor)
         SELECT kernel.current_actor(), $1, $2, $3, $4,
                (SELECT last_value FROM kernel.tracking_id_seq),
                c.uid, COALESCE(c.root_id, c.uid), COALESCE(c.depth + 1, 0),
                COALESCE(c.root_actor, c.actor)
         FROM (SELECT) one LEFT JOIN kernel.events c ON c.uid = kernel.current_cause()
         WHERE EXISTS (SELECT FROM kernel.tracking t
                       WHERE t.operation_id = kernel.current_operation())",
    )
    .bind(event.name)
    .bind(object_id)
    .bind(event.version)
    .bind(related)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// What tells the last event of this object from any other, when this transaction recorded
/// it: what comes of it later can [`follow`] it.
pub async fn recorded(tx: &mut TenantTx, object: Uuid) -> Result<Uuid> {
    Ok(sqlx::query_scalar(
        "SELECT uid FROM kernel.events
         WHERE entity_id = $1 AND operation_id = kernel.current_operation()
         ORDER BY id DESC LIMIT 1",
    )
    .bind(object)
    .fetch_one(tx.conn())
    .await?)
}

/// The same, when this transaction may not have recorded any.
pub async fn just_recorded(tx: &mut TenantTx, object: Uuid) -> Result<Option<Uuid>> {
    Ok(sqlx::query_scalar(
        "SELECT uid FROM kernel.events
         WHERE entity_id = $1 AND operation_id = kernel.current_operation()
         ORDER BY id DESC LIMIT 1",
    )
    .bind(object)
    .fetch_optional(tx.conn())
    .await?)
}

/// The same event for many objects changed at once.
pub async fn record_all(tx: &mut TenantTx, event: EventType, objects: &[Uuid]) -> Result<()> {
    if objects.is_empty() {
        return Ok(());
    }
    // One lock instead of one for each object: PostgreSQL only has a few
    // thousand. See `lock_object`.
    sqlx::query("LOCK TABLE kernel.events IN SHARE ROW EXCLUSIVE MODE")
        .execute(tx.conn())
        .await?;
    sqlx::query(
        "INSERT INTO kernel.events (actor, kind, entity_id, version, related, tracking_id,
                                    cause_id, root_id, depth, root_actor)
         SELECT kernel.current_actor(), $1, object.id, $3, '[]',
                (SELECT last_value FROM kernel.tracking_id_seq),
                c.uid, COALESCE(c.root_id, c.uid), COALESCE(c.depth + 1, 0),
                COALESCE(c.root_actor, c.actor)
         FROM unnest($2::uuid[]) object (id)
              LEFT JOIN kernel.events c ON c.uid = kernel.current_cause()",
    )
    .bind(event.name)
    .bind(objects)
    .bind(event.version)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Who was doing something when the system reacted to it: see [`react`].
#[must_use = "whoever asked would keep the rights of the system"]
pub struct Asking {
    ctx: Context,
    actor: Option<String>,
    cause: Option<String>,
    acts: Acts,
}

/// What this transaction does from now on is a reaction to the last event of this object,
/// that it just recorded: the system does it, with every right, on behalf of this
/// listener. Who did the event stays at the origin. Until [`Asking::again`].
pub async fn react(tx: &mut TenantTx, listener: &str, object: Uuid) -> Result<Asking> {
    let (actor, cause): (Option<String>, Option<String>) = sqlx::query_as(
        "SELECT current_setting('app.actor', true), current_setting('app.cause_id', true)",
    )
    .fetch_one(tx.conn())
    .await?;
    let as_system = format!("{SYSTEM}:{listener}");
    sqlx::query(
        "SELECT set_config('app.actor', $1, true), set_config('app.cause_id', uid::text, true)
         FROM kernel.events
         WHERE entity_id = $2 AND operation_id = kernel.current_operation()
         ORDER BY id DESC LIMIT 1",
    )
    .bind(&as_system)
    .bind(object)
    .fetch_one(tx.conn())
    .await?;
    let system = Context::unrestricted(tx.tenant_id(), as_system);
    let ctx = tx.asked_by(system);
    let acts = std::mem::take(&mut tx.acts);
    Ok(Asking {
        ctx,
        actor,
        cause,
        acts,
    })
}

impl Asking {
    /// Whoever asked goes on. `done`: what came of the reaction. The settings of a
    /// transaction that failed go away with it.
    pub async fn again<T>(self, tx: &mut TenantTx, done: Result<T>) -> Result<T> {
        tx.asked_by(self.ctx);
        tx.acts = self.acts;
        let done = done?;
        sqlx::query(
            "SELECT set_config('app.actor', $1, true), set_config('app.cause_id', $2, true)",
        )
        .bind(self.actor.unwrap_or_default())
        .bind(self.cause.unwrap_or_default())
        .execute(tx.conn())
        .await?;
        Ok(done)
    }
}

/// The last event that this transaction reacts to, to go on later in another one: see
/// [`follow`].
pub async fn cause(tx: &mut TenantTx) -> Result<Option<Uuid>> {
    Ok(sqlx::query_scalar("SELECT kernel.current_cause()")
        .fetch_one(tx.conn())
        .await?)
}

/// What this transaction does comes from this event, recorded by another one before: who
/// did it stays at the origin.
pub async fn follow(tx: &mut TenantTx, cause: Uuid) -> Result<()> {
    sqlx::query("SELECT set_config('app.cause_id', $1, true)")
        .bind(cause.to_string())
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// What this transaction does from now on comes from no event.
pub async fn follow_nothing(tx: &mut TenantTx) -> Result<()> {
    sqlx::query("SELECT set_config('app.cause_id', '', true)")
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// This transaction goes on with what a listener began in another one, saved since: it is
/// a reaction to the same event, with every right of the system. Without any, a chain
/// starts here.
pub async fn resume(tx: &mut TenantTx, listener: &str, cause: Option<Uuid>) -> Result<()> {
    let actor = format!("{SYSTEM}:{listener}");
    sqlx::query("SELECT set_config('app.actor', $1, true), set_config('app.cause_id', $2, true)")
        .bind(&actor)
        .bind(cause.map(|cause| cause.to_string()).unwrap_or_default())
        .execute(tx.conn())
        .await?;
    let system = Context::unrestricted(tx.tenant_id(), actor);
    tx.asked_by(system);
    Ok(())
}

/// Whoever asks, while the system reads for them: see [`look`].
#[must_use = "whoever asked would keep the rights of the system"]
pub struct Looking(Context);

/// The system reads from now on, with every right, on behalf of this listener: what it
/// decides does not depend on who asks. Whoever calls this only tells people what they
/// can see of it, and changes nothing until [`Looking::over`].
pub fn look(tx: &mut TenantTx, listener: &str) -> Looking {
    let system = Context::unrestricted(tx.tenant_id(), format!("{SYSTEM}:{listener}"));
    Looking(tx.asked_by(system))
}

/// The same for what depends on who asks, but not on what they can see: whoever reads stays
/// them, with every right.
pub fn look_as_them(tx: &mut TenantTx) -> Looking {
    let them = tx.context().seeing_all();
    Looking(tx.asked_by(them))
}

impl Looking {
    /// Whoever asked goes on, whatever came of it.
    pub fn over(self, tx: &mut TenantTx) {
        tx.asked_by(self.0);
    }
}

/// Refuses to record one more event when the chain that leads here is as long as it can
/// be: nothing would react to it. Whoever asks can say why at once.
pub async fn check_chain(tx: &mut TenantTx) -> Result<()> {
    let depth: Option<i32> =
        sqlx::query_scalar("SELECT depth FROM kernel.events WHERE uid = kernel.current_cause()")
            .fetch_optional(tx.conn())
            .await?;
    if depth.is_some_and(|depth| depth >= MAX_CHAIN) {
        return Err(Error::conflict(Reason::ChainTooLong { max: MAX_CHAIN }));
    }
    Ok(())
}

/// Whether the settings are being replaced: nothing begins meanwhile, and what began goes on
/// later.
pub async fn is_paused(tx: &mut TenantTx) -> Result<bool> {
    reminders::is_paused(tx).await
}

/// What the events that led one to another to this transaction are about, the latest
/// first: only those of these kinds. None if a person does it.
pub async fn chain(tx: &mut TenantTx, kinds: &[&str]) -> Result<Vec<Uuid>> {
    Ok(sqlx::query_scalar(
        "WITH RECURSIVE chain AS (
             SELECT uid, cause_id, kind, entity_id, 0 AS far FROM kernel.events
             WHERE uid = kernel.current_cause()
             UNION ALL
             SELECT e.uid, e.cause_id, e.kind, e.entity_id, c.far + 1
             FROM chain c JOIN kernel.events e ON e.uid = c.cause_id
         )
         SELECT entity_id FROM chain WHERE kind = ANY ($1) ORDER BY far",
    )
    .bind(kinds)
    .fetch_all(tx.conn())
    .await?)
}

/// An event, as far as who is behind it goes.
#[derive(Debug, sqlx::FromRow)]
pub struct Link {
    pub kind: String,
    /// Who did it. None if the system did, or a program that had a key: nobody was there.
    pub person: Option<Uuid>,
    /// The system did it, because of the one before.
    pub reacts: bool,
    /// What it is about.
    pub object_id: Option<Uuid>,
    /// Last change known then.
    pub tracking_id: i64,
}

/// This event, then those that led to it one after another, the latest first.
pub async fn lineage(tx: &mut TenantTx, event: Uuid) -> Result<Vec<Link>> {
    Ok(sqlx::query_as(
        "WITH RECURSIVE chain AS (
             SELECT e.*, 0 AS far FROM kernel.events e WHERE uid = $1
             UNION ALL
             SELECT e.*, c.far + 1 FROM chain c JOIN kernel.events e ON e.uid = c.cause_id
         )
         SELECT c.kind, c.entity_id AS object_id, c.tracking_id, c.actor LIKE 'system:%' AS reacts,
                CASE WHEN c.actor LIKE 'user:%' AND k.kind IS DISTINCT FROM 'key'
                     THEN substr(c.actor, 6)::uuid END AS person
         FROM chain c LEFT JOIN kernel.connections k ON k.id = c.connection_id
         ORDER BY c.far",
    )
    .bind(event)
    .fetch_all(tx.conn())
    .await?)
}

/// Records an event in the system database, about something it holds. Nothing
/// reacts to it. Does nothing if nothing changed.
pub(crate) async fn record_system(tx: &mut SystemTx, event: EventType, id: Uuid) -> Result<()> {
    insert_system(tx, event, id, false).await
}

/// The same for a change that no tracked table shows, such as that of a secret.
pub(crate) async fn record_system_untracked(
    tx: &mut SystemTx,
    event: EventType,
    id: Uuid,
) -> Result<()> {
    insert_system(tx, event, id, true).await
}

async fn insert_system(
    tx: &mut SystemTx,
    event: EventType,
    id: Uuid,
    untracked: bool,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO system.events (kind, version, entity_id)
         SELECT $1, $2, $3
         WHERE $4 OR EXISTS (SELECT FROM system.tracking t
                             WHERE t.operation_id = system.current_operation())",
    )
    .bind(event.name)
    .bind(event.version)
    .bind(id)
    .bind(untracked)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Events are numbered when recorded, not when committed. Those of an object
/// are recorded one transaction at a time, so that both orders are the same.
async fn lock_object(tx: &mut TenantTx, object_id: Uuid) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('kernel.events:' || $1, 0))")
        .bind(object_id.to_string())
        .execute(tx.conn())
        .await?;
    Ok(())
}

//! Journal of business facts (`account.created`...). It feeds the history of
//! each record, and is what modules react to.
//!
//! - A module declares what can happen in [`crate::Module::objects`], and
//!   calls [`record`] next to each change. The database refuses a change
//!   without an event.
//! - A module that wants to react declares a [`Listener`]: it receives each
//!   event once the change is saved, in a transaction of its own.
//! - An event can be asked for later: see [`remind`].
//! - A tenant makes events of its own, with fields: see [`send`].

mod business;
mod catalogue;
mod dispatch;
mod failures;
mod history;
mod journal;
mod looks;
mod occurrence;
mod reminders;

use serde_json::{Value, json};
use uuid::Uuid;

use crate::db::SystemTx;
use crate::{Result, TenantTx};

pub use business::{BUSINESS, ModuleTold, SentEvent, SentField, send};
pub use catalogue::{
    BoxFuture, Catalogue, Column, EventType, ListKey, ObjectType, Part, Properties,
    PropertyColumns, names,
};
pub(crate) use catalogue::{Links, link_of};
pub(crate) use dispatch::register;
pub use dispatch::{Dispatcher, Listener, Running, is_waiting};
pub(crate) use failures::routes;
pub use history::{Change, Event, changes, history};
pub use journal::Title;
pub(crate) use journal::{FieldChange, Linked, Named, block_titles, title};
pub(crate) use looks::Looks;
pub use occurrence::{Occurrence, Related};
pub use reminders::{cancel_reminder, remind};

/// Who does what no person asked for directly.
pub(crate) const SYSTEM: &str = "system";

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

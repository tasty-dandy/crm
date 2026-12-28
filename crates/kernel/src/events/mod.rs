//! Journal of business facts (`account.created`...). It feeds the history of
//! each record, and is what modules react to.
//!
//! - A module declares what can happen in [`crate::Module::objects`], and
//!   calls [`record`] next to each change. The database refuses a change
//!   without an event.
//! - A module that wants to react declares a [`Listener`]: it receives each
//!   event once the change is saved, in a transaction of its own.
//! - An event can be asked for later: see [`remind`].

mod catalogue;
mod dispatch;
mod failures;
mod history;
mod occurrence;
mod reminders;

use serde_json::{Value, json};
use uuid::Uuid;

use crate::{Result, TenantTx};

pub use catalogue::{
    BoxFuture, Catalogue, Column, EventType, ObjectType, Part, Properties, PropertyKeys, names,
};
pub(crate) use dispatch::register;
pub use dispatch::{Dispatcher, Listener, Running};
pub(crate) use failures::routes;
pub use history::{Change, Event, history};
pub use occurrence::{Occurrence, Related};
pub use reminders::{cancel_reminder, remind};

/// Who does what no person asked for directly.
pub(crate) const SYSTEM: &str = "system";

/// Longest chain of events leading to one another. Beyond, the last one is set
/// aside: two processes are answering each other without end.
pub const MAX_CHAIN: i32 = 20;

/// Records an event in the current transaction: it exists if and only if the
/// change it describes is committed. Does nothing if nothing changed.
///
/// The content of the change needs not be given: the database keeps it.
pub async fn record(tx: &mut TenantTx, event: EventType, object_id: Uuid) -> Result<()> {
    insert(tx, event, object_id, &[], false).await
}

/// The same with the other objects concerned, and their type.
pub async fn record_about(
    tx: &mut TenantTx,
    event: EventType,
    object_id: Uuid,
    related: &[(&str, Uuid)],
) -> Result<()> {
    insert(tx, event, object_id, related, false).await
}

/// The same for a change that no tracked table shows, such as that of a secret.
pub async fn record_untracked(tx: &mut TenantTx, event: EventType, object_id: Uuid) -> Result<()> {
    insert(tx, event, object_id, &[], true).await
}

async fn insert(
    tx: &mut TenantTx,
    event: EventType,
    object_id: Uuid,
    related: &[(&str, Uuid)],
    untracked: bool,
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
         WHERE $5 OR EXISTS (SELECT FROM kernel.tracking t
                             WHERE t.operation_id = kernel.current_operation())",
    )
    .bind(event.name)
    .bind(object_id)
    .bind(event.version)
    .bind(related)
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

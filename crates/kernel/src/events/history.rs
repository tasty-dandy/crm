//! What happened to a record, as shown to people.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

use crate::culture::Labels;
use crate::masks::Masks;
use crate::views::Page;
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
    /// Name of the connection that did it for them.
    pub connection: Option<String>,
    /// Who was at the origin, when the actor is the system: it reacted to what
    /// they did.
    pub origin: Option<String>,
    pub origin_name: Option<String>,
    pub kind: String,
    /// Name of the event when the tenant made it, in the words of that day.
    #[sqlx(json(nullable))]
    pub labels: Option<Labels>,
    /// The record, or what follows it.
    #[serde(skip)]
    entity_id: Uuid,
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

impl Masks {
    /// For whoever is told what changed.
    pub(super) fn hide_all(&self, changes: &mut [Change]) {
        for change in changes {
            let table = &change.table_name;
            self.hide_change(table, &mut change.before, &mut change.after);
        }
    }
}

/// Latest events of a record and of what follows it ([`crate::Follower`]), newest
/// first. `before` is the id of the last event already read, to go further back.
pub async fn history(
    tx: &mut TenantTx,
    entity_id: Uuid,
    before: Option<i64>,
    limit: i64,
) -> Result<Vec<Event>> {
    read(tx, entity_id, before, limit, 0).await
}

/// The same by pages, with how many there are in all.
pub async fn history_page(
    tx: &mut TenantTx,
    entity_id: Uuid,
    page: Page,
) -> Result<(Vec<Event>, i64)> {
    let query = format!("SELECT count(*) FROM kernel.events e WHERE {ABOUT}");
    let hidden = hidden(tx, entity_id).await?;
    let total = sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .bind(entity_id)
        .bind(super::about(entity_id))
        .bind(followers(tx))
        .bind(&hidden)
        .fetch_one(tx.conn())
        .await?;
    let events = read(tx, entity_id, None, page.limit, page.offset).await?;
    Ok((events, total))
}

/// What follows the record and is also about another one, that whoever reads it does not see.
async fn hidden(tx: &mut TenantTx, record: Uuid) -> Result<Vec<Uuid>> {
    let settings = tx.settings();
    let mut all = Vec::new();
    for module in settings.modules() {
        all.extend(module.hidden_followers(tx, record).await?);
    }
    Ok(all)
}

/// The events of a record, and those of what follows it.
const ABOUT: &str = "e.id IN (SELECT id FROM kernel.events WHERE entity_id = $1
                        UNION ALL
                        SELECT id FROM kernel.events
                        WHERE related <> '[]' AND related @> $2 AND object_type = ANY ($3)
                            AND entity_id <> ALL ($4))";

fn followers(tx: &TenantTx) -> Vec<&'static str> {
    let settings = tx.settings();
    let followers = settings.modules().iter().flat_map(|m| m.followers());
    followers.map(|follower| follower.object).collect()
}

async fn read(
    tx: &mut TenantTx,
    entity_id: Uuid,
    before: Option<i64>,
    limit: i64,
    offset: i64,
) -> Result<Vec<Event>> {
    let query = format!(
        "SELECT e.id, e.operation_id, e.occurred_at, e.actor, u.name AS actor_name,
                c.name AS connection, e.kind,
                e.entity_id,
                CASE WHEN e.object_type = 'event' THEN e.payload -> 'labels' END AS labels,
                e.root_actor AS origin, o.name AS origin_name
         FROM kernel.events e
             LEFT JOIN kernel.members u ON e.actor = 'user:' || u.user_id
             LEFT JOIN kernel.connections c ON c.id = e.connection_id
             LEFT JOIN kernel.members o ON e.root_actor = 'user:' || o.user_id
         WHERE {ABOUT} AND ($5::bigint IS NULL OR e.id < $5)
         ORDER BY e.id DESC LIMIT $6 OFFSET $7"
    );
    let hidden = hidden(tx, entity_id).await?;
    let mut events: Vec<Event> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(entity_id)
        .bind(super::about(entity_id))
        .bind(followers(tx))
        .bind(hidden)
        .bind(before)
        .bind(limit)
        .bind(offset)
        .fetch_all(tx.conn())
        .await?;

    let operations: Vec<Uuid> = events.iter().map(|event| event.operation_id).collect();
    let mut changes = changes_of(tx, &operations).await?;
    Masks::of(tx).await?.hide_all(&mut changes);
    let mut by_operation: HashMap<Uuid, Vec<Change>> = HashMap::new();
    for change in changes {
        by_operation
            .entry(change.operation_id)
            .or_default()
            .push(change);
    }
    // Each of those that follow it only tells its own.
    for event in events.iter_mut().filter(|one| one.entity_id != entity_id) {
        if let Some(changes) = by_operation.get_mut(&event.operation_id) {
            let own = changes.extract_if(.., |change| change.row_id == event.entity_id);
            event.changes = own.collect();
        }
    }
    for event in events.iter_mut().filter(|one| one.entity_id == entity_id) {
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

/// Who was at the origin of the first event of an object: see [`Event::origin`].
#[derive(Clone, Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "EventOrigin")]
pub struct Origin {
    #[serde(skip)]
    pub object: Uuid,
    pub actor: String,
    /// Name of the person, when the actor is one.
    pub name: Option<String>,
}

/// That of each of these objects, when it is known.
pub async fn origins(tx: &mut TenantTx, objects: &[Uuid]) -> Result<Vec<Origin>> {
    Ok(sqlx::query_as(
        "SELECT DISTINCT ON (e.entity_id) e.entity_id AS object,
                COALESCE(e.root_actor, e.actor) AS actor, m.name
         FROM kernel.events e
             LEFT JOIN kernel.members m ON COALESCE(e.root_actor, e.actor) = 'user:' || m.user_id
         WHERE e.entity_id = ANY ($1) ORDER BY e.entity_id, e.id",
    )
    .bind(objects)
    .fetch_all(tx.conn())
    .await?)
}

/// All that an operation, such as the one of an event, changed, in order. The values are
/// whole: they are there to be compared, and never told.
pub async fn changes(tx: &mut TenantTx, operation: Uuid) -> Result<Vec<Change>> {
    changes_of(tx, &[operation]).await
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

/// Whether this happened to an object at this time or since.
pub async fn happened_since(
    tx: &mut TenantTx,
    kind: &str,
    object: Uuid,
    since: DateTime<Utc>,
) -> Result<bool> {
    let sql = "SELECT EXISTS (SELECT FROM kernel.events
                              WHERE entity_id = $1 AND kind = $2 AND occurred_at >= $3)";
    Ok(sqlx::query_scalar(sql)
        .bind(object)
        .bind(kind)
        .bind(since)
        .fetch_one(tx.conn())
        .await?)
}

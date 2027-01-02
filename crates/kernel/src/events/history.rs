//! What happened to a record, as shown to people.

use std::collections::{BTreeSet, HashMap, HashSet};

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

use super::SentEvent;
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
    /// What it held, if it is one that the history tells.
    #[sqlx(json(nullable))]
    pub sent: Option<SentEvent>,
    /// The other record, when two were merged.
    pub merged_with: Option<Uuid>,
    /// What brought the change, if it was not typed on the record.
    #[sqlx(skip)]
    pub brought: Option<Brought>,
    #[serde(skip)]
    cause_kind: Option<String>,
    #[serde(skip)]
    cause_of: Option<Uuid>,
    /// The record, or what follows it.
    #[serde(skip)]
    entity_id: Uuid,
    /// The record that it is told of, when it is another one than the one that is read: see
    /// [`history_of`].
    #[sqlx(skip)]
    pub of: Option<Source>,
    /// What the same operation changed in the record: its row and those of its
    /// parts, in order.
    #[sqlx(skip)]
    pub changes: Vec<Change>,
}

/// An event that brings records by itself: see [`crate::Module::bringing`].
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "EventBrought")]
pub struct Brought {
    /// Such as `import.started`.
    pub kind: String,
    /// What the event is about, and its name if it still has one.
    pub id: Uuid,
    pub name: Option<String>,
}

/// A record that another one comes from: its history can be told with that of the other.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "EventSource")]
pub struct Source {
    /// Its type, by its name.
    pub object: String,
    /// Name of its properties in the schemas.
    pub target: String,
    pub id: Uuid,
    /// As whoever reads the history sees it.
    pub name: String,
}

/// An event of a record that a follower tells with its own: see
/// [`crate::Module::told_together`].
#[derive(Debug, sqlx::FromRow)]
pub struct Together {
    pub event: i64,
    pub operation_id: Uuid,
    /// The follower. Its own event comes from the same operation.
    pub teller: Uuid,
}

#[derive(Clone, Debug, Serialize, sqlx::FromRow, TS)]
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
    /// What someone gave for a field that is masked since is not told here.
    fn hide_sent(&self, sent: &mut SentEvent) {
        let hidden = |key: &str| self.is_masked(key) || self.is_masked(&format!("x_{key}"));
        sent.values.retain(|key, _| !hidden(key));
    }

    /// For whoever is told what changed.
    pub(super) fn hide_all(&self, changes: &mut Vec<Change>) {
        changes.retain(|change| !self.unseen().contains(&change.table_name));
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
    history_of(tx, entity_id, &[], before, limit).await
}

/// The same with those of the records that it comes from, that whoever asks was checked to
/// see: each event is told once, and says of which of them it is.
pub async fn history_of(
    tx: &mut TenantTx,
    entity_id: Uuid,
    sources: &[Source],
    before: Option<i64>,
    limit: i64,
) -> Result<Vec<Event>> {
    let about = About::all(tx, entity_id, sources).await?;
    let mut ids = BTreeSet::new();
    for one in &about {
        // No more of each one than what is told in all.
        ids.extend(one.ids(tx, before, Some(limit)).await?);
    }
    let ids = ids.into_iter().rev();
    let ids: Vec<i64> = ids.take(usize::try_from(limit).unwrap_or(0)).collect();
    read(tx, &about, &ids).await
}

/// The same by pages, with how many there are in all.
pub async fn history_page(
    tx: &mut TenantTx,
    entity_id: Uuid,
    sources: &[Source],
    page: Page,
) -> Result<(Vec<Event>, i64)> {
    let about = About::all(tx, entity_id, sources).await?;
    let mut ids = BTreeSet::new();
    for one in &about {
        ids.extend(one.ids(tx, None, None).await?);
    }
    let total = i64::try_from(ids.len()).unwrap_or(i64::MAX);
    let [offset, limit] = [page.offset, page.limit].map(|n| usize::try_from(n).unwrap_or(0));
    let ids: Vec<i64> = ids.into_iter().rev().skip(offset).take(limit).collect();
    Ok((read(tx, &about, &ids).await?, total))
}

/// A record whose events are read, and what whoever reads them is not told of it.
struct About<'a> {
    record: Uuid,
    /// None for the one that is read.
    source: Option<&'a Source>,
    hidden: Vec<Uuid>,
    together: Vec<Together>,
    silent: Vec<i64>,
}

impl<'a> About<'a> {
    /// The record that is read, then those that it comes from.
    async fn all(tx: &mut TenantTx, record: Uuid, sources: &'a [Source]) -> Result<Vec<Self>> {
        let mut all = vec![Self::of(tx, record, None).await?];
        for source in sources {
            all.push(Self::of(tx, source.id, Some(source)).await?);
        }
        Ok(all)
    }

    async fn of(tx: &mut TenantTx, record: Uuid, source: Option<&'a Source>) -> Result<Self> {
        let hidden = hidden(tx, record).await?;
        let together = together(tx, record).await?;
        let mut silent = silent(tx, record).await?;
        silent.extend(together.iter().map(|one| one.event));
        Ok(Self {
            record,
            source,
            hidden,
            together,
            silent,
        })
    }

    /// Its events and those of what follows it, the newest ones first.
    async fn ids(
        &self,
        tx: &mut TenantTx,
        before: Option<i64>,
        limit: Option<i64>,
    ) -> Result<Vec<i64>> {
        let query = format!(
            "SELECT e.id FROM kernel.events e
             WHERE {ABOUT} AND ($6::bigint IS NULL OR e.id < $6)
             ORDER BY e.id DESC LIMIT $7"
        );
        Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(query))
            .bind(self.record)
            .bind(super::about(self.record))
            .bind(followers(tx))
            .bind(&self.hidden)
            .bind(&self.silent)
            .bind(before)
            .bind(limit)
            .fetch_all(tx.conn())
            .await?)
    }

    /// Among these events, those that are of this record.
    async fn among(&self, tx: &mut TenantTx, ids: &[i64]) -> Result<Vec<i64>> {
        let query = format!("SELECT e.id FROM kernel.events e WHERE {ABOUT} AND e.id = ANY ($6)");
        Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(query))
            .bind(self.record)
            .bind(super::about(self.record))
            .bind(followers(tx))
            .bind(&self.hidden)
            .bind(&self.silent)
            .bind(ids)
            .fetch_all(tx.conn())
            .await?)
    }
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

/// See [`crate::Module::told_together`].
async fn together(tx: &mut TenantTx, record: Uuid) -> Result<Vec<Together>> {
    let settings = tx.settings();
    let mut all = Vec::new();
    for module in settings.modules() {
        all.extend(module.told_together(tx, record).await?);
    }
    Ok(all)
}

/// The events of this record that only changed what whoever reads it may know nothing of: to
/// tell them that something changed would tell that it is there.
async fn silent(tx: &mut TenantTx, record: Uuid) -> Result<Vec<i64>> {
    let masks = Masks::of(tx).await?;
    if masks.unseen().is_empty() {
        return Ok(Vec::new());
    }
    let unseen: Vec<&String> = masks.unseen().iter().collect();
    let events: Vec<(i64, Uuid)> = sqlx::query_as(
        "SELECT e.id, e.operation_id FROM kernel.events e
         WHERE e.entity_id = $1 AND e.object_type <> 'event'
             AND EXISTS (SELECT FROM kernel.tracking t
                         WHERE t.operation_id = e.operation_id AND t.table_name = ANY ($2))",
    )
    .bind(record)
    .bind(unseen)
    .fetch_all(tx.conn())
    .await?;
    let operations: Vec<Uuid> = events.iter().map(|(_, operation)| *operation).collect();
    let mut by_operation: HashMap<Uuid, Vec<Change>> = HashMap::new();
    for change in changes_of(tx, &operations).await? {
        let of = by_operation.entry(change.operation_id).or_default();
        of.push(change);
    }
    let mut told = HashSet::new();
    for (operation, changes) in by_operation {
        let changes = about(record, changes).into_iter();
        let mut seen = changes.filter(|change| !masks.unseen().contains(&change.table_name));
        if seen.any(|change| change.says_something()) {
            told.insert(operation);
        }
    }
    let silent = events.into_iter();
    let silent = silent.filter(|(_, operation)| !told.contains(operation));
    Ok(silent.map(|(id, _)| id).collect())
}

impl Change {
    /// Besides the date and the version of the row, which follow anything else.
    fn says_something(&self) -> bool {
        let (Some(Value::Object(before)), Some(Value::Object(after))) = (&self.before, &self.after)
        else {
            return true;
        };
        let mut columns = before.keys().chain(after.keys());
        columns.any(|column| {
            !["version", "updated_at"].contains(&column.as_str())
                && before.get(column) != after.get(column)
        })
    }
}

/// The events of a record, and those of what follows it. Not those of [`super::WORKED_OUT`].
const ABOUT: &str =
    "e.actor <> 'system:worked_out' AND e.id <> ALL ($5) AND e.id IN (SELECT id FROM kernel.events WHERE entity_id = $1
                        UNION ALL
                        SELECT id FROM kernel.events
                        WHERE related <> '[]' AND related @> $2 AND object_type = ANY ($3)
                            AND entity_id <> ALL ($4))";

fn followers(tx: &TenantTx) -> Vec<&'static str> {
    let settings = tx.settings();
    let followers = settings.modules().iter().flat_map(|m| m.followers());
    followers.map(|follower| follower.object).collect()
}

/// These events, the newest ones first. One that is of several of these records is told of the
/// first of them.
async fn read(tx: &mut TenantTx, about: &[About<'_>], ids: &[i64]) -> Result<Vec<Event>> {
    let mut left = ids.to_vec();
    let mut all = Vec::new();
    for one in about {
        if left.is_empty() {
            break;
        }
        let own = match about.len() {
            1 => std::mem::take(&mut left),
            _ => one.among(tx, &left).await?,
        };
        left.retain(|id| !own.contains(id));
        all.extend(tell(tx, one, &own).await?);
    }
    all.sort_by_key(|event| std::cmp::Reverse(event.id));
    tell_brought(tx, &mut all).await?;
    Ok(all)
}

/// These events of a record, with what they changed there.
async fn tell(tx: &mut TenantTx, of: &About<'_>, ids: &[i64]) -> Result<Vec<Event>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut events: Vec<Event> = sqlx::query_as(
        "SELECT e.id, e.operation_id, e.occurred_at, e.actor, u.name AS actor_name,
                c.name AS connection, e.kind,
                e.entity_id,
                CASE WHEN e.object_type = 'event' THEN e.payload -> 'labels' END AS labels,
                CASE WHEN e.object_type = 'event' AND e.payload -> 'shown' = 'true'
                     THEN e.payload END AS sent,
                e.root_actor AS origin, o.name AS origin_name,
                CASE WHEN e.kind LIKE '%.merged' THEN (e.related -> 0 ->> 'id')::uuid END
                    AS merged_with,
                b.kind AS cause_kind, b.entity_id AS cause_of
         FROM kernel.events e
             LEFT JOIN kernel.events b ON b.uid = e.cause_id
             LEFT JOIN kernel.members u ON e.actor = 'user:' || u.user_id
             LEFT JOIN kernel.connections c ON c.id = e.connection_id
             LEFT JOIN kernel.members o ON e.root_actor = 'user:' || o.user_id
         WHERE e.id = ANY ($1)
         ORDER BY e.id DESC",
    )
    .bind(ids)
    .fetch_all(tx.conn())
    .await?;
    let entity_id = of.record;
    let operations: Vec<Uuid> = events.iter().map(|event| event.operation_id).collect();
    let mut changes = changes_of(tx, &operations).await?;
    let masks = Masks::of(tx).await?;
    for event in &mut events {
        event.of = of.source.cloned();
        if let Some(sent) = &mut event.sent {
            masks.hide_sent(sent);
        }
    }
    masks.hide_all(&mut changes);
    let settings = tx.settings();
    for module in settings.modules() {
        module.hide_changes(tx, &mut changes).await?;
    }
    let mut by_operation: HashMap<Uuid, Vec<Change>> = HashMap::new();
    for change in changes {
        by_operation
            .entry(change.operation_id)
            .or_default()
            .push(change);
    }
    // Each of those that follow it only tells its own.
    for event in events.iter_mut().filter(|one| one.entity_id != entity_id) {
        // This one also tells what changed in the record.
        let place = (event.operation_id, event.entity_id);
        if of
            .together
            .iter()
            .any(|one| (one.operation_id, one.teller) == place)
        {
            let changes = by_operation.get(&event.operation_id).cloned();
            event.changes = about(entity_id, changes.unwrap_or_default());
            continue;
        }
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

/// Says what brought each of these changes, when something did.
async fn tell_brought(tx: &mut TenantTx, events: &mut [Event]) -> Result<()> {
    let settings = tx.settings();
    for module in settings.modules() {
        let bringing = module.bringing();
        let mut brought: HashMap<&'static str, HashSet<Uuid>> = HashMap::new();
        for event in events.iter() {
            let kind = bringing
                .iter()
                .find(|kind| Some(**kind) == event.cause_kind.as_deref());
            if let Some((kind, id)) = kind.zip(event.cause_of) {
                let object = kind.split_once('.').map_or(*kind, |(object, _)| object);
                brought.entry(object).or_default().insert(id);
            }
        }
        let mut names: HashMap<Uuid, String> = HashMap::new();
        for object in module.objects() {
            let (Some(ids), Some(title)) = (brought.remove(object.name), object.title.first())
            else {
                continue;
            };
            // These names come from the code of the modules.
            let query = format!(
                "SELECT id, {title} FROM {} WHERE id = ANY ($1)",
                object.table
            );
            let found: Vec<(Uuid, String)> = sqlx::query_as(sqlx::AssertSqlSafe(query))
                .bind(ids.into_iter().collect::<Vec<_>>())
                .fetch_all(tx.conn())
                .await?;
            names.extend(found);
        }
        for event in events.iter_mut() {
            let (Some(kind), Some(id)) = (&event.cause_kind, event.cause_of) else {
                continue;
            };
            if bringing.contains(&kind.as_str()) {
                event.brought = Some(Brought {
                    kind: kind.clone(),
                    id,
                    name: names.get(&id).cloned(),
                });
            }
        }
    }
    Ok(())
}

/// Those of these records that something else has changed since what this event led to did.
/// What reacted to it is a part of it.
pub async fn changed_apart(
    tx: &mut TenantTx,
    records: &[Uuid],
    root: Uuid,
) -> Result<HashSet<Uuid>> {
    let found: Vec<Uuid> = sqlx::query_scalar(
        "SELECT o.id FROM unnest($1::uuid[]) o (id)
         WHERE EXISTS (
             SELECT FROM kernel.events e
             WHERE e.entity_id = o.id AND e.root_id IS DISTINCT FROM $2
                 AND e.id > (SELECT min(f.id) FROM kernel.events f
                             WHERE f.entity_id = o.id AND f.root_id = $2))",
    )
    .bind(records)
    .bind(root)
    .fetch_all(tx.conn())
    .await?;
    Ok(found.into_iter().collect())
}

/// Whether something else has changed this record since an event, which may never have led to it.
pub async fn changed_after(tx: &mut TenantTx, record: Uuid, event: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel.events e
                        WHERE e.entity_id = $1 AND e.root_id IS DISTINCT FROM $2
                            AND e.id > (SELECT id FROM kernel.events WHERE uid = $2))",
    )
    .bind(record)
    .bind(event)
    .fetch_one(tx.conn())
    .await?)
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

/// What a program made, or changed if it did not make it, for someone.
#[derive(Clone, Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct ByProgram {
    /// Name of the person. `null` once nobody knows it.
    pub name: Option<String>,
    /// Name of the program.
    pub program: String,
    /// It made it.
    pub made: bool,
    pub at: DateTime<Utc>,
}

/// Who made this object with a program, or else who changed it last with one, if it was here.
pub async fn by_program(tx: &mut TenantTx, object: Uuid) -> Result<Option<ByProgram>> {
    Ok(sqlx::query_as(
        "SELECT m.name, c.name AS program, e.kind LIKE '%.created' AS made,
                e.occurred_at AS at
         FROM kernel.events e
             JOIN kernel.connections c ON c.id = e.connection_id
             LEFT JOIN kernel.members m ON m.user_id = c.user_id
         WHERE e.entity_id = $1 ORDER BY made DESC, e.id DESC LIMIT 1",
    )
    .bind(object)
    .fetch_optional(tx.conn())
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

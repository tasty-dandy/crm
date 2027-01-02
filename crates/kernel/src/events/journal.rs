//! All that happened in a tenant, as shown to its administrators: what is in
//! its own database, with what the system one holds about it.
//!
//! Only what the catalogue declares is told of a change. For the rest, the name
//! of the table and the action: a secret never goes out.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use axum::Extension;
use axum::extract::State;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgConnection, Postgres, QueryBuilder};
use ts_rs::TS;
use uuid::Uuid;

use super::business::SentEvent;
use super::catalogue::{Catalogue, Links, ListKey, ObjectType, link_of};
use super::failures::Known;
use super::history::Change;
use super::incoming::{
    self, INCOMING, IncomingError, IncomingSource, IncomingTold, StepFailure, StepWarnings,
};
use super::retention::{self, PersonalTold, soon};
use super::{occurrence, queues};
use crate::culture::{Labels, Language, Names};
use crate::db::SystemTx;
use crate::http::{Json, Path, Query};
use crate::masks::Masks;
use crate::structure::{Block, MODULE};
use crate::{Context, Db, Error, Permission, Reason, Result, TenantTx};

pub(super) const MAX_PAGE: i64 = 100;
/// Most events told as the consequences of one.
const MAX_LED_TO: i64 = 50;

#[derive(Deserialize)]
pub(super) struct Filters {
    /// Type of object, e.g. `account`.
    object: Option<String>,
    /// E.g. `account.updated`.
    event: Option<String>,
    /// One of those given by [`authors`].
    actor: Option<String>,
    /// Of the messages received: who sent them, with which contract and version, and which
    /// method they are. Nothing else is given then.
    sender: Option<String>,
    contract: Option<String>,
    version: Option<String>,
    method: Option<String>,
    /// Only the messages that were done with a warning.
    #[serde(default)]
    warned: bool,
    /// Only those with something about people…
    #[serde(default)]
    personal: bool,
    /// … that are still to be anonymised or erased…
    #[serde(default)]
    waiting: bool,
    /// … or in error, and about to be.
    #[serde(default)]
    expiring: bool,
    /// Only what happened in the last days.
    days: Option<i32>,
    /// Id of the last event already read.
    before: Option<Uuid>,
    limit: Option<i64>,
}

impl Filters {
    /// Each column of the messages received that is asked for, with its value.
    fn incoming(&self) -> Vec<(&'static str, &String)> {
        let asked = [
            ("sender", &self.sender),
            ("contract_id", &self.contract),
            ("contract_version", &self.version),
            ("method", &self.method),
        ];
        let given = asked.into_iter();
        given
            .filter_map(|(column, value)| Some((column, value.as_ref()?)))
            .collect()
    }
}

/// Where an event is.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    System,
    Company,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    uid: Uuid,
    occurred_at: DateTime<Utc>,
    actor: String,
    root_actor: Option<String>,
    connection_id: Option<Uuid>,
    kind: String,
    object_type: String,
    entity_id: Option<Uuid>,
    /// Name of an event that the tenant made.
    #[sqlx(json(nullable))]
    labels: Option<Labels>,
    operation_id: Uuid,
    cause_id: Option<Uuid>,
    /// Something is still to handle it, and whether it failed.
    set_aside: Option<bool>,
    #[sqlx(json(nullable))]
    incoming: Option<IncomingTold>,
}

/// Name of an object: a text, or one in each language.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(untagged)]
#[ts(export)]
pub enum Title {
    Text(String),
    Labels(BTreeMap<String, String>),
}

impl Title {
    /// The same for every language when nobody translated it.
    pub(crate) fn labels(&self) -> Labels {
        match self {
            Self::Text(text) => Labels::in_every_language(text),
            Self::Labels(labels) => {
                let labels = labels.iter();
                let labels = labels.filter_map(|(language, name)| {
                    Some((Language::coded(language)?, name.clone()))
                });
                labels.collect()
            }
        }
    }
}

/// An event of the journal. The names are missing when nothing declares it any
/// more.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct JournalEvent {
    id: Uuid,
    occurred_at: DateTime<Utc>,
    actor: String,
    actor_name: Option<String>,
    /// Name of the connection that did it for them.
    connection: Option<String>,
    /// Who was at the origin, when the system reacted to what they did.
    origin: Option<String>,
    origin_name: Option<String>,
    event: String,
    event_names: Option<Names>,
    /// Its name when the tenant made it, in the words of that day.
    event_labels: Option<Labels>,
    /// `event` for one of these without a record.
    object_type: String,
    object_names: Option<Names>,
    object_id: Option<Uuid>,
    /// Its latest name, even if it is gone.
    title: Option<Title>,
    /// How far what reacts to it went. Nothing is said once all is done.
    handling: Option<Handling>,
    /// For a message that another program sent.
    incoming: Option<IncomingTold>,
    /// Name of the record that the error of this message is about.
    stuck_on: Option<Title>,
    /// The message in error that this one waits for.
    waits_for: Option<WaitsFor>,
}

/// A message in error that others wait for.
#[derive(Clone, Copy, Debug, Serialize, TS)]
#[ts(export, rename = "IncomingWaitsFor")]
pub(super) struct WaitsFor {
    pub id: Uuid,
    pub received_at: DateTime<Utc>,
}

impl From<queues::Blocking> for WaitsFor {
    fn from((id, received_at): queues::Blocking) -> Self {
        Self { id, received_at }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
enum Handling {
    Waiting,
    Failed,
}

fn handling(set_aside: bool) -> Handling {
    if set_aside {
        Handling::Failed
    } else {
        Handling::Waiting
    }
}

#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct JournalDetail {
    #[serde(flatten)]
    event: JournalEvent,
    operation_id: Uuid,
    /// What it holds, when the tenant made it.
    sent: Option<SentEvent>,
    /// What a message received holds. `null` too once it is erased.
    received: Option<Value>,
    /// What is about people in this message, and what its contract does not describe.
    personal: Option<PersonalTold>,
    /// What the scripts warned about for this message.
    warnings: Option<StepWarnings>,
    changes: Vec<FieldChange>,
    /// What is still to handle it.
    reactions: Vec<Reaction>,
    /// What happened because of it.
    led_to: Vec<JournalEvent>,
    /// What it happened because of.
    cause: Option<JournalEvent>,
    /// The one just before about the same object. None for the first one known.
    previous: Option<JournalEvent>,
    /// All that the same operation changed.
    tables: Vec<TableChange>,
}

/// A field of the object that changed.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct FieldChange {
    /// Of a row that belongs to the object: what these rows are.
    pub part: Option<Names>,
    /// Column that changed.
    pub key: String,
    /// Missing for a custom property: `extended` says of which table.
    pub names: Option<Names>,
    pub extended: Option<String>,
    pub before: Value,
    pub after: Value,
    /// Names of the objects that these values lead to.
    pub before_title: Option<Title>,
    pub after_title: Option<Title>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct Reaction {
    listener: String,
    listener_names: Option<Names>,
    handling: Handling,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct TableChange {
    table: String,
    /// `insert`, `update` or `delete`.
    action: String,
    count: usize,
}

type Knowledge = Extension<Arc<Known>>;

/// The latest first.
pub(super) async fn list(
    State(db): State<Db>,
    Extension(known): Knowledge,
    ctx: Context,
    Query(filters): Query<Filters>,
) -> Result<Json<Vec<JournalEvent>>> {
    let limit = filters.limit.unwrap_or(50);
    if !(1..=MAX_PAGE).contains(&limit) {
        return Err(out_of_range(MAX_PAGE).on("limit"));
    }
    if filters.days.is_some_and(|days| !(1..=3650).contains(&days)) {
        return Err(out_of_range(3650).on("days"));
    }
    let mut journal = Journal::open(&db, &ctx, &known.catalogue).await?;
    let before = match filters.before {
        Some(id) => {
            let (place, row) = journal.find(id).await?.ok_or(Error::NotFound)?;
            Some((row.occurred_at, place, row.id))
        }
        None => None,
    };
    let mut rows = Vec::new();
    for place in [Place::Company, Place::System] {
        let page = select(place, &filters, before, limit)
            .build_query_as::<Row>()
            .fetch_all(journal.conn(place))
            .await?;
        rows.extend(page.into_iter().map(|row| (place, row)));
    }
    rows.sort_by_key(|(place, row)| std::cmp::Reverse((row.occurred_at, *place, row.id)));
    rows.truncate(limit as usize);
    let rows = rows.into_iter().map(|(_, row)| row).collect();
    Ok(Json(journal.told(rows).await?))
}

pub(super) fn out_of_range(max: i64) -> Error {
    Error::invalid(Reason::OutOfRange { min: 1, max })
}

pub(super) async fn detail(
    State(db): State<Db>,
    Extension(known): Knowledge,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<JournalDetail>> {
    let mut journal = Journal::open(&db, &ctx, &known.catalogue).await?;
    let (place, row) = journal.find(id).await?.ok_or(Error::NotFound)?;
    let cause = match row.cause_id {
        Some(cause) => journal.find(cause).await?.map(|(_, row)| row),
        None => None,
    };
    let previous = match (place, row.entity_id) {
        (Place::Company, Some(object)) => journal.previous(object, row.id).await?,
        _ => None,
    };
    let (led_to, reactions) = match place {
        Place::Company => (journal.led_to(id).await?, journal.reactions(row.id).await?),
        // Nothing reacts to what is in the system database.
        Place::System => (Vec::new(), Vec::new()),
    };
    let changes = journal.changes(place, row.operation_id).await?;
    let mut tables: Vec<TableChange> = Vec::new();
    // A row can change twice in the same operation.
    let mut known_rows = HashSet::new();
    for change in &changes {
        if !known_rows.insert((&change.table_name, &change.action, change.row_id)) {
            continue;
        }
        let same = |t: &&mut TableChange| t.table == change.table_name && t.action == change.action;
        match tables.iter_mut().find(same) {
            Some(table) => table.count += 1,
            None => tables.push(TableChange {
                table: change.table_name.clone(),
                action: change.action.clone(),
                count: 1,
            }),
        }
    }
    let operation_id = row.operation_id;
    let changes = match (journal.catalogue.object(&row.object_type), row.entity_id) {
        (Some(object), Some(id)) => {
            let at = row.occurred_at;
            journal.fields(object, id, at, &changes).await?
        }
        _ => Vec::new(),
    };
    let sent = match row.labels {
        Some(_) => Some(journal.sent(row.id).await?),
        None => None,
    };
    let received = match row.incoming {
        Some(_) => incoming::content(&mut journal.company, id).await?,
        None => None,
    };
    let personal = match &row.incoming {
        Some(IncomingTold {
            retention: Some(_), ..
        }) => retention::told(&mut journal.company, id).await?,
        _ => None,
    };
    let warnings = match &row.incoming {
        Some(told) if told.warned => incoming::warnings(&mut journal.company, id).await?,
        _ => None,
    };
    let reactions = reactions.into_iter().map(|(name, set_aside)| Reaction {
        listener_names: known
            .listeners
            .iter()
            .find(|listener| listener.name() == name)
            .map(|listener| listener.names()),
        listener: name,
        handling: handling(set_aside),
    });
    let reactions = reactions.collect();
    let one = |events: Vec<JournalEvent>| events.into_iter().next();
    Ok(Json(JournalDetail {
        event: one(journal.told(vec![row]).await?).ok_or(Error::NotFound)?,
        operation_id,
        sent,
        received,
        personal,
        warnings,
        changes,
        reactions,
        led_to: journal.told(led_to).await?,
        cause: one(journal.told(cause.into_iter().collect()).await?),
        previous: one(journal.told(previous.into_iter().collect()).await?),
        tables,
    }))
}

/// Someone, or something, that did at least one thing.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct Author {
    actor: String,
    name: Option<String>,
}

/// Those that can be asked for. All that the system does is one author.
pub(super) async fn authors(
    State(db): State<Db>,
    Extension(known): Knowledge,
    ctx: Context,
) -> Result<Json<Vec<Author>>> {
    let mut journal = Journal::open(&db, &ctx, &known.catalogue).await?;
    let mut actors = HashSet::new();
    for (place, table) in [
        (Place::Company, "kernel.events"),
        (Place::System, "system.events"),
    ] {
        // Goes from one to the next in the index, instead of reading it all.
        let found: Vec<String> = sqlx::query_scalar(AssertSqlSafe(format!(
            "WITH RECURSIVE known AS (
                 (SELECT actor FROM {table} ORDER BY actor LIMIT 1)
                 UNION ALL
                 SELECT (SELECT e.actor FROM {table} e WHERE e.actor > known.actor
                         ORDER BY e.actor LIMIT 1)
                 FROM known WHERE known.actor IS NOT NULL
             ) SELECT actor FROM known WHERE actor IS NOT NULL"
        )))
        .fetch_all(journal.conn(place))
        .await?;
        actors.extend(found.into_iter().map(|actor| {
            let system = actor.starts_with("system:");
            if system {
                super::SYSTEM.to_owned()
            } else {
                actor
            }
        }));
    }
    let names = journal.people(actors.iter()).await?;
    let mut authors: Vec<Author> = actors
        .into_iter()
        .map(|actor| Author {
            name: names.get(&actor).cloned(),
            actor,
        })
        .collect();
    authors.sort_by(|a, b| (&a.name, &a.actor).cmp(&(&b.name, &b.actor)));
    Ok(Json(authors))
}

/// How many times each event happened in the last 30 days.
pub(super) async fn counts(
    State(db): State<Db>,
    ctx: Context,
) -> Result<Json<BTreeMap<String, i64>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let counts: Vec<(String, i64)> = sqlx::query_as(
        "SELECT kind, count(*) FROM kernel.events
         WHERE occurred_at >= now() - interval '30 days' GROUP BY kind",
    )
    .fetch_all(tx.conn())
    .await?;
    Ok(Json(counts.into_iter().collect()))
}

/// What can be asked for among the messages received.
pub(super) async fn incoming(
    State(db): State<Db>,
    ctx: Context,
) -> Result<Json<Vec<IncomingSource>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    Ok(Json(incoming::sources(&mut tx).await?))
}

/// The last time that an event happened.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct EventExample {
    id: Uuid,
    occurred_at: DateTime<Utc>,
    /// All that a listener was given.
    content: Value,
}

/// Shows what an event holds with a real one, or nothing if it never happened.
pub(super) async fn example(
    State(db): State<Db>,
    Extension(known): Knowledge,
    ctx: Context,
    Path(event): Path<String>,
) -> Result<Json<Option<EventExample>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    if let Some(source) = event.strip_prefix(INCOMING)
        && source.starts_with('.')
    {
        return Ok(Json(received(&mut tx, &event).await?));
    }
    // The others are never given to anything.
    let catalogue = known.catalogue.of(&mut tx).await?;
    if !catalogue.event_names().contains(&event.as_str()) {
        return Err(Error::NotFound);
    }
    let last: Option<i64> =
        sqlx::query_scalar("SELECT id FROM kernel.events WHERE kind = $1 ORDER BY id DESC LIMIT 1")
            .bind(&event)
            .fetch_optional(tx.conn())
            .await?;
    let Some(last) = last else {
        return Ok(Json(None));
    };
    let last = occurrence::read(&mut tx, &catalogue, last).await?;
    Ok(Json(Some(EventExample {
        id: last.id,
        occurred_at: last.occurred_at,
        content: serde_json::to_value(last)?,
    })))
}

/// The last message of this kind that is as its contract says, and that is whole.
async fn received(tx: &mut TenantTx, event: &str) -> Result<Option<EventExample>> {
    let last: Option<(Uuid, DateTime<Utc>, Value)> = sqlx::query_as(
        "SELECT e.uid, e.occurred_at, i.content
         FROM kernel.events e JOIN kernel.incoming i ON i.event_id = e.uid
         WHERE e.kind = $1 AND i.error IS NULL AND i.content IS NOT NULL
             AND i.identify_at IS NULL
             AND NOT EXISTS (SELECT FROM kernel.incoming_retention r
                             WHERE r.event_id = i.event_id AND r.done_at IS NOT NULL)
         ORDER BY e.id DESC LIMIT 1",
    )
    .bind(event)
    .fetch_optional(tx.conn())
    .await?;
    Ok(last.map(|(id, occurred_at, content)| EventExample {
        id,
        occurred_at,
        content,
    }))
}

/// Start of a request for [`Row`]s.
fn rows(place: Place) -> QueryBuilder<Postgres> {
    QueryBuilder::new(match place {
        Place::Company => concat!(
            "SELECT id, uid, occurred_at, actor, root_actor, connection_id, kind,
                    COALESCE(entity_type, object_type) AS object_type, entity_id,
                    CASE WHEN object_type = 'event' THEN payload -> 'labels' END AS labels,
                    operation_id, cause_id,
                    (SELECT bool_or(d.set_aside_at IS NOT NULL) FROM kernel.deliveries d
                     WHERE d.event_id = e.id) AS set_aside,
                    CASE WHEN object_type = 'incoming' THEN
                        (SELECT jsonb_build_object('service_id', i.service_id, 'sender', i.sender,
                             'contract_id', i.contract_id, 'method', i.method,
                             'contract_version', i.contract_version,
                             'version_from', i.version_from, 'error', i.error,
                             'identifying', i.identify_at IS NOT NULL, 'identifier_personal',
                             COALESCE((i.identifying ->> 'personal')::boolean, false),
                             'processing', i.content IS NOT NULL
                                 AND (i.process_at IS NOT NULL OR i.replay_at IS NOT NULL),
                             'processed', i.processed_at IS NOT NULL,
                             'warned', i.warnings IS NOT NULL,
                             'abandoned', i.error IS NOT NULL
                                 AND (i.abandoned_at IS NOT NULL OR i.content IS NULL),
                             'retention', CASE WHEN r.event_id IS NOT NULL THEN
                                 jsonb_build_object('due_at', r.due_at, 'action', r.action,
                                     'done', r.done, 'done_at', r.done_at,
                                     'soon', r.done_at IS NULL AND i.error IS NOT NULL
                                         AND i.abandoned_at IS NULL AND r.due_at <= ",
            soon!(),
            ") END)
                         FROM kernel.incoming i
                              LEFT JOIN kernel.incoming_retention r USING (event_id) WHERE i.event_id = e.uid) END AS incoming
             FROM kernel.events e WHERE true"
        ),
        Place::System => {
            "SELECT id, uid, occurred_at, actor, NULL::text AS root_actor, connection_id, kind, object_type,
                    entity_id, NULL::jsonb AS labels, operation_id, NULL::uuid AS cause_id, NULL::boolean AS set_aside,
                    NULL::jsonb AS incoming
             FROM system.events e WHERE true"
        }
    })
}

fn select(
    place: Place,
    filters: &Filters,
    before: Option<(DateTime<Utc>, Place, i64)>,
    limit: i64,
) -> QueryBuilder<Postgres> {
    let mut query = rows(place);
    if let Some(object) = &filters.object {
        query.push(" AND (object_type = ").push_bind(object.clone());
        if place == Place::Company {
            query.push(" OR entity_type = ").push_bind(object.clone());
        }
        query.push(")");
    }
    if let Some(event) = &filters.event {
        query.push(" AND kind = ").push_bind(event.clone());
    }
    let asked = filters.incoming();
    let personal = filters.personal || filters.waiting || filters.expiring;
    if !asked.is_empty() || filters.warned || personal {
        match place {
            Place::System => {
                query.push(" AND false");
            }
            Place::Company => {
                query.push(" AND uid IN (SELECT event_id FROM kernel.incoming WHERE true");
                for (column, value) in asked {
                    query.push(format!(" AND {column} = "));
                    query.push_bind(value.clone());
                }
                if filters.warned {
                    query.push(" AND warnings IS NOT NULL AND processed_at IS NOT NULL");
                }
                if personal {
                    query.push(
                        " AND event_id IN (SELECT event_id FROM kernel.incoming_retention
                                           WHERE true",
                    );
                    if filters.waiting || filters.expiring {
                        query.push(" AND done_at IS NULL");
                    }
                    if filters.expiring {
                        query.push(concat!(" AND due_at <= ", soon!()));
                    }
                    query.push(")");
                }
                if filters.expiring {
                    query.push(" AND error IS NOT NULL AND abandoned_at IS NULL");
                }
                query.push(")");
            }
        }
    }
    match filters.actor.as_deref() {
        // `;` comes right after `:`.
        Some(super::SYSTEM) => {
            query.push(
                " AND (actor = 'system' OR (actor COLLATE \"C\" >= 'system:'
                                            AND actor COLLATE \"C\" < 'system;'))",
            );
        }
        Some(actor) => {
            query.push(" AND actor = ").push_bind(actor.to_owned());
        }
        None => {}
    }
    if let Some(days) = filters.days {
        query
            .push(" AND occurred_at >= now() - make_interval(days => ")
            .push_bind(days)
            .push(")");
    }
    if let Some((at, of, id)) = before {
        // At the same time, what is in the system database comes last.
        let id = match place.cmp(&of) {
            std::cmp::Ordering::Equal => id,
            std::cmp::Ordering::Less => i64::MAX,
            std::cmp::Ordering::Greater => 0,
        };
        query.push(" AND (occurred_at, id) < (").push_bind(at);
        query.push(", ").push_bind(id).push(")");
    }
    query.push(" ORDER BY occurred_at DESC, id DESC LIMIT ");
    query.push_bind(limit);
    query
}

pub(super) struct Journal {
    pub company: TenantTx,
    system: SystemTx,
    /// With the types of record of the tenant.
    pub catalogue: Catalogue,
}

impl Journal {
    pub async fn open(db: &Db, ctx: &Context, catalogue: &Catalogue) -> Result<Self> {
        let mut company = db.begin(ctx, Permission::Admin).await?;
        Ok(Self {
            catalogue: catalogue.with_former(&mut company).await?,
            company,
            system: db.begin_system(ctx, Permission::Admin).await?,
        })
    }

    fn conn(&mut self, place: Place) -> &mut PgConnection {
        match place {
            Place::Company => self.company.conn(),
            Place::System => self.system.conn(),
        }
    }

    async fn find(&mut self, uid: Uuid) -> Result<Option<(Place, Row)>> {
        for place in [Place::Company, Place::System] {
            let mut query = rows(place);
            query.push(" AND uid = ").push_bind(uid);
            let row = query
                .build_query_as()
                .fetch_optional(self.conn(place))
                .await?;
            if let Some(row) = row {
                return Ok(Some((place, row)));
            }
        }
        Ok(None)
    }

    /// The event about an object just before another one. It is the one that this other
    /// one names, if it was recorded since events do.
    async fn previous(&mut self, object: Uuid, event: i64) -> Result<Option<Row>> {
        let mut query = rows(Place::Company);
        query.push(" AND entity_id = ").push_bind(object);
        query.push(" AND id < ").push_bind(event);
        query.push(" ORDER BY id DESC LIMIT 1");
        let found = query.build_query_as();
        Ok(found.fetch_optional(self.company.conn()).await?)
    }

    async fn led_to(&mut self, cause: Uuid) -> Result<Vec<Row>> {
        let mut query = rows(Place::Company);
        query.push(" AND cause_id = ").push_bind(cause);
        query.push(" ORDER BY id LIMIT ").push_bind(MAX_LED_TO);
        Ok(query
            .build_query_as()
            .fetch_all(self.company.conn())
            .await?)
    }

    async fn reactions(&mut self, event: i64) -> Result<Vec<(String, bool)>> {
        Ok(sqlx::query_as(
            "SELECT listener, set_aside_at IS NOT NULL FROM kernel.deliveries
             WHERE event_id = $1 ORDER BY listener",
        )
        .bind(event)
        .fetch_all(self.company.conn())
        .await?)
    }

    /// What an event that the tenant made holds.
    async fn sent(&mut self, event: i64) -> Result<SentEvent> {
        let content: Value = sqlx::query_scalar("SELECT payload FROM kernel.events WHERE id = $1")
            .bind(event)
            .fetch_one(self.company.conn())
            .await?;
        Ok(serde_json::from_value(content)?)
    }

    async fn changes(&mut self, place: Place, operation: Uuid) -> Result<Vec<Change>> {
        let function = match place {
            Place::Company => "kernel.changes",
            Place::System => "system.changes",
        };
        let mut changes: Vec<Change> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT operation_id, table_name, row_id, action, before, after
             FROM {function}($1) ORDER BY tracking_id"
        )))
        .bind(vec![operation])
        .fetch_all(self.conn(place))
        .await?;
        if let Place::Company = place {
            Masks::of(&mut self.company).await?.hide_all(&mut changes);
        }
        Ok(changes)
    }

    async fn told(&mut self, rows: Vec<Row>) -> Result<Vec<JournalEvent>> {
        let actors = rows.iter().map(|row| &row.actor);
        let people = self
            .people(actors.chain(rows.iter().filter_map(|row| row.root_actor.as_ref())))
            .await?;
        let connections = self.connections(&rows).await?;
        let named = rows.iter().flat_map(|row| {
            let own = self.catalogue.object(&row.object_type);
            let own = own.and_then(|object| Some((object.name, row.entity_id?.to_string())));
            [own, self.stuck_on(row)]
        });
        let named = named.flatten().collect();
        let titles = self.titles(named).await?;
        let waiting = rows.iter().filter(|row| {
            let incoming = row.incoming.as_ref();
            incoming.is_some_and(|told| told.processing && told.error.is_none())
        });
        let waiting = waiting.map(|row| row.uid).collect();
        let waiting = queues::blocking(&mut self.company, waiting).await?;
        let told = rows.into_iter().map(|row| {
            let object = self.catalogue.object(&row.object_type);
            JournalEvent {
                stuck_on: (self.stuck_on(&row)).and_then(|named| titles.get(&named).cloned()),
                waits_for: waiting.get(&row.uid).copied().map(Into::into),
                id: row.uid,
                occurred_at: row.occurred_at,
                actor_name: people.get(&row.actor).cloned(),
                actor: row.actor,
                connection: (row.connection_id).and_then(|id| connections.get(&id).cloned()),
                origin_name: row.root_actor.as_ref().and_then(|o| people.get(o).cloned()),
                origin: row.root_actor,
                event_names: self.catalogue.event(&row.kind).map(|event| event.names),
                event_labels: row.labels,
                event: row.kind,
                object_names: object.map(|object| object.names),
                title: object.and_then(|object| {
                    let named = (object.name, row.entity_id?.to_string());
                    titles.get(&named).cloned()
                }),
                object_type: row.object_type,
                object_id: row.entity_id,
                handling: row.set_aside.map(handling),
                incoming: row.incoming,
            }
        });
        Ok(told.collect())
    }

    /// Names of the connections through which these were done.
    async fn connections(&mut self, rows: &[Row]) -> Result<HashMap<Uuid, String>> {
        let ids: Vec<Uuid> = rows.iter().filter_map(|row| row.connection_id).collect();
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        // Those of a copy are in its own base: they only start to change its settings here.
        let in_copies: Vec<(Uuid, String)> = sqlx::query_as(
            "SELECT connection_id, connection_name FROM system.settings_batches
             WHERE connection_id = ANY ($1) AND connection_name IS NOT NULL",
        )
        .bind(&ids)
        .fetch_all(self.system.conn())
        .await?;
        let names: Vec<(Uuid, String)> =
            sqlx::query_as("SELECT id, name FROM kernel.connections WHERE id = ANY ($1)")
                .bind(ids)
                .fetch_all(self.company.conn())
                .await?;
        Ok(in_copies.into_iter().chain(names).collect())
    }

    /// The record that the error of a message is about.
    fn stuck_on(&self, row: &Row) -> Option<Named> {
        self.record_of(row.incoming.as_ref()?.error.as_ref()?)
    }

    /// The same for the error itself.
    pub fn record_of(&self, error: &IncomingError) -> Option<Named> {
        let IncomingError::Step { failure, .. } = error else {
            return None;
        };
        let StepFailure::Archived { object, id } = &**failure else {
            return None;
        };
        Some((self.catalogue.object(object)?.name, id.to_string()))
    }

    /// Names of the actors that are people, former members included.
    pub async fn people(
        &mut self,
        actors: impl Iterator<Item = &String>,
    ) -> Result<HashMap<String, String>> {
        let ids: HashSet<Uuid> = actors
            .filter_map(|actor| actor.strip_prefix("user:")?.parse().ok())
            .collect();
        let names: Vec<(String, String)> = sqlx::query_as(
            "SELECT 'user:' || user_id, name FROM kernel.members WHERE user_id = ANY ($1)",
        )
        .bind(ids.into_iter().collect::<Vec<_>>())
        .fetch_all(self.company.conn())
        .await?;
        Ok(names.into_iter().collect())
    }

    /// Latest names of some objects, those that no longer exist included.
    pub async fn titles(&mut self, mut asked: HashSet<Named>) -> Result<HashMap<Named, Title>> {
        let mut titles = HashMap::new();
        // Named by another object, itself never named by a third one.
        let mut same_as: Vec<(Named, Named)> = Vec::new();
        for _ in 0..2 {
            let mut by_type: HashMap<&'static str, Vec<String>> = HashMap::new();
            for (object, value) in asked.drain() {
                by_type.entry(object).or_default().push(value);
            }
            for (name, values) in by_type {
                let Some(object) = self.catalogue.object(name) else {
                    continue;
                };
                for (value, columns) in self.titled(object, values).await? {
                    let target = object
                        .title
                        .first()
                        .and_then(|column| link_of(object.links, column));
                    if let (Some(target), Some(Value::String(id))) = (target, columns.first()) {
                        asked.insert((target, id.clone()));
                        same_as.push(((name, value), (target, id.clone())));
                    } else if let Some(title) = title(&columns) {
                        titles.insert((name, value), title);
                    }
                }
            }
        }
        for (one, other) in same_as {
            if let Some(title) = titles.get(&other).cloned() {
                titles.insert(one, title);
            }
        }
        Ok(titles)
    }

    /// The columns that make the names of some objects of a type.
    async fn titled(
        &mut self,
        object: &ObjectType,
        values: Vec<String>,
    ) -> Result<Vec<(String, Vec<Value>)>> {
        if object.title.is_empty() {
            return Ok(Vec::new());
        }
        let place = if object.is_common() {
            Place::System
        } else {
            Place::Company
        };
        // An id, or the key of a type, which never looks like one.
        let (ids, keys): (Vec<_>, Vec<_>) = values
            .into_iter()
            .partition(|value| value.parse::<Uuid>().is_ok());
        let mut found = Vec::new();
        for (column, values) in [(object.id, ids), ("key", keys)] {
            if values.is_empty() {
                continue;
            }
            // The index is not the same.
            let mut filter = if column == "id" {
                "h.row_id = ANY ($1::uuid[])".to_owned()
            } else {
                format!("h.data ->> '{column}' = ANY ($1)")
            };
            match object.list {
                None => {}
                Some(ListKey::Of(list)) => {
                    filter += &format!(" AND h.data ->> 'list' = '{list}'");
                }
                Some(ListKey::Own) => filter += " AND strpos(h.data ->> 'list', '.') = 0",
            }
            let columns: Vec<_> = object
                .title
                .iter()
                .map(|column| format!("h.data -> '{column}'"))
                .collect();
            // All these names only come from literals in the code.
            let rows: Vec<(String, Value)> = sqlx::query_as(AssertSqlSafe(format!(
                "SELECT DISTINCT ON (h.data ->> '{column}')
                        h.data ->> '{column}', jsonb_build_array({})
                 FROM {}_history h WHERE {filter}
                 ORDER BY h.data ->> '{column}', h.tracking_id DESC",
                columns.join(", "),
                object.table,
            )))
            .bind(values)
            .fetch_all(self.conn(place))
            .await?;
            for (value, columns) in rows {
                found.push((value, serde_json::from_value(columns)?));
            }
        }
        Ok(found)
    }

    /// What an event changed in its object, and in the rows that belong to it.
    async fn fields(
        &mut self,
        object: &'static ObjectType,
        id: Uuid,
        at: DateTime<Utc>,
        changes: &[Change],
    ) -> Result<Vec<FieldChange>> {
        let mut told = Vec::new();
        let mut links = Vec::new();
        let mut added = Vec::new();
        let parts = object
            .parts
            .iter()
            .map(|part| (part.table, &part.properties));
        for (table, properties) in [(object.table, &object.properties)]
            .into_iter()
            .chain(parts)
        {
            let Some(properties) = properties else {
                continue;
            };
            let columns = (properties.columns)(&mut self.company, properties.target, at);
            let mut columns: Vec<_> = columns.await?.into_keys().collect();
            columns.sort();
            added.push((table, properties.target, columns));
        }
        let mut tell = |change: &Change, key: &str, names, part, extended, all: Links| {
            if !change.differs(key) {
                return;
            }
            let value = |row: &Option<Value>| {
                let value = row.as_ref().and_then(|row| row.get(key).cloned());
                value.unwrap_or(Value::Null)
            };
            let (before, after) = (value(&change.before), value(&change.after));
            links.push([&before, &after].map(|value| Linked::of(all, key, value)));
            told.push(FieldChange {
                part,
                key: key.to_owned(),
                names,
                extended,
                before,
                after,
                before_title: None,
                after_title: None,
            });
        };
        for change in changes {
            if change.table_name == object.table && change.belongs_to(object.id, id) {
                for column in object.all_fields() {
                    let names = Some(column.names);
                    tell(change, column.key, names, None, None, object.links);
                }
                for (target, column) in added_to(&added, object.table) {
                    tell(change, column, None, None, Some(target.to_owned()), &[]);
                }
            }
            for part in object.parts {
                if change.table_name == part.table && change.belongs_to(part.owner, id) {
                    let mut fields = object.fields.iter();
                    let whole = fields.find(|column| column.key == part.field);
                    let whole = whole.map(|column| column.names);
                    for column in part.columns {
                        tell(
                            change,
                            column.key,
                            Some(column.names),
                            whole,
                            None,
                            part.links,
                        );
                    }
                    for (target, column) in added_to(&added, part.table) {
                        tell(change, column, None, whole, Some(target.to_owned()), &[]);
                    }
                }
            }
        }
        let asked = links.iter().flatten().flat_map(Linked::all).collect();
        let mut titles = self.titles(asked).await?;
        titles.extend(block_titles(self.catalogue.blocks()));
        for (field, [before, after]) in told.iter_mut().zip(links) {
            field.before_title = before.title(&titles);
            field.after_title = after.title(&titles);
        }
        Ok(told)
    }
}

/// The columns of the custom properties of a table, each with its target.
fn added_to<'a>(
    added: &'a [(&'static str, &'static str, Vec<String>)],
    table: &str,
) -> impl Iterator<Item = (&'static str, &'a str)> {
    let of = added.iter().filter(move |(name, ..)| *name == table);
    of.flat_map(|(_, target, columns)| columns.iter().map(|column| (*target, column.as_str())))
}

/// Objects that a value leads to, by their type, and their id or their key.
pub(crate) type Named = (&'static str, String);

/// What the value of a column leads to.
pub(crate) enum Linked {
    Nothing,
    One(Named),
    /// The value is an array.
    Several(Vec<Named>),
}

impl Linked {
    pub fn of(links: Links, column: &str, value: &Value) -> Self {
        let Some(object) = link_of(links, column) else {
            return Self::Nothing;
        };
        let named = |value: &Value| Some((object, value.as_str()?.to_owned()));
        match value {
            Value::Array(values) => Self::Several(values.iter().filter_map(named).collect()),
            value => named(value).map_or(Self::Nothing, Self::One),
        }
    }

    fn all(&self) -> Vec<Named> {
        match self {
            Self::Nothing => Vec::new(),
            Self::One(one) => vec![one.clone()],
            Self::Several(all) => all.clone(),
        }
    }

    /// Several objects have one title, with all their names.
    pub fn title(&self, titles: &HashMap<Named, Title>) -> Option<Title> {
        match self {
            Self::Nothing => None,
            Self::One(one) => titles.get(one).cloned(),
            Self::Several(all) => {
                let title = |one: &Named| {
                    let known = titles.get(one).cloned();
                    known.unwrap_or_else(|| Title::Text(one.1.clone()))
                };
                joined(&all.iter().map(title).collect::<Vec<_>>())
            }
        }
    }
}

/// In each language that one of them has.
fn joined(titles: &[Title]) -> Option<Title> {
    let languages: BTreeSet<&String> = titles
        .iter()
        .filter_map(|title| match title {
            Title::Text(_) => None,
            Title::Labels(names) => Some(names.keys()),
        })
        .flatten()
        .collect();
    let all = |language: Option<&String>| {
        let names = titles.iter().filter_map(|title| match title {
            Title::Text(text) => Some(text.as_str()),
            Title::Labels(names) => {
                let own = language.and_then(|language| names.get(language));
                own.or_else(|| names.values().next()).map(String::as_str)
            }
        });
        names.collect::<Vec<_>>().join(", ")
    };
    match (titles.is_empty(), languages.is_empty()) {
        (true, _) => None,
        (_, true) => Some(Title::Text(all(None))),
        _ => {
            let names = languages.into_iter().map(|of| (of.clone(), all(Some(of))));
            Some(Title::Labels(names.collect()))
        }
    }
}

/// The modules of the program, that those of the tenants lead to.
pub(crate) fn block_titles(blocks: &[Block]) -> impl Iterator<Item = (Named, Title)> {
    blocks.iter().filter_map(|block| {
        let title = title(&[json!(block.names)])?;
        Some(((MODULE, block.key.to_owned()), title))
    })
}

pub(crate) fn title(columns: &[Value]) -> Option<Title> {
    if let [labels @ Value::Object(_)] = columns {
        return serde_json::from_value(labels.clone())
            .ok()
            .map(Title::Labels);
    }
    let texts: Vec<_> = columns.iter().filter_map(Value::as_str).collect();
    (!texts.is_empty()).then(|| Title::Text(texts.join(" ")))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_name_is_made_of_what_is_filled_in() {
        let text = |text: &str| Some(Title::Text(text.to_owned()));
        assert_eq!(title(&[json!("Anne"), json!("Riou")]), text("Anne Riou"));
        assert_eq!(title(&[Value::Null, json!("Riou")]), text("Riou"));
        assert_eq!(title(&[Value::Null]), None);
        let labels = BTreeMap::from([("fr".to_owned(), "Bois".to_owned())]);
        assert_eq!(
            title(&[json!({ "fr": "Bois" })]),
            Some(Title::Labels(labels))
        );
    }
}

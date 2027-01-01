//! For the administrators of a tenant: the messages in error, what waits for them, and how
//! to have them done or given up.
//!
//! What a message is about may be about people: it is never in the address of a page, nor
//! in an error. A page is asked for with the id of one of its messages.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use axum::Extension;
use axum::extract::State;
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use super::IncomingError;
use super::failures::Known;
use super::journal::{Journal, Named, Title, WaitsFor, out_of_range};
use super::queues::{AllExpected, expected, with_expected};
use super::replaying;
use super::retention::{RetentionDone, soon};
use crate::actions::Action;
use crate::culture::Names;
use crate::http::{Json, Path, Query};
use crate::{Context, Db, Error, Permission, Reason, Result, TenantTx};

/// Lines of a page, and messages asked for again at once.
const MAX_PAGE: usize = 100;
/// Messages told about the same thing: those still to be done, then the last ones done.
const MAX_LEFT: i64 = 200;
const MAX_DONE: i64 = 50;

/// What is changed here. The screens have something to do for each one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub(super) enum BlockageAction {
    /// One message.
    Replay,
    /// Several at once.
    ReplaySelected,
    Abandon,
}

type Told = Action<BlockageAction>;

impl BlockageAction {
    const fn names(self) -> Names {
        match self {
            Self::Replay => Names::new(
                "Rejouer",
                "Replay",
                "Reprocesar",
                "Erneut verarbeiten",
                "Rielabora",
            ),
            Self::ReplaySelected => Names::new(
                "Rejouer la sélection",
                "Replay the selection",
                "Reprocesar la selección",
                "Auswahl erneut verarbeiten",
                "Rielabora la selezione",
            ),
            Self::Abandon => Names::new(
                "Abandonner",
                "Abandon",
                "Abandonar",
                "Verwerfen",
                "Abbandona",
            ),
        }
    }

    /// `off`: what would refuse it now.
    fn told(self, off: Option<&Error>) -> Told {
        Action::new(self, self.names(), off)
    }
}

/// What can be done with a message in error. Settings that are being changed refuse
/// nothing: what is asked for meanwhile is done once it is over.
fn of_message(replaying: bool) -> Vec<Told> {
    let off = replaying.then(being_replayed);
    [BlockageAction::Replay, BlockageAction::Abandon]
        .map(|action| action.told(off.as_ref()))
        .into()
}

/// With one that was anonymised or erased: nobody asks for it again, and why.
fn of_handled(done: RetentionDone) -> Vec<Told> {
    vec![BlockageAction::Replay.told(Some(&done.refusal()))]
}

/// With several lines: nothing if there is none.
fn of_lines(replaying: &[bool]) -> Vec<Told> {
    if replaying.is_empty() {
        return Vec::new();
    }
    let off = replaying.iter().all(|one| *one).then(being_replayed);
    vec![BlockageAction::ReplaySelected.told(off.as_ref())]
}

fn being_replayed() -> Error {
    Error::conflict(Reason::MessageReplaying)
}

type Knowledge = Extension<Arc<Known>>;

#[derive(Deserialize)]
pub(super) struct Filters {
    service: Option<Uuid>,
    /// Name of a type of record.
    object: Option<String>,
    /// A part of the identifier, short or whole.
    search: Option<String>,
    /// Id of the last one already read.
    after: Option<Uuid>,
}

/// A page of what is blocked.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct BlockagePage {
    /// On several of them at once.
    actions: Vec<Told>,
    /// The oldest first.
    blockages: Vec<Blockage>,
}

/// What is blocked: a message in error, and those that wait for it.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct Blockage {
    /// Of the first message in error.
    id: Uuid,
    received_at: DateTime<Utc>,
    service_id: Uuid,
    sender: String,
    method: Option<String>,
    /// What it is about. Without both, nothing waits for it.
    object: Option<String>,
    object_names: Option<Names>,
    /// As it was before it was shortened, if it was.
    identifier: Option<String>,
    /// That identifier is about people.
    personal: bool,
    error: IncomingError,
    /// Name of the record that the error is about.
    stuck_on: Option<Title>,
    actions: Vec<Told>,
    /// Messages that wait for it.
    #[ts(type = "number")]
    waiting: i64,
    /// One that came after it was already done: it would undo it.
    overtaken: bool,
}

#[derive(sqlx::FromRow)]
struct Line {
    event_id: Uuid,
    received_at: DateTime<Utc>,
    service_id: Uuid,
    sender: String,
    method: Option<String>,
    object: Option<String>,
    identifier: Option<String>,
    personal: bool,
    error: Jsonb<IncomingError>,
    replaying: bool,
    waiting: i64,
    overtaken: bool,
}

/// The messages in error that keep others, or that nothing waits for: `open`. Of several
/// about the same thing, only the first.
macro_rules! open {
    () => {
        concat!(
            "WITH ",
            expected!(),
            ", found AS (
                 SELECT m.event_id, m.received_at, m.service_id, m.sender, m.external_id,
                     CASE WHEN m.external_id IS NOT NULL THEN o.object END AS object
                 FROM ",
            with_expected!("m", "o"),
            "    WHERE m.error IS NOT NULL AND m.abandoned_at IS NULL AND m.content IS NOT NULL
             ), open AS (
                 (SELECT DISTINCT ON (sender, object, external_id) * FROM found
                  WHERE object IS NOT NULL
                  ORDER BY sender, object, external_id, received_at, event_id)
                 UNION ALL SELECT * FROM found WHERE object IS NULL
             ) "
        )
    };
}

/// Whether a message that came after `m`, about the same object `object`, was done.
macro_rules! overtaken {
    ($object:literal) => {
        concat!(
            "EXISTS (SELECT FROM ",
            with_expected!("l", "q"),
            "    WHERE l.sender = m.sender AND l.external_id = m.external_id
                     AND q.object = ",
            $object,
            "    AND l.processed_at IS NOT NULL
                     AND (l.received_at, l.event_id) > (m.received_at, m.event_id))"
        )
    };
}

pub(super) async fn list(
    State(db): State<Db>,
    Extension(known): Knowledge,
    ctx: Context,
    Query(filters): Query<Filters>,
) -> Result<Json<BlockagePage>> {
    let mut journal = Journal::open(&db, &ctx, &known.catalogue).await?;
    let all = AllExpected::read(&mut journal.company).await?;
    let search = filters.search.filter(|search| !search.trim().is_empty());
    let lines: Vec<Line> = sqlx::query_as(concat!(
        open!(),
        "SELECT m.event_id, m.received_at, m.service_id, m.sender, m.method, open.object,
             COALESCE(m.content ->> '_external_id_full', m.external_id) AS identifier,
             COALESCE((m.identifying ->> 'personal')::boolean, false) AS personal,
             m.error, m.replay_at IS NOT NULL AS replaying,
             (SELECT count(*) FROM ",
        with_expected!("w", "q"),
        "     WHERE w.sender = m.sender AND w.external_id = m.external_id
                  AND q.object = open.object AND w.process_at IS NOT NULL
                  AND (w.process_at IS NOT NULL OR w.error IS NOT NULL)
                  AND w.abandoned_at IS NULL
                  AND (w.received_at, w.event_id) > (m.received_at, m.event_id)) AS waiting,
             ",
        overtaken!("open.object"),
        "    AS overtaken
         FROM open JOIN kernel.incoming m USING (event_id)
         WHERE ($5::uuid IS NULL OR m.service_id = $5)
             AND ($6::text IS NULL OR open.object = $6)
             AND ($7::text IS NULL OR strpos(lower(m.external_id), lower($7)) > 0
                  OR strpos(lower(m.content ->> '_external_id_full'), lower($7)) > 0)
             AND ($8::uuid IS NULL OR (m.received_at, m.event_id) >
                  (SELECT received_at, event_id FROM kernel.incoming WHERE event_id = $8))
         ORDER BY m.received_at, m.event_id LIMIT $9"
    ))
    .bind(&all.services)
    .bind(&all.versions)
    .bind(&all.methods)
    .bind(&all.objects)
    .bind(filters.service)
    .bind(filters.object)
    .bind(search.as_deref().map(str::trim))
    .bind(filters.after)
    .bind(MAX_PAGE as i64)
    .fetch_all(journal.company.conn())
    .await?;
    let stuck: HashMap<Uuid, Named> = lines
        .iter()
        .filter_map(|line| Some((line.event_id, journal.record_of(&line.error)?)))
        .collect();
    let titles = journal.titles(stuck.values().cloned().collect()).await?;
    let replaying: Vec<bool> = lines.iter().map(|line| line.replaying).collect();
    let blockages = lines.into_iter().map(|line| Blockage {
        stuck_on: (stuck.get(&line.event_id)).and_then(|named| titles.get(named).cloned()),
        object_names: names_of(&journal, line.object.as_deref()),
        id: line.event_id,
        received_at: line.received_at,
        service_id: line.service_id,
        sender: line.sender,
        method: line.method,
        object: line.object,
        identifier: line.identifier,
        personal: line.personal,
        error: line.error.0,
        actions: of_message(line.replaying),
        waiting: line.waiting,
        overtaken: line.overtaken,
    });
    Ok(Json(BlockagePage {
        actions: of_lines(&replaying),
        blockages: blockages.collect(),
    }))
}

fn names_of(journal: &Journal, object: Option<&str>) -> Option<Names> {
    journal.catalogue.object(object?).map(|object| object.names)
}

/// How many there are, and what they can be asked for with.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct BlockageSummary {
    count: usize,
    /// Messages in error that are given up soon, at their date.
    #[ts(type = "number")]
    expiring: i64,
    /// The first of these dates.
    expiring_at: Option<DateTime<Utc>>,
    services: Vec<BlockedService>,
    objects: Vec<BlockedObject>,
}

#[derive(Serialize, PartialEq, Eq, Hash, TS)]
#[ts(export)]
struct BlockedService {
    id: Uuid,
    sender: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct BlockedObject {
    name: String,
    names: Option<Names>,
}

pub(super) async fn summary(
    State(db): State<Db>,
    Extension(known): Knowledge,
    ctx: Context,
) -> Result<Json<BlockageSummary>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let all = AllExpected::read(&mut tx).await?;
    let open: Vec<(Uuid, String, Option<String>, i64)> = sqlx::query_as(concat!(
        open!(),
        "SELECT service_id, max(sender), object, count(*) FROM open
         GROUP BY service_id, object ORDER BY max(sender), service_id, object"
    ))
    .bind(&all.services)
    .bind(&all.versions)
    .bind(&all.methods)
    .bind(&all.objects)
    .fetch_all(tx.conn())
    .await?;
    let count = open.iter().map(|(.., count)| *count).sum::<i64>();
    let (expiring, expiring_at): (i64, Option<DateTime<Utc>>) = sqlx::query_as(concat!(
        "SELECT count(*), min(r.due_at)
         FROM kernel.incoming_retention r JOIN kernel.incoming i USING (event_id)
         WHERE r.done_at IS NULL AND i.error IS NOT NULL AND i.abandoned_at IS NULL
             AND r.due_at <= ",
        soon!()
    ))
    .fetch_one(tx.conn())
    .await?;
    let mut objects: Vec<&String> = open
        .iter()
        .filter_map(|(_, _, one, _)| one.as_ref())
        .collect();
    objects.sort();
    objects.dedup();
    // Most often, there is nothing to name.
    let objects = match objects.is_empty() {
        true => Vec::new(),
        false => {
            let catalogue = known.catalogue.with_former(&mut tx).await?;
            let told = objects.into_iter().map(|name| BlockedObject {
                names: catalogue.object(name).map(|object| object.names),
                name: name.clone(),
            });
            told.collect()
        }
    };
    let mut seen = HashSet::new();
    let services = open.iter().filter(|(id, ..)| seen.insert(*id));
    let services = services.map(|(id, sender, ..)| BlockedService {
        id: *id,
        sender: sender.clone(),
    });
    Ok(Json(BlockageSummary {
        count: usize::try_from(count).unwrap_or_default(),
        expiring,
        expiring_at,
        services: services.collect(),
        objects,
    }))
}

/// Where a message is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
enum MessageState {
    Processed,
    Error,
    Abandoned,
    /// It is being done, or someone asked for it again.
    Processing,
    /// Another one is in error.
    Waiting,
    /// It is kept, and the settings say nothing to do with it.
    Nothing,
}

/// All that came about the same thing.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct MessageQueue {
    service_id: Uuid,
    sender: String,
    object: Option<String>,
    object_names: Option<Names>,
    /// As it was before it was shortened, if it was.
    identifier: Option<String>,
    personal: bool,
    /// What these messages wrote, when it is a single record.
    record: Option<QueueRecord>,
    /// In the order that they came.
    messages: Vec<QueuedMessage>,
    /// Others that are not shown: done long ago, or still to be done.
    #[ts(type = "number")]
    older: i64,
    #[ts(type = "number")]
    newer: i64,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct QueueRecord {
    id: Uuid,
    title: Option<Title>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct QueuedMessage {
    id: Uuid,
    received_at: DateTime<Utc>,
    service_id: Uuid,
    method: Option<String>,
    version: Option<String>,
    state: MessageState,
    /// Only for one in error, or that was before it was anonymised or erased.
    actions: Vec<Told>,
    error: Option<IncomingError>,
    stuck_on: Option<Title>,
    /// The one in error that it waits for.
    waits_for: Option<WaitsFor>,
    /// How many messages go on if this one is given up.
    #[ts(type = "number")]
    frees: i64,
    overtaken: bool,
    abandoned_at: Option<DateTime<Utc>>,
    /// Name of who gave it up.
    abandoned_by: Option<String>,
}

#[derive(sqlx::FromRow)]
struct One {
    event_id: Uuid,
    received_at: DateTime<Utc>,
    service_id: Uuid,
    method: Option<String>,
    contract_version: Option<String>,
    error: Option<Jsonb<IncomingError>>,
    is_processed: bool,
    is_processing: bool,
    is_erased: bool,
    emptied: Option<RetentionDone>,
    overtaken: bool,
    abandoned_at: Option<DateTime<Utc>>,
    abandoned_by: Option<String>,
}

impl One {
    fn is_in_error(&self) -> bool {
        self.error.is_some() && self.abandoned_at.is_none() && !self.is_erased
    }
}

/// `message`: any of them.
pub(super) async fn queue(
    State(db): State<Db>,
    Extension(known): Knowledge,
    ctx: Context,
    Path(message): Path<Uuid>,
) -> Result<Json<MessageQueue>> {
    #[derive(sqlx::FromRow)]
    struct About {
        service_id: Uuid,
        sender: String,
        external_id: Option<String>,
        object: Option<String>,
        identifier: Option<String>,
        personal: bool,
    }
    let mut journal = Journal::open(&db, &ctx, &known.catalogue).await?;
    let all = AllExpected::read(&mut journal.company).await?;
    let about: Option<About> = sqlx::query_as(concat!(
        "WITH ",
        expected!(),
        "SELECT m.service_id, m.sender, m.external_id, o.object,
             COALESCE(m.content ->> '_external_id_full', m.external_id) AS identifier,
             COALESCE((m.identifying ->> 'personal')::boolean, false) AS personal
         FROM ",
        with_expected!("m", "o"),
        " WHERE m.event_id = $5"
    ))
    .bind(&all.services)
    .bind(&all.versions)
    .bind(&all.methods)
    .bind(&all.objects)
    .bind(message)
    .fetch_optional(journal.company.conn())
    .await?;
    let about = about.ok_or(Error::NotFound)?;
    let object = about.external_id.as_ref().and(about.object.as_ref());
    let ones: Vec<One> = sqlx::query_as(concat!(
        "WITH ",
        expected!(),
        ", these AS (
             SELECT m.event_id, m.received_at, m.service_id, m.method, m.contract_version,
                 m.error, m.processed_at IS NOT NULL AS is_processed,
                 m.process_at IS NOT NULL OR m.replay_at IS NOT NULL AS is_processing,
                 m.content IS NULL AS is_erased, m.abandoned_at, m.abandoned_by,
                 (SELECT done FROM kernel.incoming_retention r
                  WHERE r.event_id = m.event_id) AS emptied,
                 (m.process_at IS NOT NULL OR m.error IS NOT NULL) AND m.abandoned_at IS NULL
                     AS is_left,
                 m.error IS NOT NULL AND m.abandoned_at IS NULL AND ",
        overtaken!("$6"),
        "            AS overtaken
             FROM ",
        with_expected!("m", "o"),
        "    WHERE m.event_id = $5 OR (m.sender = $7 AND m.external_id = $8 AND o.object = $6)
         )
         SELECT * FROM (
             (SELECT * FROM these WHERE is_left ORDER BY received_at, event_id LIMIT $9)
             UNION
             (SELECT * FROM these WHERE NOT is_left ORDER BY received_at DESC, event_id DESC
              LIMIT $10)
             UNION
             (SELECT * FROM these WHERE event_id = $5)
         ) AS told ORDER BY received_at, event_id"
    ))
    .bind(&all.services)
    .bind(&all.versions)
    .bind(&all.methods)
    .bind(&all.objects)
    .bind(message)
    .bind(object)
    .bind(&about.sender)
    .bind(&about.external_id)
    .bind(MAX_LEFT)
    .bind(MAX_DONE)
    .fetch_all(journal.company.conn())
    .await?;
    let first = ones.iter().find(|one| one.is_in_error());
    let first = first.map(|one| (one.event_id, one.received_at));
    let (done, left, frees): (i64, i64, i64) = match object {
        None => (0, 0, 0),
        Some(object) => {
            sqlx::query_as(concat!(
                "WITH ",
                expected!(),
                ", these AS (
                     SELECT m.event_id, m.received_at, m.process_at, m.error, m.abandoned_at,
                         (m.process_at IS NOT NULL OR m.error IS NOT NULL)
                             AND m.abandoned_at IS NULL AS is_left
                     FROM ",
                with_expected!("m", "o"),
                "    WHERE m.sender = $5 AND m.external_id = $6 AND o.object = $7
                 ), next AS (
                     SELECT received_at, event_id FROM these
                     WHERE error IS NOT NULL AND abandoned_at IS NULL AND event_id <> $8
                     ORDER BY received_at, event_id LIMIT 1
                 )
                 SELECT count(*) FILTER (WHERE NOT is_left), count(*) FILTER (WHERE is_left),
                     count(*) FILTER (WHERE process_at IS NOT NULL
                         AND (received_at, event_id) > ($9, $8)
                         AND NOT EXISTS (SELECT FROM next
                                         WHERE (next.received_at, next.event_id)
                                             < (these.received_at, these.event_id)))
                 FROM these"
            ))
            .bind(&all.services)
            .bind(&all.versions)
            .bind(&all.methods)
            .bind(&all.objects)
            .bind(&about.sender)
            .bind(&about.external_id)
            .bind(object)
            .bind(first.map(|(id, _)| id))
            .bind(first.map(|(_, at)| at))
            .fetch_one(journal.company.conn())
            .await?
        }
    };
    let record = match object {
        Some(object) => record(&mut journal.company, object, &ones).await?,
        None => None,
    };
    let record_name = record.and_then(|id| {
        let object = journal.catalogue.object(object?)?;
        Some((object.name, id.to_string()))
    });
    let stuck: HashMap<Uuid, Named> = ones
        .iter()
        .filter_map(|one| Some((one.event_id, journal.record_of(one.error.as_ref()?)?)))
        .collect();
    let asked = stuck.values().chain(&record_name).cloned().collect();
    let titles = journal.titles(asked).await?;
    let people = journal
        .people(ones.iter().filter_map(|one| one.abandoned_by.as_ref()))
        .await?;
    let (mut shown_left, mut shown_done) = (0, 0);
    let messages = ones.into_iter().map(|one| {
        let is_after = first.is_some_and(|(id, at)| (at, id) < (one.received_at, one.event_id));
        let state = state(&one, is_after);
        match state {
            MessageState::Processed | MessageState::Abandoned | MessageState::Nothing => {
                shown_done += 1;
            }
            _ => shown_left += 1,
        }
        QueuedMessage {
            waits_for: first
                .filter(|_| state == MessageState::Waiting)
                .map(Into::into),
            frees: match first {
                Some((id, _)) if id == one.event_id => frees,
                _ => 0,
            },
            stuck_on: (stuck.get(&one.event_id)).and_then(|named| titles.get(named).cloned()),
            actions: match (one.is_in_error(), one.emptied) {
                (true, _) => of_message(one.is_processing),
                (false, Some(done)) if one.error.is_some() => of_handled(done),
                _ => Vec::new(),
            },
            id: one.event_id,
            received_at: one.received_at,
            service_id: one.service_id,
            method: one.method,
            version: one.contract_version,
            state,
            error: one.error.map(|Jsonb(error)| error),
            overtaken: one.overtaken,
            abandoned_at: one.abandoned_at,
            abandoned_by: one
                .abandoned_by
                .and_then(|actor| people.get(&actor).cloned()),
        }
    });
    let messages = messages.collect();
    Ok(Json(MessageQueue {
        object_names: names_of(&journal, object.map(String::as_str)),
        record: record.map(|id| QueueRecord {
            title: record_name.and_then(|named| titles.get(&named).cloned()),
            id,
        }),
        object: object.cloned(),
        service_id: about.service_id,
        sender: about.sender,
        identifier: about.identifier,
        personal: about.personal,
        messages,
        older: (done - shown_done).max(0),
        newer: (left - shown_left).max(0),
    }))
}

/// `is_after`: one before it is in error.
fn state(one: &One, is_after: bool) -> MessageState {
    match (&one.error, one.is_processing) {
        _ if one.is_processed => MessageState::Processed,
        _ if one.abandoned_at.is_some() => MessageState::Abandoned,
        (Some(_), _) if one.is_erased => MessageState::Abandoned,
        (Some(_), true) => MessageState::Processing,
        (Some(_), false) => MessageState::Error,
        (None, true) if one.is_erased => MessageState::Nothing,
        (None, true) if is_after => MessageState::Waiting,
        (None, true) => MessageState::Processing,
        (None, false) => MessageState::Nothing,
    }
}

/// The record that these messages wrote, if they wrote a single one of this type.
async fn record(tx: &mut TenantTx, object: &str, ones: &[One]) -> Result<Option<Uuid>> {
    let done = ones.iter().filter(|one| one.is_processed);
    let done: Vec<Uuid> = done.map(|one| one.event_id).collect();
    let found: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT entity_id FROM kernel.events
         WHERE cause_id = ANY ($1) AND COALESCE(entity_type, object_type) = $2
             AND entity_id IS NOT NULL LIMIT 2",
    )
    .bind(done)
    .bind(object)
    .fetch_all(tx.conn())
    .await?;
    Ok(match found[..] {
        [one] => Some(one),
        _ => None,
    })
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub(super) struct ReplayInput {
    ids: Vec<Uuid>,
}

/// Those that are asked for again: the others are not in error any more.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct Replayed {
    ids: Vec<Uuid>,
}

pub(super) async fn replay(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<ReplayInput>,
) -> Result<Json<Replayed>> {
    if !(1..=MAX_PAGE).contains(&input.ids.len()) {
        return Err(out_of_range(MAX_PAGE as i64).on("ids"));
    }
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let ids = replaying::replay(&mut tx, &input.ids).await?;
    if ids.is_empty() {
        return Err(refused(&mut tx, &input.ids).await?);
    }
    tx.commit().await?;
    Ok(Json(Replayed { ids }))
}

/// Why nothing can be done with any of these, as their actions tell it.
async fn refused(tx: &mut TenantTx, ids: &[Uuid]) -> Result<Error> {
    let done: Option<RetentionDone> = sqlx::query_scalar(
        "SELECT done FROM kernel.incoming_retention
         WHERE event_id = ANY ($1) AND done IS NOT NULL LIMIT 1",
    )
    .bind(ids)
    .fetch_optional(tx.conn())
    .await?;
    if let Some(done) = done {
        return Ok(done.refusal());
    }
    let replaying: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel.incoming
                        WHERE event_id = ANY ($1) AND replay_at IS NOT NULL)",
    )
    .bind(ids)
    .fetch_one(tx.conn())
    .await?;
    Ok(match replaying {
        true => being_replayed(),
        false => Error::conflict(Reason::MessageNotInError),
    })
}

pub(super) async fn abandon(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    if !replaying::abandon(&mut tx, id).await? {
        let known: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT FROM kernel.incoming WHERE event_id = $1)")
                .bind(id)
                .fetch_one(tx.conn())
                .await?;
        return Err(match known {
            true => refused(&mut tx, &[id]).await?,
            false => Error::NotFound,
        });
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub(super) struct Asked {
    /// Separated by commas.
    ids: String,
}

/// What became of messages that were asked for again.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub(super) struct ReplayProgress {
    #[ts(type = "number")]
    left: i64,
    #[ts(type = "number")]
    done: i64,
    #[ts(type = "number")]
    failed: i64,
}

pub(super) async fn progress(
    State(db): State<Db>,
    ctx: Context,
    Query(Asked { ids }): Query<Asked>,
) -> Result<Json<ReplayProgress>> {
    let ids: std::result::Result<Vec<Uuid>, _> = ids.split(',').map(str::parse).collect();
    let ids = ids.ok().filter(|ids| ids.len() <= MAX_PAGE);
    let ids = ids.ok_or_else(|| out_of_range(MAX_PAGE as i64).on("ids"))?;
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let progress = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE is_left) AS left,
             count(*) FILTER (WHERE NOT is_left AND error IS NULL) AS done,
             count(*) FILTER (WHERE NOT is_left AND error IS NOT NULL) AS failed
         FROM (SELECT error, process_at IS NOT NULL OR replay_at IS NOT NULL AS is_left
               FROM kernel.incoming WHERE event_id = ANY ($1)) AS these",
    )
    .bind(ids)
    .fetch_one(tx.conn())
    .await?;
    Ok(Json(progress))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each action, with the reason when it is not possible.
    fn told(actions: &[Told]) -> Vec<String> {
        let tell = |action: &Told| {
            let off = action.off.as_ref().map(|off| &off["reason"]);
            format!(
                "{:?} {}",
                action.key,
                off.unwrap_or(&serde_json::Value::Null)
            )
        };
        actions.iter().map(tell).collect()
    }

    #[test]
    fn what_is_being_replayed_can_neither_be_replayed_nor_given_up() {
        assert_eq!(told(&of_message(false)), ["Replay null", "Abandon null"]);
        let off = [
            r#"Replay "message_replaying""#,
            r#"Abandon "message_replaying""#,
        ];
        assert_eq!(told(&of_message(true)), off);
    }

    #[test]
    fn what_was_emptied_says_why_nobody_replays_it() {
        let off = [r#"Replay "message_anonymised""#];
        assert_eq!(told(&of_handled(RetentionDone::Anonymised)), off);
        let off = [r#"Replay "message_erased""#];
        assert_eq!(told(&of_handled(RetentionDone::Erased)), off);
    }

    #[test]
    fn several_are_replayed_while_one_can_be() {
        assert!(of_lines(&[]).is_empty());
        assert_eq!(told(&of_lines(&[true, false])), ["ReplaySelected null"]);
        let off = [r#"ReplaySelected "message_replaying""#];
        assert_eq!(told(&of_lines(&[true, true])), off);
    }

    #[test]
    fn a_message_is_in_one_state() {
        let one = |error: bool, is_processing| One {
            event_id: Uuid::nil(),
            received_at: DateTime::default(),
            service_id: Uuid::nil(),
            method: None,
            contract_version: None,
            error: error.then_some(Jsonb(IncomingError::MethodMissing)),
            is_processed: false,
            is_processing,
            is_erased: false,
            emptied: None,
            overtaken: false,
            abandoned_at: None,
            abandoned_by: None,
        };
        let of = |one: One| state(&one, true);
        assert_eq!(of(one(true, false)), MessageState::Error);
        // Asked for again, it is not one that waits: the others wait for it.
        assert_eq!(of(one(true, true)), MessageState::Processing);
        assert_eq!(of(one(false, true)), MessageState::Waiting);
        assert_eq!(state(&one(false, true), false), MessageState::Processing);
        assert_eq!(of(one(false, false)), MessageState::Nothing);
        let erased = One {
            is_erased: true,
            ..one(true, false)
        };
        assert!(!erased.is_in_error());
        assert_eq!(of(erased), MessageState::Abandoned);
        let given_up = One {
            abandoned_at: Some(DateTime::default()),
            ..one(true, false)
        };
        assert!(!given_up.is_in_error());
        assert_eq!(of(given_up), MessageState::Abandoned);
    }
}

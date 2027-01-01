//! How long the messages received are kept as they came.
//!
//! - A message is judged when it is received, with the settings of its service: whoever has
//!   the services says what is about people in it, and for how long. If there is something,
//!   it is written in a table of its own with the date when it goes. So is what the contract
//!   does not describe: nobody knows what it is.
//! - Each message keeps the settings that it was judged with, in short. Once these change,
//!   it is judged again: see [`to_judge`].
//! - At its date, what is about people becomes empty, or all that the message held goes. So
//!   does what repeats it: its warnings, the words of its error, its identifier. Nothing is
//!   ever done afterwards with one that was still in error or waited.
//! - All of it is done by small parts, each one in a transaction of its own: whatever stops
//!   goes on later, and nothing is done twice. What the messages made is not touched.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use super::{FIELDS, IncomingError, SYSTEM, identifiers};
use crate::{Context, Db, Error, Reason, Result, TenantTx};

/// Messages done in the same transaction.
const PART: i64 = 50;
/// Places kept for a message: beyond, all of it goes.
const MAX_PLACES: usize = 200;
/// The same, in bytes of their names.
const MAX_NAMES: usize = 20_000;

/// Before that, a message in error is told to the administrators.
macro_rules! soon {
    () => {
        "now() + interval '7 days'"
    };
}
pub(super) use soon;

/// What is done with a message at its date.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export)]
pub enum RetentionAction {
    /// What is about people is emptied. The rest stays.
    Anonymise,
    /// Nothing stays of what it held.
    Erase,
}

/// What was done with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export)]
pub enum RetentionDone {
    Anonymised,
    Erased,
}

impl RetentionDone {
    /// Why nobody asks again for such a message.
    pub(super) fn refusal(self) -> Error {
        Error::conflict(match self {
            Self::Anonymised => Reason::MessageAnonymised,
            Self::Erased => Reason::MessageErased,
        })
    }
}

/// On the way to something in a message.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Step {
    Name(String),
    /// Each row of a list, or each value of an object whose names are free.
    Each,
}

pub type Place = Vec<Step>;

/// As they are written in the database.
type Places = Json<Vec<Place>>;

/// Where a message has something about people, whoever they are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Personal {
    /// What is marked.
    pub marked: Vec<Place>,
    /// What the contract does not describe. An empty place is the whole message.
    pub undescribed: Vec<Place>,
}

impl Personal {
    /// Nothing describes the message.
    pub fn whole() -> Self {
        Self {
            marked: Vec::new(),
            undescribed: vec![Vec::new()],
        }
    }

    fn is_whole(&self) -> bool {
        self.undescribed.iter().any(Vec::is_empty)
    }

    /// All of the message, if there is too much to keep.
    fn bounded(self) -> Self {
        let all = || self.marked.iter().chain(&self.undescribed);
        let size = |step: &Step| match step {
            Step::Name(name) => name.len(),
            Step::Each => 0,
        };
        let size: usize = all().flatten().map(size).sum();
        match all().count() > MAX_PLACES || size > MAX_NAMES {
            true => Self::whole(),
            false => self,
        }
    }

    /// As `kernel.emptied` reads it.
    fn told(&self) -> Value {
        #[derive(Default)]
        struct Node<'a> {
            end: Option<&'static str>,
            names: BTreeMap<&'a str, Node<'a>>,
            each: Option<Box<Node<'a>>>,
        }
        impl Node<'_> {
            /// `row`: one among others, that may be something else than them. It stays if
            /// it holds anything, without what is told of it.
            fn told(&self, row: bool) -> Value {
                if let Some(end) = self.end.filter(|_| !row) {
                    return json!({ "end": end });
                }
                let names = self.names.iter();
                let names: serde_json::Map<String, Value> = names
                    .map(|(name, node)| ((*name).to_owned(), node.told(false)))
                    .collect();
                let mut told = json!({ "names": names });
                if let Some(each) = &self.each {
                    told["each"] = each.told(true);
                }
                if let Some(end) = self.end {
                    told["end"] = json!(end);
                }
                told
            }
        }
        let mut top = Node::default();
        let marked = self.marked.iter().map(|place| (place, "empty"));
        for (place, end) in marked.chain(self.undescribed.iter().map(|place| (place, "gone"))) {
            let mut at = &mut top;
            for step in place {
                at = match step {
                    Step::Name(name) => at.names.entry(name).or_default(),
                    Step::Each => at.each.get_or_insert_default(),
                };
            }
            at.end.get_or_insert(end);
        }
        top.told(false)
    }
}

/// `client.email`, `lines[].name`. Nothing for the whole message.
fn written(places: &[Place]) -> Vec<String> {
    let one = |place: &Place| {
        let mut text = String::new();
        for step in place {
            match step {
                Step::Name(name) => {
                    if !text.is_empty() {
                        text.push('.');
                    }
                    text.push_str(name);
                }
                Step::Each => text.push_str("[]"),
            }
        }
        text
    };
    places.iter().map(one).collect()
}

/// For how long, and what is done then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keeping {
    /// From the day when a message came.
    pub days: i32,
    pub action: RetentionAction,
}

/// What a message becomes, and with which settings it was judged.
#[derive(Clone, Debug)]
pub struct Judged {
    pub rule: String,
    pub keeping: Keeping,
    /// `None`: nothing in it is about people.
    pub personal: Option<Personal>,
}

/// Notes what becomes of a message just received.
pub(super) async fn note(tx: &mut TenantTx, event: Uuid, judged: &Judged) -> Result<()> {
    let Some(personal) = judged.personal.clone() else {
        return Ok(());
    };
    let personal = personal.bounded();
    sqlx::query(
        "INSERT INTO kernel.incoming_retention (event_id, due_at, action, marked, undescribed)
         SELECT event_id, received_at + make_interval(days => $2), $3, $4, $5
         FROM kernel.incoming WHERE event_id = $1
         ON CONFLICT (event_id) DO UPDATE SET due_at = excluded.due_at,
             action = excluded.action, marked = excluded.marked,
             undescribed = excluded.undescribed",
    )
    .bind(event)
    .bind(judged.keeping.days)
    .bind(judged.keeping.action)
    .bind(Json(&personal.marked))
    .bind(Json(&personal.undescribed))
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// The versions of a contract of which messages came. `None`: nobody knew which one.
pub async fn versions_known(tx: &mut TenantTx, contract: &str) -> Result<Vec<Option<String>>> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT contract_version FROM kernel.incoming_sources
         WHERE contract_id = $1 ORDER BY contract_version",
    )
    .bind(contract)
    .fetch_all(tx.conn())
    .await?)
}

/// Whether nobody else takes care of these messages now. Until the end of the transaction.
pub async fn take_care(tx: &mut TenantTx) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT pg_try_advisory_xact_lock(hashtextextended('kernel.incoming.retention', 0))",
    )
    .fetch_one(tx.conn())
    .await?)
}

/// A message that was judged with other settings.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct ToJudge {
    pub event: Uuid,
    pub method: Option<String>,
    #[sqlx(json(nullable))]
    pub identifying: Option<super::Identifying>,
    /// Nothing is left of what it held.
    pub erased: bool,
}

/// The same, whatever they were judged with.
macro_rules! judged_otherwise {
    ($columns:literal) => {
        concat!(
            "(SELECT ",
            $columns,
            " FROM kernel.incoming WHERE service_id = $1 AND contract_version = $2
                  AND retention_rule < $3 ORDER BY retention_rule DESC LIMIT $4)
             UNION ALL
             (SELECT ",
            $columns,
            " FROM kernel.incoming WHERE service_id = $1 AND contract_version = $2
                  AND retention_rule > $3 ORDER BY retention_rule LIMIT $4)
             UNION ALL
             (SELECT ",
            $columns,
            " FROM kernel.incoming WHERE service_id = $1 AND contract_version IS NULL
                  AND $2::text IS NULL AND retention_rule <> $3 LIMIT $4)"
        )
    };
}

/// A part of the messages of this version that were judged with other settings than `rule`.
/// It is quick to say that there is none.
pub async fn to_judge(
    tx: &mut TenantTx,
    service: Uuid,
    version: Option<&str>,
    rule: &str,
) -> Result<Vec<ToJudge>> {
    Ok(sqlx::query_as(judged_otherwise!(
        "event_id AS event, method, identifying, content IS NULL AS erased"
    ))
    .bind(service)
    .bind(version)
    .bind(rule)
    .bind(PART)
    .fetch_all(tx.conn())
    .await?)
}

/// What a message holds, without the fields of the CRM, in JSON. `None` once it is erased.
pub async fn sent(tx: &mut TenantTx, event: Uuid) -> Result<Option<String>> {
    identifiers::written(tx, event, &FIELDS).await
}

/// A message is judged with the settings of now. `identifying`: whether what it is about
/// may be about people.
pub async fn judge(
    tx: &mut TenantTx,
    event: Uuid,
    judged: &Judged,
    identifying: Option<bool>,
) -> Result<()> {
    sqlx::query(
        "UPDATE kernel.incoming SET retention_rule = $2,
             identifying = CASE WHEN identifying IS NOT NULL AND $3 IS NOT NULL
                 THEN identifying || jsonb_build_object('personal', $3::boolean)
                 ELSE identifying END
         WHERE event_id = $1",
    )
    .bind(event)
    .bind(&judged.rule)
    .bind(identifying)
    .execute(tx.conn())
    .await?;
    let before: Option<(Option<RetentionDone>, Places)> = sqlx::query_as(
        "SELECT done, marked FROM kernel.incoming_retention WHERE event_id = $1 FOR UPDATE",
    )
    .bind(event)
    .fetch_optional(tx.conn())
    .await?;
    match before {
        // Nothing comes back, and there is nothing left to take.
        Some((Some(RetentionDone::Erased), _)) => Ok(()),
        Some((Some(RetentionDone::Anonymised), Json(before))) => {
            let Some(personal) = judged.personal.clone() else {
                return Ok(());
            };
            again(tx, event, before, personal.bounded()).await
        }
        None | Some((None, _)) if judged.personal.is_some() => note(tx, event, judged).await,
        None => Ok(()),
        Some((None, _)) => {
            sqlx::query("DELETE FROM kernel.incoming_retention WHERE event_id = $1")
                .bind(event)
                .execute(tx.conn())
                .await?;
            Ok(())
        }
    }
}

/// What is marked since a message was anonymised goes at once.
async fn again(
    tx: &mut TenantTx,
    event: Uuid,
    mut marked: Vec<Place>,
    personal: Personal,
) -> Result<()> {
    if !empty(tx, event, &personal, false).await? {
        return Ok(());
    }
    marked.extend(personal.marked);
    marked.sort();
    marked.dedup();
    sqlx::query(
        "UPDATE kernel.incoming_retention SET marked = $2, done_at = now() WHERE event_id = $1",
    )
    .bind(event)
    .bind(Json(marked))
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// The same for messages of which nobody can tell any more what is about people: what was
/// found stays, and only the date changes. Returns whether there was any.
pub async fn judge_dates(
    tx: &mut TenantTx,
    service: Uuid,
    version: Option<&str>,
    rule: &str,
    keeping: Keeping,
) -> Result<bool> {
    let events: Vec<Uuid> = sqlx::query_scalar(judged_otherwise!("event_id"))
        .bind(service)
        .bind(version)
        .bind(rule)
        .bind(10 * PART)
        .fetch_all(tx.conn())
        .await?;
    keep_as_found(tx, events, rule, keeping).await
}

/// The same for messages that nobody ever judged, and whose service is gone. `services`:
/// those that are there.
pub async fn judge_left(tx: &mut TenantTx, services: &[Uuid], keeping: Keeping) -> Result<bool> {
    let events: Vec<Uuid> = sqlx::query_scalar(
        "SELECT event_id FROM kernel.incoming
         WHERE retention_rule = '' AND service_id <> ALL ($1) LIMIT $2",
    )
    .bind(services)
    .bind(10 * PART)
    .fetch_all(tx.conn())
    .await?;
    keep_as_found(tx, events, "gone", keeping).await
}

async fn keep_as_found(
    tx: &mut TenantTx,
    events: Vec<Uuid>,
    rule: &str,
    keeping: Keeping,
) -> Result<bool> {
    if events.is_empty() {
        return Ok(false);
    }
    // Nobody ever looked at these: all that they hold may be about people.
    sqlx::query(
        "INSERT INTO kernel.incoming_retention (event_id, due_at, action, marked, undescribed)
         SELECT event_id, received_at, $2, '[]', '[[]]' FROM kernel.incoming
         WHERE event_id = ANY ($1) AND retention_rule = '' AND content IS NOT NULL
         ON CONFLICT (event_id) DO NOTHING",
    )
    .bind(&events)
    .bind(keeping.action)
    .execute(tx.conn())
    .await?;
    sqlx::query(
        "UPDATE kernel.incoming_retention r
         SET due_at = i.received_at + make_interval(days => $2), action = $3
         FROM kernel.incoming i
         WHERE r.event_id = ANY ($1) AND i.event_id = r.event_id AND r.done_at IS NULL",
    )
    .bind(&events)
    .bind(keeping.days)
    .bind(keeping.action)
    .execute(tx.conn())
    .await?;
    sqlx::query("UPDATE kernel.incoming SET retention_rule = $2 WHERE event_id = ANY ($1)")
        .bind(events)
        .bind(rule)
        .execute(tx.conn())
        .await?;
    Ok(true)
}

/// Handles a part of the messages whose date has passed, the oldest first. Returns whether
/// there was any. One that is being done right now waits for its end.
pub async fn handle_due(tx: &mut TenantTx) -> Result<bool> {
    let due: Vec<(Uuid, RetentionAction, Places, Places)> = sqlx::query_as(
        "SELECT r.event_id, r.action, r.marked, r.undescribed
         FROM kernel.incoming_retention r JOIN kernel.incoming i USING (event_id)
         WHERE r.done_at IS NULL AND r.due_at <= now()
             AND (i.taken_until IS NULL OR i.taken_until <= now())
         ORDER BY r.due_at, r.event_id LIMIT $1 FOR UPDATE OF r, i SKIP LOCKED",
    )
    .bind(PART)
    .fetch_all(tx.conn())
    .await?;
    for (event, action, Json(marked), Json(undescribed)) in &due {
        let personal = Personal {
            marked: marked.clone(),
            undescribed: undescribed.clone(),
        };
        empty(tx, *event, &personal, *action == RetentionAction::Erase).await?;
        sqlx::query(
            "UPDATE kernel.incoming_retention
             SET done = $2, done_at = now(), undescribed = '[]' WHERE event_id = $1",
        )
        .bind(event)
        .bind(match action {
            RetentionAction::Anonymise => RetentionDone::Anonymised,
            RetentionAction::Erase => RetentionDone::Erased,
        })
        .execute(tx.conn())
        .await?;
    }
    Ok(!due.is_empty())
}

/// Takes what is there out of a message, with all that repeats it. Nothing will be done any
/// more with one that still had something to be done: those that wait for it go on. Returns
/// whether anything of what it held changed.
async fn empty(tx: &mut TenantTx, event: Uuid, personal: &Personal, erases: bool) -> Result<bool> {
    let changed: Option<bool> = sqlx::query_scalar(
        "WITH before AS (SELECT content FROM kernel.incoming WHERE event_id = $1), told AS (
             SELECT CASE
                 WHEN $2::boolean OR content IS NULL THEN NULL
                 WHEN $3::boolean THEN (SELECT COALESCE(jsonb_object_agg(key, value), '{}')
                                        FROM jsonb_each(content) WHERE key = ANY ($4::text[]))
                 -- The CRM wrote these, whatever a mark says.
                 ELSE kernel.emptied(content - $4::text[], $5)
                     || (SELECT COALESCE(jsonb_object_agg(key, value), '{}')
                         FROM jsonb_each(content) WHERE key = ANY ($4::text[]))
             END AS content FROM before
         )
         UPDATE kernel.incoming i
         SET content = told.content - CASE
                 WHEN $3 OR COALESCE((i.identifying ->> 'personal')::boolean, false)
                 THEN ARRAY['_external_id', '_external_id_full'] ELSE '{}' END,
             warnings = NULL,
             identify_at = NULL, process_at = NULL, taken_by = NULL, taken_until = NULL,
             replay_at = NULL,
             -- The words of a refusal can be those of the message: only its kind stays.
             error = COALESCE(CASE
                 WHEN i.error #>> '{failure,why}' = 'refused'
                     AND (i.error #> '{failure,refusal}') - 'reason' <> '{}'
                 THEN jsonb_set(i.error, '{failure}',
                                jsonb_build_object('why', 'forgotten'))
                 ELSE i.error #- '{failure,message}' END,
                              CASE WHEN i.process_at IS NOT NULL THEN $6::jsonb END),
             abandoned_at = COALESCE(i.abandoned_at, CASE
                 WHEN i.error IS NOT NULL OR i.process_at IS NOT NULL THEN now() END),
             abandoned_by = COALESCE(i.abandoned_by, CASE
                 WHEN i.error IS NOT NULL OR i.process_at IS NOT NULL THEN $7 END)
         FROM told, before WHERE i.event_id = $1
         RETURNING i.content IS DISTINCT FROM before.content",
    )
    .bind(event)
    .bind(erases)
    .bind(personal.is_whole())
    .bind(FIELDS.map(str::to_owned).to_vec())
    .bind(personal.told())
    .bind(Json(IncomingError::Expired))
    .bind(SYSTEM)
    .fetch_optional(tx.conn())
    .await?;
    Ok(changed.unwrap_or_default())
}

/// Some of the messages that a change of the settings concerns.
#[derive(Clone, Debug)]
pub struct Touched {
    pub service: Uuid,
    /// Of its contract. `None`: nobody knew which one.
    pub version: Option<String>,
    pub methods: Methods,
    /// For how long they will be kept.
    pub days: i32,
    /// What is marked in them changes too: even those that had nothing count. Otherwise,
    /// only those that have a date do.
    pub marks: Option<MarksChange>,
}

#[derive(Clone, Debug)]
pub enum Methods {
    Only(Vec<String>),
    AllBut(Vec<String>),
}

#[derive(Clone, Copy, Debug)]
pub struct MarksChange {
    /// Something is still marked in them.
    pub left: bool,
    /// Something more is: what was anonymised loses it too.
    pub more: bool,
}

/// The messages that a change of settings concerns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MessagesTouched {
    /// Their date, or what is about people in them, is worked out again.
    #[ts(type = "number")]
    pub count: i64,
    /// Among them, those that are anonymised or erased at once: nobody gets them back.
    #[ts(type = "number")]
    pub at_once: i64,
}

impl MessagesTouched {
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

pub async fn touched(tx: &mut TenantTx, all: &[Touched]) -> Result<MessagesTouched> {
    let mut total = MessagesTouched::default();
    for one in all {
        let (only, but) = match &one.methods {
            Methods::Only(methods) => (Some(methods), None),
            Methods::AllBut(methods) => (None, Some(methods)),
        };
        let marks = one.marks;
        let (count, at_once): (i64, i64) = sqlx::query_as(
            "SELECT count(*), count(*) FILTER (WHERE r.done_at IS NOT NULL
                 OR (i.received_at + make_interval(days => $5) <= now()
                     AND ($7 OR r.undescribed <> '[]')))
             FROM kernel.incoming i LEFT JOIN kernel.incoming_retention r USING (event_id)
             WHERE i.service_id = $1 AND i.contract_version IS NOT DISTINCT FROM $2
                 AND i.content IS NOT NULL
                 AND ($3::text[] IS NULL OR i.method = ANY ($3))
                 AND ($4::text[] IS NULL OR i.method IS NULL OR i.method <> ALL ($4))
                 AND ($6 OR r.event_id IS NOT NULL) AND (r.done_at IS NULL OR $8)",
        )
        .bind(one.service)
        .bind(&one.version)
        .bind(only)
        .bind(but)
        .bind(one.days)
        .bind(marks.is_some())
        .bind(marks.is_none_or(|marks| marks.left))
        .bind(marks.is_some_and(|marks| marks.more))
        .fetch_one(tx.conn())
        .await?;
        total.count += count;
        total.at_once += at_once;
    }
    Ok(total)
}

/// What the journal tells of it.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RetentionTold {
    pub due_at: DateTime<Utc>,
    pub action: RetentionAction,
    pub done: Option<RetentionDone>,
    /// For the last time: what is marked afterwards goes too.
    pub done_at: Option<DateTime<Utc>>,
    /// It is in error, and will be given up at its date, that is near.
    pub soon: bool,
}

/// Where a message has something about people.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub(super) struct PersonalTold {
    /// `client.email`, `lines[].name`.
    marked: Vec<String>,
    /// What its contract does not describe, as long as it is there.
    undescribed: Vec<String>,
    /// Its contract describes nothing of it.
    whole: bool,
}

pub(super) async fn told(tx: &mut TenantTx, event: Uuid) -> Result<Option<PersonalTold>> {
    let found: Option<(Places, Places)> = sqlx::query_as(
        "SELECT marked, undescribed FROM kernel.incoming_retention WHERE event_id = $1",
    )
    .bind(event)
    .fetch_optional(tx.conn())
    .await?;
    Ok(found.map(|(Json(marked), Json(undescribed))| {
        let whole = undescribed.iter().any(Vec::is_empty);
        PersonalTold {
            marked: written(&marked),
            undescribed: match whole {
                true => Vec::new(),
                false => written(&undescribed),
            },
            whole,
        }
    }))
}

/// Takes out of a database that nobody uses yet all that had to go since it was saved.
pub(crate) async fn clean(db: &Db, ctx: &Context, pool: &PgPool) -> Result<()> {
    for module in db.settings().modules() {
        loop {
            let (mut tx, _) = db.start(pool, ctx).await?;
            if !module.keep_messages(&mut tx).await? {
                break;
            }
            tx.commit().await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(text: &str) -> Place {
        let step = |step: &str| match step {
            "*" => Step::Each,
            name => Step::Name(name.to_owned()),
        };
        text.split('.').map(step).collect()
    }

    #[test]
    fn places_are_kept_and_told_as_people_read_them() {
        let places = [
            place("client.email"),
            place("lines.*.name"),
            place("codes.*.*.by"),
        ];
        let kept = serde_json::to_value(&places).unwrap();
        assert_eq!(kept[1], json!(["lines", null, "name"]));
        assert_eq!(
            serde_json::from_value::<Vec<Place>>(kept).unwrap(),
            places.clone()
        );
        let told = ["client.email", "lines[].name", "codes[][].by"];
        assert_eq!(written(&places), told);
    }

    #[test]
    fn what_goes_is_told_once_for_each_place() {
        let personal = Personal {
            marked: vec![place("client.email"), place("lines.*.name")],
            undescribed: vec![place("client.note"), place("lines.*"), place("client")],
        };
        let told = json!({ "names": {
            // A part of something that goes says nothing more.
            "client": { "end": "gone" },
            // One row is a text, the others have a name.
            "lines": { "names": {}, "each": {
                "names": { "name": { "end": "empty" } }, "end": "gone",
            } },
        } });
        assert_eq!(personal.told(), told);
        let marked = Personal {
            undescribed: vec![place("client.note")],
            ..personal
        };
        let told = json!({ "names": {
            "client": { "names": { "email": { "end": "empty" }, "note": { "end": "gone" } } },
            "lines": { "names": {}, "each": { "names": { "name": { "end": "empty" } } } },
        } });
        assert_eq!(marked.told(), told);
    }

    #[test]
    fn too_many_places_are_the_whole_message() {
        let personal = |count: usize| Personal {
            marked: Vec::new(),
            undescribed: (0..count).map(|rank| place(&format!("n{rank}"))).collect(),
        };
        assert!(!personal(MAX_PLACES).bounded().is_whole());
        assert!(personal(MAX_PLACES + 1).bounded().is_whole());
        let long = Personal {
            undescribed: vec![place(&"a".repeat(MAX_NAMES + 1))],
            ..Personal::default()
        };
        assert!(long.bounded().is_whole());
        assert!(!Personal::default().is_whole());
    }
}

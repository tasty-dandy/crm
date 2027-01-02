//! Where a workflow starts from. An event that the tenant made is sent from a record, or
//! from none, and never says which one follows the workflow: the start does, by type of
//! record. It is the record itself, or a single one that it leads to.
//!
//! - The journal keeps the event for good, with the record and what people typed then. The
//!   record that follows the workflow only knows which event it was.
//! - What the actions and the guards read of « the event » is always this one, whatever has
//!   the record advance later.
//! - An event finds the record that it has advance the same way, or by a value: see
//!   [`Reach`]. What it says, and the record that it comes from, are only known then.
//! - When nothing starts, the record that the event was sent from says why. It names no
//!   other record: not everyone sees it.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use crm_guards::{Catalogue, Subject};
use crm_kernel::culture::{Labels, Language};
use crm_kernel::events::{self, Occurrence, Sent, SentEvent};
use crm_kernel::records::EXTENDED;
use crm_kernel::{Context, Error, Reason as Common, Result, TenantTx};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::automations::{self, Automation};
use crate::following::By;
use crate::model::{Awaited, Change, Definition, Match, Relied, Transition};
use crate::objects::{REFUSED, RUN_REFUSED, STAYED};
use crate::sources::{self, RECORD};
use crate::store::{self, Workflow};
use crate::wrongs::Wrongs;
use crate::{AUTOMATION, Reason, WORKFLOW};

/// Why an event had nothing start, or advance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "WorkflowRefused")]
pub enum Why {
    /// It was sent from no record.
    NoRecord,
    /// The start does not say what to follow for this type of record.
    NotForeseen { object: Labels },
    /// The record leads to none by this link.
    NoLinked { link: Labels },
    /// The one that would follow the workflow is archived. No link if it is the one that
    /// the event was sent from.
    Archived { link: Option<Labels> },
    /// No record has the value that the event gives for this field, or it gives none.
    NoMatch { field: Labels },
    /// It does not meet the condition of the start.
    ConditionUnmet,
    /// The linked record follows this workflow already.
    AlreadyFollowed,
    /// An action refused, for the linked record: its page says why.
    ActionRefused,
}

impl Why {
    /// The one to tell, when several starts had nothing begin: something that can be
    /// corrected on a record, rather than what the settings leave out.
    pub fn first(mut all: Vec<Self>) -> Option<Self> {
        all.sort_by_key(|why| match why {
            Self::NotForeseen { .. } => 2,
            Self::ConditionUnmet => 1,
            _ => 0,
        });
        all.into_iter().next()
    }

    /// The settings of the workflow leave this event out.
    pub fn is_chosen(&self) -> bool {
        matches!(
            self,
            Self::NoRecord | Self::NotForeseen { .. } | Self::ConditionUnmet
        )
    }
}

/// What the guards of a workflow can be about.
pub struct Known<'a> {
    /// The record that follows it, or would.
    pub object: &'a str,
    pub record: Uuid,
    /// What the workflow started with.
    pub sent: Option<&'a Sent>,
    /// What has it take this way out, if an event does.
    pub arrived: Option<(&'a Transition, Arrival<'a>)>,
}

/// An event that arrives at a step.
#[derive(Clone, Copy, Default)]
pub struct Arrival<'a> {
    /// The record that it comes from.
    pub from: Option<(&'a str, Uuid)>,
    /// What it says, if the tenant made it.
    pub sent: Option<&'a Sent>,
}

impl Known<'_> {
    /// Whether a guard is met, for this person: the record that they do not see meets none.
    pub async fn meets(
        &self,
        tx: &mut TenantTx,
        ctx: &Context,
        catalogue: &Catalogue,
        guard: Option<&str>,
    ) -> Result<bool> {
        let Some(key) = guard else {
            return Ok(true);
        };
        let mut known = vec![(self.object, Subject::Saved(self.record))];
        // Someone who has no right to its type learns nothing of it.
        let seen = |object: &str| {
            let record = catalogue.record(object);
            record.is_ok_and(|record| ctx.allows(record.table.read))
        };
        let says = |sent| {
            let sent: &Sent = sent;
            let event = catalogue.event(&sent.key)?;
            Some((event.target, Subject::Sent(&sent.values)))
        };
        // The event that arrives rather than the one that started it: what this one does
        // not tell is not read in the other.
        let mut arriving = Vec::new();
        if let Some((way, arrival)) = self.arrived {
            arriving = about_event(catalogue, way);
            let from = arrival.from.filter(|(object, _)| seen(object));
            known.extend(from.map(|(object, id)| (object, Subject::Saved(id))));
            known.extend(arrival.sent.and_then(says));
        }
        if let Some(sent) = self.sent {
            let from = sent.record.as_ref().filter(|(object, _)| seen(object));
            let from = from.map(|(object, id)| (object.as_str(), Subject::Saved(*id)));
            let before = from.into_iter().chain(says(sent));
            known.extend(before.filter(|(object, _)| !arriving.contains(object)));
        }
        crm_guards::is_met_among(tx, ctx, key, &known).await
    }
}

/// What a guard of a way out can be about thanks to its event: the types of record that it
/// can come from, and what it says.
fn about_event<'a>(catalogue: &'a Catalogue, way: &'a Transition) -> Vec<&'a str> {
    let event = way.event.as_deref().and_then(crm_schemas::key_of);
    let event = event.and_then(|key| catalogue.event(key));
    let from = way.follows.keys().map(String::as_str);
    from.chain(event.map(|event| event.target)).collect()
}

/// Whether the guard of a way out is about its event, which nobody knows before it happens.
pub async fn is_to_come(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    object: &str,
    way: &Transition,
) -> Result<bool> {
    let about = about_event(catalogue, way);
    let Some(guard) = way.guard.as_deref().filter(|_| !about.is_empty()) else {
        return Ok(false);
    };
    let on = crm_guards::object_of(tx, guard).await?;
    Ok(on.is_some_and(|on| on != object && about.contains(&&*on)))
}

/// What an event of the tenant says, as it is handled. `None` for another one.
pub fn told(event: &Occurrence) -> Option<Sent> {
    let key = crm_schemas::key_of(&event.name)?;
    let content = SentEvent::deserialize(event.data.as_ref()?).ok()?;
    Some(Sent {
        id: event.id,
        key: key.to_owned(),
        record: event.object_id.map(|id| (event.object_type.clone(), id)),
        values: content.values,
    })
}

/// The event that a record started with, if the tenant made it and it is known here.
pub async fn of(tx: &mut TenantTx, event: Option<Uuid>) -> Result<Option<Sent>> {
    match event {
        Some(id) => events::sent(tx, id).await,
        None => Ok(None),
    }
}

/// The record that follows a workflow, whose records are of this type, for an event that
/// comes from this one.
pub async fn aim(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    object: &str,
    follows: &BTreeMap<String, String>,
    from: Option<(&str, Uuid)>,
) -> Result<std::result::Result<Uuid, Why>> {
    let Some((from, id)) = from else {
        return Ok(Err(Why::NoRecord));
    };
    let place = match follows.get(from) {
        Some(place) => place,
        None if from == object => RECORD,
        None => return Ok(Err(not_foreseen(catalogue, from))),
    };
    let column = match sources::followed(catalogue, from, place) {
        Some((to, column)) if to == object => column,
        // What it led to is gone since.
        _ => return Ok(Err(not_foreseen(catalogue, from))),
    };
    let link = link_of(catalogue, from, place);
    let id = match column {
        None => Some(id),
        Some(column) => {
            let ctx = tx.context().clone();
            let record = catalogue.record(from).map_err(Error::conflict)?;
            let row = crm_presets::row(tx, &ctx, record, id).await?;
            row.and_then(|row| row.value(column)?.as_str()?.parse().ok())
        }
    };
    let there = match id {
        Some(id) => is_archived(tx, catalogue, object, id)
            .await?
            .map(|archived| (id, archived)),
        None => None,
    };
    Ok(match there {
        Some((id, false)) => Ok(id),
        Some((_, true)) => Err(Why::Archived { link }),
        None => Err(Why::NoLinked {
            link: link.unwrap_or_default(),
        }),
    })
}

/// The one that has the value that an event gives.
async fn matched(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    object: &str,
    one: &Match,
    sent: &Sent,
) -> Result<std::result::Result<Uuid, Why>> {
    let Ok(field) = crm_guards::find(catalogue.all_of(object), &one.to) else {
        return Ok(Err(unknown(&one.to)));
    };
    let none = || Why::NoMatch {
        field: field.labels.clone(),
    };
    let key = one.field.strip_prefix(EXTENDED);
    let key = key.and_then(|key| key.strip_prefix('.'));
    let value = match key.and_then(|key| sent.values.get(key)) {
        Some(Value::String(text)) if !text.trim().is_empty() => text.trim().to_owned(),
        Some(Value::Number(number)) => number.to_string(),
        _ => return Ok(Err(none())),
    };
    let Some(column) = sources::column_of(field) else {
        return Ok(Err(none()));
    };
    let table = catalogue
        .record(object)
        .map_err(Error::conflict)?
        .object
        .table;
    let kind = field.kind.sql();
    let sql = format!("SELECT t.id FROM {table} t WHERE t.\"{column}\" = $1::text::{kind} LIMIT 2");
    let found: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(sql))
        .bind(value)
        .fetch_all(tx.conn())
        .await?;
    // Two could only be there if their field was changed since.
    let [id] = found[..] else {
        return Ok(Err(none()));
    };
    Ok(match is_archived(tx, catalogue, object, id).await? {
        Some(false) => Ok(id),
        Some(true) => Err(Why::Archived {
            link: Some(field.labels.clone()),
        }),
        None => Err(none()),
    })
}

fn unknown(field: &str) -> Why {
    Why::NoMatch {
        field: Labels::from_iter([(Language::En, field.to_owned())]),
    }
}

/// Where an event leads from a step at which records are: see [`Transition::aims`].
pub struct Reach {
    /// The workflow, and the type of the records that follow it.
    pub workflow: Uuid,
    pub labels: Labels,
    object: String,
    follows: BTreeMap<String, String>,
    matches: Option<Match>,
    /// The changes that the ways out wait for. None as soon as one does not.
    changes: Option<Vec<Change>>,
    pub to: std::result::Result<Uuid, Why>,
}

impl Reach {
    /// Whether the event has this record take this way.
    pub fn leads(&self, way: &Transition, (object, record): (&str, Uuid)) -> bool {
        self.to == Ok(record)
            && self.object == object
            && self.follows == way.follows
            && self.matches == way.matches
    }

    /// What it says tells which record, rather than the one that it comes from.
    pub fn is_matched(&self) -> bool {
        self.matches.is_some()
    }

    pub fn place(&self) -> Option<(String, Uuid)> {
        let id = self.to.as_ref().ok()?;
        Some((self.object.clone(), *id))
    }

    /// Whether what it waits for is there.
    pub fn is_awaited(&self, tells: impl Fn(&Change) -> bool) -> bool {
        let changes = self.changes.as_ref();
        changes.is_none_or(|changes| changes.iter().any(tells))
    }
}

/// All the records that this event leads to, for the steps where some are now.
pub async fn reached(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    event: &str,
    arrival: Arrival<'_>,
) -> Result<Vec<Reach>> {
    type Row = (Uuid, Json<Labels>, String, Json<Definition>, Vec<String>);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT v.workflow_id, v.labels, v.object, v.definition, here.steps
         FROM workflows.versions v CROSS JOIN LATERAL (
             SELECT array_agg(DISTINCT i.step) AS steps FROM workflows.instances i
             WHERE i.version_id = v.id AND i.ended_at IS NULL
         ) here
         WHERE here.steps IS NOT NULL AND jsonb_path_exists(
             v.definition,
             '$.steps[*].transitions[*]
                 ? (@.event == $event && (exists(@.follows) || exists(@.matches)))',
             jsonb_build_object('event', $1::text))
         ORDER BY v.id",
    )
    .bind(event)
    .fetch_all(tx.conn())
    .await?;
    let mut all: Vec<Reach> = Vec::new();
    for (workflow, Json(labels), object, Json(definition), steps) in rows {
        let here = definition
            .steps
            .iter()
            .filter(|one| steps.contains(&one.key));
        for step in here {
            let ways = step.transitions.iter();
            let ways: Vec<_> = ways
                .filter(|way| way.event.as_deref() == Some(event))
                .collect();
            let Some(way) = ways.first().filter(|way| way.aims()) else {
                continue;
            };
            let to = match (&way.matches, arrival.sent) {
                (Some(one), Some(sent)) => matched(tx, catalogue, &object, one, sent).await?,
                // Nobody knows yet what it says.
                (Some(one), None) => Err(unknown(&one.to)),
                (None, _) => aim(tx, catalogue, &object, &way.follows, arrival.from).await?,
            };
            all.push(Reach {
                workflow,
                labels: labels.clone(),
                object: object.clone(),
                follows: way.follows.clone(),
                matches: way.matches.clone(),
                changes: ways.iter().map(|way| way.change.clone()).collect(),
                to,
            });
        }
    }
    Ok(all)
}

fn not_foreseen(catalogue: &Catalogue, object: &str) -> Why {
    let names = catalogue.record(object).map(|one| one.object.names.into());
    Why::NotForeseen {
        object: names.unwrap_or_default(),
    }
}

/// Name of the link that a place goes through. `None` for the record itself.
fn link_of(catalogue: &Catalogue, object: &str, place: &str) -> Option<Labels> {
    let key = place.strip_prefix(RECORD)?.strip_prefix('.')?;
    let link = catalogue.way(object, key).ok()?;
    Some(link.labels.clone())
}

async fn is_archived(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    object: &str,
    id: Uuid,
) -> Result<Option<bool>> {
    let record = catalogue.record(object).map_err(Error::conflict)?;
    crate::following::is_archived(tx, catalogue, record, id).await
}

/// A workflow that an event of the tenant starts, and what each of its starts leads to: its
/// rank, then the record.
pub struct Aimed {
    pub workflow: Workflow,
    /// It is this automation, told as a workflow.
    pub automation: Option<Automation>,
    pub starts: Vec<(usize, std::result::Result<Uuid, Why>)>,
}

impl Aimed {
    /// Type and id of each record that it leads to.
    pub fn places(&self) -> impl Iterator<Item = (String, Uuid)> {
        let found = self.starts.iter().filter_map(|(_, to)| to.as_ref().ok());
        found.map(|id| (self.workflow.object.clone(), *id))
    }
}

/// Whether an event had this record start, and still would: an action refused then.
pub async fn starts(
    tx: &mut TenantTx,
    ctx: &Context,
    catalogue: &Catalogue,
    workflow: &Workflow,
    sent: &Sent,
    record: Uuid,
) -> Result<bool> {
    let known = Known {
        object: &workflow.object,
        record,
        sent: Some(sent),
        arrived: None,
    };
    let starts = workflow.definition.starts.iter();
    for start in starts.filter(|start| crm_schemas::key_of(&start.event) == Some(&*sent.key)) {
        if known
            .meets(tx, ctx, catalogue, start.guard.as_deref())
            .await?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// All those that this event starts, whatever the record that it was sent from.
pub async fn aimed(tx: &mut TenantTx, catalogue: &Catalogue, sent: &Sent) -> Result<Vec<Aimed>> {
    let name = format!("{}.{}", events::BUSINESS, sent.key);
    let mut all = Vec::new();
    let workflows = store::started_by(tx, &name, None).await?.into_iter();
    let automations = automations::started_by(tx, &name, None).await?.into_iter();
    let automations = automations.map(|one| (one.as_workflow(), Some(one)));
    let from = sent
        .record
        .as_ref()
        .map(|(object, id)| (object.as_str(), *id));
    let both = workflows.map(|one| (one, None)).chain(automations);
    for (workflow, automation) in both {
        let mut starts = Vec::new();
        for (rank, start) in workflow.definition.starts.iter().enumerate() {
            if start.event == name {
                let to = aim(tx, catalogue, &workflow.object, &start.follows, from).await?;
                starts.push((rank, to));
            }
        }
        all.push(Aimed {
            workflow,
            automation,
            starts,
        });
    }
    Ok(all)
}

/// What an event had no effect on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Left {
    /// This workflow did not start.
    Workflow,
    Automation,
    /// No record of this workflow advanced.
    Step,
}

/// What an event had not start or advance: a workflow or an automation.
pub struct Unstarted {
    pub left: Left,
    pub id: Uuid,
    pub labels: Labels,
}

/// Has the history of the record that an event was sent from say why nothing started. That
/// of the workflow does for an event sent from no record.
pub async fn refuse(
    tx: &mut TenantTx,
    from: Option<(&str, Uuid)>,
    unstarted: &Unstarted,
    (by, why, at): (&By, &Why, DateTime<Utc>),
) -> Result<()> {
    let (object, record) = match (from, unstarted.left) {
        (Some(from), _) => from,
        (None, Left::Automation) => (AUTOMATION, unstarted.id),
        (None, _) => (WORKFLOW, unstarted.id),
    };
    let id = sqlx::query_scalar(
        "INSERT INTO workflows.refusals
             (id, workflow_id, object, record_id, labels, by, why, refused_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (workflow_id, object, record_id) DO UPDATE
             SET labels = excluded.labels, by = excluded.by, why = excluded.why,
                 refused_at = excluded.refused_at
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(unstarted.id)
    .bind(object)
    .bind(record)
    .bind(Json(&unstarted.labels))
    .bind(Json(by))
    .bind(Json(why))
    .bind(at)
    .fetch_one(tx.conn())
    .await?;
    let event = match unstarted.left {
        Left::Automation => RUN_REFUSED,
        Left::Workflow => REFUSED,
        Left::Step => STAYED,
    };
    events::record_about(tx, event, id, &[(object, record)]).await
}

/// Refuses a start or a way out that could never find the record to follow, or that would
/// not know which one among several.
pub fn check(catalogue: &Catalogue, object: &str, one: &Awaited<'_>) -> Result<()> {
    for (from, place) in one.follows {
        check_place(catalogue, object, from, place)
            .map_err(|error| error.on(format!("{}.follows.{from}", one.path)))?;
    }
    if let Some(both) = one.matches {
        check_match(catalogue, object, one.event, both)
            .map_err(|error| error.within(&format!("{}.matches", one.path)))?;
    }
    Ok(())
}

/// The two fields are there, and hold the same kind of value.
fn check_match(catalogue: &Catalogue, object: &str, event: &str, both: &Match) -> Result<()> {
    let event = crm_schemas::key_of(event).and_then(|key| catalogue.event(key));
    let there = |object: &str, key: &str| {
        let field = crm_guards::find(catalogue.all_of(object), key).ok();
        field.filter(|one| !one.archived && sources::column_of(one).is_some())
    };
    let unknown = |place: &str| Error::invalid(Reason::UnknownField).on(place);
    let field = event.and_then(|event| there(event.target, &both.field));
    let field = field.ok_or_else(|| unknown("field"))?;
    let to = there(object, &both.to).ok_or_else(|| unknown("to"))?;
    match field.kind == to.kind {
        true => Ok(()),
        false => Err(Error::invalid(Reason::UnlikeFields).on("to")),
    }
}

/// Refuses to find a record by a field that two of them can have the same of.
pub async fn check_single(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    object: &str,
    definition: &Definition,
    wrong: &mut Wrongs,
) -> Result<()> {
    let found: Vec<_> = definition
        .awaited()
        .filter_map(|one| Some((format!("{}.matches", one.path), one.matches?)))
        .filter(|(path, _)| !wrong.touches(path))
        .collect();
    if found.is_empty() {
        return Ok(());
    }
    let single = sources::single(tx, catalogue, object).await?;
    for (path, both) in found {
        if single.iter().all(|one| one.key != both.to) {
            let to = crm_guards::find(catalogue.all_of(object), &both.to);
            let refused = match to {
                Ok(to) => Error::invalid(Reason::NotSingle {
                    name: to.labels.clone(),
                }),
                Err(reason) => Error::invalid(reason),
            };
            wrong.add(refused.on(format!("{path}.to")));
        }
    }
    Ok(())
}

fn check_place(catalogue: &Catalogue, object: &str, from: &str, place: &str) -> Result<()> {
    catalogue.record(from).map_err(Error::invalid)?;
    if place.is_empty() {
        return Err(Error::invalid(Common::Required));
    }
    if let Some((to, _)) = sources::followed(catalogue, from, place) {
        return match to == object {
            true => Ok(()),
            false => Err(Error::invalid(Reason::FollowsAnother)),
        };
    }
    let key = place
        .strip_prefix(RECORD)
        .and_then(|key| key.strip_prefix('.'));
    let link = key.and_then(|key| catalogue.way(from, key).ok());
    let link = link.ok_or_else(|| Error::invalid(Reason::UnknownSource))?;
    let single = catalogue.ways(from).filter(|way| {
        let there = sources::followed(catalogue, from, &format!("{RECORD}.{}", way.key));
        !way.archived && there.is_some_and(|(to, _)| to == object)
    });
    Err(Error::invalid(Reason::FollowsSeveral {
        link: link.labels.clone(),
        instead: single.map(|way| way.labels.clone()).collect(),
    }))
}

/// What a guard of a workflow can be about there: the types of record, then the events. A
/// start only knows its own event, and a way out also knows the one that arrives.
pub fn among<'a>(
    catalogue: &'a Catalogue,
    object: &'a str,
    definition: &'a Definition,
    relied: &Relied<'a>,
) -> Vec<&'a str> {
    let start = relied.start;
    let starts = definition.starts.iter().enumerate();
    let starts = starts.filter(|(rank, _)| start.is_none_or(|start| start == *rank));
    let mut among = vec![object];
    among.extend(
        relied
            .way
            .into_iter()
            .flat_map(|way| about_event(catalogue, way)),
    );
    for (_, start) in starts {
        if let Some(key) = crm_schemas::key_of(&start.event) {
            among.extend(start.follows.keys().map(String::as_str));
            among.extend(catalogue.event(key).map(|event| event.target));
        }
    }
    among
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_can_be_corrected_on_a_record_is_told_first() {
        let linked = Why::NoLinked {
            link: Labels::default(),
        };
        let other = Why::NotForeseen {
            object: Labels::default(),
        };
        let all = vec![other.clone(), Why::ConditionUnmet, linked.clone()];
        assert_eq!(Why::first(all), Some(linked.clone()));
        assert_eq!(Why::first(vec![other.clone()]), Some(other.clone()));
        assert_eq!(Why::first(Vec::new()), None);
        assert!(other.is_chosen() && !linked.is_chosen());
    }
}

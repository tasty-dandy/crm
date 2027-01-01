//! Where a workflow starts from. An event that the tenant made is sent from a record, or
//! from none, and never says which one follows the workflow: the start does, by type of
//! record. It is the record itself, or a single one that it leads to.
//!
//! - The journal keeps the event for good, with the record and what people typed then. The
//!   record that follows the workflow only knows which event it was.
//! - What the actions and the guards read of « the event » is always this one, whatever has
//!   the record advance later.
//! - When nothing starts, the record that the event was sent from says why. It names no
//!   other record: not everyone sees it.

use chrono::{DateTime, Utc};
use crm_guards::{Catalogue, Subject};
use crm_kernel::culture::Labels;
use crm_kernel::events::{self, Occurrence, Sent, SentEvent};
use crm_kernel::{Context, Error, Reason as Common, Result, TenantTx};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::automations::{self, Automation};
use crate::following::By;
use crate::model::{Definition, Start};
use crate::objects::{REFUSED, RUN_REFUSED};
use crate::sources::{self, RECORD};
use crate::store::{self, Workflow};
use crate::{AUTOMATION, Reason, WORKFLOW};

/// Why an event had nothing start.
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
        if let Some(sent) = self.sent {
            // Someone who has no right to its type learns nothing of it.
            let seen = |object: &str| {
                let record = catalogue.record(object);
                record.is_ok_and(|record| ctx.allows(record.table.read))
            };
            let from = sent.record.as_ref().filter(|(object, _)| seen(object));
            known.extend(from.map(|(object, id)| (object.as_str(), Subject::Saved(*id))));
            let event = catalogue.event(&sent.key);
            known.extend(event.map(|event| (event.target, Subject::Sent(&sent.values))));
        }
        crm_guards::is_met_among(tx, ctx, key, &known).await
    }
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

/// The record that a start has follow the workflow, whose records are of this type.
pub async fn aim(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    object: &str,
    start: &Start,
    sent: &Sent,
) -> Result<std::result::Result<Uuid, Why>> {
    let Some((from, id)) = &sent.record else {
        return Ok(Err(Why::NoRecord));
    };
    let place = match start.follows.get(from) {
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
        None => Some(*id),
        Some(column) => {
            let ctx = tx.context().clone();
            let record = catalogue.record(from).map_err(Error::conflict)?;
            let row = crm_presets::row(tx, &ctx, record, *id).await?;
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
    let both = workflows.map(|one| (one, None)).chain(automations);
    for (workflow, automation) in both {
        let mut starts = Vec::new();
        for (rank, start) in workflow.definition.starts.iter().enumerate() {
            if start.event == name {
                let to = aim(tx, catalogue, &workflow.object, start, sent).await?;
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

/// What an event had not start: a workflow or an automation.
pub struct Unstarted {
    pub is_automation: bool,
    pub id: Uuid,
    pub labels: Labels,
}

/// Has the history of the record that an event was sent from say why nothing started. That
/// of the workflow does for an event sent from no record.
pub async fn refuse(
    tx: &mut TenantTx,
    sent: &Sent,
    unstarted: &Unstarted,
    (by, why, at): (&By, &Why, DateTime<Utc>),
) -> Result<()> {
    let (object, record) = match &sent.record {
        Some((object, id)) => (object.as_str(), *id),
        None if unstarted.is_automation => (AUTOMATION, unstarted.id),
        None => (WORKFLOW, unstarted.id),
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
    let event = match unstarted.is_automation {
        true => RUN_REFUSED,
        false => REFUSED,
    };
    events::record_about(tx, event, id, &[(object, record)]).await
}

/// Refuses a start that could never find the record to follow, or that would not know which
/// one among several.
pub fn check(catalogue: &Catalogue, object: &str, definition: &Definition) -> Result<()> {
    for (rank, start) in definition.starts.iter().enumerate() {
        for (from, place) in &start.follows {
            check_place(catalogue, object, from, place)
                .map_err(|error| error.on(format!("starts[{rank}].follows.{from}")))?;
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
/// start only knows its own event.
pub fn among<'a>(
    catalogue: &'a Catalogue,
    object: &'a str,
    definition: &'a Definition,
    start: Option<usize>,
) -> Vec<&'a str> {
    let starts = definition.starts.iter().enumerate();
    let starts = starts.filter(|(rank, _)| start.is_none_or(|start| start == *rank));
    let mut among = vec![object];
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

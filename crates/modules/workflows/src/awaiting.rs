//! What a workflow says of an event of the tenant before it is sent: whether a step waits for
//! it now, or a workflow would start with it, and whether its conditions are met. What an
//! automation does of it says nothing: it has no step where a record waits.

use std::collections::{BTreeSet, HashMap};

use crm_guards::Catalogue;
use crm_kernel::events::{BUSINESS, Sent};
use crm_kernel::{Error, Result, TenantTx};
use uuid::Uuid;

use crate::following::{self, Instance};
use crate::model::Transition;
use crate::origin::{self, Arrival, Known, Reach, Why};
use crate::store::{self, Workflow};
use crate::{Reason, counting};

/// What an event would have go on or start, before any condition is looked at.
struct Hearing {
    /// Some workflow listens to it when it comes from such a record, now or later.
    is_heard: bool,
    /// What it says tells which record advances: nobody knows before.
    may_match: bool,
    /// Those at a step that waits for it, with the ranks of its ways out.
    there: Vec<(Instance, Vec<usize>)>,
    /// The workflows that it would start: the rank of the start, and the record.
    starting: Vec<(Workflow, usize, Uuid)>,
}

/// Whether this way out can be taken by an event that comes from such a record.
fn hears(way: &Transition, object: &str, name: &str, from: &str) -> bool {
    way.event.as_deref() == Some(name)
        && (way.matches.is_some() || way.follows.contains_key(from) || object == from)
}

/// `known`: the event itself, if its values are.
async fn heard(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    workflows: &[Workflow],
    name: &str,
    (from, known): ((&str, Uuid), Option<&Sent>),
) -> Result<Hearing> {
    let arrival = Arrival {
        from: Some(from),
        sent: known,
    };
    let reached = origin::reached(tx, catalogue, name, arrival).await?;
    let mut hearing = Hearing {
        is_heard: false,
        may_match: known.is_none() && reached.iter().any(Reach::is_matched),
        there: Vec::new(),
        starting: Vec::new(),
    };
    let mut places = BTreeSet::from([(from.0.to_owned(), from.1)]);
    places.extend(reached.iter().filter_map(Reach::place));
    for (object, id) in places {
        for one in standing(tx, catalogue, &object, id).await? {
            let place = (object.as_str(), id);
            let ways = one.step()?.transitions.iter().enumerate();
            let ways = ways.filter(|(_, way)| {
                let leads = match way.aims() {
                    true => reached.iter().any(|one| one.leads(way, place)),
                    false => place == from,
                };
                leads && way.event.as_deref() == Some(name)
            });
            let ways: Vec<_> = ways.map(|(rank, _)| rank).collect();
            if !ways.is_empty() {
                hearing.there.push((one, ways));
            }
        }
    }
    for workflow in workflows {
        let object = workflow.object.as_str();
        let definition = &workflow.definition;
        let mut ways = definition.steps.iter().flat_map(|step| &step.transitions);
        hearing.is_heard |= ways.any(|way| hears(way, object, name, from.0));
        for (rank, start) in definition.starts.iter().enumerate() {
            if start.event != name {
                continue;
            }
            let to = origin::aim(tx, catalogue, object, &start.follows, Some(from)).await?;
            hearing.is_heard |= !matches!(to, Err(Why::NoRecord | Why::NotForeseen { .. }));
            let Ok(record) = to else {
                continue;
            };
            let follows = |one: &Instance| one.workflow_id == workflow.id;
            let there = standing(tx, catalogue, object, record).await?;
            if definition.multiple || !there.iter().any(follows) {
                hearing.starting.push((workflow.clone(), rank, record));
            }
        }
    }
    hearing.is_heard |= hearing.may_match || !hearing.there.is_empty();
    Ok(hearing)
}

/// What a record follows now. An archived one does not move.
async fn standing(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    object: &str,
    id: Uuid,
) -> Result<Vec<Instance>> {
    let Ok(record) = catalogue.record(object) else {
        return Ok(Vec::new());
    };
    match following::is_archived(tx, catalogue, record, id).await? {
        Some(false) => following::standing_there(tx, object, id).await,
        _ => Ok(Vec::new()),
    }
}

/// See [`crm_kernel::events::awaited`].
pub async fn awaits(
    tx: &mut TenantTx,
    from: (&str, Uuid),
    events: &[String],
) -> Result<HashMap<String, bool>> {
    let catalogue = Catalogue::load(tx).await?;
    let workflows = store::all(tx).await?;
    let mut all = HashMap::new();
    for event in events {
        let name = format!("{BUSINESS}.{event}");
        let hearing = heard(tx, &catalogue, &workflows, &name, (from, None)).await?;
        if hearing.is_heard {
            let now =
                hearing.may_match || !hearing.there.is_empty() || !hearing.starting.is_empty();
            all.insert(event.clone(), now);
        }
    }
    Ok(all)
}

/// Refuses an event if all that waits for it has a condition that is not met. One that
/// nothing waits for leaves as any other: it is a fact by itself.
pub async fn check(tx: &mut TenantTx, sent: &Sent) -> Result<()> {
    let Some((object, id)) = &sent.record else {
        return Ok(());
    };
    let from = (object.as_str(), *id);
    let ctx = tx.context().clone();
    let catalogue = Catalogue::load(tx).await?;
    let workflows = store::all(tx).await?;
    let name = format!("{BUSINESS}.{}", sent.key);
    let hearing = heard(tx, &catalogue, &workflows, &name, (from, Some(sent))).await?;
    if hearing.there.is_empty() && hearing.starting.is_empty() {
        return Ok(());
    }
    let arrival = Arrival {
        from: Some(from),
        sent: Some(sent),
    };
    let mut otherwise = None;
    for (one, ways) in &hearing.there {
        let started = origin::of(tx, one.event_id).await?;
        for way in ways
            .iter()
            .filter_map(|rank| one.step().ok()?.transitions.get(*rank))
        {
            let known = Known {
                arrived: Some((way, arrival)),
                ..one.known(started.as_ref())
            };
            let ready = match &way.records {
                Some(records) => counting::is_met(tx, one.id, records).await?,
                None => true,
            };
            let guard = way.guard.as_deref();
            if ready && known.meets(tx, &ctx, &catalogue, guard).await? {
                return Ok(());
            }
            otherwise = otherwise.or_else(|| way.otherwise.clone());
        }
    }
    for (workflow, rank, record) in &hearing.starting {
        let known = Known {
            object: &workflow.object,
            record: *record,
            sent: Some(sent),
            arrived: None,
        };
        let guard = workflow.definition.starts[*rank].guard.as_deref();
        if known.meets(tx, &ctx, &catalogue, guard).await? {
            return Ok(());
        }
    }
    Err(Error::conflict(Reason::ConditionUnmet { otherwise }))
}

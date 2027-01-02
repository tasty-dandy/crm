//! Going on without what a way out of a step expects: the guard of the record, or the
//! records of the workflow. It takes a right of its own, and a reason. All the rest is as
//! usual: the actions of both steps are done, or nothing is.

use chrono::{DateTime, Utc};
use crm_guards::{Catalogue, Conditions};
use crm_kernel::culture::Labels;
use crm_kernel::deeds::{Deed, ScreenAction};
use crm_kernel::records::RecordType;
use crm_kernel::{Context, Permission, Result, TenantTx, auth, text};
use crm_kernel::{Error, Reason as Common};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::counting::{self, Counted, Expected};
use crate::following::{By, Cause, Has, Instance, advance, now, standing};
use crate::model::{Bound, Records, Transition};
use crate::origin;
use crate::{Reason, does};

/// To have a record go on although the condition is not met. Not the right to change the
/// record: neither gives the other.
pub const FORCE: Permission = Permission::new("workflows.force");

/// Why someone had a record go on, in the words of that day.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, rename = "WorkflowForced")]
pub struct Forced {
    reason: String,
    /// The one that does the same once the condition is met, if there is one.
    button: Option<Labels>,
    unmet: Unmet,
}

/// What was missing. It names no record: not everyone sees them.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, rename = "WorkflowUnmet")]
pub struct Unmet {
    /// Name of the guard that the record does not meet.
    guard: Option<Labels>,
    records: Option<UnmetRecords>,
    /// Nothing lacks, but another case comes first: the step where this one leads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    first: Option<Labels>,
}

/// What the records of the workflow lack.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, rename = "WorkflowUnmetRecords")]
struct UnmetRecords {
    /// Of their type, for several.
    names: Labels,
    /// How many count, and how many of them meet the guard.
    #[ts(type = "number")]
    all: i64,
    #[ts(type = "number")]
    met: i64,
    /// None if their number is as expected.
    expected: Option<Expected>,
    /// None if what they add up to is. The sum is not told: it would tell of those that
    /// the reader does not see.
    total: Option<UnmetTotal>,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, rename = "WorkflowUnmetTotal")]
struct UnmetTotal {
    /// Name of the field.
    field: Labels,
    is: Bound,
    value: f64,
}

/// A way out that the person can force now.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ForcedWay")]
pub struct WayView {
    /// The same for all those that go together.
    #[ts(as = "ScreenAction")]
    pub action: Deed,
    /// Its rank at this step, to give back.
    #[ts(type = "number")]
    pub transition: usize,
    /// The same for the first case of what happens: those of a button go together.
    #[ts(type = "number")]
    pub lead: usize,
    pub button: Option<Labels>,
    /// The step that it leads to.
    pub to: Labels,
    otherwise: Option<Labels>,
    unmet: Unmet,
}

fn unmet_records(records: &Records, counted: &Counted) -> Option<UnmetRecords> {
    if counted.is_met {
        return None;
    }
    let count = records.count.as_ref();
    let enough = count.is_none_or(|count| count.is_met(counted.met, counted.all));
    let total = counted.total.as_ref().filter(|total| !total.is_met);
    Some(UnmetRecords {
        names: counted.names.clone(),
        all: counted.all,
        met: counted.met,
        expected: counted.expected.clone().filter(|_| !enough),
        total: total.map(|total| UnmetTotal {
            field: total.field.clone(),
            is: total.is,
            value: total.value,
        }),
    })
}

/// Name of the step where the record would go instead, by a case that comes before the one
/// with this rank. None if it is the first one that is met.
async fn first(
    tx: &mut TenantTx,
    ctx: &Context,
    catalogue: &Catalogue,
    one: &Instance,
    rank: usize,
) -> Result<Option<Labels>> {
    let step = one.step()?;
    let sent = origin::of(tx, one.event_id).await?;
    let known = one.known(sent.as_ref());
    for other in step.cases(rank).into_iter().take_while(|one| *one < rank) {
        let way = &step.transitions[other];
        // Nobody knows yet what will change, nor what the event will say.
        if way.change.is_some()
            || origin::is_to_come(tx, catalogue, &one.object, way).await?
            || !known
                .meets(tx, ctx, catalogue, way.guard.as_deref())
                .await?
        {
            continue;
        }
        let ready = match &way.records {
            Some(records) => counting::is_met(tx, one.id, records).await?,
            None => true,
        };
        if ready {
            let to = one.definition.step(&way.to);
            return Ok(Some(to.map(|step| step.labels.clone()).unwrap_or_default()));
        }
    }
    Ok(None)
}

/// Why a record does not take a way out: what this one expects and does not have, or another
/// case that comes before. None if it takes it.
async fn unmet(
    tx: &mut TenantTx,
    ctx: &Context,
    catalogue: &Catalogue,
    one: &Instance,
    (rank, way): (usize, &Transition),
    counted: Option<&Counted>,
) -> Result<Option<Unmet>> {
    let key = way.guard.as_deref();
    // Someone who does not see the record that the event was sent from is told each time
    // that the guard about it is not met: it says nothing of this record.
    let sent = origin::of(tx, one.event_id).await?;
    let known = one.known(sent.as_ref());
    // What the event would say is not met either as long as it does not come.
    let met = !origin::is_to_come(tx, catalogue, &one.object, way).await?
        && known.meets(tx, ctx, catalogue, key).await?;
    let guard = match met {
        true => None,
        false => {
            let keys: Vec<_> = key.into_iter().map(str::to_owned).collect();
            let guards = Conditions::load(tx, ctx, catalogue, &keys, 1).await?;
            let labels = keys.first().and_then(|key| guards.labels(key));
            Some(labels.cloned().unwrap_or_default())
        }
    };
    let records = way.records.as_ref().zip(counted);
    let records = records.and_then(|(records, counted)| unmet_records(records, counted));
    let first = match guard.is_some() || records.is_some() {
        true => None,
        false => match first(tx, ctx, catalogue, one, rank).await? {
            Some(first) => Some(first),
            None => return Ok(None),
        },
    };
    Ok(Some(Unmet {
        guard,
        records,
        first,
    }))
}

/// Refuses whoever cannot force this way: the roles of a button say who decides, which is
/// no condition. Without any role, the right to force is enough.
fn check(ctx: &Context, kind: &RecordType, way: &Transition) -> Result<()> {
    ctx.require(FORCE)?;
    match &way.button {
        Some(button) if !button.roles.is_empty() => {
            crm_filling::check_press(ctx, kind, &button.roles)
        }
        _ => ctx.require(kind.table.read),
    }
}

/// Those that the person can force. `counted`: what the ways out expect of the records of
/// the workflow, as it was just looked at.
pub async fn ways(
    tx: &mut TenantTx,
    ctx: &Context,
    (catalogue, kind): (&Catalogue, &RecordType),
    one: &Instance,
    (counted, pause): (&[Counted], Option<&Common>),
) -> Result<Vec<WayView>> {
    let mut found = Vec::new();
    if !ctx.allows(FORCE) {
        return Ok(found);
    }
    let step = one.step()?;
    for (transition, way) in step.transitions.iter().enumerate() {
        if check(ctx, kind, way).is_err() {
            continue;
        }
        let counted = counted.iter().find(|one| one.transition == transition);
        if let Some(unmet) = unmet(tx, ctx, catalogue, one, (transition, way), counted).await? {
            let to = one.definition.step(&way.to);
            let lead = step.lead(transition);
            found.push(WayView {
                action: does::force((one.id, &one.step, lead), pause),
                transition,
                lead,
                button: way.button.as_ref().map(|button| button.labels.clone()),
                to: to.map(|step| step.labels.clone()).unwrap_or_default(),
                otherwise: way.otherwise.clone(),
                unmet,
            });
        }
    }
    does::name_forced(&mut found);
    Ok(found)
}

/// A way out of the step that the person sees.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowForce")]
pub struct Force {
    /// As for a button: nothing happens if the record left this step.
    pub step: String,
    pub entered_at: DateTime<Utc>,
    #[ts(type = "number")]
    pub transition: usize,
    #[serde(default)]
    pub reason: String,
}

/// Someone has a record go on without the condition. Refused if it is met: the usual way
/// is there for that.
pub async fn force(tx: &mut TenantTx, id: Uuid, force: Force) -> Result<()> {
    tx.context().require(FORCE)?;
    let reason = text::required("reason", force.reason)?;
    let (catalogue, kind, one) = standing(tx, id, &force.step, force.entered_at).await?;
    let ctx = tx.context().clone();
    let way = one.step()?.transitions.get(force.transition);
    let way = way.ok_or_else(|| Error::conflict(Common::RecordChanged))?;
    check(&ctx, &kind, way)?;
    let counted = match &way.records {
        Some(records) => Some(counting::look(tx, one.id, force.transition, records).await?),
        None => None,
    };
    let way = (force.transition, way);
    let unmet = unmet(tx, &ctx, &catalogue, &one, way, counted.as_ref()).await?;
    let (_, way) = way;
    let forced = Forced {
        reason,
        button: way.button.as_ref().map(|button| button.labels.clone()),
        unmet: unmet.ok_or_else(|| Error::conflict(Reason::NothingToForce))?,
    };
    let cause = Cause {
        by: By::Force(forced),
        at: now(tx).await?,
        about: Vec::new(),
        operation: None,
        sent: None,
        event: None,
        person: auth::someone(tx).await?,
        answers: None,
        settling: None,
    };
    let has = Has::Forced(force.transition);
    advance(tx, &ctx, &catalogue, one, has, &cause).await?;
    Ok(())
}

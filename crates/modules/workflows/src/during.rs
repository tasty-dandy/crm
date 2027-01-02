//! What a step does while a record is there, without having it advance: each action is done
//! some time after the record entered, if its guard is met then. It is done as the others
//! are, in its own transaction: one that is refused says so, and the next ones go on.
//!
//! When they are done, and what takes them away: see [`crate::timing`].

use chrono::{DateTime, Utc};
use crm_guards::{Catalogue, Conditions};
use crm_kernel::culture::Labels;
use crm_kernel::{Context, Error, Result, TenantTx, events};
use crm_presets::Fill;
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::acting::{self, Going};
use crate::automations;
use crate::engine::Move;
use crate::following::{By, Failure, Instance, Passage};
use crate::model::{Action, Moment};
use crate::objects::{ACTED, PASSED_OVER};
use crate::origin;
use crate::sending::Sender;

/// What an action does, in the words of that day.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, rename = "WorkflowActionName")]
pub struct ActionName {
    /// Full name of the service that it calls, then what people call it.
    pub service: String,
    pub labels: Labels,
    /// What it makes, fills in, sends or starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub target: Option<Labels>,
    /// Name of the record to add, if the settings tell it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
}

pub async fn name_of(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    action: &Action,
) -> Result<ActionName> {
    // Its service may be gone: then there is only its key to tell.
    let service = crm_services::find(tx, &action.service).await;
    let field = action.context.get("field");
    let target = if let Some(object) = action.makes() {
        let record = catalogue.record(object).ok();
        record.map(|record| record.object.names.into())
    } else if let Some(event) = action.sends() {
        let all = crm_schemas::business_events(tx).await?;
        let event = all.into_iter().find(|one| one.target() == event);
        event.map(|event| event.labels)
    } else if let Some(name) = action.starts() {
        let automation = automations::named(tx, name).await?;
        automation.map(|one| one.labels)
    } else if let (Some(object), Some(field)) = (action.object(), field) {
        let field = crm_guards::find(catalogue.all_of(object), field).ok();
        field.map(|field| field.labels.clone())
    } else {
        None
    };
    let name = action.makes().and_then(|object| {
        let title = catalogue.record(object).ok()?.object.title;
        let fixed = title
            .iter()
            .filter_map(|key| match action.values.get(*key) {
                Some(Fill::Constant { value }) => value.as_str(),
                _ => None,
            });
        let name = fixed.collect::<Vec<_>>().join(" ");
        (!name.is_empty()).then_some(name)
    });
    Ok(ActionName {
        service: action.service.clone(),
        labels: service.map(|one| one.labels).unwrap_or_default(),
        target,
        name,
    })
}

/// Name of the guard of an action.
pub async fn guard_of(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    action: &Action,
) -> Result<Option<Labels>> {
    let Some(key) = &action.guard else {
        return Ok(None);
    };
    let ctx = tx.context().clone();
    let keys = [key.clone()];
    let guards = Conditions::load(tx, &ctx, catalogue, &keys, 1).await?;
    Ok(guards.labels(key).cloned())
}

/// Does the action of the step that has this rank. Its history says so, or that its guard
/// was not met: then gives false. The record is locked.
pub async fn act(
    tx: &mut TenantTx,
    ctx: &Context,
    catalogue: &Catalogue,
    one: &Instance,
    rank: usize,
    by: By,
    at: DateTime<Utc>,
) -> Result<bool> {
    let step = one.step()?;
    let action = step.timed_actions.get(rank);
    let action = action.ok_or_else(|| Error::Internal("no such action".to_owned()))?;
    let sent = origin::of(tx, one.event_id).await?;
    let known = one.known(sent.as_ref());
    let guard = action.guard.as_deref();
    let met = known.meets(tx, ctx, catalogue, guard).await?;
    let passage = Passage {
        workflow: one.labels.clone(),
        from: None,
        to: step.labels.clone(),
        by,
        guard: guard_of(tx, catalogue, action).await?,
        at,
        made: None,
        sent_events: None,
        kept: None,
        chosen: None,
        computed: None,
        dropped: 0,
    };
    sqlx::query("UPDATE workflows.instances SET last = $2 WHERE id = $1")
        .bind(one.id)
        .bind(Json(passage))
        .execute(tx.conn())
        .await?;
    let about: &[(&str, Uuid)] = &[(&one.object, one.record_id)];
    if !met {
        events::record_about(tx, PASSED_OVER, one.id, about).await?;
        return Ok(false);
    }
    Failure::during(one, action).replace(tx).await?;
    events::record_about(tx, ACTED, one.id, about).await?;
    let going = Going {
        catalogue,
        instance: one.id,
        module: &one.module,
        sender: Sender {
            workflow: one.labels.clone(),
            to: Some(step.labels.clone()),
        },
        object: &one.object,
        record: one.record_id,
        definition: &one.definition,
        from: Some((step, one.entered_at)),
        to: step,
        at,
        about: &[],
        sent: sent.as_ref(),
        arrived: None,
        // Whoever had the record enter the step, even if it was a while ago.
        person: one.person_id,
        settling: None,
    };
    let moved = Move {
        to: step.key.clone(),
        actions: vec![(Moment::During, rank)],
    };
    acting::act(tx, &going, &moved, &mut one.made.clone()).await?;
    Ok(true)
}

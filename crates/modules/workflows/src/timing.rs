//! What a record does by itself because time passes, at the step where it is: the actions of
//! the step that come later, see [`during`], then it leaves the step once this one expires.
//!
//! - Each one is a row of `workflows.timers`, and is in the agenda of the kernel until its
//!   time. Leaving the step takes both away: nothing of a step is done after it.
//! - The record is locked before anything is done, as for an event or a button: whichever
//!   comes first has it advance, and the other one finds nothing.
//! - An archived record does not move, and nothing is done for it. Once it is restored, a
//!   step that should have expired meanwhile does at once, see [`resume`], but the actions
//!   that were due are over.
//! - What just happened to the record comes first: it may have it leave the step.

use std::collections::HashMap;

use chrono::{DateTime, TimeDelta, Utc};
use crm_guards::Catalogue;
use crm_kernel::culture::Labels;
use crm_kernel::events::{self, Coming, Due, ModuleTold, Told};
use crm_kernel::{Result, TenantTx, timezone};
use serde::Serialize;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::delay::Delay;
use crate::during::{self, ActionName};
use crate::following::{
    ADVANCING, By, Cause, Failure, Has, Instance, advance, find, is_archived, lock, now, point,
};
use crate::model::{Action, Definition, Step};
use crate::store::SHOWN;
use crate::{WORKFLOW, calling};

/// What the agenda calls it.
const EXPIRING: &str = "workflow_instance.expiring";
const ACTING: &str = "workflow_instance.acting";

fn kind_of(action: Option<&str>) -> &'static str {
    match action {
        Some(_) => ACTING,
        None => EXPIRING,
    }
}

/// Seconds after which what waits for something else to be handled looks at it less often.
const PATIENCE: i64 = 20;

/// A record that is in a workflow.
#[derive(Clone, Copy)]
pub struct Followed<'a> {
    pub instance: Uuid,
    pub object: &'a str,
    pub record: Uuid,
}

/// When a step expires for a record that enters it then. None if it does not.
pub async fn expiry(
    tx: &mut TenantTx,
    step: &Step,
    entered: DateTime<Utc>,
) -> Result<Option<DateTime<Utc>>> {
    let Some(one) = &step.expiration else {
        return Ok(None);
    };
    let zone = timezone::of_company(tx).await?;
    one.after.from(entered, zone).map(Some)
}

/// A record leaves its step: what this one had to come is over. Gives how many of its
/// actions will never be done.
pub async fn leave(tx: &mut TenantTx, instance: Uuid, record: Uuid) -> Result<u32> {
    let sql = "DELETE FROM workflows.timers WHERE instance_id = $1 RETURNING id, action";
    let over: Vec<(Uuid, Option<String>)> = sqlx::query_as(sql)
        .bind(instance)
        .fetch_all(tx.conn())
        .await?;
    for (id, _) in &over {
        events::unplan(tx, *id, record).await?;
    }
    let actions = over.iter().filter(|(_, action)| action.is_some()).count();
    Ok(u32::try_from(actions).unwrap_or(u32::MAX) + calling::leave(tx, instance).await?)
}

/// A record entered a step: what this one has to come is asked for.
pub async fn enter(
    tx: &mut TenantTx,
    followed: Followed<'_>,
    step: &Step,
    entered: DateTime<Utc>,
) -> Result<()> {
    let expires = expiry(tx, step, entered).await?;
    let mut planned = Vec::new();
    if !step.timed_actions.is_empty() {
        let zone = timezone::of_company(tx).await?;
        for rank in step.in_time() {
            let action = &step.timed_actions[rank];
            let Some(after) = action.after else {
                continue;
            };
            let due = after.from(entered, zone)?;
            // A day can be shorter than 24 hours: it was to come before the expiration.
            let due = expires.map_or(due, |expires| due.min(expires));
            planned.push((Some(&action.key), due));
        }
    }
    // Last: what is due at the same time is done before it.
    planned.extend(expires.map(|due| (None, due)));
    for (action, due) in planned {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO workflows.timers (id, instance_id, due_at, action)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(id)
        .bind(followed.instance)
        .bind(due)
        .bind(action)
        .execute(tx.conn())
        .await?;
        let record = (followed.object, followed.record);
        let kind = kind_of(action.map(String::as_str));
        events::pause(tx, id, record, kind, due).await?;
    }
    Ok(())
}

/// The time of something came. Says whether it was one of ours.
pub async fn wake(tx: &mut TenantTx, due: &Due) -> Result<bool> {
    lock(tx, due.object_id).await?;
    // Whoever had the record leave the step took it away.
    let sql = "SELECT instance_id, action, due_at FROM workflows.timers WHERE id = $1";
    let timer: Option<(Uuid, Option<String>, DateTime<Utc>)> = sqlx::query_as(sql)
        .bind(due.rule_id)
        .fetch_optional(tx.conn())
        .await?;
    let Some((instance, action, due_at)) = timer else {
        return Ok(false);
    };
    let Some(one) = find(tx, instance).await? else {
        return Ok(true);
    };
    let at = now(tx).await?;
    // The change of an action, say: it may have the record leave, and nothing is done then.
    if events::is_waiting(tx, ADVANCING, one.record_id).await? {
        let next = match at - due_at < TimeDelta::seconds(PATIENCE) {
            true => at,
            false => at + TimeDelta::seconds(1),
        };
        put_off(tx, &one, next).await?;
        return Ok(true);
    }
    let catalogue = Catalogue::load(tx).await?;
    let Ok(record) = catalogue.record(&one.object) else {
        return Ok(true);
    };
    let archived = is_archived(tx, &catalogue, record, one.record_id).await? != Some(false);
    let ctx = tx.context().clone();
    if let Some(key) = action {
        // Once, whatever comes of it.
        sqlx::query("DELETE FROM workflows.timers WHERE id = $1")
            .bind(due.rule_id)
            .execute(tx.conn())
            .await?;
        // It was archived then.
        let restored = format!("{}.restored", one.object);
        if archived || events::happened_since(tx, &restored, one.record_id, due_at).await? {
            return Ok(true);
        }
        let actions = &one.step()?.timed_actions;
        let Some(rank) = actions.iter().position(|action| action.key == key) else {
            return Ok(true);
        };
        let action = &actions[rank];
        let Some(after) = action.after else {
            return Ok(true);
        };
        let by = By::Timed {
            after,
            action: during::name_of(tx, &catalogue, action).await?,
        };
        let refused = Failure::during(&one, action);
        let person = one.person_id;
        let cause = Cause {
            person,
            ..itself(by, at)
        };
        point(tx, "SAVEPOINT advancing").await?;
        let done = during::act(tx, &ctx, &catalogue, &one, rank, cause.by.clone(), at).await;
        refused.told(tx, done, &cause).await?;
        return Ok(true);
    }
    let Some(expiration) = one.step()?.expiration.clone().filter(|_| !archived) else {
        return Ok(true);
    };
    let after = expiration.after;
    let cause = itself(By::Expired { after }, at);
    let refused = Failure::of(&one);
    point(tx, "SAVEPOINT advancing").await?;
    let done = advance(tx, &ctx, &catalogue, one, Has::Expired, &cause).await;
    refused.told(tx, done, &cause).await?;
    Ok(true)
}

/// Nothing but time.
fn itself(by: By, at: DateTime<Utc>) -> Cause {
    Cause {
        by,
        at,
        about: Vec::new(),
        operation: None,
        sent: None,
        event: None,
        person: None,
        answers: None,
        settling: None,
    }
}

/// All that is due for a record comes again a moment after this, in the same order.
async fn put_off(tx: &mut TenantTx, one: &Instance, from: DateTime<Utc>) -> Result<()> {
    let late: Vec<(Uuid, Option<String>)> = sqlx::query_as(
        "SELECT id, action FROM workflows.timers
         WHERE instance_id = $1 AND due_at <= now() ORDER BY due_at, id",
    )
    .bind(one.id)
    .fetch_all(tx.conn())
    .await?;
    let mut next = from;
    for (id, action) in late {
        next += TimeDelta::microseconds(1);
        let record = (one.object.as_str(), one.record_id);
        events::pause(tx, id, record, kind_of(action.as_deref()), next).await?;
    }
    Ok(())
}

/// A record was restored: if its step expired while it was archived, it leaves it in a
/// moment.
pub async fn resume(tx: &mut TenantTx, object: &str, record: Uuid) -> Result<()> {
    let late: Vec<Uuid> = sqlx::query_scalar(
        "SELECT t.id FROM workflows.timers t JOIN workflows.instances i ON i.id = t.instance_id
         WHERE i.object = $1 AND i.record_id = $2 AND t.due_at <= now() AND t.action IS NULL
             AND i.ended_at IS NULL
         ORDER BY t.due_at, t.id",
    )
    .bind(object)
    .bind(record)
    .fetch_all(tx.conn())
    .await?;
    for id in late {
        let at = now(tx).await?;
        events::pause(tx, id, (object, record), EXPIRING, at).await?;
    }
    Ok(())
}

/// An action that a step does later, for a record that is there.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "FollowedAction")]
pub struct Planned {
    at: DateTime<Utc>,
    action: ActionName,
    /// Name of the guard that is looked at then.
    guard: Option<Labels>,
}

pub async fn planned(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    one: &Instance,
    step: &Step,
) -> Result<Vec<Planned>> {
    if step.timed_actions.is_empty() {
        return Ok(Vec::new());
    }
    let sql = "SELECT due_at, action FROM workflows.timers
               WHERE instance_id = $1 AND action IS NOT NULL ORDER BY due_at, id";
    let found: Vec<(DateTime<Utc>, String)> = sqlx::query_as(sql)
        .bind(one.id)
        .fetch_all(tx.conn())
        .await?;
    let mut planned = Vec::with_capacity(found.len());
    for (at, key) in found {
        let Some(action) = during_of(step, &key) else {
            continue;
        };
        planned.push(Planned {
            at,
            action: during::name_of(tx, catalogue, action).await?,
            guard: during::guard_of(tx, catalogue, action).await?,
        });
    }
    Ok(planned)
}

fn during_of<'a>(step: &'a Step, key: &str) -> Option<&'a Action> {
    step.timed_actions.iter().find(|action| action.key == key)
}

/// What a record will do by itself at its step.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "FollowedExpiration")]
pub struct Expires {
    pub at: DateTime<Utc>,
    /// Name of the step where it goes then.
    pub to: Labels,
}

/// When a record leaves its step by itself. None once this time is over: either it is
/// leaving, or something keeps it there and is told.
pub async fn expires(
    tx: &mut TenantTx,
    instance: Uuid,
    definition: &Definition,
    step: &Step,
) -> Result<Option<Expires>> {
    let Some(expiration) = &step.expiration else {
        return Ok(None);
    };
    let sql = "SELECT due_at FROM workflows.timers
               WHERE instance_id = $1 AND due_at > now() AND action IS NULL";
    let at: Option<DateTime<Utc>> = sqlx::query_scalar(sql)
        .bind(instance)
        .fetch_optional(tx.conn())
        .await?;
    let to = definition.step(&expiration.to);
    Ok(at.map(|at| Expires {
        at,
        to: to.map(|step| step.labels.clone()).unwrap_or_default(),
    }))
}

/// Why something is done then, among all that will happen by itself.
#[derive(Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, rename = "WorkflowComing")]
enum Details {
    Expiration {
        /// Names of the step that expires, and of the one where the record goes.
        step: Labels,
        after: Delay,
        to: Labels,
    },
    Action {
        step: Labels,
        after: Delay,
        action: ActionName,
        /// Name of its guard.
        guard: Option<Labels>,
    },
}

pub async fn coming(tx: &mut TenantTx, planned: &[Coming]) -> Result<Vec<Told>> {
    type Row = (
        Uuid,
        Json<Labels>,
        String,
        Json<Definition>,
        String,
        Option<String>,
        Option<Uuid>,
    );
    let ids: Vec<Uuid> = planned.iter().map(|one| one.rule_id).collect();
    let found: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT t.id, v.labels, v.module, v.definition, i.step, t.action,
                (SELECT w.id FROM workflows.workflows w WHERE w.id = v.workflow_id AND {SHOWN})
         FROM workflows.timers t JOIN workflows.instances i ON i.id = t.instance_id
             JOIN workflows.versions v ON v.id = i.version_id
         WHERE t.id = ANY ($1)"
    )))
    .bind(ids)
    .fetch_all(tx.conn())
    .await?;
    if found.is_empty() {
        return Ok(Vec::new());
    }
    let rows: HashMap<Uuid, &Coming> = planned.iter().map(|one| (one.rule_id, one)).collect();
    let modules = crm_schemas::module_names(tx).await?;
    let catalogue = Catalogue::load(tx).await?;
    let mut told = Vec::new();
    for (id, Json(labels), module, Json(definition), step, action, workflow) in found {
        let (Some(row), Some(step)) = (rows.get(&id), definition.step(&step)) else {
            continue;
        };
        let details = match action {
            Some(key) => {
                let action = during_of(step, &key);
                let Some((action, after)) = action.and_then(|one| Some((one, one.after?))) else {
                    continue;
                };
                Details::Action {
                    step: step.labels.clone(),
                    after,
                    action: during::name_of(tx, &catalogue, action).await?,
                    guard: during::guard_of(tx, &catalogue, action).await?,
                }
            }
            None => {
                let Some(expiration) = &step.expiration else {
                    continue;
                };
                let to = definition.step(&expiration.to);
                Details::Expiration {
                    step: step.labels.clone(),
                    after: expiration.after,
                    to: to.map(|step| step.labels.clone()).unwrap_or_default(),
                }
            }
        };
        told.push(Told {
            id: row.id,
            labels,
            module: ModuleTold {
                labels: modules.get(&module).cloned().unwrap_or_default(),
                key: module,
            },
            zone: None,
            setting: WORKFLOW,
            setting_id: workflow,
            details: serde_json::to_value(details)?,
        });
    }
    Ok(told)
}

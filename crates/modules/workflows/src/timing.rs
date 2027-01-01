//! What a record does by itself because time passes, at the step where it is: it leaves the
//! step once this one expires.
//!
//! - Each one is a row of `workflows.timers`, and is in the agenda of the kernel until its
//!   time. Leaving the step takes both away: nothing of a step is done after it.
//! - The record is locked before anything is done, as for an event or a button: whichever
//!   comes first has it advance, and the other one finds nothing.
//! - An archived record does not move. Its row stays: once it is restored, what was due
//!   meanwhile is done at once. See [`resume`].

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use crm_guards::Catalogue;
use crm_kernel::culture::Labels;
use crm_kernel::events::{self, Coming, Due, ModuleTold, Told};
use crm_kernel::{Result, TenantTx, timezone};
use serde::Serialize;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::WORKFLOW;
use crate::delay::Delay;
use crate::following::{By, Cause, Failure, Has, advance, find, is_archived, lock, now, point};
use crate::model::{Definition, Step};
use crate::store::SHOWN;

/// What the agenda calls it.
const EXPIRING: &str = "workflow_instance.expiring";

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

/// A record entered a step: what the former one had to come is over, and what this one has
/// is asked for.
pub async fn enter(
    tx: &mut TenantTx,
    followed: Followed<'_>,
    step: &Step,
    entered: DateTime<Utc>,
) -> Result<()> {
    let sql = "DELETE FROM workflows.timers WHERE instance_id = $1 RETURNING id";
    let over: Vec<Uuid> = sqlx::query_scalar(sql)
        .bind(followed.instance)
        .fetch_all(tx.conn())
        .await?;
    for id in over {
        events::unplan(tx, id, followed.record).await?;
    }
    if let Some(due) = expiry(tx, step, entered).await? {
        let id = Uuid::now_v7();
        sqlx::query("INSERT INTO workflows.timers (id, instance_id, due_at) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(followed.instance)
            .bind(due)
            .execute(tx.conn())
            .await?;
        let record = (followed.object, followed.record);
        events::pause(tx, id, record, EXPIRING, due).await?;
    }
    Ok(())
}

/// The time of something came. Says whether it was one of ours.
pub async fn wake(tx: &mut TenantTx, due: &Due) -> Result<bool> {
    lock(tx, due.object_id).await?;
    // Whoever had the record leave the step took it away.
    let sql = "SELECT instance_id FROM workflows.timers WHERE id = $1";
    let timer: Option<Uuid> = sqlx::query_scalar(sql)
        .bind(due.rule_id)
        .fetch_optional(tx.conn())
        .await?;
    let Some(instance) = timer else {
        return Ok(false);
    };
    let Some(one) = find(tx, instance).await? else {
        return Ok(true);
    };
    let catalogue = Catalogue::load(tx).await?;
    let Ok(record) = catalogue.record(&one.object) else {
        return Ok(true);
    };
    if is_archived(tx, &catalogue, record, one.record_id).await? != Some(false) {
        return Ok(true);
    }
    let Some(expiration) = one.step()?.expiration.clone() else {
        return Ok(true);
    };
    let cause = Cause {
        by: By::Expired {
            after: expiration.after,
        },
        at: now(tx).await?,
        about: Vec::new(),
        operation: None,
        sent: None,
        event: None,
    };
    let refused = Failure::of(&one);
    let ctx = tx.context().clone();
    point(tx, "SAVEPOINT advancing").await?;
    let done = advance(tx, &ctx, &catalogue, one, Has::Expired, &cause).await;
    refused.told(tx, done, &cause).await?;
    Ok(true)
}

/// A record was restored: what was due while it was archived is done in a moment.
pub async fn resume(tx: &mut TenantTx, object: &str, record: Uuid) -> Result<()> {
    let late: Vec<Uuid> = sqlx::query_scalar(
        "SELECT t.id FROM workflows.timers t JOIN workflows.instances i ON i.id = t.instance_id
         WHERE i.object = $1 AND i.record_id = $2 AND t.due_at <= now() AND i.ended_at IS NULL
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
    let sql = "SELECT due_at FROM workflows.timers WHERE instance_id = $1 AND due_at > now()";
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

/// Why a record advances then, among all that will happen by itself.
#[derive(Serialize, TS)]
#[ts(export, rename = "WorkflowComing")]
struct Details {
    /// Names of the step that expires, and of the one where the record goes.
    step: Labels,
    after: Delay,
    to: Labels,
}

pub async fn coming(tx: &mut TenantTx, planned: &[Coming]) -> Result<Vec<Told>> {
    type Row = (
        Uuid,
        Json<Labels>,
        String,
        Json<Definition>,
        String,
        Option<Uuid>,
    );
    let ids: Vec<Uuid> = planned.iter().map(|one| one.rule_id).collect();
    let found: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT t.id, v.labels, v.module, v.definition, i.step,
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
    let mut told = Vec::new();
    for (id, Json(labels), module, Json(definition), step, workflow) in found {
        let step = definition.step(&step);
        let expiration = step.and_then(|step| Some((step, step.expiration.as_ref()?)));
        let (Some(row), Some((step, expiration))) = (rows.get(&id), expiration) else {
            continue;
        };
        let to = definition.step(&expiration.to);
        let details = Details {
            step: step.labels.clone(),
            after: expiration.after,
            to: to.map(|step| step.labels.clone()).unwrap_or_default(),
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

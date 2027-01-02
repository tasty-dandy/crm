//! Having a record that is in progress follow the version of today, when the one that it
//! started with cannot be finished. An administrator does it, record by record, and
//! chooses the step. No action is done, neither on leaving nor on entering: what the
//! workflow made already would be made twice.
//!
//! The records of the workflow stay with it, as they are kept by what follows the
//! workflow, not by the version. The steps that it left stay too, each with the version
//! where it was: see [`trail`].
//!
//! From then on it follows this version as any other record. If the step goes on by itself
//! and its records are ready already, it goes on a moment later, as usual: held back, it
//! would wait for a change that may never come. Whoever moves it is told so first.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use crm_kernel::culture::Labels;
use crm_kernel::{Error, Permission, Result, TenantTx, auth, events, text};
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::following::{
    By, Failure, Instance, Passage, Passed, StepView, now, open_one, ready, standing, version_of,
};
use crate::model::Definition;
use crate::objects::MOVED;
use crate::results;
use crate::store::{self, Workflow};
use crate::timing;
use crate::versions::name_of;

/// From a version to another, in the words of that day.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, rename = "WorkflowMoved")]
pub struct Moved {
    reason: String,
    from_version: i32,
    to_version: i32,
    /// The step has the same key in both.
    same_step: bool,
}

/// Whether a record follows something else than the workflow as it is now. The number is
/// not enough: two copies of a tenant can have made different versions with the same one.
fn is_behind(one: &Instance, workflow: &Workflow) -> bool {
    (one.number, &one.labels, &one.definition)
        != (workflow.version, &workflow.labels, &workflow.definition)
}

/// The version that the person can have a record go to, among the workflows of today.
pub fn target(one: &Instance, workflows: &[Workflow]) -> Option<i32> {
    let mut workflows = workflows.iter();
    let workflow = workflows.find(|workflow| workflow.id == one.workflow_id)?;
    (one.ended_at.is_none() && is_behind(one, workflow)).then_some(workflow.version)
}

/// Where a record can go in the version of today.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "WorkflowMoveChoices")]
pub struct Choices {
    /// Name of the record.
    name: String,
    /// To give back.
    pub version: i32,
    pub steps: Vec<Arrival>,
    /// Key of the step that is the same as the one where it is, if there is one.
    pub proposed: Option<String>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "WorkflowArrival")]
pub struct Arrival {
    pub key: String,
    pub labels: Labels,
    /// Nothing leads out of it: the record finishes the workflow there.
    is_end: bool,
    /// The records of the workflow are ready already: it leaves this step by itself, a
    /// moment later.
    goes_on: bool,
    /// When it would leave it by itself, if it goes there now.
    expires_at: Option<DateTime<Utc>>,
    /// It does something later, counted from now if the record goes there.
    acts_later: bool,
}

pub async fn choices(tx: &mut TenantTx, id: Uuid) -> Result<Choices> {
    tx.context().require(Permission::Admin)?;
    let (catalogue, kind, one) = open_one(tx, id).await?;
    let workflow = store::current(tx, one.workflow_id).await?;
    if !is_behind(&one, &workflow) {
        return Err(Error::conflict(Reason::LatestVersion));
    }
    let ctx = tx.context().clone();
    let at = now(tx).await?;
    let mut steps = Vec::with_capacity(workflow.definition.steps.len());
    for step in &workflow.definition.steps {
        let goes_on = ready(tx, &ctx, &catalogue, &one, step).await?.is_some();
        steps.push(Arrival {
            key: step.key.clone(),
            labels: step.labels.clone(),
            is_end: step.is_end(),
            goes_on,
            expires_at: timing::expiry(tx, step, at).await?,
            acts_later: !step.timed_actions.is_empty(),
        });
    }
    let (name, table) = (name_of(&kind), kind.object.table);
    let sql = format!("SELECT {name} FROM {table} t WHERE t.id = $1");
    let found = sqlx::query_scalar(AssertSqlSafe(sql)).bind(one.record_id);
    Ok(Choices {
        name: found.fetch_one(tx.conn()).await?,
        version: workflow.version,
        steps,
        proposed: (workflow.definition.step(&one.step)).map(|step| step.key.clone()),
    })
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowMove")]
pub struct Move {
    /// Where the record is: nothing happens if it left this step, or if someone else moved
    /// it.
    pub step: String,
    pub entered_at: DateTime<Utc>,
    /// The version that was shown, and the step chosen there.
    pub version: i32,
    pub to: String,
    #[serde(default)]
    pub reason: String,
}

pub async fn change_version(tx: &mut TenantTx, id: Uuid, asked: Move) -> Result<()> {
    tx.context().require(Permission::Admin)?;
    let reason = text::required("reason", asked.reason)?;
    let (_, _, one) = standing(tx, id, &asked.step, asked.entered_at).await?;
    // Nobody saves it until the end of the transaction.
    let workflow = store::current(tx, one.workflow_id).await?;
    if workflow.version != asked.version {
        let version = workflow.version;
        return Err(Error::conflict(Reason::NewerVersion { version }));
    }
    if !is_behind(&one, &workflow) {
        return Err(Error::conflict(Reason::LatestVersion));
    }
    let to = workflow.definition.step(&asked.to);
    let to = to.ok_or_else(|| Error::invalid(Reason::NoSuchStep).on("to"))?;
    let at = now(tx).await?;
    let mut passed = one.passed.clone();
    passed.push(Passed {
        step: one.step.clone(),
        entered_at: one.entered_at,
        left_at: at,
        version: None,
        answers: None,
    });
    for step in &mut passed {
        step.version.get_or_insert(one.version_id);
    }
    let passage = Passage {
        workflow: workflow.labels.clone(),
        from: Some(one.step()?.labels.clone()),
        to: to.labels.clone(),
        by: By::Move(Moved {
            reason,
            from_version: one.number,
            to_version: workflow.version,
            same_step: to.key == one.step,
        }),
        guard: None,
        at,
        made: None,
        sent_events: None,
        kept: None,
        chosen: None,
        computed: None,
        dropped: timing::leave(tx, one.id, one.record_id).await?,
    };
    let version = version_of(tx, &workflow).await?;
    sqlx::query(
        "UPDATE workflows.instances
         SET version_id = $2, step = $3, passed = $4, entered_at = $5, ended_at = $6, last = $7,
             made = $8, person_id = $9, arrived_at = CASE WHEN $10 THEN arrived_at ELSE $5 END,
             late_at = CASE WHEN $10 THEN late_at END
         WHERE id = $1",
    )
    .bind(one.id)
    .bind(version)
    .bind(&to.key)
    .bind(Json(passed))
    .bind(at)
    .bind(to.is_end().then_some(at))
    .bind(Json(passage))
    .bind(Json(one.made_at(to)))
    .bind(auth::someone(tx).await?)
    .bind(to.key == one.step)
    .execute(tx.conn())
    .await?;
    if to.key != one.step {
        results::forget(tx, one.id).await?;
    }
    // What the former version could not do is not to be tried again.
    Failure::of(&one).clear(tx).await?;
    let followed = timing::Followed {
        instance: one.id,
        object: &one.object,
        record: one.record_id,
    };
    timing::enter(tx, followed, to, at).await?;
    let about: &[(&str, Uuid)] = &[(&one.object, one.record_id)];
    events::record_about(tx, MOVED, one.id, about).await
}

/// The versions where a record was before, by their id.
pub type Former = HashMap<Uuid, (i32, Definition)>;

/// Those of the steps that it left.
pub async fn former(tx: &mut TenantTx, passed: &[Passed]) -> Result<Former> {
    let ids: Vec<Uuid> = passed.iter().filter_map(|step| step.version).collect();
    if ids.is_empty() {
        return Ok(Former::new());
    }
    type Row = (Uuid, i32, Json<Definition>);
    let sql = "SELECT id, number, definition FROM workflows.versions WHERE id = ANY ($1)";
    let found: Vec<Row> = sqlx::query_as(sql).bind(ids).fetch_all(tx.conn()).await?;
    let found = found.into_iter();
    Ok(found
        .map(|(id, number, Json(definition))| (id, (number, definition)))
        .collect())
}

/// The steps of the version that a record follows, then those that it left in another one
/// and that the first ones do not show: they are gone since, or had other fields.
pub fn trail(
    definition: &Definition,
    at: &str,
    passed: &[Passed],
    former: &Former,
) -> (Vec<StepView>, Vec<StepView>) {
    let mut steps: Vec<StepView> = (definition.steps.iter())
        .map(|step| StepView {
            key: step.key.clone(),
            labels: step.labels.clone(),
            fields: step.fields.clone(),
            left_at: None,
            version: None,
        })
        .collect();
    let mut others: Vec<StepView> = Vec::new();
    let mut known = Vec::new();
    // The last time that it left each one.
    for left in passed.iter().rev() {
        if known.contains(&(left.version, &left.step)) {
            continue;
        }
        known.push((left.version, &left.step));
        let then = left.version.and_then(|version| former.get(&version));
        let then = then.and_then(|(number, there)| Some((*number, there.step(&left.step)?)));
        let shown = steps.iter_mut().find(|step| step.key == left.step);
        if let Some(shown) = shown {
            if shown.left_at.is_none() {
                shown.left_at = Some(left.left_at);
                // Where the record is, they are those to fill in now.
                if let Some((number, step)) = then.filter(|_| at != left.step) {
                    shown.fields.clone_from(&step.fields);
                    shown.version = Some(number);
                }
            }
            let has = |field: &String| shown.fields.contains(field);
            if then.is_none_or(|(_, step)| step.fields.iter().all(has)) {
                continue;
            }
        }
        if let Some((number, step)) = then {
            others.push(StepView {
                key: step.key.clone(),
                labels: step.labels.clone(),
                fields: step.fields.clone(),
                left_at: Some(left.left_at),
                version: Some(number),
            });
        }
    }
    others.reverse();
    (steps, others)
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;
    use serde_json::json;

    use super::*;

    fn definition(steps: &[(&str, &[&str])]) -> Definition {
        let steps = steps.iter().map(|(key, fields)| {
            json!({ "key": key, "labels": { "fr": key }, "fields": fields, "transitions": [] })
        });
        let steps: Vec<_> = steps.collect();
        serde_json::from_value(json!({ "starts": [], "steps": steps })).unwrap()
    }

    fn left(step: &str, version: Option<u128>, minute: i64) -> Passed {
        let at = DateTime::<Utc>::UNIX_EPOCH + TimeDelta::minutes(minute);
        Passed {
            step: step.to_owned(),
            entered_at: at,
            left_at: at,
            version: version.map(Uuid::from_u128),
            answers: None,
        }
    }

    /// Key, fields, whether it was left, and the version of then.
    type Told<'a> = (&'a str, Vec<&'a str>, bool, Option<i32>);

    fn told(steps: &[StepView]) -> Vec<Told<'_>> {
        let steps = steps.iter().map(|step| {
            let fields = step.fields.iter().map(String::as_str).collect();
            let left = step.left_at.is_some();
            (step.key.as_str(), fields, left, step.version)
        });
        steps.collect()
    }

    #[test]
    fn a_record_that_never_moved_only_has_the_steps_of_its_version() {
        let now = definition(&[("a", &["x"]), ("b", &[]), ("c", &[])]);
        let passed = [left("a", None, 1)];
        let (steps, others) = trail(&now, "b", &passed, &Former::new());
        let expected = [
            ("a", vec!["x"], true, None),
            ("b", vec![], false, None),
            ("c", vec![], false, None),
        ];
        assert_eq!(told(&steps), expected);
        assert!(others.is_empty());
    }

    #[test]
    fn the_steps_of_a_former_version_keep_their_fields() {
        let first = definition(&[("a", &["x"]), ("gone", &["y"]), ("b", &["z"])]);
        let former = Former::from([(Uuid::from_u128(1), (1, first))]);
        let now = definition(&[("a", &["w"]), ("b", &["v"]), ("c", &[])]);
        let passed = [
            left("a", Some(1), 1),
            left("gone", Some(1), 2),
            left("b", Some(1), 3),
        ];
        // It is at the same step: what to fill in there is what this version asks.
        let (steps, others) = trail(&now, "b", &passed, &former);
        let expected = [
            ("a", vec!["x"], true, Some(1)),
            ("b", vec!["v"], true, None),
            ("c", vec![], false, None),
        ];
        assert_eq!(told(&steps), expected);
        let expected = [
            ("gone", vec!["y"], true, Some(1)),
            ("b", vec!["z"], true, Some(1)),
        ];
        assert_eq!(told(&others), expected);
    }

    #[test]
    fn a_step_left_again_since_is_told_once_if_it_shows_the_same() {
        let first = definition(&[("a", &["x"]), ("b", &["z"])]);
        let former = Former::from([(Uuid::from_u128(1), (1, first))]);
        let passed = [left("a", Some(1), 1), left("a", None, 2)];
        let now = definition(&[("a", &["x", "w"]), ("b", &[])]);
        let (steps, others) = trail(&now, "b", &passed, &former);
        assert_eq!(told(&steps)[0], ("a", vec!["x", "w"], true, None));
        assert!(others.is_empty());
        // What this version no longer asks there is still read.
        let now = definition(&[("a", &["w"]), ("b", &[])]);
        let (_, others) = trail(&now, "b", &passed, &former);
        assert_eq!(told(&others), [("a", vec!["x"], true, Some(1))]);
    }
}

//! The waits of the automations, as told to those who look at all that will happen by
//! itself.

use std::collections::HashMap;

use chrono::{DateTime, TimeDelta, Utc};
use crm_kernel::culture::Labels;
use crm_kernel::events::{Coming, ModuleTold, Told};
use crm_kernel::{Result, TenantTx};
use crm_presets::Fill;
use serde::Serialize;
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use super::engine::{self, Taken};
use super::model::{Automation as Definition, Outcome};
use crate::AUTOMATION;
use crate::store::SHOWN;

/// Why an automation goes on then, and what it does next.
#[derive(Serialize, TS)]
#[ts(export, rename = "AutomationComing")]
struct Details {
    /// Name of the service that waits.
    service: Labels,
    amount: i64,
    unit: Unit,
    /// What it counts from. None for the start of the automation.
    since: Option<Since>,
    /// Name of the service called then. None if the automation ends there.
    next: Option<Labels>,
}

/// How a box went, and the name of its service.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, rename = "AutomationComingSince")]
struct Since {
    #[ts(type = "\"started\" | \"succeeded\" | \"failed\"")]
    outcome: &'static str,
    service: Labels,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "AutomationComingUnit")]
enum Unit {
    Minute,
    Hour,
    Day,
}

/// How long a box waits: what its settings say, or else, for a length that came from the
/// record, what was worked out then. The box may have been asked for a little before.
fn length(definition: &Definition, waiting: &Waiting) -> TimeDelta {
    let constant = |fill: &Fill| match fill {
        Fill::Constant { value } => Some(value.clone()),
        _ => None,
    };
    let values = definition.find(&waiting.key).map(|one| &one.values);
    let values = values.into_iter().flatten();
    let set = values.filter_map(|(key, fill)| Some((key.clone(), constant(fill)?)));
    let set = crm_services::wait_of(&set.collect()).ok().flatten();
    set.and_then(|time| TimeDelta::from_std(time).ok())
        .unwrap_or(waiting.due_at - waiting.asked_at)
}

/// A time in the largest unit that tells it without a rest.
fn told_in(time: TimeDelta) -> (i64, Unit) {
    let minutes = time.num_minutes().max(0);
    match minutes {
        days if days > 0 && days % (24 * 60) == 0 => (days / (24 * 60), Unit::Day),
        hours if hours > 0 && hours % 60 == 0 => (hours / 60, Unit::Hour),
        _ => (minutes, Unit::Minute),
    }
}

#[derive(sqlx::FromRow)]
struct Waiting {
    passage_id: Uuid,
    run_id: Uuid,
    rank: i32,
    #[sqlx(rename = "box")]
    key: String,
    #[sqlx(json)]
    service: Labels,
    asked_at: DateTime<Utc>,
    due_at: DateTime<Utc>,
    #[sqlx(json)]
    labels: Labels,
    module: String,
    #[sqlx(json)]
    definition: Definition,
    #[sqlx(json)]
    taken: Taken,
    /// The automation, if it is still there.
    automation_id: Option<Uuid>,
}

/// A box done before, in the same run.
#[derive(Debug, sqlx::FromRow)]
struct Before {
    run_id: Uuid,
    rank: i32,
    #[sqlx(rename = "box")]
    key: String,
    #[sqlx(json)]
    service: Labels,
    ended_at: Option<DateTime<Utc>>,
    outcome: Option<String>,
}

/// What led to a box asked for at this time: a box that ended just then, or else the last
/// one that leads there without waiting for its answer.
fn since<'a>(
    definition: &Definition,
    before: impl Iterator<Item = &'a Before> + Clone,
    key: &str,
    asked_at: DateTime<Utc>,
) -> Option<Since> {
    let leads = |one: &Before, outcome: Outcome| {
        let way = definition.find(&one.key).and_then(|one| one.way(outcome));
        way.is_some_and(|way| way.leads_to(key))
    };
    let last = |outcome: Outcome| {
        let found = before.clone().filter(|one| {
            let just_then = match outcome {
                Outcome::Started => true,
                _ => {
                    one.ended_at == Some(asked_at) && one.outcome.as_deref() == Some(outcome.name())
                }
            };
            just_then && leads(one, outcome)
        });
        let found = found.max_by_key(|one| one.rank)?;
        Some(Since {
            outcome: outcome.name(),
            service: found.service.clone(),
        })
    };
    last(Outcome::Succeeded)
        .or_else(|| last(Outcome::Failed))
        .or_else(|| last(Outcome::Started))
}

pub async fn told(tx: &mut TenantTx, planned: &[Coming]) -> Result<Vec<Told>> {
    let ids: Vec<Uuid> = planned.iter().map(|one| one.rule_id).collect();
    // What no longer waits goes nowhere: nothing is said of it.
    let waiting: Vec<Waiting> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT p.id AS passage_id, p.run_id, p.rank, p.box, p.service, p.asked_at, p.due_at,
                r.labels, v.module, v.definition, COALESCE(t.taken, '{{}}') AS taken,
                (SELECT w.id FROM workflows.automations w
                 WHERE w.id = r.automation_id AND {SHOWN}) AS automation_id
         FROM workflows.pending q JOIN workflows.passages p ON p.id = q.passage_id
             JOIN workflows.runs r ON r.id = p.run_id
             JOIN workflows.automation_versions v ON v.id = r.version_id
             LEFT JOIN workflows.progress t ON t.run_id = r.id
         WHERE q.passage_id = ANY ($1) AND q.todo = 'wait' AND p.due_at IS NOT NULL"
    )))
    .bind(ids)
    .fetch_all(tx.conn())
    .await?;
    if waiting.is_empty() {
        return Ok(Vec::new());
    }
    let runs: Vec<Uuid> = waiting.iter().map(|one| one.run_id).collect();
    let before: Vec<Before> = sqlx::query_as(
        "SELECT run_id, rank, box, service, ended_at, outcome
         FROM workflows.passages WHERE run_id = ANY ($1)",
    )
    .bind(runs)
    .fetch_all(tx.conn())
    .await?;
    let rows: HashMap<Uuid, &Coming> = planned.iter().map(|one| (one.rule_id, one)).collect();
    let modules = crm_schemas::module_names(tx).await?;
    let mut told = Vec::new();
    for one in waiting {
        let Some(row) = rows.get(&one.passage_id) else {
            continue;
        };
        let mut taken = one.taken.clone();
        let next = engine::advance(&one.definition, &one.key, Outcome::Succeeded, &mut taken)?;
        let next = next.and_then(|next| one.definition.find(&next));
        let next = match next {
            Some(next) => {
                let service = crm_services::find(tx, &next.service).await;
                Some(service.map(|one| one.labels).unwrap_or_default())
            }
            None => None,
        };
        let same = |other: &&Before| other.run_id == one.run_id && other.rank < one.rank;
        let (amount, unit) = told_in(length(&one.definition, &one));
        let details = Details {
            amount,
            unit,
            since: since(
                &one.definition,
                before.iter().filter(same),
                &one.key,
                one.asked_at,
            ),
            next,
            service: one.service,
        };
        told.push(Told {
            id: row.id,
            labels: one.labels,
            module: ModuleTold {
                labels: modules.get(&one.module).cloned().unwrap_or_default(),
                key: one.module,
            },
            zone: None,
            setting: AUTOMATION,
            setting_id: one.automation_id,
            details: serde_json::to_value(details)?,
        });
    }
    Ok(told)
}

#[cfg(test)]
mod tests {
    use super::super::model::tests::{read, welcome};
    use super::*;

    #[test]
    fn a_time_is_told_in_its_largest_unit() {
        let told = |seconds| told_in(TimeDelta::seconds(seconds));
        assert_eq!(told(4 * 86_400), (4, Unit::Day));
        assert_eq!(told(4 * 86_400 + 12), (4, Unit::Day));
        assert_eq!(told(36 * 3600), (36, Unit::Hour));
        assert_eq!(told(90 * 60), (90, Unit::Minute));
        assert_eq!(told(5), (0, Unit::Minute));
    }

    #[test]
    fn a_wait_counts_from_the_box_that_led_to_it() {
        let definition = read(welcome());
        let at = |second: u32| {
            let at = format!("2027-01-04T08:00:{second:02}Z");
            at.parse::<DateTime<Utc>>().unwrap()
        };
        let name = |key: &str, rank: i32| {
            let text = format!("{key} {rank}");
            serde_json::from_value::<Labels>(serde_json::json!({ "fr": text })).unwrap()
        };
        let before = |rank, key: &str, ended: Option<u32>, outcome: Option<&str>| Before {
            run_id: Uuid::nil(),
            rank,
            key: key.to_owned(),
            service: name(key, rank),
            ended_at: ended.map(at),
            outcome: outcome.map(str::to_owned),
        };
        let done = [
            before(1, "ticket", Some(1), Some("succeeded")),
            before(2, "message", Some(2), Some("failed")),
            before(3, "message", Some(3), Some("failed")),
        ];
        let told = |key, second| {
            let found = since(&definition, done.iter(), key, at(second));
            found.map(|one| (one.outcome, one.service))
        };
        assert_eq!(told("message", 1), Some(("succeeded", name("ticket", 1))));
        assert_eq!(told("message", 2), Some(("failed", name("message", 2))));
        // What comes once the way back was taken enough.
        assert_eq!(told("mark", 3), Some(("failed", name("message", 3))));
        // The first one.
        assert_eq!(told("ticket", 0), None);
    }
}

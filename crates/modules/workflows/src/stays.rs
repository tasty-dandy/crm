//! How long the records stay at the steps of their workflows: since when they are at their
//! step, how long they spent at each one, and whether this is longer than what is normal.
//!
//! - Everything is worked out when it is read, see [`crm_kernel::measures`]: lists, guards,
//!   widgets and reports all have the same answer.
//! - What is normal is told by the workflow as it is today, whatever the version that the
//!   record follows: a limit that changes counts at once for those that are there.
//! - A record that is late is told once for each time that it comes to a step, and stays
//!   there. It is looked for from time to time: nothing is planned, so nothing is to be
//!   planned again when a limit changes, or when a record is archived or restored.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use crm_kernel::culture::{Labels, Language, Names};
use crm_kernel::measures::{self, Kind, Measure, PREFIX};
use crm_kernel::uses::{self, Setting};
use crm_kernel::{Result, TenantTx, events, quoted, timezone};
use serde::Serialize;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::delay::{Delay, Unit};
use crate::following::{By, Instance, Passage, lock, now};
use crate::model::{Definition, Step};
use crate::moving::Former;
use crate::objects::OVERDUE;
use crate::store::{self, Workflow};

/// How many records are told as late in one transaction.
const BATCH: i64 = 100;

const AT: Names = Names::new("Étape", "Step", "Etapa", "Schritt", "Fase");
const SINCE: Names = Names::new(
    "À cette étape depuis",
    "At this step for",
    "En esta etapa desde hace",
    "In diesem Schritt seit",
    "In questa fase da",
);
const LATE: Names = Names::new(
    "Trop longtemps à cette étape",
    "Too long at this step",
    "Demasiado tiempo en esta etapa",
    "Zu lange in diesem Schritt",
    "Troppo tempo in questa fase",
);

fn spent(language: Language, step: &str) -> String {
    match language {
        Language::Fr => format!("Temps passé à « {step} »"),
        Language::En => format!("Time spent at “{step}”"),
        Language::Es => format!("Tiempo en «{step}»"),
        Language::De => format!("Zeit in „{step}“"),
        Language::It => format!("Tempo in «{step}»"),
    }
}

/// The name of a measure, with that of its workflow if the records can follow others.
fn named(labels: impl Fn(Language) -> String, workflow: Option<&Workflow>) -> Labels {
    Labels::in_each(|language| {
        let name = labels(language);
        match workflow.and_then(|one| name_in(&one.labels, language)) {
            Some(workflow) => format!("{name} ({workflow})"),
            None => name,
        }
    })
}

fn name_in(labels: &Labels, language: Language) -> Option<&str> {
    let any = || labels.iter().next().map(|(_, name)| name);
    labels.get(language).or_else(any)
}

/// Those of every workflow, by type of record.
pub async fn measures(tx: &mut TenantTx) -> Result<HashMap<String, Vec<Measure>>> {
    let workflows = store::all(tx).await?;
    if workflows.is_empty() {
        return Ok(HashMap::new());
    }
    let zone = timezone::of_company(tx).await?;
    let records = tx.records().await?;
    let mut all: HashMap<String, Vec<Measure>> = HashMap::new();
    for workflow in &workflows {
        let mut records = records.iter();
        let Some(record) = records.find(|one| one.object.name == workflow.object) else {
            continue;
        };
        let others = workflows.iter().filter(|one| one.object == workflow.object);
        let among = (others.count() > 1).then_some(workflow);
        let of_it = all.entry(workflow.object.clone()).or_default();
        of_it.extend(measures_of(workflow, among, record.object.table, zone));
    }
    Ok(all)
}

fn measures_of(
    workflow: &Workflow,
    among: Option<&Workflow>,
    table: &str,
    zone: Tz,
) -> Vec<Measure> {
    let base = format!("{PREFIX}{}.{}.", workflow.module, workflow.key);
    let (object, id) = (quoted(&workflow.object), workflow.id);
    // The one that goes on, or else the last one.
    let of_last = |value: &str| {
        format!(
            "(SELECT {value} FROM workflows.instances inst
                  JOIN workflows.versions ver ON ver.id = inst.version_id
              WHERE inst.record_id = #id AND inst.object = {object} AND ver.workflow_id = '{id}'
              ORDER BY inst.ended_at DESC NULLS FIRST, inst.id DESC LIMIT 1)"
        )
    };
    let measure = |end: &str, names: &dyn Fn(Language) -> String, kind, sql: String| Measure {
        key: format!("{base}{end}"),
        labels: named(names, among),
        kind,
        sql: sql.into(),
        reads: (measures::TABLE, measures::RECORD),
    };
    let steps = &workflow.definition.steps;
    let choices = steps
        .iter()
        .map(|one| (one.key.clone(), one.labels.clone()));
    let since = format!(
        "CASE WHEN inst.ended_at IS NULL THEN {} END",
        days("inst.arrived_at")
    );
    let late = match is_late(&workflow.definition, zone) {
        Some(late) => format!(
            "(SELECT its.archived_at IS NULL FROM {table} its WHERE its.id = #id)
             AND coalesce({}, false)",
            of_last(&format!("inst.ended_at IS NULL AND {late}"))
        ),
        None => "false".to_owned(),
    };
    let mut all = vec![
        measure(
            measures::STEP,
            &|language| AT.get(language).to_owned(),
            Kind::Step(choices.collect()),
            of_last("inst.step"),
        ),
        measure(
            measures::SINCE,
            &|language| SINCE.get(language).to_owned(),
            Kind::Duration,
            of_last(&since),
        ),
        measure(
            measures::LATE,
            &|language| LATE.get(language).to_owned(),
            Kind::Flag,
            format!("coalesce({late}, false)"),
        ),
    ];
    // Nobody waits for anything once it is over.
    for step in steps.iter().filter(|step| !step.is_end()) {
        let name = |language| {
            spent(
                language,
                name_in(&step.labels, language).unwrap_or_default(),
            )
        };
        let end = format!("{}{}", measures::TIME, step.key);
        all.push(measure(
            &end,
            &name,
            Kind::Duration,
            of_last(&time_at(&step.key)),
        ));
    }
    all
}

/// A time until now, in days.
fn days(since: &str) -> String {
    format!("round(extract(epoch FROM now() - {since}) / 86400, 4)")
}

/// How many days `inst` spent at a step, all its stays together. NULL if it never was there.
fn time_at(step: &str) -> String {
    let step = quoted(step);
    format!(
        "(SELECT round(sum(extract(epoch FROM stay.until - stay.since)) / 86400, 4)
          FROM (SELECT (past ->> 'entered_at')::timestamptz, (past ->> 'left_at')::timestamptz
                FROM jsonb_array_elements(inst.passed) past WHERE past ->> 'step' = {step}
                UNION ALL
                SELECT inst.entered_at, now() WHERE inst.step = {step} AND inst.ended_at IS NULL
               ) stay (since, until))"
    )
}

/// Whether `inst` is at its step for longer than what is normal there. None if nothing says
/// what is normal.
fn is_late(definition: &Definition, zone: Tz) -> Option<String> {
    let limits = definition.steps.iter().filter_map(|step| {
        let normal = step.normal.filter(|_| !step.is_end())?;
        let over = ends(normal, zone)?;
        Some(format!("WHEN {} THEN {over} < now()", quoted(&step.key)))
    });
    let limits: Vec<_> = limits.collect();
    (!limits.is_empty()).then(|| format!("(CASE inst.step {} ELSE false END)", limits.join(" ")))
}

/// When a stay stops being normal: as [`Delay::from`], for the database.
fn ends(normal: Delay, zone: Tz) -> Option<String> {
    let amount = normal.amount?;
    Some(match normal.unit {
        Unit::Minute => format!("inst.arrived_at + interval '{amount} minutes'"),
        Unit::Hour => format!("inst.arrived_at + interval '{amount} hours'"),
        Unit::Day => {
            let zone = quoted(zone.name());
            format!(
                "((inst.arrived_at AT TIME ZONE {zone}) + interval '{amount} days')
                     AT TIME ZONE {zone}"
            )
        }
    })
}

/// Tells a few of the records that just became late at their step. Returns whether there
/// was any.
pub async fn tell_late(tx: &mut TenantTx) -> Result<bool> {
    let sql = "SELECT EXISTS (SELECT FROM workflows.workflows
                              WHERE jsonb_path_exists(definition, '$.steps[*].normal'))";
    let any: bool = sqlx::query_scalar(sql).fetch_one(tx.conn()).await?;
    if !any {
        return Ok(false);
    }
    let zone = timezone::of_company(tx).await?;
    let records = tx.records().await?;
    for workflow in store::all(tx).await? {
        let mut records = records.iter();
        let record = records.find(|one| one.object.name == workflow.object);
        let late = is_late(&workflow.definition, zone);
        let (Some(record), Some(late)) = (record, late) else {
            continue;
        };
        let limited = workflow.definition.steps.iter();
        let limited = limited.filter(|step| step.normal.is_some());
        let limited: Vec<&str> = limited.map(|step| step.key.as_str()).collect();
        let found: Vec<(Uuid, Uuid)> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT inst.id, inst.record_id
             FROM workflows.instances inst JOIN workflows.versions ver ON ver.id = inst.version_id
                 JOIN {table} r ON r.id = inst.record_id AND r.archived_at IS NULL
             WHERE inst.object = $1 AND ver.workflow_id = $2 AND inst.step = ANY ($3)
                 AND inst.ended_at IS NULL AND inst.late_at IS NULL AND {late}
             ORDER BY inst.record_id, inst.id LIMIT {BATCH}",
            table = record.object.table,
        )))
        .bind(&workflow.object)
        .bind(workflow.id)
        .bind(&limited)
        .fetch_all(tx.conn())
        .await?;
        for (id, record) in &found {
            // Something may have it leave at the same time: whichever comes first.
            lock(tx, *record).await?;
            tell(tx, &workflow, (*id, *record), &late).await?;
        }
        if !found.is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}

async fn tell(
    tx: &mut TenantTx,
    workflow: &Workflow,
    (id, record): (Uuid, Uuid),
    late: &str,
) -> Result<()> {
    let sql = format!(
        "SELECT inst.step FROM workflows.instances inst
         WHERE inst.id = $1 AND inst.ended_at IS NULL AND inst.late_at IS NULL AND {late}
         FOR UPDATE"
    );
    let step: Option<String> = sqlx::query_scalar(AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(tx.conn())
        .await?;
    let step = step.and_then(|key| workflow.definition.step(&key));
    let Some((step, after)) = step.and_then(|step| Some((step, step.normal?))) else {
        return Ok(());
    };
    let at = now(tx).await?;
    let told = Passage {
        workflow: workflow.labels.clone(),
        from: None,
        to: step.labels.clone(),
        by: By::Late { after },
        guard: None,
        at,
        made: None,
        sent_events: None,
        kept: None,
        chosen: None,
        computed: None,
        dropped: 0,
    };
    sqlx::query("UPDATE workflows.instances SET late_at = $2, last = $3 WHERE id = $1")
        .bind(id)
        .bind(at)
        .bind(Json(told))
        .execute(tx.conn())
        .await?;
    events::record_about(tx, OVERDUE, id, &[(&workflow.object, record)]).await
}

/// Refuses to take a workflow away as long as a condition or a widget looks at where its
/// records are.
pub async fn check_gone(tx: &mut TenantTx, workflow: &Workflow) -> Result<()> {
    let setting = Setting {
        kind: measures::OF_WORKFLOW,
        within: &workflow.module,
        key: &workflow.key,
    };
    uses::check_none(tx, setting).await
}

/// The same for the steps that it loses.
pub async fn check_steps(tx: &mut TenantTx, workflow: &Workflow, after: &Definition) -> Result<()> {
    let within = format!("{}.{}", workflow.module, workflow.key);
    let steps = workflow.definition.steps.iter();
    for step in steps.filter(|step| after.step(&step.key).is_none()) {
        let setting = Setting {
            kind: measures::OF_STEP,
            within: &within,
            key: &step.key,
        };
        uses::check_none(tx, setting).await?;
    }
    Ok(())
}

/// One time that a record was at a step.
#[derive(Debug, PartialEq, Serialize, TS)]
#[ts(export, rename = "FollowedStay")]
pub struct Stay {
    step: String,
    labels: Labels,
    since: DateTime<Utc>,
    /// None if it is still there.
    until: Option<DateTime<Utc>>,
}

/// All of them, in order, but for the step where the workflow ended.
pub fn stays(one: &Instance, former: &Former) -> Vec<Stay> {
    let labels = |key: &str, version: Option<&Uuid>| {
        let then = version.and_then(|version| former.get(version));
        let step: Option<&Step> = match then {
            Some((_, definition)) => definition.step(key),
            None => one.definition.step(key),
        };
        step.map(|step| step.labels.clone()).unwrap_or_default()
    };
    let passed = one.passed.iter();
    let passed = passed.map(|left| {
        (
            &left.step,
            left.entered_at,
            Some(left.left_at),
            left.version,
        )
    });
    let here = (&one.step, one.entered_at, None, None);
    let all = passed.chain(one.ended_at.is_none().then_some(here));
    let mut stays: Vec<Stay> = Vec::new();
    let mut before: Option<Option<Uuid>> = None;
    for (step, since, until, version) in all {
        // It only followed another version there.
        let goes_on = before.is_some_and(|before| before != version);
        before = Some(version);
        match stays
            .last_mut()
            .filter(|last| goes_on && last.step == *step)
        {
            Some(last) => last.until = until,
            None => stays.push(Stay {
                step: step.clone(),
                labels: labels(step, version.as_ref()),
                since,
                until,
            }),
        }
    }
    stays
}

/// What is normal at the step where a record is, and whether it is there for longer.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "FollowedLimit")]
pub struct Limit {
    normal: Delay,
    until: DateTime<Utc>,
    pub is_late: bool,
}

/// `today`: its workflow as it is now.
pub async fn limit(
    tx: &mut TenantTx,
    one: &Instance,
    today: Option<&Workflow>,
) -> Result<Option<Limit>> {
    let step = today.and_then(|workflow| workflow.definition.step(&one.step));
    let step = step.filter(|step| one.ended_at.is_none() && !step.is_end());
    let Some(normal) = step.and_then(|step| step.normal) else {
        return Ok(None);
    };
    let zone = timezone::of_company(tx).await?;
    let until = normal.from(one.arrived_at, zone)?;
    Ok(Some(Limit {
        normal,
        until,
        is_late: until < now(tx).await?,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delay(amount: i64, unit: Unit) -> Delay {
        Delay {
            amount: Some(amount),
            unit,
        }
    }

    #[test]
    fn a_limit_in_days_follows_the_clocks_of_the_company() {
        let over = |amount, unit| ends(delay(amount, unit), Tz::Europe__Paris).unwrap();
        assert_eq!(over(3, Unit::Hour), "inst.arrived_at + interval '3 hours'");
        assert!(over(5, Unit::Day).contains("'Europe/Paris') + interval '5 days'"));
    }

    #[test]
    fn a_measure_tells_its_workflow_only_among_others() {
        let workflow = Workflow {
            id: Uuid::nil(),
            module: "support".to_owned(),
            key: "main".to_owned(),
            labels: Labels::in_every_language("Support"),
            object: "account".to_owned(),
            version: 1,
            definition: Definition::default(),
            places: Default::default(),
        };
        let name = |among| {
            let all = measures_of(&workflow, among, "accounts.accounts", Tz::UTC);
            assert_eq!(all[1].key, "workflow.support.main.since");
            all[0].labels.get(Language::Fr).map(str::to_owned)
        };
        assert_eq!(name(None).as_deref(), Some("Étape"));
        assert_eq!(name(Some(&workflow)).as_deref(), Some("Étape (Support)"));
    }
}

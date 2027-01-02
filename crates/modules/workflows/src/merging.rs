//! Two records are merged: what the other one follows goes on with the one that stays, at the
//! same step. What is over stays where it happened.

use crm_kernel::culture::{Labels, Language, Names};
use crm_kernel::merging::{Holding, Merge, Moved, Question, Side};
use crm_kernel::{Result, TenantTx, events};
use sqlx::types::Json;
use uuid::Uuid;

use crate::following::{self, By, Failure, Instance, Passage, now};
use crate::objects::STOPPED;
use crate::{CALLS, FAILURES, INSTANCES, RECORDS, REFUSALS, RUNS, TO, automations, timing};

const IN_PROGRESS: Names = Names::new(
    "Workflows en cours",
    "Workflows in progress",
    "Workflows en curso",
    "Laufende Workflows",
    "Workflow in corso",
);

const AUTOMATIONS_IN_PROGRESS: Names = Names::new(
    "Automatismes en cours",
    "Automations in progress",
    "Automatismos en curso",
    "Laufende Automatisierungen",
    "Automatismi in corso",
);

pub const HOLDINGS: &[Holding] = &[
    Holding::follows(INSTANCES, TO.1),
    Holding::follows(FAILURES, TO.1),
    Holding::follows(RECORDS, TO.1),
    Holding::follows(CALLS, TO.1),
    Holding::follows("workflows.waiting_calls", TO.1),
    Holding::follows(RUNS, TO.1),
    Holding::stays(REFUSALS, TO.1, "it tells what an event had nothing start"),
];

/// Those that both follow, and that a record can only follow once: that of the record that
/// stays, then the other one.
async fn rivals(tx: &mut TenantTx, merge: &Merge<'_>) -> Result<Vec<(Instance, Instance)>> {
    let object = merge.object();
    let others = following::open(tx, object, merge.other).await?;
    if others.is_empty() {
        return Ok(Vec::new());
    }
    let mut kept = following::open(tx, object, merge.kept).await?;
    let mut rivals = Vec::new();
    for other in others {
        // The settings of today say it: those that it started with may be old.
        let same = kept.iter().position(|one| {
            one.workflow_id == other.workflow_id
                && !(one.definition.multiple && other.definition.multiple)
        });
        if let Some(at) = same {
            rivals.push((kept.remove(at), other));
        }
    }
    Ok(rivals)
}

fn question(one: &Instance) -> String {
    format!("workflows.{}", one.workflow_id)
}

fn step_of(language: Language, step: &str) -> String {
    match language {
        Language::Fr => format!("Étape « {step} »"),
        Language::En => format!("Step “{step}”"),
        Language::Es => format!("Etapa «{step}»"),
        Language::De => format!("Schritt „{step}“"),
        Language::It => format!("Fase «{step}»"),
    }
}

fn place(one: &Instance) -> Result<Labels> {
    let step = &one.step()?.labels;
    let any = step.iter().next().map_or("", |(_, name)| name);
    Ok(Labels::in_each(|language| {
        step_of(language, step.get(language).unwrap_or(any))
    }))
}

pub async fn questions(tx: &mut TenantTx, merge: &Merge<'_>) -> Result<Vec<Question>> {
    let rivals = rivals(tx, merge).await?;
    let all = rivals.iter().map(|(kept, other)| {
        Ok(Question {
            key: question(other),
            labels: other.labels.clone(),
            kept: place(kept)?,
            other: place(other)?,
        })
    });
    all.collect()
}

pub async fn merge(tx: &mut TenantTx, merge: &Merge<'_>) -> Result<Vec<Moved>> {
    let mut stopped = 0;
    for (kept, other) in rivals(tx, merge).await? {
        let gone = match merge.answer(&question(&other))? {
            Side::Kept => other,
            Side::Other => kept,
        };
        stop(tx, &gone).await?;
        stopped += 1;
    }
    let moved: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE workflows.instances SET record_id = $1
         WHERE object = $3 AND record_id = $2 AND ended_at IS NULL RETURNING id",
    )
    .bind(merge.kept)
    .bind(merge.other)
    .bind(merge.object())
    .fetch_all(tx.conn())
    .await?;
    for sql in [
        "UPDATE workflows.failures SET record_id = $1 WHERE instance_id = ANY ($2)",
        "UPDATE workflows.calls SET record_id = $1 WHERE instance_id = ANY ($2)",
        "UPDATE workflows.waiting_calls w SET record_id = $1 FROM workflows.calls c
         WHERE c.id = w.call_id AND c.instance_id = ANY ($2)",
    ] {
        sqlx::query(sql)
            .bind(merge.kept)
            .bind(&moved)
            .execute(tx.conn())
            .await?;
    }
    let timers: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM workflows.timers WHERE instance_id = ANY ($1)")
            .bind(&moved)
            .fetch_all(tx.conn())
            .await?;
    events::plan_for(tx, &timers, merge.other, merge.kept).await?;
    belong(tx, merge).await?;
    let runs = automations::merge(tx, merge).await?;
    Ok(vec![
        Moved {
            stopped,
            ..Moved::new(IN_PROGRESS, count(moved.len()))
        },
        Moved::new(AUTOMATIONS_IN_PROGRESS, count(runs)),
    ])
}

fn count(of: usize) -> i64 {
    i64::try_from(of).unwrap_or(i64::MAX)
}

/// The other record can be one of those that a workflow made, or that someone added there: as
/// long as it goes on, it is about the one that stays.
async fn belong(tx: &mut TenantTx, merge: &Merge<'_>) -> Result<()> {
    for sql in [
        // Both can be there.
        "DELETE FROM workflows.records r USING workflows.instances i
         WHERE i.id = r.instance_id AND i.ended_at IS NULL AND r.record_id = $2
             AND EXISTS (SELECT FROM workflows.records o
                         WHERE o.instance_id = r.instance_id AND o.record_id = $1)",
        "UPDATE workflows.records r SET record_id = $1 FROM workflows.instances i
         WHERE i.id = r.instance_id AND i.ended_at IS NULL AND r.record_id = $2",
        // An id is only there as an id.
        "UPDATE workflows.instances
         SET made = replace(made::text, $2::text, $1::text)::jsonb
         WHERE ended_at IS NULL AND strpos(made::text, $2::text) > 0",
    ] {
        sqlx::query(sql)
            .bind(merge.kept)
            .bind(merge.other)
            .execute(tx.conn())
            .await?;
    }
    Ok(())
}

/// It ends where it is: nothing of what its step does when it is left is done. It stays on its
/// record, where people can still read it.
async fn stop(tx: &mut TenantTx, one: &Instance) -> Result<()> {
    let at = now(tx).await?;
    let step = one.step()?.labels.clone();
    let passage = Passage {
        workflow: one.labels.clone(),
        from: Some(step.clone()),
        to: step,
        by: By::Merge,
        guard: None,
        at,
        made: None,
        kept: None,
        sent_events: None,
        dropped: timing::leave(tx, one.id, one.record_id).await?,
        chosen: None,
        computed: None,
    };
    sqlx::query("UPDATE workflows.instances SET ended_at = $2, last = $3 WHERE id = $1")
        .bind(one.id)
        .bind(at)
        .bind(Json(passage))
        .execute(tx.conn())
        .await?;
    Failure::of(one).clear(tx).await?;
    events::record_about(tx, STOPPED, one.id, &[(&one.object, one.record_id)]).await
}

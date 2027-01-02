//! What an automation does on a record, from its start to its end.
//!
//! - Starting one only notes its first box: whatever comes next is done a moment later, by
//!   nobody in particular. What had it start never waits for it, nor fails with it.
//! - Each box is done in a transaction of its own, with where it leads: a program that
//!   stops loses nothing, and does nothing twice. A box that fails leaves nothing behind
//!   it, but keeps what the others did.
//! - What waits for a service or for a date is only a row, in `workflows.pending`: nothing
//!   stays open. See [`super::calls`] and [`crm_kernel::events::pause`].
//! - Nothing goes on while a version of the settings is being applied.
//! - An automation can start others, and itself again: one that comes back too many times
//!   in the same chain is stopped, and says why. A wait ends the chain.

use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use crm_guards::Catalogue;
use crm_kernel::culture::Labels;
use crm_kernel::events::{self, Due, EventType};
use crm_kernel::merging::Merge;
use crm_kernel::people::Person;
use crm_kernel::{Error, Result, TenantTx};
use crm_services::Inputs;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use super::engine::{self, Taken};
use super::model::{Automation as Definition, Outcome};
use super::store::{self, Automation};
use crate::acting::{AllMade, Before, Doing, Done, Going, Made, Named, refused};
use crate::drawing::Places;
use crate::following::{ADVANCING, By, Cause, is_archived, now, point, rounds, seen};
use crate::model::Moment;
use crate::objects::{RUN_ENDED, RUN_FAILED, RUN_FOUND, RUN_MADE, RUN_STARTED, RUN_STOPPED};
use crate::origin;
use crate::results::{Computed, Results};
use crate::sending::{EventSent, Sender};
use crate::store::{Held, Workflow};
use crate::turns::Chosen;
use crate::{AUTOMATION, Reason};

/// What the agenda calls a wait.
const WAITING: &str = "automation_run.waiting";
/// Seconds before trying again what only the settings kept from being done.
const LOCKED: i32 = 10;

/// An automation that a service started.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, rename = "LaunchedAutomation")]
pub struct Launched {
    /// Of what it does then.
    pub id: Uuid,
    pub labels: Labels,
}

/// What has one start.
struct From<'a> {
    by: &'a By,
    about: &'a [Named],
    event: Option<Uuid>,
    at: DateTime<Utc>,
    person: Option<Uuid>,
}

/// An event has an automation start on a record. If it comes back without end, it is
/// stopped at once, and the record says why.
pub async fn begin(
    tx: &mut TenantTx,
    automation: &Automation,
    record: Uuid,
    cause: &Cause,
) -> Result<()> {
    let from = From {
        by: &cause.by,
        about: &cause.about,
        event: cause.event,
        at: cause.at,
        person: cause.person,
    };
    let looped = rounds(tx, automation.id, |_| true).await?;
    let looped = looped.map(|with| Reason::AutomationLoop {
        automation: automation.labels.clone(),
        with,
    });
    start(tx, automation, record, &from, looped).await.map(drop)
}

/// A service has one start on a record, that has to be of its type. Whoever asks goes on.
pub async fn launch(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    name: &str,
    record: Uuid,
    (by, person): (By, Option<Uuid>),
) -> Result<Launched> {
    let found = store::named(tx, name).await?;
    let automation = found.ok_or_else(|| Error::invalid(Reason::UnknownAutomation))?;
    let kind = catalogue
        .record(&automation.object)
        .map_err(Error::conflict)?;
    let on = |error: Error| error.on("inputs.record");
    match is_archived(tx, catalogue, kind, record).await? {
        Some(false) => {}
        Some(true) => return Err(on(Error::conflict(Reason::RunArchived))),
        None => return Err(on(Error::invalid(crm_schemas::Reason::UnknownRecord))),
    }
    if let Some(with) = rounds(tx, automation.id, |_| true).await? {
        let automation = automation.labels;
        return Err(Error::conflict(Reason::AutomationLoop { automation, with }));
    }
    let from = From {
        by: &by,
        about: &[],
        event: None,
        at: now(tx).await?,
        person,
    };
    let id = start(tx, &automation, record, &from, None).await?;
    let id = id.ok_or_else(|| Error::Internal("no event comes twice here".to_owned()))?;
    Ok(Launched {
        id,
        labels: automation.labels,
    })
}

/// None if this event had it start on this record already.
async fn start(
    tx: &mut TenantTx,
    automation: &Automation,
    record: Uuid,
    from: &From<'_>,
    stopped: Option<Reason>,
) -> Result<Option<Uuid>> {
    let reason = stopped.as_ref().map(serde_json::to_value).transpose()?;
    let version = version_of(tx, automation).await?;
    let id: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO workflows.runs
             (id, automation_id, version_id, object, record_id, labels, by, about, event_id,
              started_at, ended_at, outcome, reason, person_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10,
                 CASE WHEN $11::jsonb IS NOT NULL THEN $10 END,
                 CASE WHEN $11::jsonb IS NOT NULL THEN 'stopped' END, $11, $12)
         ON CONFLICT (automation_id, record_id, event_id) DO NOTHING
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(automation.id)
    .bind(version)
    .bind(&automation.object)
    .bind(record)
    .bind(Json(&automation.labels))
    .bind(Json(from.by))
    .bind(Json(from.about))
    .bind(from.event)
    .bind(from.at)
    .bind(reason)
    .bind(from.person)
    .fetch_optional(tx.conn())
    .await?;
    let Some(id) = id else {
        return Ok(None);
    };
    let about: &[(&str, Uuid)] = &[(&automation.object, record)];
    if stopped.is_some() {
        events::record_about(tx, RUN_STOPPED, id, about).await?;
        return Ok(Some(id));
    }
    events::record_about(tx, RUN_STARTED, id, about).await?;
    // All that it does comes from this event.
    let asking = events::react(tx, ADVANCING, id).await?;
    let cause = events::cause(tx).await;
    let cause = asking.again(tx, cause).await?;
    let run = Run::find(tx, id).await?;
    match engine::start(&automation.definition)? {
        Some(first) => queue(tx, &run, &first, cause).await?,
        None => end_if_over(tx, &run).await?,
    }
    Ok(Some(id))
}

/// The automation as it is now, kept for as long as something may read it.
async fn version_of(tx: &mut TenantTx, automation: &Automation) -> Result<Uuid> {
    let known: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM workflows.automation_versions
         WHERE automation_id = $1 AND number = $2 AND labels = $3 AND definition = $4
             AND (module, key, object) = ($5, $6, $7)
         LIMIT 1",
    )
    .bind(automation.id)
    .bind(automation.version)
    .bind(Json(&automation.labels))
    .bind(Json(&automation.definition))
    .bind(&automation.module)
    .bind(&automation.key)
    .bind(&automation.object)
    .fetch_optional(tx.conn())
    .await?;
    if let Some(known) = known {
        return Ok(known);
    }
    let kept = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO workflows.automation_versions
             (id, automation_id, number, labels, definition, module, key, object)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(kept)
    .bind(automation.id)
    .bind(automation.version)
    .bind(Json(&automation.labels))
    .bind(Json(&automation.definition))
    .bind(&automation.module)
    .bind(&automation.key)
    .bind(&automation.object)
    .execute(tx.conn())
    .await?;
    Ok(kept)
}

/// How many times each version of an automation runs now, the latest first, on the records
/// that the person sees. Nothing for whoever does not see these records.
pub async fn in_progress(
    tx: &mut TenantTx,
    automation: &Automation,
) -> Result<Option<Vec<(i32, i64)>>> {
    let catalogue = Catalogue::load(tx).await?;
    let Ok(record) = catalogue.record(&automation.object) else {
        return Ok(None);
    };
    if !tx.allows(record.table.read) {
        return Ok(None);
    }
    let table = record.object.table;
    let seen = catalogue.seen(table, "t").unwrap_or("true".to_owned());
    let all = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT v.number, count(*)
         FROM workflows.runs r JOIN workflows.automation_versions v ON v.id = r.version_id
             JOIN {table} t ON t.id = r.record_id
         WHERE r.ended_at IS NULL AND v.automation_id = $1 AND {seen}
         GROUP BY v.number ORDER BY v.number DESC"
    )));
    Ok(Some(all.bind(automation.id).fetch_all(tx.conn()).await?))
}

/// The versions that something still runs on, as settings that rely on others.
pub async fn held(tx: &mut TenantTx) -> Result<Vec<Held>> {
    type Row = (
        Uuid,
        i32,
        String,
        String,
        Json<Labels>,
        String,
        Json<Definition>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT v.automation_id, v.number, v.module, v.key, v.labels, v.object, v.definition
         FROM workflows.automation_versions v
         WHERE EXISTS (SELECT FROM workflows.runs r
                       WHERE r.version_id = v.id AND r.ended_at IS NULL)
         ORDER BY v.automation_id, v.number DESC",
    )
    .fetch_all(tx.conn())
    .await?;
    let rows = rows.into_iter();
    let held = rows.map(
        |(id, version, module, key, Json(labels), object, Json(definition))| {
            let workflow = Workflow {
                id,
                module,
                key,
                labels,
                object,
                version,
                definition: definition.as_steps(),
                places: Places::new(),
            };
            Held::new(AUTOMATION, workflow)
        },
    );
    Ok(held.collect())
}

/// What an automation is doing, or did, on a record.
#[derive(Debug, sqlx::FromRow)]
struct Run {
    id: Uuid,
    object: String,
    record_id: Uuid,
    #[sqlx(json)]
    labels: Labels,
    #[sqlx(json)]
    about: Vec<Named>,
    event_id: Option<Uuid>,
    /// Who had it start: its boxes are done for them.
    person_id: Option<Uuid>,
    #[sqlx(json)]
    made: AllMade,
    #[sqlx(json)]
    taken: Taken,
    #[sqlx(json)]
    results: Results,
    module: String,
    #[sqlx(json)]
    definition: Definition,
}

impl Run {
    async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Self> {
        Ok(sqlx::query_as(
            "SELECT r.id, r.object, r.record_id, r.labels, r.about, r.event_id, r.person_id,
                    r.made,
                    COALESCE(p.taken, '{}') AS taken,
                    COALESCE(p.results, '{}') AS results, v.module, v.definition
             FROM workflows.runs r JOIN workflows.automation_versions v ON v.id = r.version_id
                 LEFT JOIN workflows.progress p ON p.run_id = r.id
             WHERE r.id = $1",
        )
        .bind(id)
        .fetch_one(tx.conn())
        .await?)
    }
}

/// Notes the next box of a run, to be done in a moment. One that did not succeed gives the
/// service that it calls the same id again.
async fn queue(tx: &mut TenantTx, run: &Run, key: &str, cause: Option<Uuid>) -> Result<()> {
    let one = run.definition.find(key);
    let one = one.ok_or_else(|| Error::Internal(format!("{} has no box {key}", run.id)))?;
    // Its settings keep the service there. If they did not, the box says it.
    let service = crm_services::find(tx, &one.service).await;
    let service = service.map(|one| one.labels).unwrap_or_default();
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO workflows.passages
             (id, run_id, rank, box, turn, service, asked_at, call_key)
         SELECT $1, $2, COALESCE(max(rank), 0) + 1, $3,
                count(*) FILTER (WHERE box = $3) + 1, $4, now(),
                COALESCE((SELECT CASE WHEN outcome = 'failed' THEN call_key END
                          FROM workflows.passages WHERE run_id = $2 AND box = $3
                          ORDER BY rank DESC LIMIT 1), $1)
         FROM workflows.passages WHERE run_id = $2",
    )
    .bind(id)
    .bind(run.id)
    .bind(key)
    .bind(Json(service))
    .execute(tx.conn())
    .await?;
    let sql = "INSERT INTO workflows.pending (passage_id, run_id, cause_id) VALUES ($1, $2, $3)";
    sqlx::query(sql)
        .bind(id)
        .bind(run.id)
        .bind(cause)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// How a box went.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Answer {
    pub succeeded: bool,
    /// As an error tells it.
    #[serde(default)]
    pub reason: Option<Value>,
    /// Nothing really left.
    #[serde(default)]
    pub example: bool,
    #[serde(skip)]
    pub(super) field: Option<Labels>,
    #[serde(skip)]
    pub(super) made: Option<Made>,
    #[serde(skip)]
    pub(super) sent: Option<EventSent>,
    #[serde(skip)]
    pub(super) launched: Option<Launched>,
    /// The field that stays as it was: it goes to the person, and nobody was there.
    #[serde(skip)]
    pub(super) kept: Option<Labels>,
    /// Who was chosen in a team, or why nobody was.
    #[serde(skip)]
    pub(super) chosen: Vec<Chosen>,
    /// The service written in Rust that was called, and what it gave.
    #[serde(skip)]
    pub(super) computed: Option<(Computed, Inputs)>,
}

impl Answer {
    fn success() -> Self {
        Self {
            succeeded: true,
            ..Self::default()
        }
    }
}

/// A box that is not over.
#[derive(Debug, sqlx::FromRow)]
struct Pending {
    passage_id: Uuid,
    #[sqlx(rename = "box")]
    key: String,
    #[sqlx(json)]
    service: Labels,
    cause_id: Option<Uuid>,
    attempts: i32,
    #[sqlx(json(nullable))]
    answer: Option<Answer>,
}

/// Does the next box that is ready, or has a run go on once a service answered. Says
/// whether there was one.
pub async fn go_on(tx: &mut TenantTx) -> Result<bool> {
    // Only one box of a run at a time: they share what was made, and what was taken.
    let next: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT r.id, w.passage_id
         FROM workflows.pending w JOIN workflows.runs r ON r.id = w.run_id
         WHERE w.todo IN ('begin', 'answer') AND w.next_attempt_at <= now()
         ORDER BY w.rank LIMIT 1 FOR UPDATE OF r SKIP LOCKED",
    )
    .fetch_optional(tx.conn())
    .await?;
    let Some((run, passage)) = next else {
        return Ok(false);
    };
    if events::is_paused(tx).await? {
        return Ok(false);
    }
    let pending: Option<Pending> = sqlx::query_as(
        "SELECT w.passage_id, p.box, p.service, w.cause_id, w.attempts, w.answer
         FROM workflows.pending w JOIN workflows.passages p ON p.id = w.passage_id
         WHERE w.passage_id = $1 AND w.todo IN ('begin', 'answer') AND w.next_attempt_at <= now()
         FOR UPDATE OF w",
    )
    .bind(passage)
    .fetch_optional(tx.conn())
    .await?;
    // Another program did it just before.
    let Some(pending) = pending else {
        return Ok(true);
    };
    let run = Run::find(tx, run).await?;
    events::resume(tx, ADVANCING, pending.cause_id).await?;
    point(tx, "SAVEPOINT passing").await?;
    match advance(tx, run, &pending).await {
        Ok(()) => point(tx, "RELEASE SAVEPOINT passing").await?,
        Err(error) => {
            point(tx, "ROLLBACK TO SAVEPOINT passing").await?;
            point(tx, "RELEASE SAVEPOINT passing").await?;
            postpone(tx, &pending, &error).await?;
        }
    }
    Ok(true)
}

async fn advance(tx: &mut TenantTx, mut run: Run, pending: &Pending) -> Result<()> {
    let catalogue = Catalogue::load(tx).await?;
    let kind = catalogue.record(&run.object).map_err(Error::conflict)?;
    if is_archived(tx, &catalogue, kind, run.record_id).await? != Some(false) {
        let reason = serde_json::to_value(Reason::RunArchived)?;
        return cut(tx, &run, Some(reason)).await;
    }
    if let Some(answer) = &pending.answer {
        return finish(tx, &mut run, pending, answer).await;
    }
    let answer = perform(tx, &catalogue, &run, pending).await?;
    // It was called: what does not wait for the answer leaves now.
    lead(tx, &mut run, pending, Outcome::Started).await?;
    match answer {
        Some(answer) => finish(tx, &mut run, pending, &answer).await,
        None => keep(tx, &run).await,
    }
}

/// Calls the service of a box. None if it is not over: something else will have the run go
/// on.
async fn perform(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    run: &Run,
    pending: &Pending,
) -> Result<Option<Answer>> {
    let steps = run.definition.as_steps();
    let step = steps.step(&pending.key);
    let action = step.and_then(|step| Some((step, step.actions.first()?)));
    let (step, action) = action.ok_or_else(|| Error::Internal("no such box".to_owned()))?;
    let sent = origin::of(tx, run.event_id).await?;
    let going = Going {
        catalogue,
        instance: run.id,
        module: &run.module,
        sender: Sender {
            workflow: run.labels.clone(),
            to: None,
        },
        object: &run.object,
        record: run.record_id,
        definition: &steps,
        from: None,
        to: step,
        at: now(tx).await?,
        about: &run.about,
        sent: sent.as_ref(),
        arrived: None,
        person: run.person_id,
        settling: None,
    };
    let mut doing = Doing {
        step,
        moment: Moment::Enter,
        rank: 0,
        action,
        service: None,
        fields: Vec::new(),
        chosen: Vec::new(),
    };
    let before = Before {
        made: &run.made,
        results: &run.results,
    };
    point(tx, "SAVEPOINT performing").await?;
    let done = going.one(tx, &mut doing, before).await;
    if done.is_err() {
        point(tx, "ROLLBACK TO SAVEPOINT performing").await?;
    }
    point(tx, "RELEASE SAVEPOINT performing").await?;
    let mut answer = Answer::success();
    if done.is_ok() {
        answer.chosen = std::mem::take(&mut doing.chosen);
    }
    match done {
        Ok(Done::Here) => {}
        Ok(Done::Made(made, _)) => answer.made = Some(*made),
        Ok(Done::Sent(event)) => answer.sent = Some(event),
        Ok(Done::Kept(field)) => answer.kept = Some(field),
        Ok(Done::Computed(what, values)) => answer.computed = Some((what, values)),
        Ok(Done::Launched(launched)) => answer.launched = Some(launched),
        Ok(Done::Wait(time)) => {
            wait(tx, run, pending, going.at, time).await?;
            return Ok(None);
        }
        Ok(Done::Asked(values)) => {
            sqlx::query(
                "UPDATE workflows.pending
                 SET todo = 'call', service = $2, context = $3, values = $4, attempts = 0
                 WHERE passage_id = $1",
            )
            .bind(pending.passage_id)
            .bind(&action.service)
            .bind(Json(&action.context))
            .bind(Json(values))
            .execute(tx.conn())
            .await?;
            return Ok(None);
        }
        Err(error) => match refused(&error, &doing.fields) {
            Some(why) => {
                answer = Answer {
                    reason: why.cause,
                    field: why.on,
                    ..Answer::default()
                };
            }
            None => return Err(error),
        },
    }
    Ok(Some(answer))
}

/// The run goes on at this date. What comes then starts a chain: something done again each
/// week is not two processes that answer each other.
async fn wait(
    tx: &mut TenantTx,
    run: &Run,
    pending: &Pending,
    from: DateTime<Utc>,
    time: Duration,
) -> Result<()> {
    let time = TimeDelta::from_std(time).ok();
    let due = time.and_then(|time| from.checked_add_signed(time));
    let due = due.ok_or_else(|| Error::Internal("no such date".to_owned()))?;
    events::pause(
        tx,
        pending.passage_id,
        (&run.object, run.record_id),
        WAITING,
        due,
    )
    .await?;
    sqlx::query("UPDATE workflows.passages SET due_at = $2 WHERE id = $1")
        .bind(pending.passage_id)
        .bind(due)
        .execute(tx.conn())
        .await?;
    sqlx::query(
        "UPDATE workflows.pending SET todo = 'wait', cause_id = NULL, attempts = 0
         WHERE passage_id = $1",
    )
    .bind(pending.passage_id)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// A wait is over. Says whether it was one.
pub async fn wake(tx: &mut TenantTx, due: &Due) -> Result<bool> {
    let over = sqlx::query(
        "UPDATE workflows.pending SET todo = 'answer', answer = $2, next_attempt_at = now()
         WHERE passage_id = $1 AND todo = 'wait'",
    )
    .bind(due.rule_id)
    .bind(Json(Answer::success()))
    .execute(tx.conn())
    .await?;
    Ok(over.rows_affected() > 0)
}

/// Goes from a box to the next one, if something leads there.
async fn lead(tx: &mut TenantTx, run: &mut Run, pending: &Pending, outcome: Outcome) -> Result<()> {
    let next = engine::advance(&run.definition, &pending.key, outcome, &mut run.taken)?;
    match next {
        Some(next) => queue(tx, run, &next, pending.cause_id).await,
        None => Ok(()),
    }
}

/// How a box went is known: it is kept with where it leads.
async fn finish(
    tx: &mut TenantTx,
    run: &mut Run,
    pending: &Pending,
    answer: &Answer,
) -> Result<()> {
    let outcome = match answer.succeeded {
        true => Outcome::Succeeded,
        false => Outcome::Failed,
    };
    sqlx::query(
        "UPDATE workflows.passages
         SET ended_at = now(), outcome = $2, reason = $3, field = $4, made = $5, sent = $6,
             launched = $7, example = $8, kept = $9, chosen = $10,
             computed = $11
         WHERE id = $1",
    )
    .bind(pending.passage_id)
    .bind(outcome.name())
    .bind(&answer.reason)
    .bind(answer.field.as_ref().map(Json))
    .bind(answer.made.as_ref().map(Json))
    .bind(answer.sent.as_ref().map(Json))
    .bind(answer.launched.as_ref().map(Json))
    .bind(answer.example)
    .bind(answer.kept.as_ref().map(Json))
    .bind((!answer.chosen.is_empty()).then_some(Json(&answer.chosen)))
    .bind(answer.computed.as_ref().map(|(what, _)| Json(what)))
    .execute(tx.conn())
    .await?;
    sqlx::query("DELETE FROM workflows.pending WHERE passage_id = $1")
        .bind(pending.passage_id)
        .execute(tx.conn())
        .await?;
    lead(tx, run, pending, outcome).await?;
    if let Some((_, values)) = &answer.computed {
        run.results.insert(pending.key.clone(), values.clone());
    }
    keep(tx, run).await?;
    if let Some(made) = &answer.made {
        run.made.insert(pending.key.clone(), made.id);
        sqlx::query("UPDATE workflows.runs SET made = $2 WHERE id = $1")
            .bind(run.id)
            .bind(Json(&run.made))
            .execute(tx.conn())
            .await?;
        // Its own history says where it comes from.
        let about: &[(&str, Uuid)] = &[(&made.object, made.id)];
        let event = match made.found {
            true => RUN_FOUND,
            false => RUN_MADE,
        };
        events::record_about(tx, event, run.id, about).await?;
    }
    end_if_over(tx, run).await
}

/// Keeps how many times each way was taken, and what the services written in Rust gave.
async fn keep(tx: &mut TenantTx, run: &Run) -> Result<()> {
    sqlx::query(
        "INSERT INTO workflows.progress (run_id, taken, results) VALUES ($1, $2, $3)
         ON CONFLICT (run_id) DO UPDATE SET taken = EXCLUDED.taken, results = EXCLUDED.results",
    )
    .bind(run.id)
    .bind(Json(&run.taken))
    .bind(Json(&run.results))
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// A run is over once none of its ways goes on. It failed if one of them ended on an error
/// that nothing was foreseen for.
async fn end_if_over(tx: &mut TenantTx, run: &Run) -> Result<()> {
    let sql = "SELECT EXISTS (SELECT FROM workflows.pending WHERE run_id = $1)";
    let goes_on: bool = sqlx::query_scalar(sql)
        .bind(run.id)
        .fetch_one(tx.conn())
        .await?;
    if goes_on {
        return Ok(());
    }
    type Row = (
        String,
        Json<Labels>,
        Option<Json<Labels>>,
        Option<Json<Value>>,
    );
    let failed: Vec<Row> = sqlx::query_as(
        "SELECT box, service, field, reason FROM workflows.passages
         WHERE run_id = $1 AND outcome = 'failed' ORDER BY rank",
    )
    .bind(run.id)
    .fetch_all(tx.conn())
    .await?;
    let mut failed = failed.into_iter().filter(|(key, ..)| {
        let one = run.definition.find(key);
        one.is_some_and(|one| one.way(Outcome::Failed).is_none())
    });
    match failed.next() {
        None => close(tx, run, "done", None).await,
        Some((_, Json(service), on, cause)) => {
            let reason = Reason::BoxFailed {
                service,
                on: on.map(|Json(on)| on),
                cause: cause.map(|Json(cause)| cause),
            };
            close(tx, run, "failed", Some(serde_json::to_value(reason)?)).await
        }
    }
}

async fn close(tx: &mut TenantTx, run: &Run, outcome: &str, reason: Option<Value>) -> Result<()> {
    let sql = "UPDATE workflows.runs SET ended_at = now(), outcome = $2, reason = $3 WHERE id = $1";
    sqlx::query(sql)
        .bind(run.id)
        .bind(outcome)
        .bind(reason)
        .execute(tx.conn())
        .await?;
    sqlx::query("DELETE FROM workflows.progress WHERE run_id = $1")
        .bind(run.id)
        .execute(tx.conn())
        .await?;
    let event: EventType = match outcome {
        "done" => RUN_ENDED,
        "failed" => RUN_FAILED,
        _ => RUN_STOPPED,
    };
    events::record_about(tx, event, run.id, &[(&run.object, run.record_id)]).await
}

/// Nothing more is done of a run that was not over. What it did stays. A call that is being
/// made cannot be taken back: nobody will know how it went.
async fn cut(tx: &mut TenantTx, run: &Run, reason: Option<Value>) -> Result<()> {
    let left: Vec<(Uuid, bool)> = sqlx::query_as(
        "DELETE FROM workflows.pending WHERE run_id = $1 RETURNING passage_id, claim IS NOT NULL",
    )
    .bind(run.id)
    .fetch_all(tx.conn())
    .await?;
    let unknown = serde_json::to_value(Reason::ServiceResultUnknown)?;
    for (passage, is_called) in left {
        events::unplan(tx, passage, run.record_id).await?;
        let (outcome, reason) = match is_called {
            true => ("failed", Some(&unknown)),
            false => ("stopped", None),
        };
        sqlx::query(
            "UPDATE workflows.passages SET ended_at = now(), outcome = $2, reason = $3
             WHERE id = $1",
        )
        .bind(passage)
        .bind(outcome)
        .bind(reason)
        .execute(tx.conn())
        .await?;
    }
    close(tx, run, "stopped", reason).await
}

/// An administrator stops an automation in progress, on a record that they see.
pub async fn stop(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    let sql = "SELECT object, record_id FROM workflows.runs WHERE id = $1";
    let place: Option<(String, Uuid)> = sqlx::query_as(sql)
        .bind(id)
        .fetch_optional(tx.conn())
        .await?;
    let (object, record) = place.ok_or(Error::NotFound)?;
    seen(tx, &object, record).await?;
    let sql = "SELECT id FROM workflows.runs WHERE id = $1 AND ended_at IS NULL FOR UPDATE";
    let open: Option<Uuid> = sqlx::query_scalar(sql)
        .bind(id)
        .fetch_optional(tx.conn())
        .await?;
    if open.is_none() {
        return Err(Error::conflict(Reason::RunEnded));
    }
    let run = Run::find(tx, id).await?;
    cut(tx, &run, None).await
}

/// Someone is anonymised: what is in progress on their record stops, and so does all that is
/// about to send one of their e-mails or phones somewhere.
pub async fn forget(tx: &mut TenantTx, person: &Person) -> Result<()> {
    let runs: Vec<Uuid> = sqlx::query_scalar(
        "SELECT r.id FROM workflows.runs r
         WHERE r.ended_at IS NULL AND ((r.object = $1 AND r.record_id = $2) OR EXISTS (
             SELECT FROM workflows.pending p WHERE p.run_id = r.id AND kernel.speaks_of(
                 jsonb_build_array(p.context, p.values, p.answer), $3, $4)))
         ORDER BY r.id FOR UPDATE",
    )
    .bind(person.object)
    .bind(person.id)
    .bind(&person.emails)
    .bind(&person.phones)
    .fetch_all(tx.conn())
    .await?;
    for run in runs {
        let run = Run::find(tx, run).await?;
        cut(tx, &run, None).await?;
    }
    Ok(())
}

/// Two records are merged: what is in progress on the other one goes on with the one that
/// stays. Gives how many. An event about both had it start twice: once is enough.
pub async fn merge(tx: &mut TenantTx, merge: &Merge<'_>) -> Result<usize> {
    let twice: Vec<Uuid> = sqlx::query_scalar(
        "SELECT r.id FROM workflows.runs r
         WHERE r.ended_at IS NULL AND r.record_id = $2 AND EXISTS (
             SELECT FROM workflows.runs o
             WHERE o.automation_id = r.automation_id AND o.event_id = r.event_id
                 AND o.record_id = $1)
         ORDER BY r.id FOR UPDATE",
    )
    .bind(merge.kept)
    .bind(merge.other)
    .fetch_all(tx.conn())
    .await?;
    for run in twice {
        let run = Run::find(tx, run).await?;
        cut(tx, &run, None).await?;
    }
    let moved: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE workflows.runs SET record_id = $1
         WHERE ended_at IS NULL AND record_id = $2 RETURNING id",
    )
    .bind(merge.kept)
    .bind(merge.other)
    .fetch_all(tx.conn())
    .await?;
    let waits: Vec<Uuid> =
        sqlx::query_scalar("SELECT passage_id FROM workflows.pending WHERE run_id = ANY ($1)")
            .bind(&moved)
            .fetch_all(tx.conn())
            .await?;
    events::plan_for(tx, &waits, merge.other, merge.kept).await?;
    // What a box made, and what the event was about. An id is only there as an id.
    sqlx::query(
        "UPDATE workflows.runs
         SET made = replace(made::text, $2::text, $1::text)::jsonb,
             about = replace(about::text, $2::text, $1::text)::jsonb
         WHERE ended_at IS NULL AND strpos(made::text || about::text, $2::text) > 0",
    )
    .bind(merge.kept)
    .bind(merge.other)
    .execute(tx.conn())
    .await?;
    Ok(moved.len())
}

/// Something went wrong in the program, not in what the box asks: it is tried again later,
/// then given up. What the settings keep from being done only waits.
async fn postpone(tx: &mut TenantTx, pending: &Pending, error: &Error) -> Result<()> {
    let is_locked = error.reason().is_some();
    let (attempts, retry_in) = match is_locked {
        true => (pending.attempts, Some(LOCKED)),
        false => (pending.attempts + 1, events::retry_in(pending.attempts)),
    };
    let passage = pending.passage_id;
    tracing::warn!(?error, %passage, retry_in, "a box of an automation was not done");
    if let Some(retry_in) = retry_in {
        sqlx::query(
            "UPDATE workflows.pending
             SET attempts = $2, next_attempt_at = now() + make_interval(secs => $3)
             WHERE passage_id = $1",
        )
        .bind(passage)
        .bind(attempts)
        .bind(retry_in)
        .execute(tx.conn())
        .await?;
        return Ok(());
    }
    let run: Uuid = sqlx::query_scalar("SELECT run_id FROM workflows.passages WHERE id = $1")
        .bind(passage)
        .fetch_one(tx.conn())
        .await?;
    let run = Run::find(tx, run).await?;
    let reason = Reason::BoxFailed {
        service: pending.service.clone(),
        on: None,
        cause: None,
    };
    cut(tx, &run, Some(serde_json::to_value(reason)?)).await
}

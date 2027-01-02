//! What people read on a record of the automations that started on it.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use crm_kernel::culture::Labels;
use crm_kernel::deeds::{self, Deed, ScreenAction};
use crm_kernel::events::{self, Origin};
use crm_kernel::{Permission, Result, TenantTx};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

use super::running::Launched;
use crate::acting::Made;
use crate::does;
use crate::following::{ADVANCING, By, seen};
use crate::results::Computed;
use crate::sending::EventSent;
use crate::turns::Chosen;

/// Most runs that are over, whatever is asked, and those told first.
const MOST: u32 = 200;
const FIRST: u32 = 5;

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "AutomationRuns")]
pub struct Runs {
    /// Something just happened to the record, and may have one start.
    waiting: bool,
    /// Those in progress, then those that are over, the latest first.
    runs: Vec<Run>,
    /// There are others, that are over.
    more: bool,
}

#[derive(Debug, sqlx::FromRow, Serialize, TS)]
#[ts(export, rename = "AutomationRun")]
struct Run {
    id: Uuid,
    /// Name of the automation, in the words of that day.
    #[sqlx(json)]
    labels: Labels,
    #[sqlx(json)]
    by: By,
    /// Who did what had it start. None if nobody knows.
    #[sqlx(skip)]
    origin: Option<Origin>,
    started_at: DateTime<Utc>,
    ended_at: Option<DateTime<Utc>>,
    /// None as long as it is in progress.
    #[ts(type = "\"done\" | \"failed\" | \"stopped\" | null")]
    outcome: Option<String>,
    /// To stop it. None for whoever cannot, or once it is over.
    #[sqlx(skip)]
    #[ts(as = "Option<ScreenAction>")]
    stop: Option<Deed>,
    /// As an error tells it. None if it is done, or if someone stopped it.
    reason: Option<Value>,
    #[sqlx(skip)]
    passages: Vec<Passage>,
}

/// A box that was done, or that is being done.
#[derive(Debug, sqlx::FromRow, Serialize, TS)]
#[ts(export, rename = "AutomationPassage")]
struct Passage {
    id: Uuid,
    #[serde(skip)]
    run_id: Uuid,
    #[sqlx(json)]
    service: Labels,
    /// How many times the box was done, this one included.
    turn: i32,
    asked_at: DateTime<Utc>,
    /// When a wait is over.
    due_at: Option<DateTime<Utc>>,
    ended_at: Option<DateTime<Utc>>,
    /// None as long as it is not known.
    #[ts(type = "\"succeeded\" | \"failed\" | \"stopped\" | null")]
    outcome: Option<String>,
    /// Why it failed, as an error tells it. None for what says nothing to people.
    reason: Option<Value>,
    /// The field that was refused.
    #[sqlx(json(nullable))]
    field: Option<Labels>,
    /// Not its name: not everyone sees it.
    #[sqlx(json(nullable))]
    made: Option<Made>,
    #[sqlx(json(nullable))]
    sent: Option<EventSent>,
    #[sqlx(json(nullable))]
    launched: Option<Launched>,
    /// The field that stays as it was: it goes to whoever had this start, and nobody did.
    #[sqlx(json(nullable))]
    kept: Option<Labels>,
    /// How someone of a team was chosen for its fields, or why nobody was.
    #[sqlx(json(nullable))]
    chosen: Option<Vec<Chosen>>,
    /// The service written in Rust that it called, and its version.
    #[sqlx(json(nullable))]
    computed: Option<Computed>,
    /// Nothing really left.
    example: bool,
}

/// `ended`: how many of those that are over, the first ones if it is 0.
pub async fn of_record(tx: &mut TenantTx, object: &str, record: Uuid, ended: u32) -> Result<Runs> {
    let (_, _, archived) = seen(tx, object, record).await?;
    let pause = deeds::pause(tx).await?;
    let stops = !archived && tx.allows(Permission::Admin);
    // Before reading them: what is handled meanwhile is not missed.
    let waiting = events::is_waiting(tx, ADVANCING, record).await?;
    let ended = i64::from(if ended == 0 { FIRST } else { ended.min(MOST) });
    let mut runs: Vec<Run> = sqlx::query_as(
        "SELECT id, labels, by, started_at, ended_at, outcome, reason FROM (
             SELECT *, row_number() OVER (PARTITION BY ended_at IS NULL ORDER BY id DESC) AS nth
             FROM workflows.runs WHERE object = $1 AND record_id = $2
         ) r
         WHERE ended_at IS NULL OR nth <= $3 + 1
         ORDER BY ended_at IS NOT NULL, id DESC",
    )
    .bind(object)
    .bind(record)
    .bind(ended)
    .fetch_all(tx.conn())
    .await?;
    let open = runs.iter().filter(|run| run.ended_at.is_none()).count();
    let shown = open + usize::try_from(ended).unwrap_or(usize::MAX);
    let more = runs.len() > shown;
    runs.truncate(shown);
    let ids: Vec<Uuid> = runs.iter().map(|run| run.id).collect();
    let passages: Vec<Passage> = sqlx::query_as(
        "SELECT id, run_id, service, turn, asked_at, due_at, ended_at, outcome, reason, field,
                made, sent, launched, kept, chosen, computed, example
         FROM workflows.passages WHERE run_id = ANY ($1) ORDER BY rank",
    )
    .bind(&ids)
    .fetch_all(tx.conn())
    .await?;
    let mut by_run: HashMap<Uuid, Vec<Passage>> = HashMap::new();
    for passage in passages {
        by_run.entry(passage.run_id).or_default().push(passage);
    }
    let mut origins: HashMap<_, _> = events::origins(tx, &ids)
        .await?
        .into_iter()
        .map(|origin| (origin.object, origin))
        .collect();
    for run in &mut runs {
        if stops && run.ended_at.is_none() {
            run.stop = Some(does::stop(run.id, &run.labels, pause.as_ref()));
        }
        run.passages = by_run.remove(&run.id).unwrap_or_default();
        run.origin = origins.remove(&run.id);
    }
    Ok(Runs {
        waiting,
        runs,
        more,
    })
}

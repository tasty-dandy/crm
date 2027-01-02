//! The records that follow a workflow: where each one is, and what has it advance.
//!
//! A record keeps the version of the workflow that it started with, until its end.
//! The engine only says where it goes: everything is saved here, in the transaction
//! of whoever asks.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use crm_guards::{Catalogue, Conditions};
use crm_kernel::culture::{Labels, Names};
use crm_kernel::deeds::{self, Deed, ScreenAction};
use crm_kernel::events::{self, BoxFuture, Listener, Occurrence, Sent, SentEvent, Together};
use crm_kernel::fields::Field;
use crm_kernel::records::{RecordType, Values};
use crm_kernel::{
    Context, Error, Permission, Reason as Common, Result, SettingsState, TenantTx, Tried, auth,
    uses,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::acting::{self, AllMade, Going, Made, Named};
use crate::calling::{self, CallView};
use crate::counting::{self, Counted};
use crate::delay::Delay;
use crate::during::{self, ActionName};
use crate::engine::{self, Trigger};
use crate::finding::{Settled, Settling};
use crate::forcing::{self, Forced, WayView};
use crate::model::{Action, Change, Definition, Step, Transition};
use crate::moving::{self, Moved};
use crate::objects::{ADVANCED, FAILED, FORCED, RECORD_ADDED, RUN_STARTED, START_REFUSED, STARTED};
use crate::origin::{self, Aimed, Arrival, Known, Left, Reach, Unstarted, Why};
use crate::person;
use crate::results::{Computed, InRust};
use crate::sending::{self, EventSent, Sender};
use crate::stays::{self, Limit, Stay};
use crate::store::{self, Held, Workflow, objects};
use crate::timing::{self, Expires, Planned};
use crate::turns::Chosen;
use crate::{
    AUTOMATION_VERSIONS, AUTOMATIONS, FAILURES, INSTANCES, REFUSALS, RUNS, Reason, VERSIONS,
    WORKFLOW, WORKFLOWS, asking, automations, does, sources,
};

/// Times that a workflow can go to the same step in a chain of events that lead one to
/// another. Beyond, it answers itself without end.
const MAX_ROUNDS: usize = 3;

/// Name of what has the records advance with the events.
pub const ADVANCING: &str = "workflows.advancing";

/// Reacts to the events that the workflows of the tenant name.
pub struct Advancing;

impl Listener for Advancing {
    fn name(&self) -> &'static str {
        ADVANCING
    }

    fn names(&self) -> Names {
        Names::new(
            "Avancement des workflows",
            "Progress of the workflows",
            "Avance de los workflows",
            "Fortschritt der Workflows",
            "Avanzamento dei workflow",
        )
    }

    fn events(&self) -> Vec<&'static str> {
        Vec::new()
    }

    fn chosen_by(&self) -> Option<&'static str> {
        Some("workflows.wants")
    }

    fn handle<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        event: &'a Occurrence,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(happened(tx, event))
    }
}

/// A step that a record left.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Passed {
    pub step: String,
    pub entered_at: DateTime<Utc>,
    pub left_at: DateTime<Utc>,
    /// The version that it followed then, if it follows another one since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<Uuid>,
    /// The event of the record that tells what the button which led out of it asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<Uuid>,
}

/// What happened last to a record in a workflow, in the words of that day: its history
/// tells it as it was, whatever the settings become.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, rename = "WorkflowPassage")]
pub struct Passage {
    pub workflow: Labels,
    /// None when it starts.
    pub from: Option<Labels>,
    /// Where it is now.
    pub to: Labels,
    pub by: By,
    /// Name of the guard that was met, if this one told where to go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub guard: Option<Labels>,
    /// Twice the same is still two things that happened.
    pub at: DateTime<Utc>,
    /// The records that its actions added then, in order, or the one that someone did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub made: Option<Vec<Made>>,
    /// The events of the tenant that its actions sent then, in order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sent_events: Option<Vec<EventSent>>,
    /// Names of the fields that were to have the person who makes the passage, and stay as
    /// they were: nobody did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kept: Option<Vec<Labels>>,
    /// How someone of a team was chosen for each field that goes to one, or why nobody was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub chosen: Option<Vec<Chosen>>,
    /// The services written in Rust that its actions called then, in order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub computed: Option<Vec<Computed>>,
    /// How many actions of the step that it left were still to come, and never will.
    #[serde(default, skip_serializing_if = "is_none")]
    #[ts(as = "Option<u32>", optional)]
    pub dropped: u32,
}

fn is_none(count: &u32) -> bool {
    *count == 0
}

/// What had a record start or advance.
pub struct Cause {
    pub by: By,
    pub at: DateTime<Utc>,
    /// What the event was about. Nothing for a button.
    pub about: Vec<Named>,
    /// What the event came with. None for a button.
    pub operation: Option<Uuid>,
    /// The event itself, if the tenant made it.
    pub sent: Option<Sent>,
    /// Id of the event, whichever it is. None for what comes later, or by itself.
    pub event: Option<Uuid>,
    /// Who did it: see [`person`].
    pub person: Option<Uuid>,
    /// The event of the record that tells their answers to the button: see [`asking`].
    pub answers: Option<Uuid>,
    /// Someone who presses a button can say what becomes of the records: see [`crate::finding`].
    pub settling: Option<Settling>,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, rename = "WorkflowTrigger")]
pub enum By {
    Event {
        name: String,
        /// Of its type of object, then its own.
        object: Labels,
        labels: Labels,
        /// The passage that sent it, if a workflow did.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        from: Option<Sender>,
        /// The record that it comes from, when it led to the one that advanced.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        record: Option<Made>,
    },
    Button {
        labels: Labels,
    },
    /// The records of the workflow are as expected. Nobody did anything else.
    Records {
        /// Of their type.
        object: Labels,
    },
    /// The step expired: the record stayed there too long.
    Expired {
        after: Delay,
    },
    /// The record was there for some time: an action of the step is done.
    Timed {
        after: Delay,
        action: ActionName,
    },
    /// The record is there for longer than what is normal. It stays there.
    Late {
        after: Delay,
    },
    /// Someone, without what the step expects.
    Force(Forced),
    /// An administrator, to another version.
    Move(Moved),
    /// Its record was merged with another one, that follows the same workflow: this one stops.
    Merge,
    /// Another automation, or a step of a workflow. Only an automation starts so.
    Launch(Sender),
}

#[derive(Debug, sqlx::FromRow)]
pub struct Instance {
    pub id: Uuid,
    pub workflow_id: Uuid,
    pub version_id: Uuid,
    pub number: i32,
    /// Key of the module of the workflow.
    pub module: String,
    #[sqlx(json)]
    pub labels: Labels,
    pub object: String,
    pub record_id: Uuid,
    #[sqlx(json)]
    pub definition: Definition,
    pub step: String,
    #[sqlx(json)]
    pub passed: Vec<Passed>,
    started_at: DateTime<Utc>,
    pub entered_at: DateTime<Utc>,
    /// The same, or before if it follows another version since.
    pub arrived_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    #[sqlx(json)]
    pub made: AllMade,
    /// The one that it started with, if the tenant made it.
    pub event_id: Option<Uuid>,
    /// Who had it enter its step.
    pub person_id: Option<Uuid>,
}

const FOUND: &str =
    "SELECT i.id, v.workflow_id, i.version_id, v.number, v.module, v.labels, i.object, i.record_id,
            v.definition, i.step, i.passed, i.started_at, i.entered_at, i.arrived_at,
            i.ended_at, i.made, i.event_id, i.person_id
     FROM workflows.instances i JOIN workflows.versions v ON v.id = i.version_id";

impl Instance {
    pub fn step(&self) -> Result<&Step> {
        let step = self.definition.step(&self.step);
        step.ok_or_else(|| Error::Internal(format!("{} has no step {}", self.id, self.step)))
    }

    /// What its actions made, once it enters a step: what this one does during it is still
    /// to be done, whatever came of it another time.
    pub fn made_at(&self, step: &Step) -> AllMade {
        let mut made = self.made.clone();
        for action in &step.timed_actions {
            made.remove(&action.key);
        }
        made
    }

    /// What its guards can be about.
    pub fn known<'a>(&'a self, sent: Option<&'a Sent>) -> Known<'a> {
        Known {
            object: &self.object,
            record: self.record_id,
            sent,
            arrived: None,
        }
    }
}

/// The versions that records in progress follow, as settings that rely on others.
pub async fn held(tx: &mut TenantTx) -> Result<Vec<Held>> {
    type Row = (Uuid, String, Json<Labels>, String, Json<Definition>);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT v.workflow_id, v.module, v.labels, v.object, v.definition
         FROM workflows.versions v
         WHERE EXISTS (SELECT FROM workflows.instances i
                       WHERE i.version_id = v.id AND i.ended_at IS NULL)
         ORDER BY v.workflow_id, v.number DESC",
    )
    .fetch_all(tx.conn())
    .await?;
    let rows = rows.into_iter();
    Ok(rows
        .map(
            |(id, module, Json(labels), object, Json(definition))| Held {
                kind: WORKFLOW,
                id,
                module,
                labels,
                object,
                definition,
            },
        )
        .collect())
}

/// How many records follow a workflow, on one of its versions.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "WorkflowInProgress")]
pub struct InProgress {
    pub version: i32,
    /// Those that the person sees.
    #[ts(type = "number")]
    pub records: i64,
}

/// The records in progress of each workflow, by its id, the latest version first. Only
/// tells of those that the person can see.
pub async fn in_progress(tx: &mut TenantTx) -> Result<HashMap<Uuid, Vec<InProgress>>> {
    let objects: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT object FROM workflows.instances WHERE ended_at IS NULL",
    )
    .fetch_all(tx.conn())
    .await?;
    let mut all: HashMap<Uuid, Vec<InProgress>> = HashMap::new();
    if objects.is_empty() {
        return Ok(all);
    }
    let catalogue = Catalogue::load(tx).await?;
    for object in objects {
        let Ok(record) = catalogue.record(&object) else {
            continue;
        };
        if !tx.allows(record.table.read) {
            continue;
        }
        let table = record.object.table;
        let seen = catalogue.seen(table, "t").unwrap_or("true".to_owned());
        let sql = format!(
            "SELECT v.workflow_id, v.number, count(DISTINCT i.record_id)
             FROM workflows.instances i
                 JOIN workflows.versions v ON v.id = i.version_id
                 JOIN {table} t ON t.id = i.record_id
             WHERE i.ended_at IS NULL AND i.object = $1 AND {seen}
             GROUP BY v.workflow_id, v.number ORDER BY v.number DESC"
        );
        let counts: Vec<(Uuid, i32, i64)> = sqlx::query_as(AssertSqlSafe(sql))
            .bind(&object)
            .fetch_all(tx.conn())
            .await?;
        for (id, version, records) in counts {
            let one = InProgress { version, records };
            all.entry(id).or_default().push(one);
        }
    }
    Ok(all)
}

/// A workflow with records in progress that look at a guard.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "WorkflowWithGuard")]
pub struct WithGuard {
    id: Uuid,
    labels: Labels,
    object: String,
    #[ts(type = "number")]
    records: i64,
}

/// Those that a change of this guard concerns at once.
pub async fn with_guard(tx: &mut TenantTx, key: &str) -> Result<Vec<WithGuard>> {
    let sql = format!("{FOUND} WHERE i.ended_at IS NULL ORDER BY v.workflow_id, i.record_id");
    let open: Vec<Instance> = sqlx::query_as(AssertSqlSafe(sql))
        .fetch_all(tx.conn())
        .await?;
    let using = |one: &Instance| one.definition.guards().any(|guard| guard.key == key);
    let open: Vec<_> = open.into_iter().filter(using).collect();
    if open.is_empty() {
        return Ok(Vec::new());
    }
    let catalogue = Catalogue::load(tx).await?;
    let mut found: Vec<WithGuard> = Vec::new();
    let mut known = HashSet::new();
    let mut seen: HashMap<String, HashSet<Uuid>> = HashMap::new();
    for one in open {
        if !seen.contains_key(&one.object) {
            let ids = seen_among(tx, &catalogue, &one.object).await?;
            seen.insert(one.object.clone(), ids);
        }
        let is_seen = seen[&one.object].contains(&one.record_id);
        if !is_seen || !known.insert((one.workflow_id, one.record_id)) {
            continue;
        }
        match found.iter_mut().find(|other| other.id == one.workflow_id) {
            Some(other) => other.records += 1,
            None => found.push(WithGuard {
                id: one.workflow_id,
                labels: one.labels,
                object: one.object,
                records: 1,
            }),
        }
    }
    Ok(found)
}

impl From<WithGuard> for uses::Following {
    fn from(one: WithGuard) -> Self {
        Self {
            labels: one.labels,
            records: one.records,
        }
    }
}

/// Ids of the records in progress of this type that the person sees.
async fn seen_among(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    object: &str,
) -> Result<HashSet<Uuid>> {
    let Ok(record) = catalogue.record(object) else {
        return Ok(HashSet::new());
    };
    if !tx.allows(record.table.read) {
        return Ok(HashSet::new());
    }
    let table = record.object.table;
    let seen = catalogue.seen(table, "t").unwrap_or("true".to_owned());
    let sql = format!(
        "SELECT DISTINCT t.id FROM workflows.instances i JOIN {table} t ON t.id = i.record_id
         WHERE i.ended_at IS NULL AND i.object = $1 AND {seen}"
    );
    let ids: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(sql))
        .bind(object)
        .fetch_all(tx.conn())
        .await?;
    Ok(ids.into_iter().collect())
}

/// One at a time for a record, whatever has it advance.
pub async fn lock(tx: &mut TenantTx, record: Uuid) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('workflows:' || $1::text, 0))")
        .bind(record)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Whether a record is archived. `None` if it is not there, or not seen.
pub async fn is_archived(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    record: &RecordType,
    id: Uuid,
) -> Result<Option<bool>> {
    let table = record.object.table;
    let seen = catalogue.seen(table, "t").unwrap_or("true".to_owned());
    let sql = format!("SELECT t.archived_at IS NOT NULL FROM {table} t WHERE t.id = $1 AND {seen}");
    let found = sqlx::query_scalar(AssertSqlSafe(sql)).bind(id);
    Ok(found.fetch_optional(tx.conn()).await?)
}

/// Something happened: the records that it is about advance, or start.
async fn happened(tx: &mut TenantTx, event: &Occurrence) -> Result<()> {
    let ctx = tx.context().clone();
    let catalogue = Catalogue::load(tx).await?;
    // One that the tenant made may be about no record.
    let own = event.object_id.map(|id| Named {
        object: event.object_type.clone(),
        id,
    });
    let related = event.related.iter().map(|other| Named {
        object: other.object_type.clone(),
        id: other.id,
    });
    let all: Vec<_> = own.into_iter().chain(related).collect();
    let about: BTreeSet<_> = all.iter().map(|one| (one.object.clone(), one.id)).collect();
    let waiting = waiting_for(tx, about.iter().map(|(_, id)| *id).collect()).await?;
    let mut by = told(&catalogue, event);
    let changes = match by {
        Some(_) => events::changes(tx, event.operation_id).await?,
        None => Vec::new(),
    };
    if let Some(By::Event { from, .. }) = &mut by {
        *from = sending::sender(tx, event, &changes).await?;
    }
    let person = person::behind(tx, event.id).await?;
    let cause = by.map(|by| Cause {
        by,
        at: event.occurred_at,
        about: all,
        operation: Some(event.operation_id),
        sent: origin::told(event),
        event: Some(event.id),
        person,
        answers: None,
        settling: None,
    });
    let sent = cause.as_ref().and_then(|cause| cause.sent.as_ref());
    let aimed = match sent {
        Some(sent) => origin::aimed(tx, &catalogue, sent).await?,
        None => Vec::new(),
    };
    // The record that it comes from can lead to others, that advance with it.
    let arrival = Arrival {
        from: event.object_id.map(|id| (event.object_type.as_str(), id)),
        sent,
    };
    let reached = match &cause {
        Some(_) => origin::reached(tx, &catalogue, &event.name, arrival).await?,
        None => Vec::new(),
    };
    let arrived = Arrived::new(&catalogue, arrival, &changes);
    // Always in the same order: two events never wait for one another.
    let mut places = waiting.clone();
    if cause.is_some() {
        places.extend(about.iter().cloned());
    }
    places.extend(aimed.iter().flat_map(Aimed::places));
    let led: BTreeSet<_> = reached.iter().filter_map(Reach::place).collect();
    places.extend(led.iter().cloned());
    let mut reacted = HashSet::new();
    for (object, id) in places {
        let Ok(record) = catalogue.record(&object) else {
            continue;
        };
        lock(tx, id).await?;
        // An archived record does not move, nor one that went away since.
        if is_archived(tx, &catalogue, record, id).await? != Some(false) {
            continue;
        }
        if event.object_id == Some(id) && event.name == format!("{object}.restored") {
            timing::resume(tx, &object, id).await?;
        }
        let place = (object, id);
        let mut moved = HashSet::new();
        let is_about = about.contains(&place);
        if let Some(cause) = cause.as_ref().filter(|_| is_about || led.contains(&place)) {
            let news = News {
                event: &event.name,
                fields: fields_of(&catalogue, &place.0, id, &changes),
                is_about,
                arrived: &arrived,
                reached: Some(&reached),
            };
            moved = answered(tx, &ctx, &catalogue, &place, &news, cause).await?;
            reacted.extend(moved.iter().copied());
        }
        if waiting.contains(&place) {
            settled(tx, &ctx, &catalogue, &place, (event, person), &moved).await?;
        }
    }
    let Some(cause) = &cause else {
        return Ok(());
    };
    let starting: HashSet<_> = aimed.iter().map(|one| one.workflow.id).collect();
    stayed(tx, &reached, &starting, &arrived, cause).await?;
    sent_from(tx, &ctx, &catalogue, aimed, &reacted, cause).await
}

/// Says why an event led to no record of a workflow that waits for it, where it comes from:
/// its link is empty, for instance. `starting`: those that say it for their start.
async fn stayed(
    tx: &mut TenantTx,
    reached: &[Reach],
    starting: &HashSet<Uuid>,
    arrived: &Arrived<'_>,
    cause: &Cause,
) -> Result<()> {
    let mut known = HashSet::new();
    for one in reached {
        if starting.contains(&one.workflow) || !known.insert(one.workflow) {
            continue;
        }
        let of_it = reached
            .iter()
            .filter(|other| other.workflow == one.workflow);
        if of_it.clone().any(|other| other.to.is_ok()) {
            continue;
        }
        let awaited = of_it.filter(|one| one.is_awaited(|change| tells(&arrived.fields, change)));
        let whys = awaited.filter_map(|one| one.to.clone().err());
        // What the settings leave out is no surprise.
        let why = Why::first(whys.filter(|why| !why.is_chosen()).collect());
        if let Some(why) = why {
            let unstarted = Unstarted {
                left: Left::Step,
                id: one.workflow,
                labels: one.labels.clone(),
            };
            let told = (&cause.by, &why, cause.at);
            origin::refuse(tx, arrived.arrival.from, &unstarted, told).await?;
        }
    }
    Ok(())
}

/// What an event of the tenant starts: each workflow has the record that its start names
/// follow it. The records are locked. `moved`: the workflows where this event had the
/// record that it was sent from advance.
async fn sent_from(
    tx: &mut TenantTx,
    ctx: &Context,
    catalogue: &Catalogue,
    aimed: Vec<Aimed>,
    moved: &HashSet<Uuid>,
    cause: &Cause,
) -> Result<()> {
    let Some(sent) = &cause.sent else {
        return Ok(());
    };
    let mut reacted = !moved.is_empty();
    let mut refused = Vec::new();
    for Aimed {
        workflow,
        automation,
        starts,
    } in aimed
    {
        // One event has it either advance or start.
        if moved.contains(&workflow.id) {
            continue;
        }
        let unstarted = Unstarted {
            left: match automation {
                Some(_) => Left::Automation,
                None => Left::Workflow,
            },
            id: workflow.id,
            labels: workflow.labels.clone(),
        };
        let mut whys = Vec::new();
        let mut found = None;
        for (rank, to) in starts {
            let record = match to {
                Ok(record) => record,
                Err(why) => {
                    whys.push(why);
                    continue;
                }
            };
            let known = Known {
                object: &workflow.object,
                record,
                sent: Some(sent),
                arrived: None,
            };
            let guard = workflow.definition.starts[rank].guard.as_deref();
            if known.meets(tx, ctx, catalogue, guard).await? {
                found = Some(record);
                break;
            }
            whys.push(Why::ConditionUnmet);
        }
        let Some(record) = found else {
            refused.extend(Why::first(whys).map(|why| (unstarted, why)));
            continue;
        };
        if let Some(automation) = &automation {
            automations::begin(tx, automation, record, cause).await?;
            reacted = true;
            continue;
        }
        let itself = sent.record.as_ref() == Some(&(workflow.object.clone(), record));
        let failure = Failure::to_start(&workflow, record);
        point(tx, "SAVEPOINT advancing").await?;
        let done = start(tx, catalogue, workflow, record, cause).await;
        let failed = done.is_err();
        let started = failure.told(tx, done, cause).await?;
        reacted |= started && !failed;
        // The history of a record that follows the workflow says it already.
        let why = match (failed, started) {
            _ if itself => None,
            (true, _) => Some(Why::ActionRefused),
            (false, false) => Some(Why::AlreadyFollowed),
            (false, true) => None,
        };
        refused.extend(why.map(|why| (unstarted, why)));
        reacted |= itself;
    }
    for (unstarted, why) in refused {
        // What a workflow leaves out on purpose only matters when nothing came of the event.
        if !reacted || !why.is_chosen() {
            let told = (&cause.by, &why, cause.at);
            let from = sent.record.as_ref();
            let from = from.map(|(object, id)| (object.as_str(), *id));
            origin::refuse(tx, from, &unstarted, told).await?;
        }
    }
    Ok(())
}

/// The records that follow a workflow in progress and may advance by themselves now:
/// something happened to them, to a record of their workflow, or to where they are.
async fn waiting_for(tx: &mut TenantTx, ids: Vec<Uuid>) -> Result<BTreeSet<(String, Uuid)>> {
    let found: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT DISTINCT i.object, i.record_id FROM workflows.instances i
         WHERE i.ended_at IS NULL AND i.id IN (
             SELECT id FROM workflows.instances WHERE id = ANY ($1) OR record_id = ANY ($1)
             UNION ALL
             SELECT instance_id FROM workflows.records WHERE record_id = ANY ($1))",
    )
    .bind(ids)
    .fetch_all(tx.conn())
    .await?;
    Ok(found.into_iter().collect())
}

/// The way out of a step that a record takes by itself, if the records of its workflow are
/// ready: its rank, and why.
pub async fn ready(
    tx: &mut TenantTx,
    ctx: &Context,
    catalogue: &Catalogue,
    instance: &Instance,
    step: &Step,
) -> Result<Option<(usize, By)>> {
    let sent = origin::of(tx, instance.event_id).await?;
    let known = instance.known(sent.as_ref());
    for (rank, way) in step.transitions.iter().enumerate() {
        let Some(records) = way.records.as_ref().filter(|_| way.is_automatic()) else {
            continue;
        };
        let guard = way.guard.as_deref();
        if known.meets(tx, ctx, catalogue, guard).await?
            && counting::is_met(tx, instance.id, records).await?
        {
            let kind = catalogue.record(&records.object);
            let object = kind.map_err(Error::conflict)?.object.names.into();
            return Ok(Some((rank, By::Records { object })));
        }
    }
    Ok(None)
}

/// A record advances by itself, in each workflow whose records are ready. `moved`: those
/// where the event had an effect already. It is locked: when two records are finished at
/// the same time, the last one that is handled sees both.
async fn settled(
    tx: &mut TenantTx,
    ctx: &Context,
    catalogue: &Catalogue,
    (object, id): &(String, Uuid),
    (event, person): (&Occurrence, Option<Uuid>),
    moved: &HashSet<Uuid>,
) -> Result<()> {
    for instance in open(tx, object, *id).await? {
        if moved.contains(&instance.workflow_id) {
            continue;
        }
        let Some((rank, by)) = ready(tx, ctx, catalogue, &instance, instance.step()?).await? else {
            continue;
        };
        let cause = Cause {
            by,
            // It came to this step since, by a button.
            at: event.occurred_at.max(instance.entered_at),
            about: Vec::new(),
            operation: Some(event.operation_id),
            sent: None,
            event: None,
            person,
            answers: None,
            settling: None,
        };
        let refused = Failure::of(&instance);
        point(tx, "SAVEPOINT advancing").await?;
        let done = advance(tx, ctx, catalogue, instance, Has::Settled(rank), &cause).await;
        refused.told(tx, done, &cause).await?;
    }
    Ok(())
}

/// A record starts or advances with an event that is about it, or that leads to it. Gives
/// the workflows where this had an effect. It is locked.
async fn answered(
    tx: &mut TenantTx,
    ctx: &Context,
    catalogue: &Catalogue,
    (object, id): &(String, Uuid),
    news: &News<'_>,
    cause: &Cause,
) -> Result<HashSet<Uuid>> {
    let (id, event) = (*id, news.event);
    let mut moved = HashSet::new();
    for instance in open(tx, object, id).await? {
        // Someone pressed a button since: this step had not begun yet.
        if cause.at < instance.entered_at {
            continue;
        }
        // What people answered to a button led here: this is not one more thing.
        let answered = instance.passed.iter().filter_map(|one| one.answers);
        if answered.into_iter().any(|one| Some(one) == cause.event) {
            continue;
        }
        let has = Has::Happened(news);
        let refused = Failure::of(&instance);
        point(tx, "SAVEPOINT advancing").await?;
        let done = advance(tx, ctx, catalogue, instance, has, cause).await;
        if refused.told(tx, done, cause).await? {
            moved.insert(refused.workflow);
        }
    }
    // One that the tenant made starts what it names: see [`sent_from`].
    if cause.sent.is_some() || !news.is_about {
        return Ok(moved);
    }
    for workflow in store::started_by(tx, event, Some(object)).await? {
        // One event has it either advance or start.
        if moved.contains(&workflow.id) || !starts(tx, ctx, catalogue, &workflow, news, id).await? {
            continue;
        }
        let refused = Failure::to_start(&workflow, id);
        point(tx, "SAVEPOINT advancing").await?;
        let done = start(tx, catalogue, workflow, id, cause).await;
        refused.told(tx, done, cause).await?;
    }
    for automation in automations::started_by(tx, event, Some(object)).await? {
        let workflow = automation.as_workflow();
        if starts(tx, ctx, catalogue, &workflow, news, id).await? {
            automations::begin(tx, &automation, id, cause).await?;
        }
    }
    Ok(moved)
}

pub async fn point(tx: &mut TenantTx, sql: &'static str) -> Result<()> {
    sqlx::query(sql).execute(tx.conn()).await?;
    Ok(())
}

/// A workflow that may refuse to go on, on a record.
pub struct Failure {
    workflow: Uuid,
    labels: Labels,
    /// None if it did not start.
    instance: Option<Uuid>,
    /// Key of the action of the step, if nothing but this one was refused.
    action: Option<String>,
    object: String,
    record: Uuid,
}

impl Failure {
    pub fn of(instance: &Instance) -> Self {
        Self {
            workflow: instance.workflow_id,
            labels: instance.labels.clone(),
            instance: Some(instance.id),
            action: None,
            object: instance.object.clone(),
            record: instance.record_id,
        }
    }

    /// That of an action that is done during its step.
    pub fn during(instance: &Instance, action: &Action) -> Self {
        Self {
            action: Some(action.key.clone()),
            ..Self::of(instance)
        }
    }

    fn to_start(workflow: &Workflow, record: Uuid) -> Self {
        Self {
            workflow: workflow.id,
            labels: workflow.labels.clone(),
            instance: None,
            action: None,
            object: workflow.object.clone(),
            record,
        }
    }

    /// Ends what began at the savepoint. If an action refused, nothing of it stays but
    /// why, on the record: the other workflows and the next events go on. Whatever else
    /// fails is tried again later. Gives back whether something came of the event.
    pub async fn told(&self, tx: &mut TenantTx, done: Result<bool>, cause: &Cause) -> Result<bool> {
        let error = match done {
            Ok(done) => {
                point(tx, "RELEASE SAVEPOINT advancing").await?;
                return Ok(done);
            }
            Err(error) => error,
        };
        let is = |reason: &Value| reason == "action_failed" || reason == "workflow_loop";
        let reason = error
            .reason()
            .filter(|reason| reason.get("reason").is_some_and(is));
        let Some(reason) = reason.cloned() else {
            return Err(error);
        };
        point(tx, "ROLLBACK TO SAVEPOINT advancing").await?;
        point(tx, "RELEASE SAVEPOINT advancing").await?;
        self.replace(tx).await?;
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO workflows.failures
                 (id, workflow_id, instance_id, object, record_id, labels, by, reason, about,
                  failed_at, operation_id, event_id, action, person_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
        )
        .bind(id)
        .bind(self.workflow)
        .bind(self.instance)
        .bind(&self.object)
        .bind(self.record)
        .bind(Json(&self.labels))
        .bind(Json(&cause.by))
        .bind(Json(reason))
        .bind(Json(&cause.about))
        .bind(cause.at)
        .bind(cause.operation)
        .bind(cause.sent.as_ref().map(|sent| sent.id))
        .bind(&self.action)
        .bind(cause.person)
        .execute(tx.conn())
        .await?;
        events::record_about(tx, FAILED, id, &[(&self.object, self.record)]).await?;
        Ok(true)
    }

    /// It went through since, or fails otherwise.
    pub async fn replace(&self, tx: &mut TenantTx) -> Result<()> {
        sqlx::query(
            "DELETE FROM workflows.failures
             WHERE record_id = $1 AND object = $2 AND workflow_id = $3
                 AND instance_id IS NOT DISTINCT FROM $4 AND action IS NOT DISTINCT FROM $5",
        )
        .bind(self.record)
        .bind(&self.object)
        .bind(self.workflow)
        .bind(self.instance)
        .bind(&self.action)
        .execute(tx.conn())
        .await?;
        Ok(())
    }

    /// The record started or left its step: whatever failed there is over.
    pub async fn clear(&self, tx: &mut TenantTx) -> Result<()> {
        sqlx::query(
            "DELETE FROM workflows.failures
             WHERE record_id = $1 AND object = $2 AND workflow_id = $3
                 AND instance_id IS NOT DISTINCT FROM $4",
        )
        .bind(self.record)
        .bind(&self.object)
        .bind(self.workflow)
        .bind(self.instance)
        .execute(tx.conn())
        .await?;
        Ok(())
    }
}

/// Refuses to go on when a workflow answers itself without end: this event comes from a
/// step that it already went to several times in a row, for this record or for those that
/// it had made. `to`: the step where it would go again.
async fn check_rounds(tx: &mut TenantTx, workflow: Uuid, to: &Step) -> Result<()> {
    let again = |link: &Link| link.of == workflow && link.step.as_ref() == Some(&to.key);
    match rounds(tx, workflow, again).await? {
        Some(with) => Err(Error::conflict(Reason::WorkflowLoop {
            to: to.labels.clone(),
            with,
        })),
        None => Ok(()),
    }
}

/// What the chain of events that leads here went through: a workflow that advanced, or an
/// automation that started.
pub struct Link {
    /// Id of the workflow, or of the automation.
    pub of: Uuid,
    /// The step where the record went then. None for an automation.
    pub step: Option<String>,
}

/// Whether what has this id already did the same too many times in this chain. Then gives
/// the names of the others that it went through since the last time, in order.
pub async fn rounds(
    tx: &mut TenantTx,
    itself: Uuid,
    again: impl Fn(&Link) -> bool,
) -> Result<Option<Vec<Labels>>> {
    let kinds = [STARTED, ADVANCED, FORCED, RUN_STARTED].map(|kind| kind.name());
    let chain = events::chain(tx, &kinds).await?;
    if chain.len() < MAX_ROUNDS {
        return Ok(None);
    }
    type Row = (
        Uuid,
        Uuid,
        Json<Labels>,
        Option<String>,
        Option<Json<Vec<Passed>>>,
    );
    let found: Vec<Row> = sqlx::query_as(
        "SELECT i.id, v.workflow_id, v.labels, i.step, i.passed
         FROM workflows.instances i JOIN workflows.versions v ON v.id = i.version_id
         WHERE i.id = ANY ($1)
         UNION ALL
         SELECT id, automation_id, labels, NULL, NULL FROM workflows.runs WHERE id = ANY ($1)",
    )
    .bind(&chain)
    .fetch_all(tx.conn())
    .await?;
    let mut told: HashMap<Uuid, usize> = HashMap::new();
    let mut rounds = 0;
    // The other ones that it went through since it was last there, the latest first.
    let mut with: Vec<(Uuid, Labels)> = Vec::new();
    for id in &chain {
        let before = told.entry(*id).or_default();
        let one = found.iter().find(|(one, ..)| one == id);
        if let Some((_, other, Json(labels), step, passed)) = one {
            let passed = passed.iter().flat_map(|Json(passed)| passed.iter().rev());
            let mut steps = step.iter().chain(passed.map(|one| &one.step));
            let link = Link {
                of: *other,
                step: steps.nth(*before).cloned(),
            };
            if *other == itself {
                rounds += usize::from(again(&link));
            } else if rounds == 0 && !with.iter().any(|(known, _)| known == other) {
                with.push((*other, labels.clone()));
            }
        }
        *before += 1;
    }
    let with = with.into_iter().rev().map(|(_, labels)| labels);
    Ok((rounds >= MAX_ROUNDS).then(|| with.collect()))
}

/// What an event is called today. One that the tenant made says it itself.
fn told(catalogue: &Catalogue, event: &Occurrence) -> Option<By> {
    let name = event.name.as_str();
    if crm_schemas::key_of(name).is_some() {
        let sent = SentEvent::deserialize(event.data.as_ref()?).ok()?;
        return Some(By::Event {
            name: name.to_owned(),
            object: sent.module.labels,
            labels: sent.labels,
            from: None,
            record: None,
        });
    }
    let (object, event) = store::heard(catalogue).find(|(_, event)| event.name() == name)?;
    Some(By::Event {
        name: name.to_owned(),
        object: object.names.into(),
        labels: event.names().into(),
        from: None,
        record: None,
    })
}

/// What a record follows and has not finished.
pub async fn open(tx: &mut TenantTx, object: &str, record: Uuid) -> Result<Vec<Instance>> {
    let sql = format!(
        "{FOUND} WHERE i.object = $1 AND i.record_id = $2 AND i.ended_at IS NULL
         ORDER BY i.id FOR UPDATE OF i"
    );
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(object).bind(record);
    Ok(found.fetch_all(tx.conn()).await?)
}

/// The same, only to look at it: nothing else waits for whoever does.
pub async fn standing_there(
    tx: &mut TenantTx,
    object: &str,
    record: Uuid,
) -> Result<Vec<Instance>> {
    let sql = format!(
        "{FOUND} WHERE i.object = $1 AND i.record_id = $2 AND i.ended_at IS NULL ORDER BY i.id"
    );
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(object).bind(record);
    Ok(found.fetch_all(tx.conn()).await?)
}

/// One that is not over, by its id.
pub async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Option<Instance>> {
    let sql = format!("{FOUND} WHERE i.id = $1 AND i.ended_at IS NULL FOR UPDATE OF i");
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(id);
    Ok(found.fetch_optional(tx.conn()).await?)
}

/// An event, for a record.
pub struct News<'a> {
    event: &'a str,
    /// The information of the record that changed, with their values before and after.
    fields: Fields,
    /// It names the record itself.
    is_about: bool,
    arrived: &'a Arrived<'a>,
    /// Where it leads. None if it is known to lead to this record.
    reached: Option<&'a [Reach]>,
}

/// Values before and after, by key of information.
type Fields = HashMap<String, [Vec<String>; 2]>;

/// What an event comes from.
struct Arrived<'a> {
    arrival: Arrival<'a>,
    /// That record, as the history tells it.
    record: Option<Made>,
    /// What changed in it.
    fields: Fields,
}

impl<'a> Arrived<'a> {
    fn new(catalogue: &Catalogue, arrival: Arrival<'a>, changes: &[events::Change]) -> Self {
        let from = arrival.from;
        let kind = from.and_then(|(object, id)| Some((catalogue.record(object).ok()?, id)));
        let fields = from.map(|(object, id)| fields_of(catalogue, object, id, changes));
        Self {
            arrival,
            record: kind.map(|(kind, id)| Made::new(kind, id)),
            fields: fields.unwrap_or_default(),
        }
    }
}

/// What has a record advance.
#[derive(Clone, Copy)]
pub enum Has<'a> {
    Happened(&'a News<'a>),
    /// Rank of one of the cases of the button.
    Pressed(usize),
    /// Rank of a transition that waits for nothing any more.
    Settled(usize),
    /// The same, whatever it waits for.
    Forced(usize),
    /// Its step expired.
    Expired,
}

impl News<'_> {
    /// Whether it has this record take this way: it is about it, or leads to it, and tells
    /// the change that is waited for.
    fn has_take(&self, way: &Transition, record: (&str, Uuid)) -> bool {
        let is_there = match (way.aims(), self.reached) {
            (false, _) => self.is_about,
            (true, Some(reached)) => reached.iter().any(|one| one.leads(way, record)),
            (true, None) => true,
        };
        let fields = match way.source() {
            Some(_) => &self.arrived.fields,
            None => &self.fields,
        };
        way.event.as_deref() == Some(self.event)
            && is_there
            && way.change.as_ref().is_none_or(|one| tells(fields, one))
    }
}

/// Whether this is what changed.
fn tells(fields: &Fields, change: &Change) -> bool {
    let Some([before, after]) = fields.get(&change.field) else {
        return false;
    };
    // One of several values goes away, or comes.
    let left = |value: &String| before.contains(value) && !after.contains(value);
    let came = |value: &String| after.contains(value) && !before.contains(value);
    change.from.as_ref().is_none_or(|one| left(&plain(one)))
        && change.to.as_ref().is_none_or(|one| came(&plain(one)))
}

/// A value, to compare it whatever the way it is written.
fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.trim().to_lowercase(),
        Value::Number(number) => number.as_f64().unwrap_or_default().to_string(),
        other => other.to_string(),
    }
}

/// What an operation changed in a record, by key of information.
fn fields_of(catalogue: &Catalogue, object: &str, id: Uuid, changes: &[events::Change]) -> Fields {
    let mut found = Fields::new();
    let Ok(record) = catalogue.record(object) else {
        return found;
    };
    let mut own = changes
        .iter()
        .filter(|change| change.row_id == id && change.table_name == record.object.table);
    // The same row can be written several times.
    let Some(first) = own.next() else {
        return found;
    };
    let last = own.next_back().unwrap_or(first);
    for one in catalogue.all_of(object) {
        let Some(column) = store::changing(catalogue, object, &one.key).and(one.told_in()) else {
            continue;
        };
        let told = |row: &Option<Value>| -> Vec<String> {
            let mut values = match row.as_ref().and_then(|row| row.get(column)) {
                None | Some(Value::Null) => Vec::new(),
                Some(Value::Array(values)) => values.iter().map(plain).collect(),
                Some(value) => vec![plain(value)],
            };
            values.sort();
            values
        };
        let [before, after] = [told(&first.before), told(&last.after)];
        if before != after {
            found.insert(one.key.clone(), [before, after]);
        }
    }
    found
}

/// Whether the conditions of one of the starts with this event are met.
pub async fn starts(
    tx: &mut TenantTx,
    ctx: &Context,
    catalogue: &Catalogue,
    workflow: &Workflow,
    news: &News<'_>,
    record: Uuid,
) -> Result<bool> {
    let known = Known {
        object: &workflow.object,
        record,
        sent: None,
        arrived: None,
    };
    let starts = workflow.definition.starts.iter();
    for start in starts.filter(|one| {
        let change = one.change.as_ref();
        one.event == news.event && change.is_none_or(|one| tells(&news.fields, one))
    }) {
        if known
            .meets(tx, ctx, catalogue, start.guard.as_deref())
            .await?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

pub async fn now(tx: &mut TenantTx) -> Result<DateTime<Utc>> {
    Ok(sqlx::query_scalar("SELECT now()")
        .fetch_one(tx.conn())
        .await?)
}

/// Puts a record at the first step, unless it follows this workflow already and that
/// is not allowed twice at once: then its history says so. Gives whether it started. `at`:
/// when it happened, which is a moment ago.
async fn start(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    workflow: Workflow,
    record: Uuid,
    cause: &Cause,
) -> Result<bool> {
    let (by, at) = (cause.by.clone(), cause.at);
    let object = workflow.object.clone();
    let about: &[(&str, Uuid)] = &[(&object, record)];
    let known = match workflow.definition.multiple {
        true => None,
        false => in_progress_at(tx, &workflow, record, at).await?,
    };
    if let Some(known) = known {
        let refused = Passage {
            to: known.step()?.labels.clone(),
            workflow: known.labels,
            from: None,
            by,
            guard: None,
            at,
            made: None,
            sent_events: None,
            kept: None,
            chosen: None,
            computed: None,
            dropped: 0,
        };
        sqlx::query("UPDATE workflows.instances SET last = $2 WHERE id = $1")
            .bind(known.id)
            .bind(Json(refused))
            .execute(tx.conn())
            .await?;
        events::record_about(tx, START_REFUSED, known.id, about).await?;
        return Ok(false);
    }
    let moved = engine::start(&workflow.definition)?;
    let step = workflow.definition.step(&moved.to);
    let step = step.ok_or_else(|| Error::Internal("no first step".to_owned()))?;
    if !moved.actions.is_empty() {
        check_rounds(tx, workflow.id, step).await?;
    }
    let passage = Passage {
        workflow: workflow.labels.clone(),
        from: None,
        to: step.labels.clone(),
        by,
        guard: None,
        at,
        made: None,
        sent_events: None,
        kept: None,
        chosen: None,
        computed: None,
        dropped: 0,
    };
    let id = Uuid::now_v7();
    let version = version_of(tx, &workflow).await?;
    sqlx::query(
        "INSERT INTO workflows.instances
             (id, version_id, object, record_id, step, started_at, entered_at, arrived_at,
              ended_at, last, event_id, person_id)
         VALUES ($1, $2, $3, $4, $5, $6, $6, $6, $7, $8, $9, $10)",
    )
    .bind(id)
    .bind(version)
    .bind(&object)
    .bind(record)
    .bind(&step.key)
    .bind(at)
    .bind(step.is_end().then_some(at))
    .bind(Json(passage))
    .bind(cause.sent.as_ref().map(|sent| sent.id))
    .bind(cause.person)
    .execute(tx.conn())
    .await?;
    Failure::to_start(&workflow, record).clear(tx).await?;
    let followed = timing::Followed {
        instance: id,
        object: &object,
        record,
    };
    timing::enter(tx, followed, step, at).await?;
    events::record_about(tx, STARTED, id, about).await?;
    let going = Going {
        catalogue,
        instance: id,
        module: &workflow.module,
        sender: Sender {
            workflow: workflow.labels.clone(),
            to: Some(step.labels.clone()),
        },
        object: &object,
        record,
        definition: &workflow.definition,
        from: None,
        to: step,
        at,
        about: &cause.about,
        sent: cause.sent.as_ref(),
        arrived: cause.sent.as_ref(),
        person: cause.person,
        settling: cause.settling.as_ref(),
    };
    acting::act(tx, &going, &moved, &mut AllMade::new()).await?;
    Ok(true)
}

/// The one of this workflow that was in progress when something happened, even if a
/// button ended it since.
async fn in_progress_at(
    tx: &mut TenantTx,
    workflow: &Workflow,
    record: Uuid,
    at: DateTime<Utc>,
) -> Result<Option<Instance>> {
    let sql = format!(
        "{FOUND} WHERE i.object = $1 AND i.record_id = $2 AND v.workflow_id = $3
             AND (i.ended_at IS NULL OR i.ended_at > $4)
         ORDER BY i.id DESC LIMIT 1 FOR UPDATE OF i"
    );
    let found = sqlx::query_as(AssertSqlSafe(sql))
        .bind(&workflow.object)
        .bind(record)
        .bind(workflow.id)
        .bind(at);
    Ok(found.fetch_optional(tx.conn()).await?)
}

/// The version of a workflow that a record starts to follow, kept as it is now.
pub async fn version_of(tx: &mut TenantTx, workflow: &Workflow) -> Result<Uuid> {
    let Workflow {
        id,
        module,
        key,
        labels,
        object,
        version,
        definition,
        // Where its steps are drawn changes nothing for a record.
        places: _,
    } = workflow;
    // Two copies of a tenant can have made different ones with the same number.
    let known: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM workflows.versions
         WHERE workflow_id = $1 AND number = $2 AND labels = $3 AND definition = $4
             AND (module, key, object) = ($5, $6, $7)
         LIMIT 1",
    )
    .bind(id)
    .bind(version)
    .bind(Json(labels))
    .bind(Json(definition))
    .bind(module)
    .bind(key)
    .bind(object)
    .fetch_optional(tx.conn())
    .await?;
    if let Some(known) = known {
        return Ok(known);
    }
    let kept = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO workflows.versions
             (id, workflow_id, number, labels, definition, module, key, object)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(kept)
    .bind(id)
    .bind(version)
    .bind(Json(labels))
    .bind(Json(definition))
    .bind(module)
    .bind(key)
    .bind(object)
    .execute(tx.conn())
    .await?;
    Ok(kept)
}

/// Has a record advance, if this leads anywhere from its step. It is locked.
pub async fn advance(
    tx: &mut TenantTx,
    ctx: &Context,
    catalogue: &Catalogue,
    instance: Instance,
    has: Has<'_>,
    cause: &Cause,
) -> Result<bool> {
    let at = cause.at;
    let from = instance.step()?;
    let sent = origin::of(tx, instance.event_id).await?;
    let known = instance.known(sent.as_ref());
    let mut met = Vec::new();
    let cases = match has {
        Has::Pressed(rank) => from.cases(rank),
        _ => Vec::new(),
    };
    for (rank, transition) in from.transitions.iter().enumerate() {
        let concerned = match has {
            Has::Happened(news) => {
                news.has_take(transition, (&instance.object, instance.record_id))
            }
            Has::Pressed(_) => cases.contains(&rank),
            // This was looked at.
            Has::Settled(ready) | Has::Forced(ready) => {
                met.extend((rank == ready).then_some(rank));
                false
            }
            Has::Expired => false,
        };
        let guard = transition.guard.as_deref();
        let arrived = match has {
            Has::Happened(news) => Some((transition, news.arrived.arrival)),
            _ => None,
        };
        let known = Known { arrived, ..known };
        if !concerned || !known.meets(tx, ctx, catalogue, guard).await? {
            continue;
        }
        let ready = match &transition.records {
            Some(records) => counting::is_met(tx, instance.id, records).await?,
            None => true,
        };
        // The first one is taken.
        if ready {
            met.push(rank);
            break;
        }
    }
    let taken = met.first().and_then(|rank| from.transitions.get(*rank));
    if taken.is_none() && !matches!(has, Has::Expired) {
        return Ok(false);
    }
    let guard = taken
        .and_then(|taken| taken.guard.clone())
        .filter(|_| !matches!(has, Has::Forced(_)));
    let guard = match guard {
        Some(key) => {
            let keys = [key];
            let guards = Conditions::load(tx, ctx, catalogue, &keys, 1).await?;
            guards.labels(&keys[0]).cloned()
        }
        None => None,
    };
    let (definition, step) = (&instance.definition, instance.step.as_str());
    let by = |trigger| engine::advance(definition, step, trigger, &met);
    let moved = match has {
        Has::Happened(news) => by(Trigger::Event(news.event)),
        Has::Pressed(rank) => by(Trigger::Button(rank)),
        Has::Settled(_) => by(Trigger::Records),
        Has::Expired => by(Trigger::Expired),
        Has::Forced(rank) => engine::force(definition, step, rank),
    }?;
    let Some(moved) = moved else {
        return Ok(false);
    };
    let to = instance.definition.step(&moved.to);
    let to = to.ok_or_else(|| Error::Internal(format!("no step {}", moved.to)))?;
    // Without any action, only what goes on by itself can go round.
    if !moved.actions.is_empty() || matches!(has, Has::Settled(_)) {
        check_rounds(tx, instance.workflow_id, to).await?;
    }
    let mut made = instance.made_at(to);
    let mut passed = instance.passed.clone();
    passed.push(Passed {
        step: instance.step.clone(),
        entered_at: instance.entered_at,
        left_at: at,
        version: None,
        answers: cause.answers,
    });
    let passage = Passage {
        workflow: instance.labels.clone(),
        from: Some(from.labels.clone()),
        to: to.labels.clone(),
        by: through(&cause.by, has, taken, instance.record_id),
        guard,
        at,
        made: None,
        sent_events: None,
        kept: None,
        chosen: None,
        computed: None,
        dropped: timing::leave(tx, instance.id, instance.record_id).await?,
    };
    sqlx::query(
        "UPDATE workflows.instances
         SET step = $2, passed = $3, entered_at = $4, arrived_at = $4, late_at = NULL,
             ended_at = $5, last = $6, made = $7, person_id = $8
         WHERE id = $1",
    )
    .bind(instance.id)
    .bind(&to.key)
    .bind(Json(passed))
    .bind(at)
    .bind(to.is_end().then_some(at))
    .bind(Json(passage))
    .bind(Json(&made))
    .bind(cause.person)
    .execute(tx.conn())
    .await?;
    let about: &[(&str, Uuid)] = &[(&instance.object, instance.record_id)];
    Failure::of(&instance).clear(tx).await?;
    let followed = timing::Followed {
        instance: instance.id,
        object: &instance.object,
        record: instance.record_id,
    };
    timing::enter(tx, followed, to, at).await?;
    let event = match has {
        Has::Forced(_) => FORCED,
        _ => ADVANCED,
    };
    events::record_about(tx, event, instance.id, about).await?;
    let going = Going {
        catalogue,
        instance: instance.id,
        module: &instance.module,
        sender: Sender {
            workflow: instance.labels.clone(),
            to: Some(to.labels.clone()),
        },
        object: &instance.object,
        record: instance.record_id,
        definition: &instance.definition,
        from: Some((from, instance.entered_at)),
        to,
        at,
        about: &cause.about,
        sent: sent.as_ref(),
        arrived: cause.sent.as_ref(),
        person: cause.person,
        settling: cause.settling.as_ref(),
    };
    acting::act(tx, &going, &moved, &mut made).await?;
    Ok(true)
}

/// What had a record advance, with the one that the event comes from if it is another one.
fn through(by: &By, has: Has<'_>, way: Option<&Transition>, itself: Uuid) -> By {
    let mut by = by.clone();
    if let (By::Event { record, .. }, Has::Happened(news)) = (&mut by, has) {
        let from = news.arrived.record.as_ref();
        *record = from
            .filter(|one| way.is_some_and(Transition::aims) && one.id != itself)
            .cloned();
    }
    by
}

/// Where a record is in the workflows that it follows.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "FollowedWorkflows")]
pub struct Followed {
    /// Something just happened to the record, and may have it start or advance.
    waiting: bool,
    /// In progress, then the last one that ended of each other workflow.
    pub workflows: Vec<InstanceView>,
    /// What an event would have done, if an action had not refused. The latest first.
    pub failures: Vec<FailureView>,
    /// The outside services that its passages call, as long as they did not answer.
    pub calls: Vec<CallView>,
}

#[derive(Debug, sqlx::FromRow, Serialize, TS)]
#[ts(export, rename = "WorkflowFailure")]
pub struct FailureView {
    pub id: Uuid,
    /// To try again. None for whoever cannot change the record.
    #[sqlx(skip)]
    #[ts(as = "Option<ScreenAction>")]
    pub retry: Option<Deed>,
    /// The one in progress that did not advance. None if the workflow did not start.
    instance_id: Option<Uuid>,
    /// Name of the workflow.
    #[sqlx(json)]
    labels: Labels,
    #[sqlx(json)]
    by: By,
    /// As an error tells it.
    reason: Value,
    failed_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "FollowedWorkflow")]
pub struct InstanceView {
    pub id: Uuid,
    pub labels: Labels,
    pub version: i32,
    pub started_at: DateTime<Utc>,
    pub entered_at: DateTime<Utc>,
    /// Since when it is at its step, whatever the version that it followed there.
    pub arrived_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    /// Key of the step where it is.
    pub step: String,
    pub steps: Vec<StepView>,
    /// Those that it left in another version, when the steps of this one do not show them.
    former: Vec<StepView>,
    /// Each time that it was at a step, in order.
    pub stays: Vec<Stay>,
    /// How long it is normal to stay where it is. None if nothing says it, or for an archived
    /// record.
    pub limit: Option<Limit>,
    /// Those that the person can press. None on an archived record.
    pub buttons: Vec<ButtonView>,
    /// The ways out that the person can force.
    pub forced: Vec<WayView>,
    /// The version of today, if the person can have the record follow it.
    moves_to: Option<i32>,
    /// To have it do so.
    #[ts(as = "Option<ScreenAction>")]
    pub change_version: Option<Deed>,
    /// When it leaves this step by itself. None for an archived record, that stays there.
    expires: Option<Expires>,
    /// What this step is still to do by itself, in order. The same.
    planned: Vec<Planned>,
    /// What people read as long as an event would do nothing.
    waits_for: Vec<Labels>,
    /// What the ways out of this step expect of the records of the workflow.
    pub records: Vec<Counted>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "FollowedStep")]
pub struct StepView {
    pub key: String,
    pub labels: Labels,
    pub fields: Vec<String>,
    /// When it was left last. None if it never was.
    pub left_at: Option<DateTime<Utc>>,
    /// The version that it was in then, if these fields are those of another one.
    pub version: Option<i32>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "FollowedButton")]
pub struct ButtonView {
    /// Whether it does something now is not in it: see `met`.
    #[ts(as = "ScreenAction")]
    pub action: Deed,
    /// Its rank at this step, to give back: that of its first case, if it has several.
    #[ts(type = "number")]
    transition: usize,
    labels: Labels,
    pub confirm: bool,
    /// What it asks then, about this record.
    pub question: Option<String>,
    /// The fields that it has the person fill in first, and what they have then.
    #[ts(as = "Vec<Field>")]
    pub asks: Vec<Field>,
    pub start: Values,
    /// Whether it does something now, or may once it is given what it asks for. It is looked
    /// at again when it is pressed: the record may change until then.
    pub met: bool,
    pub otherwise: Option<Labels>,
}

/// The type of a record that the person can see, and whether it is archived.
pub async fn seen(
    tx: &mut TenantTx,
    object: &str,
    id: Uuid,
) -> Result<(Catalogue, RecordType, bool)> {
    let catalogue = Catalogue::load(tx).await?;
    let record = catalogue
        .record(object)
        .map_err(|_| Error::NotFound)?
        .clone();
    tx.context().require(record.table.read)?;
    let archived = is_archived(tx, &catalogue, &record, id).await?;
    let archived = archived.ok_or(Error::NotFound)?;
    Ok((catalogue, record, archived))
}

pub async fn followed(tx: &mut TenantTx, object: &str, record: Uuid) -> Result<Followed> {
    let (catalogue, kind, archived) = seen(tx, object, record).await?;
    let ctx = tx.context().clone();
    let here = (!archived).then_some((&catalogue, &kind));
    // Before reading them: what is handled meanwhile is not missed.
    let waiting = events::is_waiting(tx, ADVANCING, record).await?;
    let sql = format!(
        "{FOUND} WHERE i.object = $1 AND i.record_id = $2
         ORDER BY i.ended_at DESC NULLS FIRST, i.id"
    );
    let all: Vec<Instance> = sqlx::query_as(AssertSqlSafe(sql))
        .bind(object)
        .bind(record)
        .fetch_all(tx.conn())
        .await?;
    // Only an administrator has a record follow another version.
    let moves = ctx.allows(Permission::Admin) && !archived;
    let now = store::all(tx).await?;
    let pause = deeds::pause(tx).await?;
    let changes = !archived && kind.write.is_some_and(|write| ctx.allows(write));
    let mut known = HashSet::new();
    let mut workflows = Vec::new();
    for one in all {
        let first = known.insert(one.workflow_id);
        if first || one.ended_at.is_none() {
            workflows.push(view(tx, &ctx, one, here, (&now, moves), pause.as_ref()).await?);
        }
    }
    let mut failures: Vec<FailureView> = sqlx::query_as(
        "SELECT id, instance_id, labels, by, reason, failed_at FROM workflows.failures
         WHERE object = $1 AND record_id = $2 ORDER BY failed_at DESC, id DESC",
    )
    .bind(object)
    .bind(record)
    .fetch_all(tx.conn())
    .await?;
    let mut calls = calling::waiting(tx, object, record).await?;
    if changes {
        for one in &mut failures {
            one.retry = Some(does::retry(one.id, &one.labels, pause.as_ref()));
        }
        for one in &mut calls {
            one.offer_again(pause.as_ref());
        }
    }
    Ok(Followed {
        waiting,
        workflows,
        failures,
        calls,
    })
}

/// `here`: the type of the record, unless it is archived. `now`: the workflows as they are
/// today. `moves`: whether the person can have the record follow them.
async fn view(
    tx: &mut TenantTx,
    ctx: &Context,
    one: Instance,
    here: Option<(&Catalogue, &RecordType)>,
    (now, moves): (&[Workflow], bool),
    pause: Option<&Common>,
) -> Result<InstanceView> {
    let changes = here.is_some_and(|(_, kind)| kind.write.is_some_and(|one| ctx.allows(one)));
    let sent = match here {
        Some(_) => origin::of(tx, one.event_id).await?,
        None => None,
    };
    let known = one.known(sent.as_ref());
    let (mut buttons, mut waits_for, mut records) = (Vec::new(), Vec::new(), Vec::new());
    let step = one.step()?;
    // What an event without effect would tell, by rank of its first case, unless it has some.
    let mut told: BTreeMap<usize, Option<Vec<Labels>>> = BTreeMap::new();
    for (transition, by) in step.transitions.iter().enumerate() {
        let mut ready = true;
        if let Some(expected) = &by.records {
            let mut counted = counting::look(tx, one.id, transition, expected).await?;
            if changes && counted.can_add && one.ended_at.is_none() {
                let about = (one.id, one.step.as_str(), transition);
                counted.add = Some(does::add(about, &counted.one, pause));
            }
            ready = counted.is_met;
            records.push(counted);
        }
        let shown = here.filter(|(_, kind)| match &by.button {
            Some(button) => crm_filling::may_press(ctx, kind, &button.roles),
            None => changes,
        });
        if let Some((catalogue, kind)) = shown {
            let guard = by.guard.as_deref();
            let to_come = origin::is_to_come(tx, catalogue, &one.object, by).await?;
            let met = ready && (to_come || known.meets(tx, ctx, catalogue, guard).await?);
            let otherwise = by.otherwise.clone().filter(|_| !met);
            let lead = step.lead(transition);
            match &by.button {
                Some(_) if lead != transition => {
                    let mut known = buttons.iter_mut();
                    let known = known.find(|one: &&mut ButtonView| one.transition == lead);
                    if let Some(known) = known.filter(|_| met) {
                        known.met = true;
                        known.otherwise = None;
                    }
                }
                Some(button) => {
                    let asking::Asks { fields, start } =
                        asking::asks(tx, kind, one.record_id, button).await?;
                    // The answers may change what its guards say.
                    let met = met || !fields.is_empty();
                    let (object, id) = (one.object.as_str(), one.record_id);
                    let question = &button.question;
                    let about = (one.id, one.step.as_str(), transition);
                    buttons.push(ButtonView {
                        action: does::press(about, &button.labels, pause),
                        transition,
                        labels: button.labels.clone(),
                        confirm: button.confirm,
                        question: crm_filling::written(tx, catalogue, object, id, question).await?,
                        asks: fields,
                        start,
                        met,
                        otherwise: otherwise.filter(|_| !met),
                    });
                }
                None => {
                    let told = told.entry(lead).or_insert_with(|| Some(Vec::new()));
                    // Nobody knows yet what will change, nor what the event will say.
                    if met && by.change.is_none() && !to_come {
                        *told = None;
                    } else if let Some(told) = told {
                        told.extend(otherwise);
                    }
                }
            }
        }
    }
    for one in told.into_values().flatten().flatten() {
        if !waits_for.contains(&one) {
            waits_for.push(one);
        }
    }
    let forced = match here {
        Some(here) => forcing::ways(tx, ctx, here, &one, (&records, pause)).await?,
        None => Vec::new(),
    };
    let expires = match here {
        Some(_) => timing::expires(tx, one.id, &one.definition, step).await?,
        None => None,
    };
    let planned = match here {
        Some((catalogue, _)) => timing::planned(tx, catalogue, &one, step).await?,
        None => Vec::new(),
    };
    let versions = moving::former(tx, &one.passed).await?;
    let (steps, former) = moving::trail(&one.definition, &one.step, &one.passed, &versions);
    let moves_to = moving::target(&one, now).filter(|_| moves);
    let today = now.iter().find(|workflow| workflow.id == one.workflow_id);
    let limit = match here {
        Some(_) => stays::limit(tx, &one, today).await?,
        None => None,
    };
    Ok(InstanceView {
        id: one.id,
        stays: stays::stays(&one, &versions),
        limit,
        steps,
        former,
        forced,
        moves_to,
        change_version: moves_to.map(|version| does::change_version(one.id, version, pause)),
        labels: one.labels,
        version: one.number,
        started_at: one.started_at,
        entered_at: one.entered_at,
        arrived_at: one.arrived_at,
        ended_at: one.ended_at,
        step: one.step,
        buttons,
        expires,
        planned,
        waits_for,
        records,
    })
}

/// A button of the step that the person sees.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowPress")]
pub struct Press {
    /// Key of this step: nothing happens if the record left it.
    pub step: String,
    /// When it entered it: it may have come back since.
    pub entered_at: DateTime<Utc>,
    #[ts(type = "number")]
    pub transition: usize,
    /// What it asks for, by key of field. What is not given stays as it opened.
    #[serde(default)]
    #[ts(as = "Option<Values>", optional)]
    pub values: Values,
    /// Nothing is done as long as they did not see what becomes of the records that it finds
    /// or makes: what it refuses then tells them. Otherwise it only uses those that are the
    /// same one without any doubt.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub ask: bool,
    /// What they chose once they saw them, by key of action. One that is missing is asked for
    /// again if the CRM cannot tell.
    #[serde(default)]
    #[ts(optional)]
    pub settled: Option<BTreeMap<String, Settled>>,
}

/// Refuses whoever cannot change a record, and one that is archived.
async fn changed(tx: &mut TenantTx, object: &str, record: Uuid) -> Result<Catalogue> {
    let (catalogue, kind, archived) = seen(tx, object, record).await?;
    match kind.write {
        Some(write) => tx.context().require(write)?,
        None => return Err(Error::NotFound),
    }
    match archived {
        true => Err(Error::conflict(Reason::FollowedArchived)),
        false => Ok(catalogue),
    }
}

/// The type of the record that is in a workflow, and its id.
async fn place_of(tx: &mut TenantTx, instance: Uuid) -> Result<(String, Uuid)> {
    let sql = "SELECT object, record_id FROM workflows.instances WHERE id = $1";
    let place = sqlx::query_as(sql).bind(instance);
    place
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)
}

/// A record in a workflow that is not over, for someone who sees it, with its type.
/// Nobody else has it advance until the end of the transaction.
pub async fn open_one(tx: &mut TenantTx, id: Uuid) -> Result<(Catalogue, RecordType, Instance)> {
    let (object, record) = place_of(tx, id).await?;
    // Nothing tells that it exists to whoever does not see the record.
    lock(tx, record).await?;
    let (catalogue, kind, archived) = seen(tx, &object, record).await?;
    if archived {
        return Err(Error::conflict(Reason::FollowedArchived));
    }
    let mut open = open(tx, &object, record).await?.into_iter();
    let one = open.find(|one| one.id == id);
    let one = one.ok_or_else(|| Error::conflict(Reason::StepChanged { step: None }))?;
    Ok((catalogue, kind, one))
}

/// The same, still at the step that was shown.
pub async fn standing(
    tx: &mut TenantTx,
    id: Uuid,
    step: &str,
    entered_at: DateTime<Utc>,
) -> Result<(Catalogue, RecordType, Instance)> {
    let found = open_one(tx, id).await?;
    match found.2.step == step && found.2.entered_at == entered_at {
        true => Ok(found),
        false => {
            let step = Some(found.2.step()?.labels.clone());
            Err(Error::conflict(Reason::StepChanged { step }))
        }
    }
}

/// Someone presses a button. Only once: a second one finds the record elsewhere.
pub async fn press(tx: &mut TenantTx, id: Uuid, press: Press) -> Result<()> {
    let (catalogue, kind, one) = standing(tx, id, &press.step, press.entered_at).await?;
    let ctx = tx.context().clone();
    let pressed = one.step()?.transitions.get(press.transition);
    let pressed = pressed.ok_or_else(|| Error::conflict(Common::RecordChanged))?;
    let button = pressed.button.as_ref().ok_or(Error::NotFound)?;
    crm_filling::check_press(&ctx, &kind, &button.roles)?;
    let labels = button.labels.clone();
    let otherwise = pressed.otherwise.clone();
    let asks = asking::asks(tx, &kind, one.record_id, button).await?;
    // Before the guards look at the record. All of it is undone if they refuse.
    let answers = asking::answer(tx, &kind, one.record_id, &asks, &press.values).await?;
    let has = Has::Pressed(press.transition);
    let cause = Cause {
        by: By::Button { labels },
        at: now(tx).await?,
        about: Vec::new(),
        operation: None,
        sent: None,
        event: None,
        person: auth::someone(tx).await?,
        answers,
        settling: Some(Settling::new(ctx.clone(), press.ask, press.settled)),
    };
    match advance(tx, &ctx, &catalogue, one, has, &cause).await? {
        true => Ok(()),
        false => Err(Error::conflict(Reason::ConditionUnmet { otherwise })),
    }
}

/// A record that someone adds to those of a workflow.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowRecordInput")]
pub struct Added {
    /// Its type.
    pub object: String,
    pub id: Uuid,
}

/// The workflow counts one more record: the next steps can wait for it. Only of a type
/// that one of them expects, and only as long as it is in progress.
pub async fn add_record(tx: &mut TenantTx, id: Uuid, added: Added) -> Result<()> {
    let (object, record) = place_of(tx, id).await?;
    lock(tx, record).await?;
    let catalogue = changed(tx, &object, record).await?;
    let mut open = open(tx, &object, record).await?.into_iter();
    let one = open.find(|one| one.id == id);
    let one = one.ok_or_else(|| Error::conflict(Reason::StepChanged { step: None }))?;
    let mut expected = one.definition.records();
    if !expected.any(|(_, records)| records.object == added.object) {
        return Err(Error::invalid(Reason::RecordNotCounted).on("object"));
    }
    // Nothing tells that it exists to whoever does not see it.
    let kind = catalogue.record(&added.object).map_err(Error::conflict)?;
    tx.context().require(kind.table.read)?;
    let there = is_archived(tx, &catalogue, kind, added.id).await?;
    there.ok_or(Error::NotFound)?;
    let at = now(tx).await?;
    if !counting::attach(tx, id, &[(&added.object, added.id)], at).await? {
        return Ok(());
    }
    // The step is the same: its history only tells of the record.
    let made = [Made::added(tx, kind, added.id).await?];
    sqlx::query(
        "UPDATE workflows.instances
         SET last = last || jsonb_build_object('at', $2::timestamptz, 'made', $3::jsonb)
         WHERE id = $1",
    )
    .bind(id)
    .bind(at)
    .bind(Json(made))
    .execute(tx.conn())
    .await?;
    let about: &[(&str, Uuid)] = &[(&object, record), (&added.object, added.id)];
    events::record_about(tx, RECORD_ADDED, id, about).await
}

/// Someone corrected what an action refused: what happened then has the record start or
/// advance now. Refused again, it says why.
pub async fn retry(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    let sql = "SELECT object, record_id FROM workflows.failures WHERE id = $1";
    let place: Option<(String, Uuid)> = sqlx::query_as(sql)
        .bind(id)
        .fetch_optional(tx.conn())
        .await?;
    let (object, record) = place.ok_or(Error::NotFound)?;
    lock(tx, record).await?;
    let catalogue = changed(tx, &object, record).await?;
    let ctx = tx.context().clone();
    type Row = (
        Uuid,
        Option<Uuid>,
        Json<By>,
        Json<Vec<Named>>,
        Option<Uuid>,
        Option<Uuid>,
        Option<String>,
        Option<Uuid>,
    );
    let sql = "SELECT workflow_id, instance_id, by, about, operation_id, event_id, action,
                      person_id
               FROM workflows.failures WHERE id = $1";
    let found: Option<Row> = sqlx::query_as(sql)
        .bind(id)
        .fetch_optional(tx.conn())
        .await?;
    // Someone else did it since.
    let gone = || Error::conflict(Reason::StepChanged { step: None });
    let (workflow, instance, Json(by), Json(about), operation, event, action, person) =
        found.ok_or_else(gone)?;
    let sent = origin::of(tx, event).await?;
    let at = now(tx).await?;
    let unmet = || Error::conflict(Reason::ConditionUnmet { otherwise: None });
    let name = match &by {
        By::Event { name, .. } => name.clone(),
        // Whoever did it was told at once.
        By::Button { .. }
        | By::Force(_)
        | By::Move(_)
        | By::Merge
        | By::Late { .. }
        | By::Launch(_) => {
            return Err(Error::Internal("nothing else leaves a failure".to_owned()));
        }
        By::Timed { .. } => {
            let open = open(tx, &object, record).await?.into_iter();
            let one = open.into_iter().find(|one| Some(one.id) == instance);
            let one = one.ok_or_else(gone)?;
            let step = one.step()?;
            let rank = step
                .timed_actions
                .iter()
                .position(|one| Some(&one.key) == action.as_ref());
            let rank = rank.ok_or_else(gone)?;
            return match during::act(tx, &ctx, &catalogue, &one, rank, by, at).await? {
                true => Ok(()),
                false => Err(unmet()),
            };
        }
        By::Expired { .. } => {
            let open = open(tx, &object, record).await?.into_iter();
            let one = open.into_iter().find(|one| Some(one.id) == instance);
            let one = one.ok_or_else(gone)?;
            let cause = Cause {
                by,
                at,
                about,
                operation: None,
                sent: None,
                event: None,
                person,
                answers: None,
                settling: None,
            };
            advance(tx, &ctx, &catalogue, one, Has::Expired, &cause).await?;
            return Ok(());
        }
        By::Records { .. } => {
            let open = open(tx, &object, record).await?.into_iter();
            let one = open.into_iter().find(|one| Some(one.id) == instance);
            let one = one.ok_or_else(gone)?;
            let (rank, by) = ready(tx, &ctx, &catalogue, &one, one.step()?)
                .await?
                .ok_or_else(unmet)?;
            let cause = Cause {
                by,
                at,
                about,
                operation,
                sent: None,
                event: None,
                person,
                answers: None,
                settling: None,
            };
            advance(tx, &ctx, &catalogue, one, Has::Settled(rank), &cause).await?;
            return Ok(());
        }
    };
    // What the event changed that day: the workflow may wait for it.
    let changes = match operation {
        Some(operation) => events::changes(tx, operation).await?,
        None => Vec::new(),
    };
    // The first one is where an event of the CRM comes from, if it is of this type.
    let from = match &sent {
        Some(sent) => sent.record.clone(),
        None => about
            .iter()
            .find(|one| name.rsplit_once('.').map(|(of, _)| of) == Some(&one.object))
            .map(|one| (one.object.clone(), one.id)),
    };
    let arrival = Arrival {
        from: from.as_ref().map(|(object, id)| (object.as_str(), *id)),
        sent: sent.as_ref(),
    };
    let arrived = Arrived::new(&catalogue, arrival, &changes);
    let news = News {
        event: &name,
        fields: fields_of(&catalogue, &object, record, &changes),
        is_about: true,
        arrived: &arrived,
        reached: None,
    };
    let cause = Cause {
        by,
        at,
        about,
        operation,
        sent: sent.clone(),
        event: None,
        person,
        answers: None,
        settling: None,
    };
    if instance.is_some() {
        let open = open(tx, &object, record).await?.into_iter();
        let one = open.into_iter().find(|one| Some(one.id) == instance);
        let one = one.ok_or_else(gone)?;
        let has = Has::Happened(&news);
        return match advance(tx, &ctx, &catalogue, one, has, &cause).await? {
            true => Ok(()),
            false => Err(unmet()),
        };
    }
    let workflows = store::started_by(tx, &name, Some(&object))
        .await?
        .into_iter();
    let one = workflows.into_iter().find(|one| one.id == workflow);
    let one = one.ok_or(Error::NotFound)?;
    let is_met = match &cause.sent {
        Some(sent) => origin::starts(tx, &ctx, &catalogue, &one, sent, record).await?,
        None => starts(tx, &ctx, &catalogue, &one, &news, record).await?,
    };
    if !is_met {
        return Err(unmet());
    }
    start(tx, &catalogue, one, record, &cause).await.map(drop)
}

/// The same for an outside service that did not answer: it is called in a moment. The
/// record stays where it is.
pub async fn call_again(tx: &mut TenantTx, call: Uuid) -> Result<()> {
    let (object, record) = calling::place_of(tx, call).await?;
    changed(tx, &object, record).await?;
    calling::retry(tx, call).await
}

/// Refuses settings without something that a version still followed relies on: its
/// records could never finish.
pub async fn check_held(
    tx: &mut TenantTx,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<()> {
    let mut held = held(tx).await?;
    held.extend(automations::held(tx).await?);
    if held.is_empty() {
        return Ok(());
    }
    // What is put aside is no longer there for them.
    let (before, after) = (crm_schemas::present(before), crm_schemas::present(after));
    let catalogue = Catalogue::load(tx).await?;
    let (was, is) = (InRust::kept(&before)?, InRust::kept(&after)?);
    let gone = |table: &str, same: &dyn Fn(&Value) -> bool| {
        let has = |state: &SettingsState| state.get(table).into_iter().flatten().any(same);
        has(&before) && !has(&after)
    };
    let lost = held.into_iter().filter(|one| {
        let objects = objects(&one.object, &one.definition).into_iter();
        let mut objects = objects.filter(|name| crm_schemas::module_of(name).is_some());
        let object = objects.any(|name| {
            let there = |state| crm_schemas::object_in(state, name).is_some();
            there(&before) && !there(&after)
        });
        let guard = || {
            let mut guards = one.definition.guards();
            guards.any(|one| gone("guards.guards", &|row| row["key"] == one.key))
        };
        let event = || {
            let mut events = one.definition.events();
            events.any(|(_, name)| {
                let key = crm_schemas::key_of(name);
                key.is_some_and(|key| gone("schemas.events", &|row| row["key"] == key))
            })
        };
        let sent = || {
            let mut events = one.definition.actions().filter_map(|(.., one)| one.sends());
            events.any(|target| {
                let key = crm_schemas::event_in(target);
                gone("schemas.events", &|row| {
                    row["key"].as_str() == key
                        && row["module"].as_str() == crm_schemas::module_of(target)
                })
            })
        };
        let service = || {
            let actions = one.definition.actions();
            let mut called = actions.filter(|(.., action)| action.served_by().is_some());
            called.any(|(.., action)| {
                let (table, name_of): (_, fn(&str, &str) -> String) = match action.computes() {
                    true => ("services.rust_services", crm_services::rust_name_of),
                    false => ("services.services", crm_services::name_of),
                };
                gone(table, &|row| {
                    let (module, key) = (row["module"].as_str(), row["key"].as_str());
                    let name = module.zip(key).map(|(a, b)| name_of(a, b));
                    name.as_ref() == Some(&action.service)
                })
            })
        };
        // Another version of it does not take or give the same any more.
        let given = || was.suit(&one.definition) && !is.suit(&one.definition);
        let automation = || {
            let mut started = one
                .definition
                .actions()
                .filter_map(|(.., one)| one.starts());
            started.any(|name| {
                gone(AUTOMATIONS, &|row| {
                    let (module, key) = (row["module"].as_str(), row["key"].as_str());
                    let named = module.zip(key).map(|(a, b)| automations::name_of(a, b));
                    named.as_deref() == Some(name)
                })
            })
        };
        object
            || automation()
            || given()
            || guard()
            || event()
            || sent()
            || service()
            || lost_property(&catalogue, one, &before, &after)
    });
    let mut known = HashSet::new();
    let used_by: Vec<_> = lost
        .filter(|one| known.insert(one.id))
        .map(|one| crm_kernel::uses::Usage {
            object: one.kind,
            id: one.id,
            labels: one.labels,
        })
        .collect();
    match used_by.is_empty() {
        true => Ok(()),
        false => Err(Error::conflict(Common::SettingUsed { used_by })),
    }
}

/// Whether a field that it relies on goes away.
fn lost_property(
    catalogue: &Catalogue,
    held: &Held,
    before: &SettingsState,
    after: &SettingsState,
) -> bool {
    let has = |state: &SettingsState, target: &str, key: &str| {
        let rows = |table: &str| state.get(table).into_iter().flatten();
        let schema = rows("schemas.schemas").find(|row| row["target"] == target);
        schema.is_some_and(|schema| {
            rows("schemas.fields").any(|row| row["schema_id"] == schema["id"] && row["key"] == key)
        })
    };
    let used = sources::properties(catalogue, &held.object, &held.definition);
    let mut used = used.into_iter();
    used.any(|(target, key)| has(before, target, key) && !has(after, target, key))
}

/// The records of an object that goes away for good went with it: nothing follows any
/// more.
pub fn restructure(before: &SettingsState, after: &SettingsState) -> Vec<String> {
    let rows = |state| crm_schemas::objects_in(state);
    let left = rows(after);
    let gone = rows(before).into_iter().filter(|one| !left.contains(one));
    gone.map(|(_, name)| {
        let name = crm_kernel::quoted(&name);
        format!(
            "DELETE FROM workflows.runs WHERE object = {name};
             DELETE FROM workflows.calls WHERE object = {name};
             DELETE FROM workflows.records WHERE object = {name};
             DELETE FROM workflows.failures WHERE object = {name};
             DELETE FROM workflows.refusals WHERE object = {name};
             DELETE FROM workflows.instances WHERE object = {name};"
        )
    })
    .collect()
}

/// The records that follow a workflow, or an automation, as changes that are given up made it:
/// they started, or came back to it, since. Nothing says any more where they would go.
pub fn given_up(before: &SettingsState, after: &SettingsState) -> Vec<Tried> {
    let rows = |state: &SettingsState, table: &str| state.get(table).cloned().unwrap_or_default();
    let mut all = Vec::new();
    for (table, versions, following, owner) in [
        (WORKFLOWS, VERSIONS, INSTANCES, "workflow_id"),
        (AUTOMATIONS, AUTOMATION_VERSIONS, RUNS, "automation_id"),
    ] {
        let left = rows(after, table);
        for row in rows(before, table) {
            let was = left.iter().find(|other| other["id"] == row["id"]);
            let was = was.map(|was| was["version"].as_i64().unwrap_or(0));
            if was == row["version"].as_i64() {
                continue;
            }
            let Some(id) = row["id"].as_str() else {
                continue;
            };
            let made = format!(
                "SELECT id FROM {versions} WHERE {owner} = {} AND number > {}",
                crm_kernel::quoted(id),
                was.unwrap_or(0),
            );
            let mut erase = format!("DELETE FROM {following} WHERE version_id IN ({made});");
            // What was refused to those that never started.
            if was.is_none() && table == WORKFLOWS {
                for refused in [FAILURES, REFUSALS] {
                    let _ = write!(
                        erase,
                        "\nDELETE FROM {refused} WHERE workflow_id = {};",
                        crm_kernel::quoted(id)
                    );
                }
            }
            let used = format!(
                "SELECT count(DISTINCT record_id) FROM {following}
                 WHERE ended_at IS NULL AND version_id IN ({made})"
            );
            all.push(Tried::new(id, used, erase));
        }
    }
    all
}

/// The changes of a record that the passage of a button tells: see [`asking`].
pub async fn told_together(tx: &mut TenantTx, record: Uuid) -> Result<Vec<Together>> {
    let told = sqlx::query_as(
        "SELECT e.id AS event, e.operation_id, i.id AS teller
         FROM workflows.instances i, jsonb_array_elements(i.passed) AS left_step
             JOIN kernel.events a ON a.uid = (left_step ->> 'answers')::uuid
             JOIN kernel.events e ON e.operation_id = a.operation_id
                 AND e.entity_id = a.entity_id AND e.kind = a.kind
         WHERE i.record_id = $1",
    );
    Ok(told.bind(record).fetch_all(tx.conn()).await?)
}

pub fn listeners() -> Vec<Arc<dyn Listener>> {
    vec![Arc::new(Advancing)]
}

//! The records that follow a workflow: where each one is, and what has it advance.
//!
//! A record keeps the version of the workflow that it started with, until its end.
//! The engine only says where it goes: everything is saved here, in the transaction
//! of whoever asks.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use crm_guards::{Catalogue, Subject};
use crm_kernel::culture::{Labels, Names};
use crm_kernel::events::{self, BoxFuture, Listener, Occurrence};
use crm_kernel::records::RecordType;
use crm_kernel::{Context, Error, Reason as Common, Result, SettingsState, TenantTx};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::engine::{self, Trigger};
use crate::model::{Change, Definition, Step};
use crate::objects::{ADVANCED, START_REFUSED, STARTED};
use crate::store::{self, Held, Workflow, objects};
use crate::{Reason, WORKFLOW};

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
struct Passed {
    step: String,
    entered_at: DateTime<Utc>,
    left_at: DateTime<Utc>,
}

/// What happened last to a record in a workflow, in the words of that day: its history
/// tells it as it was, whatever the settings become.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, rename = "WorkflowPassage")]
struct Passage {
    workflow: Labels,
    /// None when it starts.
    from: Option<Labels>,
    /// Where it is now.
    to: Labels,
    by: By,
    /// Twice the same is still two things that happened.
    at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, rename = "WorkflowTrigger")]
enum By {
    Event {
        name: String,
        /// Of its type of object, then its own.
        object: Labels,
        labels: Labels,
    },
    Button {
        labels: Labels,
    },
}

#[derive(Debug, sqlx::FromRow)]
struct Instance {
    id: Uuid,
    workflow_id: Uuid,
    number: i32,
    #[sqlx(json)]
    labels: Labels,
    object: String,
    record_id: Uuid,
    #[sqlx(json)]
    definition: Definition,
    step: String,
    #[sqlx(json)]
    passed: Vec<Passed>,
    started_at: DateTime<Utc>,
    entered_at: DateTime<Utc>,
    ended_at: Option<DateTime<Utc>>,
}

const FOUND: &str = "SELECT i.id, v.workflow_id, v.number, v.labels, i.object, i.record_id,
            v.definition, i.step, i.passed, i.started_at, i.entered_at, i.ended_at
     FROM workflows.instances i JOIN workflows.versions v ON v.id = i.version_id";

impl Instance {
    fn step(&self) -> Result<&Step> {
        let step = self.definition.step(&self.step);
        step.ok_or_else(|| Error::Internal(format!("{} has no step {}", self.id, self.step)))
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
    let using = |one: &Instance| one.definition.guards().any(|(_, guard)| guard == key);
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
async fn lock(tx: &mut TenantTx, record: Uuid) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('workflows:' || $1::text, 0))")
        .bind(record)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Whether a record is archived. `None` if it is not there, or not seen.
async fn is_archived(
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
    let own = event.object_id;
    let own = own.map(|id| (event.object_type.clone(), id));
    let mut about = BTreeSet::from_iter(own);
    let related = event.related.iter();
    about.extend(related.map(|other| (other.object_type.clone(), other.id)));
    let Some(by) = told(&catalogue, &event.name) else {
        return Ok(());
    };
    let changes = events::changes(tx, event).await?;
    for (object, id) in about {
        let Ok(record) = catalogue.record(&object) else {
            continue;
        };
        lock(tx, id).await?;
        // An archived record does not move, nor one that went away since.
        if is_archived(tx, &catalogue, record, id).await? != Some(false) {
            continue;
        }
        let news = News {
            event: &event.name,
            fields: fields_of(&catalogue, &object, id, &changes),
        };
        let mut moved = HashSet::new();
        for instance in open(tx, &object, id).await? {
            // Someone pressed a button since: this step had not begun yet.
            if event.occurred_at < instance.entered_at {
                continue;
            }
            let trigger = Has::Happened(&news);
            let workflow = instance.workflow_id;
            if advance(tx, &ctx, instance, trigger, by.clone(), event.occurred_at).await? {
                moved.insert(workflow);
            }
        }
        for workflow in store::started_by(tx, &event.name, &object).await? {
            // One event has it either advance or start.
            if !moved.contains(&workflow.id) && starts(tx, &ctx, &workflow, &news, id).await? {
                start(tx, workflow, id, by.clone(), event.occurred_at).await?;
            }
        }
    }
    Ok(())
}

/// What an event is called today.
fn told(catalogue: &Catalogue, name: &str) -> Option<By> {
    let mut objects = catalogue.records().iter().map(|record| record.object);
    objects.find_map(|object| {
        let event = object.events.iter().find(|event| event.name() == name)?;
        Some(By::Event {
            name: name.to_owned(),
            object: object.names.into(),
            labels: event.names().into(),
        })
    })
}

/// What a record follows and has not finished.
async fn open(tx: &mut TenantTx, object: &str, record: Uuid) -> Result<Vec<Instance>> {
    let sql = format!(
        "{FOUND} WHERE i.object = $1 AND i.record_id = $2 AND i.ended_at IS NULL
         ORDER BY i.id FOR UPDATE OF i"
    );
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(object).bind(record);
    Ok(found.fetch_all(tx.conn()).await?)
}

async fn is_met(
    tx: &mut TenantTx,
    ctx: &Context,
    guard: Option<&str>,
    object: &str,
    record: Uuid,
) -> Result<bool> {
    match guard {
        Some(key) => crm_guards::is_met(tx, ctx, key, object, Subject::Saved(record), None).await,
        None => Ok(true),
    }
}

/// An event, for a record.
struct News<'a> {
    event: &'a str,
    /// The information of the record that changed, with their values before and after.
    fields: HashMap<String, [Vec<String>; 2]>,
}

/// What has a record advance.
#[derive(Clone, Copy)]
enum Has<'a> {
    Happened(&'a News<'a>),
    /// Rank of its transition.
    Pressed(usize),
}

impl News<'_> {
    /// Whether this is what changed. Without anything to wait for, it is.
    fn tells(&self, change: Option<&Change>) -> bool {
        let Some(change) = change else {
            return true;
        };
        let Some([before, after]) = self.fields.get(&change.field) else {
            return false;
        };
        // One of several values goes away, or comes.
        let left = |value: &String| before.contains(value) && !after.contains(value);
        let came = |value: &String| after.contains(value) && !before.contains(value);
        change.from.as_ref().is_none_or(|one| left(&plain(one)))
            && change.to.as_ref().is_none_or(|one| came(&plain(one)))
    }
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
fn fields_of(
    catalogue: &Catalogue,
    object: &str,
    id: Uuid,
    changes: &[events::Change],
) -> HashMap<String, [Vec<String>; 2]> {
    let mut found = HashMap::new();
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
async fn starts(
    tx: &mut TenantTx,
    ctx: &Context,
    workflow: &Workflow,
    news: &News<'_>,
    record: Uuid,
) -> Result<bool> {
    let starts = workflow.definition.starts.iter();
    for start in starts.filter(|one| one.event == news.event && news.tells(one.change.as_ref())) {
        if is_met(tx, ctx, start.guard.as_deref(), &workflow.object, record).await? {
            return Ok(true);
        }
    }
    Ok(false)
}

async fn now(tx: &mut TenantTx) -> Result<DateTime<Utc>> {
    Ok(sqlx::query_scalar("SELECT now()")
        .fetch_one(tx.conn())
        .await?)
}

/// Puts a record at the first step, unless it follows this workflow already and that
/// is not allowed twice at once: then its history says so. `at`: when it happened,
/// which is a moment ago.
async fn start(
    tx: &mut TenantTx,
    workflow: Workflow,
    record: Uuid,
    by: By,
    at: DateTime<Utc>,
) -> Result<()> {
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
            at,
        };
        sqlx::query("UPDATE workflows.instances SET last = $2 WHERE id = $1")
            .bind(known.id)
            .bind(Json(refused))
            .execute(tx.conn())
            .await?;
        return events::record_about(tx, START_REFUSED, known.id, about).await;
    }
    let step = engine::start(&workflow.definition)?;
    let step = workflow.definition.step(&step).ok_or(Error::NotFound)?;
    let passage = Passage {
        workflow: workflow.labels.clone(),
        from: None,
        to: step.labels.clone(),
        by,
        at,
    };
    let id = Uuid::now_v7();
    let version = version_of(tx, &workflow).await?;
    sqlx::query(
        "INSERT INTO workflows.instances
             (id, version_id, object, record_id, step, started_at, entered_at, ended_at, last)
         VALUES ($1, $2, $3, $4, $5, $6, $6, $7, $8)",
    )
    .bind(id)
    .bind(version)
    .bind(&object)
    .bind(record)
    .bind(&step.key)
    .bind(at)
    .bind(step.transitions.is_empty().then_some(at))
    .bind(Json(passage))
    .execute(tx.conn())
    .await?;
    events::record_about(tx, STARTED, id, about).await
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
async fn version_of(tx: &mut TenantTx, workflow: &Workflow) -> Result<Uuid> {
    let Workflow {
        id,
        module,
        key,
        labels,
        object,
        version,
        definition,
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
async fn advance(
    tx: &mut TenantTx,
    ctx: &Context,
    instance: Instance,
    has: Has<'_>,
    by: By,
    at: DateTime<Utc>,
) -> Result<bool> {
    let from = instance.step()?;
    let mut met = Vec::new();
    for (rank, transition) in from.transitions.iter().enumerate() {
        let concerned = match has {
            Has::Happened(news) => {
                transition.event.as_deref() == Some(news.event)
                    && news.tells(transition.change.as_ref())
            }
            Has::Pressed(pressed) => rank == pressed,
        };
        let guard = transition.guard.as_deref();
        if concerned && is_met(tx, ctx, guard, &instance.object, instance.record_id).await? {
            met.push(rank);
        }
    }
    if met.is_empty() {
        return Ok(false);
    }
    let trigger = match has {
        Has::Happened(news) => Trigger::Event(news.event),
        Has::Pressed(rank) => Trigger::Button(rank),
    };
    let Some(to) = engine::advance(&instance.definition, &instance.step, trigger, &met)? else {
        return Ok(false);
    };
    let to = instance.definition.step(&to).ok_or(Error::NotFound)?;
    let mut passed = instance.passed.clone();
    passed.push(Passed {
        step: instance.step.clone(),
        entered_at: instance.entered_at,
        left_at: at,
    });
    let passage = Passage {
        workflow: instance.labels.clone(),
        from: Some(from.labels.clone()),
        to: to.labels.clone(),
        by,
        at,
    };
    sqlx::query(
        "UPDATE workflows.instances
         SET step = $2, passed = $3, entered_at = $4, ended_at = $5, last = $6 WHERE id = $1",
    )
    .bind(instance.id)
    .bind(&to.key)
    .bind(Json(passed))
    .bind(at)
    .bind(to.transitions.is_empty().then_some(at))
    .bind(Json(passage))
    .execute(tx.conn())
    .await?;
    let about: &[(&str, Uuid)] = &[(&instance.object, instance.record_id)];
    events::record_about(tx, ADVANCED, instance.id, about).await?;
    Ok(true)
}

/// Where a record is in the workflows that it follows.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "FollowedWorkflows")]
pub struct Followed {
    /// Something just happened to the record, and may have it start or advance.
    waiting: bool,
    /// In progress, then the last one that ended of each other workflow.
    workflows: Vec<InstanceView>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "FollowedWorkflow")]
struct InstanceView {
    id: Uuid,
    labels: Labels,
    version: i32,
    started_at: DateTime<Utc>,
    entered_at: DateTime<Utc>,
    ended_at: Option<DateTime<Utc>>,
    /// Key of the step where it is.
    step: String,
    steps: Vec<StepView>,
    /// None for whoever cannot change the record, nor on an archived one.
    buttons: Vec<ButtonView>,
    /// What people read as long as an event would do nothing.
    waits_for: Vec<Labels>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "FollowedStep")]
struct StepView {
    key: String,
    labels: Labels,
    fields: Vec<String>,
    /// When it was left last. None if it never was.
    left_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "FollowedButton")]
struct ButtonView {
    /// Its rank at this step, to give back.
    #[ts(type = "number")]
    transition: usize,
    labels: Labels,
    confirm: bool,
    /// Whether it does something now.
    met: bool,
    otherwise: Option<Labels>,
}

/// The type of a record that the person can see, and whether it is archived.
async fn seen(tx: &mut TenantTx, object: &str, id: Uuid) -> Result<(Catalogue, RecordType, bool)> {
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
    let (_, kind, archived) = seen(tx, object, record).await?;
    let ctx = tx.context().clone();
    let changes = !archived && kind.write.is_some_and(|write| ctx.allows(write));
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
    let mut known = HashSet::new();
    let mut workflows = Vec::new();
    for one in all {
        let first = known.insert(one.workflow_id);
        if first || one.ended_at.is_none() {
            workflows.push(view(tx, &ctx, one, changes).await?);
        }
    }
    Ok(Followed { waiting, workflows })
}

async fn view(
    tx: &mut TenantTx,
    ctx: &Context,
    one: Instance,
    changes: bool,
) -> Result<InstanceView> {
    let (mut buttons, mut waits_for) = (Vec::new(), Vec::new());
    if changes {
        for (transition, by) in one.step()?.transitions.iter().enumerate() {
            let guard = by.guard.as_deref();
            let met = is_met(tx, ctx, guard, &one.object, one.record_id).await?;
            let otherwise = by.otherwise.clone().filter(|_| !met);
            match &by.button {
                Some(button) => buttons.push(ButtonView {
                    transition,
                    labels: button.labels.clone(),
                    confirm: button.confirm,
                    met,
                    otherwise,
                }),
                None => waits_for.extend(otherwise),
            }
        }
    }
    let left_at = |key: &str| {
        let mut passed = one.passed.iter().rev();
        passed
            .find(|passed| passed.step == key)
            .map(|passed| passed.left_at)
    };
    let steps = one.definition.steps.iter().map(|step| StepView {
        key: step.key.clone(),
        labels: step.labels.clone(),
        fields: step.fields.clone(),
        left_at: left_at(&step.key),
    });
    Ok(InstanceView {
        id: one.id,
        steps: steps.collect(),
        labels: one.labels,
        version: one.number,
        started_at: one.started_at,
        entered_at: one.entered_at,
        ended_at: one.ended_at,
        step: one.step,
        buttons,
        waits_for,
    })
}

/// A button of the step that the person sees.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowPress")]
pub struct Press {
    /// Key of this step: nothing happens if the record left it.
    step: String,
    /// When it entered it: it may have come back since.
    entered_at: DateTime<Utc>,
    #[ts(type = "number")]
    transition: usize,
}

/// Someone presses a button. Only once: a second one finds the record elsewhere.
pub async fn press(tx: &mut TenantTx, id: Uuid, press: Press) -> Result<()> {
    let place: Option<(String, Uuid)> =
        sqlx::query_as("SELECT object, record_id FROM workflows.instances WHERE id = $1")
            .bind(id)
            .fetch_optional(tx.conn())
            .await?;
    let (object, record) = place.ok_or(Error::NotFound)?;
    // Nothing tells that it exists to whoever does not see the record.
    lock(tx, record).await?;
    let (_, kind, archived) = seen(tx, &object, record).await?;
    let ctx = tx.context().clone();
    match kind.write {
        Some(write) => ctx.require(write)?,
        None => return Err(Error::NotFound),
    }
    if archived {
        return Err(Error::conflict(Reason::FollowedArchived));
    }
    let open = open(tx, &object, record).await?.into_iter();
    let mut open = open.filter(|one| one.step == press.step && one.entered_at == press.entered_at);
    let one = open.find(|one| one.id == id);
    let one = one.ok_or_else(|| Error::conflict(Reason::StepChanged))?;
    let pressed = one.step()?.transitions.get(press.transition);
    let pressed = pressed.ok_or_else(|| Error::conflict(Common::RecordChanged))?;
    let button = pressed.button.as_ref();
    let labels = button.ok_or(Error::NotFound)?.labels.clone();
    let otherwise = pressed.otherwise.clone();
    let has = Has::Pressed(press.transition);
    let now = now(tx).await?;
    match advance(tx, &ctx, one, has, By::Button { labels }, now).await? {
        true => Ok(()),
        false => Err(Error::conflict(Reason::ConditionUnmet { otherwise })),
    }
}

/// Refuses settings without something that a version still followed relies on: its
/// records could never finish.
pub async fn check_held(
    tx: &mut TenantTx,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<()> {
    let held = held(tx).await?;
    if held.is_empty() {
        return Ok(());
    }
    // What is put aside is no longer there for them.
    let (before, after) = (crm_schemas::present(before), crm_schemas::present(after));
    let catalogue = Catalogue::load(tx).await?;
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
            guards.any(|(_, key)| gone("guards.guards", &|row| row["key"] == key))
        };
        let event = || {
            let mut events = one.definition.events();
            events.any(|(_, name)| {
                let key = crm_schemas::key_of(name);
                key.is_some_and(|key| gone("schemas.events", &|row| row["key"] == key))
            })
        };
        object || guard() || event() || lost_property(&catalogue, one, &before, &after)
    });
    let mut known = HashSet::new();
    let used_by: Vec<_> = lost
        .filter(|one| known.insert(one.id))
        .map(|one| crm_kernel::uses::Usage {
            object: WORKFLOW,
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
    let known = catalogue.all_of(&held.object);
    held.definition.information().any(|field| {
        let field = known.iter().find(|one| one.key == field);
        let property = field.and_then(|field| field.property.as_ref());
        property.is_some_and(|one| {
            has(before, one.target, &one.key) && !has(after, one.target, &one.key)
        })
    })
}

/// The records of an object that goes away for good went with it: nothing follows any
/// more.
pub fn restructure(before: &SettingsState, after: &SettingsState) -> Vec<String> {
    let rows = |state| crm_schemas::objects_in(state);
    let left = rows(after);
    let gone = rows(before).into_iter().filter(|one| !left.contains(one));
    gone.map(|(_, name)| {
        format!(
            "DELETE FROM workflows.instances WHERE object = {};",
            crm_kernel::quoted(&name)
        )
    })
    .collect()
}

pub fn listeners() -> Vec<Arc<dyn Listener>> {
    vec![Arc::new(Advancing)]
}

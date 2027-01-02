//! The workflows that a tenant sets, in its modules.

use std::collections::{BTreeSet, HashMap};

pub use crm_filling::changing;
use crm_guards::{Catalogue, GUARD, Kind, Place};
use crm_kernel::auth::{self, ROLE, TEAM};
use crm_kernel::culture::{self, Labels};
use crm_kernel::events::{EventType, ObjectType};
use crm_kernel::structure::MODULE;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{Error, Result, SettingsState, TenantTx, Whole, events};
use crm_schemas::{BusinessEvent, HEARD, RECORDS, SENT};
use crm_services::{RUST, RUST_INPUT, RUST_INPUT_CHOICE, RUST_OUTPUT, SERVICE};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::asking::{self, Asked};
use crate::drawing::{Places, drawn};
use crate::model::{Action, Awaited, Change, Definition, Records, check_key};
use crate::objects::{
    INSTANCE, OBJECTS, OVERDUE, WORKFLOW_CREATED, WORKFLOW_DELETED, WORKFLOW_UPDATED,
};
use crate::results::{self, InRust};
use crate::sources::{self, Checks};
use crate::stays;
use crate::wrongs::Wrongs;
use crate::{
    AUTOMATION, AUTOMATIONS, Reason, WORKFLOW, WORKFLOWS, automations, following, origin, sending,
};

const COLUMNS: &str = "id, module, key, labels, object, version, definition, places";

/// What goes away with its module or its object is archived with them.
pub const SHOWN: &str =
    "NOT schemas.is_archived('m_' || module || '.') AND NOT schemas.is_archived(object)";

/// Kind of a property among the settings that others use.
const PROPERTY: &str = "schema.field";

/// Module of each event that the tenant made, by key.
type Modules<'a> = HashMap<&'a str, &'a str>;

#[derive(Clone, Debug, sqlx::FromRow, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Workflow {
    pub id: Uuid,
    /// Key of its module.
    pub module: String,
    pub key: String,
    #[sqlx(json)]
    pub labels: Labels,
    /// Type of the records that follow it.
    pub object: String,
    /// One more each time that what it does is saved.
    pub version: i32,
    #[sqlx(json)]
    pub definition: Definition,
    #[sqlx(json)]
    pub places: Places,
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct WorkflowInput {
    /// Made from its name in English. It never changes.
    pub key: String,
    pub labels: Labels,
    /// Never changes.
    pub object: String,
    pub definition: Definition,
    #[serde(default)]
    pub places: Places,
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct WorkflowUpdate {
    /// The one that was read.
    pub version: i32,
    pub labels: Labels,
    pub definition: Definition,
    /// Those that are there stay without it.
    pub places: Option<Places>,
}

pub async fn all(tx: &mut TenantTx) -> Result<Vec<Workflow>> {
    let sql = format!("SELECT {COLUMNS} FROM workflows.workflows WHERE {SHOWN} ORDER BY id");
    let all = sqlx::query_as(AssertSqlSafe(sql));
    Ok(all.fetch_all(tx.conn()).await?)
}

/// Those that this event can start, on records of this type if one is given. They do not
/// change until the end of the transaction.
pub async fn started_by(
    tx: &mut TenantTx,
    event: &str,
    object: Option<&str>,
) -> Result<Vec<Workflow>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM workflows.workflows
         WHERE ($1::text IS NULL OR object = $1) AND {SHOWN}
             AND definition -> 'starts' @> jsonb_build_array(jsonb_build_object('event', $2::text))
         ORDER BY id FOR SHARE"
    );
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(object).bind(event);
    Ok(found.fetch_all(tx.conn()).await?)
}

/// A workflow as it is now. It does not change until the end of the transaction.
pub async fn current(tx: &mut TenantTx, id: Uuid) -> Result<Workflow> {
    let sql =
        format!("SELECT {COLUMNS} FROM workflows.workflows WHERE id = $1 AND {SHOWN} FOR SHARE");
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(id);
    found
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)
}

async fn find(tx: &mut TenantTx, module: &str, key: &str) -> Result<Workflow> {
    let sql = format!(
        "SELECT {COLUMNS} FROM workflows.workflows
         WHERE module = $1 AND key = $2 AND {SHOWN} FOR UPDATE"
    );
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(module).bind(key);
    found
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)
}

pub async fn create(tx: &mut TenantTx, module: String, input: WorkflowInput) -> Result<Workflow> {
    crm_schemas::check_module(tx, &module).await?;
    let reference = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", reference)?;
    check_key(&input.key).map_err(|error| error.on("key"))?;
    let taken = "SELECT labels FROM workflows.workflows WHERE module = $1 AND key = $2";
    let taken: Option<Json<Labels>> = sqlx::query_scalar(taken)
        .bind(&module)
        .bind(&input.key)
        .fetch_optional(tx.conn())
        .await?;
    if let Some(Json(name)) = taken {
        let key = input.key;
        return Err(Error::conflict(Reason::WorkflowKeyTaken { key, name }).on("key"));
    }
    check_names(tx, &module, &labels, None).await?;
    let definition = input.definition.validated(reference);
    let definition = definition.map_err(|error| error.within("definition"))?;
    check_links(tx, &module, &input.object, &definition).await?;
    let places = drawn(input.places, |key| definition.step(key).is_some());
    let created: Workflow = sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO workflows.workflows ({COLUMNS})
         VALUES ($1, $2, $3, $4, $5, 1, $6, $7) RETURNING {COLUMNS}"
    )))
    .bind(Uuid::now_v7())
    .bind(module)
    .bind(input.key)
    .bind(Json(labels))
    .bind(input.object)
    .bind(Json(definition))
    .bind(Json(places))
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, WORKFLOW_CREATED, created.id).await?;
    Ok(created)
}

/// Makes a new version, unless only the drawing changed: the records in progress finish on
/// theirs. Nothing at all if it is the same.
pub async fn update(
    tx: &mut TenantTx,
    (module, key): (&str, &str),
    input: WorkflowUpdate,
) -> Result<Workflow> {
    let before = find(tx, module, key).await?;
    if before.version != input.version {
        let last = events::history(tx, before.id, None, 1).await?;
        let by = last.into_iter().next().and_then(|event| event.actor_name);
        return Err(Error::conflict(Reason::WorkflowChanged { by }));
    }
    let reference = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", reference)?;
    check_names(tx, module, &labels, Some(before.id)).await?;
    let definition = input.definition.validated(reference);
    let definition = definition.map_err(|error| error.within("definition"))?;
    let places = input.places.unwrap_or_else(|| before.places.clone());
    let places = drawn(places, |key| definition.step(key).is_some());
    let same = labels == before.labels && definition == before.definition;
    if same && places == before.places {
        return Ok(before);
    }
    if !same {
        check_links(tx, module, &before.object, &definition).await?;
        stays::check_steps(tx, &before, &definition).await?;
    }
    let saved: Workflow = sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE workflows.workflows
         SET labels = $2, definition = $3, places = $4, version = version + $5
         WHERE id = $1 RETURNING {COLUMNS}"
    )))
    .bind(before.id)
    .bind(Json(labels))
    .bind(Json(definition))
    .bind(Json(places))
    .bind(i32::from(!same))
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, WORKFLOW_UPDATED, saved.id).await?;
    Ok(saved)
}

/// The records in progress finish on the version that they follow.
pub async fn delete(tx: &mut TenantTx, module: &str, key: &str) -> Result<()> {
    let found = find(tx, module, key).await?;
    stays::check_gone(tx, &found).await?;
    sqlx::query("DELETE FROM workflows.workflows WHERE id = $1")
        .bind(found.id)
        .execute(tx.conn())
        .await?;
    events::record(tx, WORKFLOW_DELETED, found.id).await
}

/// Two workflows of a module never have the same name, in the same language.
pub async fn check_names(
    tx: &mut TenantTx,
    module: &str,
    labels: &Labels,
    except: Option<Uuid>,
) -> Result<()> {
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT language, theirs.value
         FROM workflows.workflows w, jsonb_each_text(w.labels) theirs (language, value)
         JOIN jsonb_each_text($1) ours (language, value) USING (language)
         WHERE w.module = $2 AND w.id IS DISTINCT FROM $3
             AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
         LIMIT 1",
    )
    .bind(Json(labels))
    .bind(module)
    .bind(except)
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name)) => {
            let error = Error::conflict(Reason::WorkflowExists { name });
            Err(error.on(format!("labels.{language}")))
        }
    }
}

/// What it leads to exists, and its module can use it.
pub async fn check_links(
    tx: &mut TenantTx,
    module: &str,
    object: &str,
    definition: &Definition,
) -> Result<()> {
    let mut wrong = Wrongs::default();
    find_lost(tx, module, (object, definition), &mut wrong).await?;
    wrong.first()
}

/// The same, with all that is refused.
pub async fn find_lost(
    tx: &mut TenantTx,
    module: &str,
    (object, definition): (&str, &Definition),
    wrong: &mut Wrongs,
) -> Result<()> {
    let catalogue = Catalogue::load_with_values(tx).await?;
    if let Err(reason) = catalogue.record(object) {
        // All the rest is about these records.
        wrong.add(Error::invalid(reason).on("object"));
        return Ok(());
    }
    let mut lost = Wrongs::default();
    in_definition(tx, &catalogue, (module, object, definition), &mut lost).await?;
    // Said where the definition names it, if it does.
    for one in lost.all() {
        wrong.add(match one.field() {
            Some("object") => one,
            _ => one.within("definition"),
        });
    }
    Ok(())
}

async fn in_definition(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    (module, object, definition): (&str, &str, &Definition),
    wrong: &mut Wrongs,
) -> Result<()> {
    let own = crm_schemas::business_events(tx).await?;
    let modules = modules(&own);
    for one in definition.awaited() {
        if !is_known(catalogue, &modules, &one, object) {
            let path = format!("{}.event", one.path);
            wrong.add(Error::invalid(Reason::UnknownEvent).on(path));
        }
    }
    // What else an event tells means nothing without it.
    let is_known = |wrong: &Wrongs, path: &str| !wrong.has(&format!("{path}.event"));
    for one in definition.awaited() {
        if is_known(wrong, &one.path) {
            wrong.keep(origin::check(catalogue, object, &one))?;
        }
    }
    origin::check_single(tx, catalogue, object, definition, wrong).await?;
    for (path, key) in definition.fields() {
        if !has_field(catalogue, object, key) {
            wrong.add(Error::invalid(Reason::UnknownField).on(path));
        }
    }
    for (path, button) in definition.buttons() {
        let asked = crm_filling::check_question(catalogue, object, &button.question);
        wrong.keep(asked.map_err(|error| error.within(&path)))?;
        let roles = auth::check_roles(tx, &button.roles).await;
        wrong.keep(roles.map_err(|error| error.within(&path)))?;
    }
    let kind = catalogue.record(object).ok().cloned();
    for (path, button) in definition.buttons().filter(|(_, one)| !one.asks.is_empty()) {
        let Some(kind) = &kind else { break };
        let offered = asking::offered(tx, kind).await?;
        for (rank, one) in button.asks.iter().enumerate() {
            if offered.iter().all(|field| field.key != one.field) {
                let refused = Error::invalid(Reason::UnknownField);
                wrong.add(refused.on(format!("{path}.asks[{rank}].field")));
            }
        }
    }
    for (one, change) in definition.changes() {
        if is_known(wrong, &one.path) {
            let of = one.source().unwrap_or(object);
            let changes = check_change(catalogue, of, one.event, change);
            wrong.keep(changes.map_err(|error| error.within(&format!("{}.change", one.path))))?;
        }
    }
    let needs = crm_schemas::needs_of(tx, module).await?;
    for used in out_of_reach(module, &needs, object, definition, &modules) {
        let path = using(definition, &used).unwrap_or_else(|| "object".to_owned());
        wrong.add(Error::invalid(Reason::WorkflowOutOfReach { module: used }).on(path));
    }
    let mut actions = Checks::new(tx, catalogue, object, definition).await?;
    actions.all(tx, wrong).await?;
    for (path, records) in definition.records() {
        let checked = check_records(catalogue, records);
        wrong.keep(checked.map_err(|error| error.within(&path)))?;
    }
    let guards = definition.guards().map(|one| {
        let among = match one.object {
            Some(object) => vec![object],
            None => origin::among(catalogue, object, definition, &one),
        };
        (one.path, one.key, among)
    });
    let guards: Vec<_> = guards.collect();
    for refused in crm_guards::unsuited(tx, &guards).await? {
        wrong.add(refused);
    }
    Ok(())
}

/// Where the definition names what it takes from this module, if it does.
fn using(definition: &Definition, module: &str) -> Option<String> {
    let named = |name: Option<&str>| name.and_then(crm_schemas::module_of) == Some(module);
    let action = |is: &dyn Fn(&Action) -> bool, at: &str| {
        let found = definition.actions().find(|(.., one)| is(one));
        found.map(|(path, ..)| format!("{path}.{at}"))
    };
    let of_block = |one: &Action| {
        one.object()
            .is_some_and(|it| crm_schemas::block_of(it) == module)
    };
    let records = || {
        let mut all = definition.records();
        let found = all.find(|(_, one)| crm_schemas::block_of(&one.object) == module);
        found.map(|(path, _)| format!("{path}.object"))
    };
    let follows = || {
        definition.awaited().find_map(|one| {
            let mut from = one.follows.keys();
            let from = from.find(|name| crm_schemas::block_of(name) == module)?;
            Some(format!("{}.follows.{from}", one.path))
        })
    };
    action(&of_block, "context.object")
        .or_else(|| action(&|one| named(one.sends()), "context.event"))
        .or_else(|| action(&|one| named(one.starts()), "context.automation"))
        .or_else(|| action(&|one| one.served_by() == Some(module), "service"))
        .or_else(records)
        .or_else(follows)
}

/// The records are of a type that exists, and what they add up to is a number.
fn check_records(catalogue: &Catalogue, records: &Records) -> Result<()> {
    if let Err(reason) = catalogue.record(&records.object) {
        return Err(Error::invalid(reason).on("object"));
    }
    if let Some(total) = &records.total
        && summed(catalogue, &records.object, &total.field).is_none()
    {
        return Err(Error::invalid(Reason::UnknownField).on("total.field"));
    }
    Ok(())
}

/// The column of a field that can be added up: a number that a record has once.
pub fn summed<'a>(catalogue: &'a Catalogue, object: &str, key: &str) -> Option<&'a str> {
    let field = crm_guards::find(catalogue.all_of(object), key).ok()?;
    match &field.place {
        Place::Column(column) if field.kind == Kind::Number && !field.of_link => Some(column),
        _ => None,
    }
}

/// Whether an event can have records of this type start or advance. One that the tenant
/// made can be sent from any record. Another one is about such a record, or comes from one
/// that leads there.
fn is_known(catalogue: &Catalogue, modules: &Modules<'_>, one: &Awaited<'_>, object: &str) -> bool {
    match crm_schemas::key_of(one.event) {
        Some(key) => modules.contains_key(key),
        // It comes from no record: nothing leads from it to another one.
        None if one.event == OVERDUE.name() => one.source().is_none(),
        None => is_about(catalogue, one.event, one.source().unwrap_or(object)),
    }
}

/// Whether an event tells something of a record of this type: about it, or given with
/// it.
pub fn is_about(catalogue: &Catalogue, event: &str, object: &str) -> bool {
    let mut all = heard(catalogue).filter(|(_, one)| one.name() == event);
    all.any(|(of, one)| {
        of.name == object
            || one.related().contains(&object)
            || (event == OVERDUE.name() && catalogue.record(object).is_ok())
    })
}

/// The events that can have a record start or advance, each with what it is about: all those
/// of the records, and that of a record which stays at a step for too long. This last one is
/// given with the record.
pub fn heard(
    catalogue: &Catalogue,
) -> impl Iterator<Item = (&'static ObjectType, &'static EventType)> + '_ {
    let records = catalogue.records().iter().map(|record| record.object);
    let of_records = records.flat_map(|object| object.events.iter().map(move |one| (object, one)));
    let instance = OBJECTS.iter().filter(|object| object.name == INSTANCE);
    let late = instance.flat_map(|object| {
        let events = object
            .events
            .iter()
            .filter(|one| one.name() == OVERDUE.name());
        events.map(move |event| (object, event))
    });
    of_records.chain(late)
}

/// A change of the record itself, between values that the field can have.
fn check_change(catalogue: &Catalogue, object: &str, event: &str, change: &Change) -> Result<()> {
    if event.strip_suffix(".updated") != Some(object) {
        return Err(Error::invalid(Reason::ChangeOfNothing).on("field"));
    }
    let Some(field) = changing(catalogue, object, &change.field) else {
        return Err(Error::invalid(Reason::UnknownField).on("field"));
    };
    for (place, value) in [("from", &change.from), ("to", &change.to)] {
        if let Some(mut value) = value.clone() {
            crm_guards::check_value(catalogue, field, &mut value)
                .map_err(|reason| Error::invalid(reason).on(place))?;
        }
    }
    Ok(())
}

/// Among those that the tenant gave to this type of record: the others are filled in
/// where they always are.
fn has_field(catalogue: &Catalogue, object: &str, key: &str) -> bool {
    let mut fields = catalogue.all_of(object).iter();
    key.starts_with("extended.") && fields.any(|field| field.key == key && !field.of_link)
}

fn modules(events: &[BusinessEvent]) -> Modules<'_> {
    let events = events.iter();
    events
        .map(|event| (event.key.as_str(), event.module.as_str()))
        .collect()
}

/// Types of record that it is about: its own, those of its events, those that its
/// actions work on, and those that it waits for.
pub fn objects<'a>(object: &'a str, definition: &'a Definition) -> BTreeSet<&'a str> {
    let events = definition.events();
    let events = events.filter(|(_, event)| crm_schemas::key_of(event).is_none());
    let of_events = events.filter_map(|(_, event)| Some(event.split_once('.')?.0));
    let of_actions = sources::objects(definition);
    of_events.chain(of_actions).chain([object]).collect()
}

/// Keys of the modules of its objects, then of the events of the tenant that it
/// listens to, then of the services that it calls, of the events that it sends and of the
/// automations that it starts.
fn blocks<'a>(
    object: &'a str,
    definition: &'a Definition,
    modules: &'a Modules<'_>,
) -> impl Iterator<Item = &'a str> {
    let objects = objects(object, definition).into_iter();
    let events = definition.events();
    let events = events.filter_map(|(_, event)| crm_schemas::key_of(event));
    let events = events.filter_map(|key| modules.get(key).copied());
    let services = definition.actions();
    let services = services.filter_map(|(.., action)| {
        let sent = || action.sends().and_then(crm_schemas::module_of);
        let started = || action.starts().and_then(crm_schemas::module_of);
        action.served_by().or_else(sent).or_else(started)
    });
    let blocks = objects.map(crm_schemas::block_of);
    blocks.chain(events).chain(services)
}

/// Keys of the modules that it uses and that its own does not say it needs.
fn out_of_reach(
    module: &str,
    needs: &[String],
    object: &str,
    definition: &Definition,
    modules: &Modules<'_>,
) -> Vec<String> {
    let mut lost: Vec<String> = Vec::new();
    for used in blocks(object, definition, modules) {
        if used != module && !needs.iter().chain(&lost).any(|known| known == used) {
            lost.push(used.to_owned());
        }
    }
    lost
}

/// Something with the settings of a workflow: a workflow as it is now, or a version
/// that records still follow.
pub struct Held {
    /// [`WORKFLOW`], or [`AUTOMATION`] for what [`automations`] tells as one.
    pub kind: &'static str,
    pub id: Uuid,
    pub module: String,
    pub labels: Labels,
    pub object: String,
    pub definition: Definition,
}

impl Held {
    pub fn new(kind: &'static str, workflow: Workflow) -> Self {
        Self {
            kind,
            id: workflow.id,
            module: workflow.module,
            labels: workflow.labels,
            object: workflow.object,
            definition: workflow.definition,
        }
    }
}

impl Held {
    fn usage(self) -> Usage {
        Usage {
            object: self.kind,
            id: self.id,
            labels: self.labels,
        }
    }

    /// Whether it listens to an event, or to what happens to any record: see [`HEARD`].
    fn hears(&self, within: &str, key: &str) -> bool {
        self.definition.events().any(|(_, event)| match within {
            RECORDS => {
                crm_schemas::key_of(event).is_none()
                    && event.rsplit_once('.').is_some_and(|(_, fact)| fact == key)
            }
            _ => event == key,
        })
    }

    /// Whether one of its steps has this property, one of its actions, or
    /// something that it waits for.
    fn has_property(&self, catalogue: &Catalogue, target: &str, key: &str) -> bool {
        let used = sources::properties(catalogue, &self.object, &self.definition);
        used.contains(&(target, key))
    }

    /// Whether one of its actions sends this event of the tenant.
    fn sends(&self, key: &str) -> bool {
        let mut actions = self.definition.actions();
        actions.any(|(.., action)| action.sends().and_then(crm_schemas::event_in) == Some(key))
    }

    /// Whether one of its actions starts this automation, by its full name.
    fn starts(&self, name: &str) -> bool {
        let mut actions = self.definition.actions();
        actions.any(|(.., action)| action.starts() == Some(name))
    }

    /// Whether one of its actions calls this service, by its full name.
    pub fn calls(&self, service: &str) -> bool {
        let mut actions = self.definition.actions();
        actions.any(|(.., action)| action.service == service)
    }
}

/// Each workflow is told once, whatever the versions that rely on it.
fn usages(found: impl Iterator<Item = Held>) -> Vec<Usage> {
    let mut known = BTreeSet::new();
    let found = found.filter(|held| known.insert(held.id));
    found.map(Held::usage).collect()
}

/// The workflows and the automations that rely on a setting, even if only a version that
/// something still follows does.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    let of_rust = [RUST, RUST_INPUT, RUST_INPUT_CHOICE, RUST_OUTPUT].contains(&setting.kind);
    if !of_rust
        && !matches!(
            setting.kind,
            PROPERTY | GUARD | HEARD | SENT | MODULE | ROLE | TEAM | SERVICE | AUTOMATION
        )
    {
        return Ok(Vec::new());
    }
    let workflows = all(tx).await?.into_iter();
    let workflows = workflows.map(|one| Held::new(WORKFLOW, one));
    let mut held: Vec<Held> = workflows.collect();
    held.extend(following::held(tx).await?);
    let automations = automations::as_workflows(tx).await?.into_iter();
    held.extend(automations.map(|one| Held::new(AUTOMATION, one)));
    held.extend(automations::held(tx).await?);
    relying_among(tx, setting, held).await
}

async fn relying_among(
    tx: &mut TenantTx,
    setting: &Setting<'_>,
    held: Vec<Held>,
) -> Result<Vec<Usage>> {
    if held.is_empty() {
        return Ok(Vec::new());
    }
    if setting.kind == HEARD {
        let hears = |held: &Held| held.hears(setting.within, setting.key);
        return Ok(usages(held.into_iter().filter(hears)));
    }
    if setting.kind == SENT {
        let sends = |held: &Held| held.sends(setting.key);
        return Ok(usages(held.into_iter().filter(sends)));
    }
    if setting.kind == AUTOMATION {
        let name = automations::name_of(setting.within, setting.key);
        return Ok(usages(held.into_iter().filter(|held| held.starts(&name))));
    }
    if setting.kind == SERVICE {
        let service = crm_services::name_of(setting.within, setting.key);
        return Ok(usages(held.into_iter().filter(|held| held.calls(&service))));
    }
    let (within, key) = (setting.within, setting.key);
    let of_rust: Option<fn(&Definition, &str, &str) -> bool> = match setting.kind {
        RUST => {
            let service = crm_services::rust_name_of(within, key);
            return Ok(usages(held.into_iter().filter(|held| held.calls(&service))));
        }
        RUST_INPUT => Some(results::uses_input),
        RUST_INPUT_CHOICE => Some(results::uses_choice),
        RUST_OUTPUT => Some(results::uses_output),
        _ => None,
    };
    if let Some(uses) = of_rust {
        let is_used = |held: &Held| uses(&held.definition, within, key);
        return Ok(usages(held.into_iter().filter(is_used)));
    }
    if setting.kind == ROLE {
        let id: Option<Uuid> = setting.key.parse().ok();
        let is_for = |held: &Held| {
            let mut buttons = held.definition.buttons();
            buttons.any(|(_, button)| id.is_some_and(|id| button.roles.contains(&id)))
        };
        return Ok(usages(held.into_iter().filter(is_for)));
    }
    if setting.kind == TEAM {
        let id: Option<Uuid> = setting.key.parse().ok();
        let chooses = |held: &Held| {
            let mut shared = held.definition.shared();
            shared.any(|sharing| Some(sharing.team) == id)
        };
        return Ok(usages(held.into_iter().filter(chooses)));
    }
    let own = crm_schemas::business_events(tx).await?;
    let modules = modules(&own);
    let catalogue = Catalogue::load(tx).await?;
    let relies = |held: &Held| match setting.kind {
        PROPERTY => held.has_property(&catalogue, setting.within, setting.key),
        GUARD => held.definition.guards().any(|one| one.key == setting.key),
        _ => {
            let mut used = blocks(&held.object, &held.definition, &modules);
            held.module == setting.within && used.any(|module| module == setting.key)
        }
    };
    Ok(usages(held.into_iter().filter(relies)))
}

/// Those that lost something they lead to.
pub async fn unsound(tx: &mut TenantTx) -> Result<Vec<Usage>> {
    let workflows = all(tx).await?;
    let mut found = unsound_among(tx, WORKFLOW, workflows).await?;
    let automations = automations::as_workflows(tx).await?;
    found.extend(unsound_among(tx, AUTOMATION, automations).await?);
    Ok(found)
}

async fn unsound_among(
    tx: &mut TenantTx,
    kind: &'static str,
    all: Vec<Workflow>,
) -> Result<Vec<Usage>> {
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let catalogue = Catalogue::load_with_values(tx).await?;
    let guards = "SELECT key, object FROM guards.guards";
    let guards: HashMap<String, String> = sqlx::query_as(guards)
        .fetch_all(tx.conn())
        .await?
        .into_iter()
        .collect();
    let services = crm_services::all(tx).await?;
    let services: BTreeSet<_> = services.iter().map(crm_services::Service::name).collect();
    let in_rust = InRust::all(tx).await?;
    let started = automations::as_workflows(tx).await?;
    let started: BTreeSet<_> = started
        .iter()
        .map(|one| automations::name_of(&one.module, &one.key))
        .collect();
    let teams = auth::team_names(tx).await?.into_iter();
    let teams: BTreeSet<Uuid> = teams.map(|(id, _)| id).collect();
    let own = crm_schemas::business_events(tx).await?;
    let modules = modules(&own);
    let is_sound = |one: &Workflow| {
        let Workflow {
            object, definition, ..
        } = one;
        catalogue.record(object).is_ok()
            && definition.guards().all(|one| {
                let about = guards.get(one.key).map(String::as_str);
                about.is_some_and(|about| match one.object {
                    Some(object) => about == object,
                    None => origin::among(&catalogue, object, definition, &one).contains(&about),
                })
            })
            && definition
                .awaited()
                .all(|one| origin::check(&catalogue, object, &one).is_ok())
            && definition
                .records()
                .all(|(_, records)| check_records(&catalogue, records).is_ok())
            && definition
                .awaited()
                .all(|one| is_known(&catalogue, &modules, &one, object))
            && definition
                .fields()
                .all(|(_, key)| has_field(&catalogue, object, key))
            && definition.buttons().all(|(_, button)| {
                let own = |one: &&Asked| one.field.starts_with("extended.");
                let mut asked = button.asks.iter().filter(own);
                asked.all(|one| has_field(&catalogue, object, &one.field))
            })
            && in_rust.suit(definition)
            && definition.shared().all(|one| teams.contains(&one.team))
            && sources::objects(definition).all(|name| catalogue.record(name).is_ok())
            && definition.actions().all(|(.., action)| {
                let is_offered = action.leaves_to().is_none() || services.contains(&action.service);
                let is_known = action.starts().is_none_or(|name| started.contains(name));
                is_offered && is_known && sending::is_there(&own, action)
            })
            && definition.changes().all(|(one, change)| {
                let of = one.source().unwrap_or(object);
                check_change(&catalogue, of, one.event, change).is_ok()
            })
    };
    let lost = all.into_iter().filter(|one| !is_sound(one));
    Ok(usages(lost.map(|one| Held::new(kind, one))))
}

/// Refuses settings where a workflow or an automation lacks its module or a service, or uses a module that
/// its own does not need.
pub fn check_settings(settings: &SettingsState) -> Result<()> {
    let rows = settings.get(WORKFLOWS).cloned().unwrap_or_default();
    let mut all: Vec<Workflow> = serde_json::from_value(Value::Array(rows))?;
    let kept = automations::kept(settings)?;
    let started: BTreeSet<_> = kept
        .iter()
        .map(|one| automations::name_of(&one.module, &one.key))
        .collect();
    all.extend(kept);
    if all.is_empty() {
        return Ok(());
    }
    let needs = crm_schemas::needs_in(settings)?;
    let events = crm_schemas::events_in(settings);
    let services = crm_services::kept(settings)?;
    let services: BTreeSet<_> = services.iter().map(crm_services::Service::name).collect();
    let in_rust = InRust::kept(settings)?;
    for one in all {
        let Some(needs) = needs.get(&one.module) else {
            return Err(Error::conflict(crm_schemas::Reason::NeededModuleMissing {
                name: one.labels,
                needed: one.module,
            }));
        };
        let mut heard = one.definition.events();
        let is_lost =
            |event| crm_schemas::key_of(event).is_some_and(|key| !events.contains_key(key));
        if heard.any(|(_, event)| is_lost(event)) {
            return Err(Error::conflict(Reason::UnknownEvent));
        }
        let mut sent = one.definition.actions().filter_map(|(.., one)| one.sends());
        if sent.any(|target| {
            let there = crm_schemas::event_in(target).and_then(|key| events.get(key).copied());
            there.is_none() || there != crm_schemas::module_of(target)
        }) {
            return Err(Error::conflict(crm_schemas::Reason::UnknownBusinessEvent));
        }
        let mut actions = one.definition.actions();
        if actions.any(|(.., one)| one.leaves_to().is_some() && !services.contains(&one.service)) {
            return Err(Error::conflict(crm_services::Reason::UnknownService));
        }
        if !in_rust.suit(&one.definition) {
            return Err(Error::conflict(Reason::ServiceChangedSince {
                name: one.labels,
            }));
        }
        let mut actions = one.definition.actions();
        if actions.any(|(.., one)| one.starts().is_some_and(|name| !started.contains(name))) {
            return Err(Error::conflict(Reason::UnknownAutomation));
        }
        let needed = out_of_reach(&one.module, needs, &one.object, &one.definition, &events);
        if let Some(needed) = needed.into_iter().next() {
            return Err(Error::conflict(crm_schemas::Reason::NeededModuleMissing {
                name: one.labels,
                needed,
            }));
        }
    }
    Ok(())
}

/// Settings of a former version of the program: nobody had moved any step.
pub fn upgrade(state: &mut SettingsState) {
    let rows = state.get_mut(WORKFLOWS).into_iter().flatten();
    for row in rows.filter_map(Value::as_object_mut) {
        row.entry("places").or_insert_with(|| json!({}));
    }
}

/// Those of a module go away with it, and those on an object with this one.
pub fn take_away(state: &mut SettingsState, whole: &Whole) {
    let gone = |row: &Value| {
        let is = |column: &str, gone: &dyn Fn(&str) -> bool| row[column].as_str().is_some_and(gone);
        is("module", &|key| whole.is_module(key)) || is("object", &|name| whole.has(name))
    };
    for table in [WORKFLOWS, AUTOMATIONS] {
        if let Some(rows) = state.get_mut(table) {
            rows.retain(|row| !gone(row));
        }
    }
}

//! The events that a tenant makes: « Installation demandée ». A module brings each one,
//! once for the whole application, and it is about nothing but itself: what sends it may
//! give it a record.
//!
//! - Its fields are those of a schema like any other, without a table: the same types,
//!   lists and norms, checked by the same code.
//! - [`send`] is the only way to send one, whatever does: nothing is recorded unless its
//!   values are right.
//! - What sends one, listens to one or fills in a field says so in
//!   [`crm_kernel::Module::uses`], for the settings [`SENT`], [`HEARD`] and
//!   `schema.field`.

use std::collections::{HashMap, HashSet};

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use crm_kernel::actions::Action;
use crm_kernel::culture::{self, Labels, Names};
use crm_kernel::elements::{self, Element, Kind};
use crm_kernel::events::{self, BUSINESS, Due, ModuleTold, SentEvent, SentField};
use crm_kernel::http::{Json, Path};
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{
    Context, Db, Error, OWN_PREFIX, Permission, Reason as Common, Result, SettingsState, TenantTx,
    auth, check_batch,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::model::{FieldType, is_key};
use crate::modules::{self, MODULES};
use crate::own::{MAX_LENGTH, module_of};
use crate::structure::{FIELDS, SCHEMAS};
use crate::wholes::rows;
use crate::{CREATE_MODULES, Definition, Field, Reason, links, objects, store};

pub const EVENTS: &str = "schemas.events";

/// Kind of an event among the settings that others use, for what sends it. The key is
/// that of the event.
pub const SENT: &str = "event.sent";
/// The same for what listens to it. The key is its full name, as the journal has it:
/// `event.installation_requested`, `contact.account_added`. For what happens to any
/// record, `within` is [`RECORDS`] and the key is `created`, for instance.
pub const HEARD: &str = "event.heard";
pub const RECORDS: &str = "records";

/// What happens to any record. The CRM tells the rest of one type of record only.
pub const FACTS: [&str; 4] = ["created", "updated", "archived", "restored"];

/// An event that the tenant made.
#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct BusinessEvent {
    pub id: Uuid,
    /// Key of the module that brings it.
    pub module: String,
    /// See [`full_key`]. Those made before it was so have a single part.
    pub key: String,
    #[sqlx(json)]
    pub labels: Labels,
    /// The roles that can send it, instead of those that can change the record that it is
    /// sent from. What no one does needs none: an automation, a date, a webhook.
    #[serde(default)]
    pub roles: Vec<Uuid>,
}

impl BusinessEvent {
    /// Its name in the schemas. Neither an object nor a table can have such a one.
    pub fn target(&self) -> String {
        format!("{OWN_PREFIX}{}.{BUSINESS}:{}", self.module, self.key)
    }

    /// Its name in the journal.
    pub fn name(&self) -> String {
        name_of(&self.key)
    }
}

/// The key of an event says where it comes from: `cases.standby`, or
/// `cases.support_case.standby` for one that is made for a workflow. `own`: its own part.
pub fn full_key(module: &str, workflow: Option<&str>, own: &str) -> String {
    match workflow {
        Some(workflow) => format!("{module}.{workflow}.{own}"),
        None => format!("{module}.{own}"),
    }
}

fn name_of(key: &str) -> String {
    format!("{BUSINESS}.{key}")
}

/// Key of the event of the tenant that has this name in the journal.
pub fn key_of(name: &str) -> Option<&str> {
    name.strip_prefix(BUSINESS)?.strip_prefix('.')
}

/// Whether a schema has the fields of an event.
pub fn is_event(target: Option<&str>) -> bool {
    let rest = target.and_then(|target| {
        module_of(target)?;
        Some(target.split_once('.')?.1)
    });
    rest.is_some_and(|rest| rest.starts_with("event:"))
}

/// Key of the event whose fields are in the schema with this name.
pub fn event_in(target: &str) -> Option<&str> {
    let (_, key) = target.rsplit_once(':').filter(|_| is_event(Some(target)))?;
    Some(key)
}

/// Those of the modules that are not archived.
pub async fn all(tx: &mut TenantTx) -> Result<Vec<BusinessEvent>> {
    Ok(sqlx::query_as(
        "SELECT * FROM schemas.events WHERE NOT schemas.is_archived('m_' || module || '.')
         ORDER BY module, id",
    )
    .fetch_all(tx.conn())
    .await?)
}

/// Every event of some settings, by key, with its module.
pub fn events_in(state: &SettingsState) -> HashMap<&str, &str> {
    let rows = rows(state, EVENTS).iter();
    rows.filter_map(|row| Some((row["key"].as_str()?, row["module"].as_str()?)))
        .collect()
}

/// To call before anything that changes the fields of a schema: those of an event
/// change with its module, which needs more.
pub async fn check_fields(tx: &mut TenantTx, ctx: &Context, schema: Uuid) -> Result<()> {
    if is_event(store::get(tx, schema).await?.target.as_deref()) {
        ctx.require(CREATE_MODULES)?;
        check_batch(tx).await?;
    }
    Ok(())
}

/// No event has a group of fields, nor a file.
pub fn check_kind(target: Option<&str>, field: FieldType) -> Result<()> {
    let refused = match field {
        FieldType::Object => Reason::GroupNotHere,
        FieldType::File => Reason::FileNotHere,
        _ => return Ok(()),
    };
    match is_event(target) {
        true => Err(Error::invalid(refused).on("type")),
        false => Ok(()),
    }
}

/// Before a field of an event becomes required: what sends it without this field has to
/// be known. `field`: its key, if it was there already.
pub async fn check_filled(tx: &mut TenantTx, target: &str, field: Option<&str>) -> Result<()> {
    let Some(key) = event_in(target) else {
        return Ok(());
    };
    uses::lock(tx).await?;
    let asked = Setting {
        within: REQUIRING,
        ..sent(key)
    };
    let mut used_by = uses::of(tx, asked).await?;
    if let Some(key) = field {
        let filled = Setting {
            kind: links::FIELD,
            within: target,
            key,
        };
        let filled = uses::of(tx, filled).await?;
        used_by.retain(|one| !filled.contains(one));
    }
    match used_by.is_empty() {
        true => Ok(()),
        false => Err(Error::conflict(Reason::EventNotFilled { used_by }).on("required")),
    }
}

/// Among the settings that send an event, when one of its fields becomes required: what asks
/// for it by itself does not count. Told by [`Setting::within`].
pub const REQUIRING: &str = "requiring";

const fn sent(key: &str) -> Setting<'_> {
    Setting {
        kind: SENT,
        within: "",
        key,
    }
}

const fn heard<'a>(within: &'a str, key: &'a str) -> Setting<'a> {
    Setting {
        kind: HEARD,
        within,
        key,
    }
}

/// The events whose senders are of this role.
pub async fn with_role(tx: &mut TenantTx, role: Uuid) -> Result<Vec<Usage>> {
    let mut all = all(tx).await?;
    all.retain(|event| event.roles.contains(&role));
    let usage = |event: BusinessEvent| Usage {
        object: objects::BUSINESS_EVENT_NAME,
        id: event.id,
        labels: event.labels,
    };
    Ok(all.into_iter().map(usage).collect())
}

/// What listens to an event that the tenant made, by its key.
pub async fn listening_to(tx: &mut TenantTx, key: &str) -> Result<Vec<Usage>> {
    uses::of(tx, heard("", &name_of(key))).await
}

/// Next to those of the modules.
pub fn routes() -> Router<Db> {
    Router::new()
        .route("/events", get(list).post(create))
        .route("/events/actions", get(actions))
        .route("/events/{id}", put(update).delete(delete))
}

/// All that can happen in the application, with what makes use of it.
#[derive(Serialize, TS)]
#[ts(export)]
struct ApplicationEvents {
    own: Vec<BusinessEventView>,
    standard: Vec<StandardEvent>,
}

/// One that the tenant made.
#[derive(Serialize, TS)]
#[ts(export, rename = "BusinessEvent")]
struct BusinessEventView {
    id: Uuid,
    /// Key of the module that brings it.
    module: String,
    key: String,
    labels: Labels,
    /// Ids of the roles that can send it. None: those that can change the record.
    roles: Vec<Uuid>,
    /// Its fields are in this schema.
    schema_id: Uuid,
    sent_by: Vec<Usage>,
    heard_by: Vec<Usage>,
}

/// One that the CRM sends by itself when a record changes.
#[derive(Serialize, TS)]
#[ts(export)]
struct StandardEvent {
    /// `created`, for what happens to any record. Otherwise its full name.
    name: String,
    /// The only type of record that it happens to, if there is one.
    object: Option<Names>,
    names: Option<Names>,
    heard_by: Vec<Usage>,
}

async fn view(tx: &mut TenantTx, event: BusinessEvent) -> Result<BusinessEventView> {
    let schema = store::for_target(tx, &event.target()).await?;
    let schema = schema.ok_or_else(|| Error::Internal("an event without a schema".to_owned()))?;
    Ok(BusinessEventView {
        schema_id: schema.schema.id,
        sent_by: uses::of(tx, sent(&event.key)).await?,
        heard_by: uses::of(tx, heard("", &event.name())).await?,
        id: event.id,
        module: event.module,
        key: event.key,
        labels: event.labels,
        roles: event.roles,
    })
}

/// What can be done with an event: the buttons of its screen, and what a program is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EventDeed {
    Add,
    Change,
    Delete,
}

impl EventDeed {
    pub const fn names(self) -> Names {
        match self {
            Self::Add => Names::new(
                "Créer l'évènement",
                "Create the event",
                "Crear el evento",
                "Ereignis anlegen",
                "Creare l'evento",
            ),
            Self::Change => Names::new(
                "Modifier l'évènement",
                "Change the event",
                "Modificar el evento",
                "Ereignis ändern",
                "Modificare l'evento",
            ),
            Self::Delete => Names::new(
                "Supprimer l'évènement",
                "Delete the event",
                "Eliminar el evento",
                "Ereignis löschen",
                "Eliminare l'evento",
            ),
        }
    }
}

/// The same for each event.
async fn actions(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Action<EventDeed>>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let lock = modules::lock(&mut tx).await?;
    let all = [EventDeed::Add, EventDeed::Change, EventDeed::Delete];
    let all = all.map(|one| Action::new(one, one.names(), lock.as_ref()));
    Ok(Json(all.into()))
}

/// What sends an event of the tenant, by its key.
pub async fn sending(tx: &mut TenantTx, key: &str) -> Result<Vec<Usage>> {
    uses::of(tx, sent(key)).await
}

/// What listens to one of the CRM, by the name of its [`StandardEvent`].
pub async fn listening_to_standard(tx: &mut TenantTx, name: &str) -> Result<Vec<Usage>> {
    let within = if FACTS.contains(&name) { RECORDS } else { "" };
    uses::of(tx, heard(within, name)).await
}

/// Those of the CRM: what happens to any record, then to those of one type. The type of
/// record and the name, for those.
pub async fn standard(tx: &mut TenantTx) -> Result<Vec<(&'static str, Option<(Names, Names)>)>> {
    let mut all: Vec<_> = FACTS.map(|fact| (fact, None)).into();
    for record in tx.records().await?.iter() {
        let events = record.object.events.iter();
        let events = events.filter(|event| !is_fact(event.name()));
        all.extend(events.map(|event| {
            let about = (record.object.names, event.names());
            (event.name(), Some(about))
        }));
    }
    Ok(all)
}

/// Every member can read them, as the other settings.
async fn list(State(db): State<Db>, ctx: Context) -> Result<Json<ApplicationEvents>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let mut own = Vec::new();
    for event in all(&mut tx).await? {
        own.push(view(&mut tx, event).await?);
    }
    let mut standard = Vec::new();
    for (name, about) in self::standard(&mut tx).await? {
        standard.push(StandardEvent {
            name: name.to_owned(),
            object: about.map(|(object, _)| object),
            names: about.map(|(_, names)| names),
            heard_by: listening_to_standard(&mut tx, name).await?,
        });
    }
    Ok(Json(ApplicationEvents { own, standard }))
}

fn is_fact(name: &str) -> bool {
    let fact = name.rsplit_once('.').map(|(_, fact)| fact);
    fact.is_some_and(|fact| FACTS.contains(&fact))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct BusinessEventInput {
    pub module: String,
    /// Key of the workflow of this module that it is made for, if it is for one.
    #[serde(default)]
    #[ts(optional)]
    pub workflow: Option<String>,
    /// Its own part of the key, made from its name in English: what comes before is added to
    /// it. None of this ever changes.
    pub key: String,
    pub labels: Labels,
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<Uuid>>")]
    pub roles: Vec<Uuid>,
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<BusinessEventInput>,
) -> Result<(StatusCode, Json<BusinessEventView>)> {
    let mut tx = modules::begin(&db, &ctx).await?;
    let event = make(&mut tx, input).await?;
    let view = view(&mut tx, event).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(view)))
}

pub async fn make(tx: &mut TenantTx, input: BusinessEventInput) -> Result<BusinessEvent> {
    let exists = modules::check_exists(tx, &input.module).await;
    exists.map_err(|error| match error {
        Error::NotFound => {
            let key = input.module.clone();
            Error::invalid(Reason::UnknownModule { key }).on("module")
        }
        error => error,
    })?;
    let language = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    let workflow = input.workflow.as_deref();
    if let Some(key) = workflow {
        check_workflow(tx, &input.module, key).await?;
    }
    check_own_key(&input.key)?;
    let key = full_key(&input.module, workflow, &input.key);
    check_free(tx, &key).await?;
    let roles = checked_roles(tx, input.roles).await?;
    let event: BusinessEvent = sqlx::query_as(
        "INSERT INTO schemas.events (id, module, key, labels, roles)
         VALUES ($1, $2, $3, $4, $5) RETURNING *",
    )
    .bind(Uuid::now_v7())
    .bind(input.module)
    .bind(key)
    .bind(Jsonb(&labels))
    .bind(roles)
    .fetch_one(tx.conn())
    .await?;
    let name = labels.get(language).unwrap_or(&event.key);
    store::ensure_for(tx, &event.target(), name).await?;
    events::record(tx, objects::BUSINESS_EVENT_CREATED, event.id).await?;
    Ok(event)
}

/// Each once. Refuses one that is not there.
async fn checked_roles(tx: &mut TenantTx, mut roles: Vec<Uuid>) -> Result<Vec<Uuid>> {
    roles.sort_unstable();
    roles.dedup();
    uses::lock(tx).await?;
    auth::check_roles(tx, &roles).await?;
    Ok(roles)
}

/// The workflows of a module of the tenant. Another block has them.
pub async fn workflows_of(tx: &mut TenantTx, module: &str) -> Result<Vec<Element>> {
    let mut all = elements::all(tx).await?;
    all.retain(|one| one.kind == Kind::Workflow && one.module.as_deref() == Some(module));
    Ok(all)
}

async fn check_workflow(tx: &mut TenantTx, module: &str, key: &str) -> Result<()> {
    let all = workflows_of(tx, module).await?;
    if all.iter().any(|one| one.key.as_deref() == Some(key)) {
        return Ok(());
    }
    let key = key.to_owned();
    Err(Error::invalid(Reason::UnknownWorkflow { key }).on("workflow"))
}

fn check_own_key(key: &str) -> Result<()> {
    let refused = if key.is_empty() {
        Error::invalid(Common::Required)
    } else if key.len() > MAX_LENGTH {
        Error::invalid(Common::TooLong { max: MAX_LENGTH })
    } else if !is_key(key) || !key.starts_with(|c: char| c.is_ascii_lowercase()) {
        Error::invalid(Reason::KeyFormat)
    } else {
        return Ok(());
    };
    Err(refused.on("key"))
}

/// Refuses the full key of any event of the application, even in an archived module.
async fn check_free(tx: &mut TenantTx, key: &str) -> Result<()> {
    let taken: Option<(Jsonb<Labels>, Jsonb<Labels>, bool)> = sqlx::query_as(
        "SELECT e.labels, m.labels, m.archived_at IS NOT NULL
             FROM schemas.events e JOIN schemas.modules m ON m.key = e.module WHERE e.key = $1",
    )
    .bind(key)
    .fetch_optional(tx.conn())
    .await?;
    let Some((Jsonb(name), Jsonb(module), archived)) = taken else {
        return Ok(());
    };
    Err(Error::conflict(Reason::EventKeyTaken {
        key: key.to_owned(),
        name,
        module,
        archived,
    })
    .on("key"))
}

/// What may change once it exists: neither its key nor its module may.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct BusinessEventUpdate {
    labels: Labels,
    /// As they are if it says nothing of them.
    #[serde(default)]
    #[ts(optional)]
    roles: Option<Vec<Uuid>>,
}

pub async fn find(tx: &mut TenantTx, id: Uuid) -> Result<BusinessEvent> {
    let all = all(tx).await?.into_iter();
    all.into_iter()
        .find(|event| event.id == id)
        .ok_or(Error::NotFound)
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<BusinessEventUpdate>,
) -> Result<Json<BusinessEventView>> {
    let mut tx = modules::begin(&db, &ctx).await?;
    let event = change(&mut tx, id, input.labels, input.roles).await?;
    let view = view(&mut tx, event).await?;
    tx.commit().await?;
    Ok(Json(view))
}

/// Its name, and who can send it unless nothing is said of them.
pub async fn change(
    tx: &mut TenantTx,
    id: Uuid,
    labels: Labels,
    roles: Option<Vec<Uuid>>,
) -> Result<BusinessEvent> {
    let now = find(tx, id).await?;
    let language = culture::reference(tx).await?.language();
    let labels = labels.validated("labels", language)?;
    let roles = match roles {
        Some(roles) => checked_roles(tx, roles).await?,
        None => now.roles,
    };
    let event: BusinessEvent = sqlx::query_as(
        "UPDATE schemas.events SET labels = $2, roles = $3 WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .bind(Jsonb(&labels))
    .bind(roles)
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, objects::BUSINESS_EVENT_UPDATED, id).await?;
    if let Some(name) = labels.get(language) {
        store::name_again(tx, &event.target(), name).await?;
    }
    Ok(event)
}

async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = modules::begin(&db, &ctx).await?;
    remove(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Refused while anything sends it, listens to it or fills in one of its fields. What
/// was sent stays in the journal as it is.
pub async fn remove(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    let event = find(tx, id).await?;
    let target = event.target();
    uses::lock(tx).await?;
    let mut used_by = uses::of(tx, sent(&event.key)).await?;
    used_by.extend(uses::of(tx, heard("", &event.name())).await?);
    let schema = store::for_target(tx, &target).await?;
    for field in schema.iter().flat_map(Definition::active_fields) {
        let field = Setting {
            kind: links::FIELD,
            within: &target,
            key: &field.key,
        };
        used_by.extend(uses::of(tx, field).await?);
    }
    let mut known = HashSet::new();
    used_by.retain(|one| known.insert((one.object, one.id)));
    if !used_by.is_empty() {
        return Err(Error::conflict(Common::SettingUsed { used_by }));
    }
    for sql in [
        "DELETE FROM schemas.fields f USING schemas.schemas s
         WHERE s.id = f.schema_id AND s.target = $1",
        "DELETE FROM schemas.schemas WHERE target = $1",
    ] {
        sqlx::query(sql).bind(&target).execute(tx.conn()).await?;
    }
    sqlx::query("DELETE FROM schemas.events WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(tx, objects::BUSINESS_EVENT_DELETED, id).await
}

/// What sends an event, and what it gives it.
#[derive(Clone, Copy, Debug)]
pub struct Sending<'a> {
    /// That of the event.
    pub key: &'a str,
    /// Key of the module of what sends it.
    pub by: &'a str,
    /// Type and id of the record that it is sent from, if any.
    pub record: Option<(&'a str, Uuid)>,
    /// By key of field.
    pub values: &'a Map<String, Value>,
    /// Whether whoever reads the history of the record reads these values.
    pub shown: bool,
}

/// Sends an event of the tenant, in the transaction of whoever asks. Its values are
/// checked here, whatever sends it: a refusal names the field, `extended.wished_date`,
/// and nothing is recorded. Returns the id of the event in the journal.
pub async fn send(tx: &mut TenantTx, sending: Sending<'_>) -> Result<Uuid> {
    let id = Uuid::now_v7();
    send_as(tx, id, sending).await?;
    Ok(id)
}

/// The same with this id, for what must be sent once: see [`events::is_sent`], to call
/// before.
pub async fn send_as(tx: &mut TenantTx, id: Uuid, sending: Sending<'_>) -> Result<()> {
    let content = content(tx, &sending).await?;
    events::send(tx, id, sending.key, sending.record, &content).await
}

/// The same for one that a rule planned about a record: what was planned goes away.
pub async fn depart(
    tx: &mut TenantTx,
    due: &Due,
    object: &str,
    sending: Sending<'_>,
) -> Result<()> {
    let record = Some((object, due.object_id));
    let content = content(tx, &Sending { record, ..sending }).await?;
    events::depart(tx, due, object, &content).await
}

/// An event with its fields, for what lets people choose them. `None` if there is none
/// with this key.
pub async fn event_with_fields(
    tx: &mut TenantTx,
    key: &str,
) -> Result<Option<(BusinessEvent, Definition)>> {
    let mut all = all(tx).await?.into_iter();
    let Some(event) = all.find(|event| event.key == key) else {
        return Ok(None);
    };
    let definition = store::for_target(tx, &event.target()).await?;
    Ok(definition.map(|definition| (event, definition)))
}

/// What the journal keeps of it, once checked.
async fn content(tx: &mut TenantTx, sending: &Sending<'_>) -> Result<SentEvent> {
    let Sending {
        key,
        by,
        record,
        values,
        shown,
    } = *sending;
    let mut all = all(tx).await?.into_iter();
    let event = all.find(|event| event.key == key);
    let event = event.ok_or_else(|| Error::invalid(Reason::UnknownBusinessEvent).on("event"))?;
    modules::check_exists(tx, by).await?;
    let is_needed = |needs: Vec<String>| needs.contains(&event.module);
    if by != event.module && !is_needed(modules::needs_of(tx, by).await?) {
        let (by, module) = (by.to_owned(), event.module);
        return Err(Error::invalid(Reason::EventOutOfReach { by, module }).on("event"));
    }
    if let Some((object, id)) = record {
        check_record(tx, object, id).await?;
    }
    let definition = store::for_target(tx, &event.target()).await?;
    let definition = definition.ok_or(Error::NotFound)?;
    let values = definition.validate(values, &Map::new())?;
    let mut fields = Vec::new();
    for field in definition.active_fields() {
        fields.push(SentField {
            key: field.key.clone(),
            labels: field.labels.clone(),
            kind: serde_json::to_value(field.field_type)?
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            chosen: chosen(tx, field, values.get(&field.key)).await?,
        });
    }
    Ok(SentEvent {
        labels: event.labels,
        module: told(tx, &event.module).await?,
        sent_by: told(tx, by).await?,
        fields,
        values,
        shown,
    })
}

async fn told(tx: &mut TenantTx, module: &str) -> Result<ModuleTold> {
    let labels = "SELECT labels FROM schemas.modules WHERE key = $1";
    let Jsonb(labels) = sqlx::query_scalar(labels)
        .bind(module)
        .fetch_one(tx.conn())
        .await?;
    Ok(ModuleTold {
        key: module.to_owned(),
        labels,
    })
}

/// Names of the values of a list, in their order.
async fn chosen(tx: &mut TenantTx, field: &Field, value: Option<&Value>) -> Result<Vec<Labels>> {
    let (Some(list), Some(value)) = (&field.list, value) else {
        return Ok(Vec::new());
    };
    let keys = match value {
        Value::Array(keys) => keys.clone(),
        key => vec![key.clone()],
    };
    let keys: Vec<_> = keys.iter().filter_map(Value::as_str).collect();
    let labels: Vec<Jsonb<Labels>> = sqlx::query_scalar(
        "SELECT v.labels FROM unnest($2::text[]) WITH ORDINALITY asked (key, rank)
             JOIN schemas.list_values v ON v.list = $1 AND v.key = asked.key
         ORDER BY asked.rank",
    )
    .bind(list)
    .bind(keys)
    .fetch_all(tx.conn())
    .await?;
    Ok(labels.into_iter().map(|Jsonb(labels)| labels).collect())
}

/// Refuses a record that is not there, or that whoever sends the event does not see.
async fn check_record(tx: &mut TenantTx, object: &str, id: Uuid) -> Result<()> {
    let records = tx.records().await?;
    let record = records.iter().find(|one| one.object.name == object);
    let refused = || Error::invalid(Reason::UnknownRecord).on("record");
    let record = record
        .filter(|record| tx.allows(record.table.read))
        .ok_or_else(refused)?;
    let (owners, in_charge) = match record.in_charge {
        Some(assignment) => (tx.owners_seen(assignment.read), assignment.column),
        None => (None, "id"),
    };
    // Names only come from the code, or were checked: see `Object::table`.
    let seen: bool = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT FROM {}
                        WHERE id = $1 AND {})",
        record.object.table,
        crm_kernel::seen(record.object.table, in_charge, "", 2)
    )))
    .bind(id)
    .bind(owners)
    .fetch_one(tx.conn())
    .await?;
    if seen { Ok(()) } else { Err(refused()) }
}

/// Refuses settings where an event lacks its module or its schema, where two have the
/// same key, or where a schema is that of no event.
pub fn check(state: &SettingsState) -> Result<()> {
    let mut targets = HashSet::new();
    let mut keys = HashMap::new();
    let modules: HashMap<&str, &Value> = rows(state, MODULES)
        .iter()
        .filter_map(|row| Some((row["key"].as_str()?, row)))
        .collect();
    for row in rows(state, EVENTS) {
        let event: BusinessEvent = serde_json::from_value(row.clone())?;
        let Some(module) = modules.get(event.module.as_str()) else {
            return Err(Error::conflict(Reason::NeededModuleMissing {
                name: event.labels,
                needed: event.module,
            }));
        };
        targets.insert(event.target());
        let key = event.key.clone();
        if let Some(name) = keys.insert(key.clone(), event.labels) {
            return Err(Error::conflict(Reason::EventKeyTaken {
                key,
                name,
                module: serde_json::from_value(module["labels"].clone())?,
                archived: !module["archived_at"].is_null(),
            }));
        }
    }
    let mut lost = targets.clone();
    for schema in rows(state, SCHEMAS) {
        let Some(target) = schema["target"].as_str().filter(|one| is_event(Some(one))) else {
            continue;
        };
        if !targets.contains(target) {
            return Err(Error::Internal(format!("{target} is no event")));
        }
        lost.remove(target);
        let grouped = rows(state, FIELDS).iter();
        let mut grouped = grouped.filter(|field| field["schema_id"] == schema["id"]);
        if grouped.any(|field| field["type"] == "object") {
            return Err(Error::conflict(Reason::GroupNotHere));
        }
    }
    match lost.into_iter().next() {
        Some(target) => Err(Error::Internal(format!("{target} has no schema"))),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_key_says_where_it_comes_from() {
        assert_eq!(full_key("cases", None, "standby"), "cases.standby");
        let key = full_key("cases", Some("support_case"), "standby");
        assert_eq!(key, "cases.support_case.standby");
        let event = BusinessEvent {
            id: Uuid::nil(),
            module: "cases".to_owned(),
            key: key.clone(),
            labels: Labels::default(),
            roles: Vec::new(),
        };
        assert_eq!(event.target(), "m_cases.event:cases.support_case.standby");
        assert!(is_event(Some(&event.target())));
        assert_eq!(event_in(&event.target()), Some(&*key));
        assert_eq!(module_of(&event.target()), Some("cases"));
        assert_eq!(key_of(&event.name()), Some(&*key));
    }

    #[test]
    fn its_schema_is_told_apart() {
        let event = BusinessEvent {
            id: Uuid::nil(),
            module: "installation".to_owned(),
            key: "installation_requested".to_owned(),
            labels: Labels::default(),
            roles: Vec::new(),
        };
        let target = event.target();
        assert_eq!(target, "m_installation.event:installation_requested");
        assert!(is_event(Some(&target)));
        assert_eq!(event_in(&target), Some("installation_requested"));
        assert_eq!(event_in("m_sales:deal"), None);
        assert_eq!(module_of(&target), Some("installation"));
        assert_eq!(event.name(), "event.installation_requested");
        assert_eq!(key_of(&event.name()), Some("installation_requested"));
        for other in ["m_installation.event", "accounts", "accounts.addresses"] {
            assert!(!is_event(Some(other)), "{other}");
        }
        assert_eq!(key_of("events.created"), None);
        assert!(is_fact("m_sales:deal.updated"));
        assert!(!is_fact("contact.account_added"));
    }
}

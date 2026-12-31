//! The automations that a tenant sets, in its modules.

use std::collections::BTreeMap;

use crm_kernel::culture::{self, Labels};
use crm_kernel::processes::Process;
use crm_kernel::uses::{self, Setting};
use crm_kernel::{Error, OWN_PREFIX, Reason as Common, Result, SettingsState, TenantTx, events};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use super::engine;
use super::model::{Automation as Definition, path_of};
use crate::model::check_key;
use crate::objects::{AUTOMATION_CREATED, AUTOMATION_DELETED, AUTOMATION_UPDATED};
use crate::store::{SHOWN, Workflow, check_links};
use crate::{AUTOMATION, AUTOMATIONS, Reason};

const COLUMNS: &str = "id, module, key, labels, object, version, definition, places";

/// Furthest that a box can be drawn: nobody goes there by hand.
const FURTHEST: i32 = 100_000;

/// Between the module and the key, in its full name.
const NAMED: &str = ".automation:";

/// Where a box is drawn, from the first corner of the drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "AutomationPlace")]
pub struct Place {
    x: i32,
    y: i32,
}

/// By key of the box. The screen places the others.
type Places = BTreeMap<String, Place>;

#[derive(Clone, Debug, sqlx::FromRow, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Automation {
    pub id: Uuid,
    /// Key of its module.
    pub module: String,
    pub key: String,
    #[sqlx(json)]
    pub labels: Labels,
    /// Type of the records that it is about.
    pub object: String,
    /// One more each time that what it does is saved.
    pub version: i32,
    #[sqlx(json)]
    pub definition: Definition,
    #[sqlx(json)]
    pub places: Places,
}

impl Automation {
    /// For all that looks at what a workflow uses.
    pub fn as_workflow(&self) -> Workflow {
        Workflow {
            id: self.id,
            module: self.module.clone(),
            key: self.key.clone(),
            labels: self.labels.clone(),
            object: self.object.clone(),
            version: self.version,
            definition: self.definition.as_steps(),
        }
    }
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct AutomationInput {
    /// Made from its name in English. It never changes.
    key: String,
    labels: Labels,
    /// Never changes.
    object: String,
    definition: Definition,
    #[serde(default)]
    places: Places,
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct AutomationUpdate {
    /// The one that was read.
    version: i32,
    labels: Labels,
    definition: Definition,
    #[serde(default)]
    places: Places,
}

pub async fn all(tx: &mut TenantTx) -> Result<Vec<Automation>> {
    let sql = format!("SELECT {COLUMNS} FROM workflows.automations WHERE {SHOWN} ORDER BY id");
    let all = sqlx::query_as(AssertSqlSafe(sql));
    Ok(all.fetch_all(tx.conn()).await?)
}

pub async fn as_workflows(tx: &mut TenantTx) -> Result<Vec<Workflow>> {
    let all = all(tx).await?;
    Ok(all.iter().map(Automation::as_workflow).collect())
}

/// The same among settings that go to another environment.
pub fn kept(settings: &SettingsState) -> Result<Vec<Workflow>> {
    let rows = settings.get(AUTOMATIONS).cloned().unwrap_or_default();
    let all: Vec<Automation> = serde_json::from_value(Value::Array(rows))?;
    Ok(all.iter().map(Automation::as_workflow).collect())
}

/// Its full name, for what starts it: `m_support.automation:welcome`.
pub fn name_of(module: &str, key: &str) -> String {
    format!("{OWN_PREFIX}{module}{NAMED}{key}")
}

/// The one with this full name. It does not change until the end of the transaction.
pub async fn named(tx: &mut TenantTx, name: &str) -> Result<Option<Automation>> {
    let name = name.strip_prefix(OWN_PREFIX);
    let Some((module, key)) = name.and_then(|name| name.split_once(NAMED)) else {
        return Ok(None);
    };
    let sql = format!(
        "SELECT {COLUMNS} FROM workflows.automations
         WHERE module = $1 AND key = $2 AND {SHOWN} FOR SHARE"
    );
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(module).bind(key);
    Ok(found.fetch_optional(tx.conn()).await?)
}

/// What a service that starts one has to know of it.
pub async fn process(tx: &mut TenantTx, name: &str) -> Result<Option<Process>> {
    let found = named(tx, name).await?;
    Ok(found.map(|one| Process {
        labels: one.labels,
        object: one.object,
    }))
}

/// Those that this event can start, on records of this type if one is given. They do not
/// change until the end of the transaction.
pub async fn started_by(
    tx: &mut TenantTx,
    event: &str,
    object: Option<&str>,
) -> Result<Vec<Automation>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM workflows.automations
         WHERE ($1::text IS NULL OR object = $1) AND {SHOWN}
             AND definition -> 'starts' @> jsonb_build_array(jsonb_build_object('event', $2::text))
         ORDER BY id FOR SHARE"
    );
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(object).bind(event);
    Ok(found.fetch_all(tx.conn()).await?)
}

async fn find(tx: &mut TenantTx, module: &str, key: &str) -> Result<Automation> {
    let sql = format!(
        "SELECT {COLUMNS} FROM workflows.automations
         WHERE module = $1 AND key = $2 AND {SHOWN} FOR UPDATE"
    );
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(module).bind(key);
    let found = found.fetch_optional(tx.conn()).await?;
    found.ok_or(Error::NotFound)
}

pub async fn create(
    tx: &mut TenantTx,
    module: String,
    input: AutomationInput,
) -> Result<Automation> {
    crm_schemas::check_module(tx, &module).await?;
    let reference = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", reference)?;
    check_key(&input.key).map_err(|error| error.on("key"))?;
    let taken = "SELECT labels FROM workflows.automations WHERE module = $1 AND key = $2";
    let taken: Option<Json<Labels>> = sqlx::query_scalar(taken)
        .bind(&module)
        .bind(&input.key)
        .fetch_optional(tx.conn())
        .await?;
    if let Some(Json(name)) = taken {
        let key = input.key;
        return Err(Error::conflict(Reason::AutomationKeyTaken { key, name }).on("key"));
    }
    check_names(tx, &module, &labels, None).await?;
    let definition = validated(input.definition)?;
    check_uses(tx, &module, &input.object, &definition).await?;
    let places = drawn(input.places, &definition);
    let created: Automation = sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO workflows.automations ({COLUMNS})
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
    events::record(tx, AUTOMATION_CREATED, created.id).await?;
    Ok(created)
}

/// Makes a new version, unless only the drawing changed: what runs then has nothing new to
/// follow. Nothing at all if it is the same.
pub async fn update(
    tx: &mut TenantTx,
    (module, key): (&str, &str),
    input: AutomationUpdate,
) -> Result<Automation> {
    let before = find(tx, module, key).await?;
    if before.version != input.version {
        let last = events::history(tx, before.id, None, 1).await?;
        let by = last.into_iter().next().and_then(|event| event.actor_name);
        return Err(Error::conflict(Reason::AutomationChanged { by }));
    }
    let reference = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", reference)?;
    check_names(tx, module, &labels, Some(before.id)).await?;
    let definition = validated(input.definition)?;
    let places = drawn(input.places, &definition);
    let same = labels == before.labels && definition == before.definition;
    if same && places == before.places {
        return Ok(before);
    }
    if !same {
        check_uses(tx, module, &before.object, &definition).await?;
    }
    let saved: Automation = sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE workflows.automations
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
    events::record(tx, AUTOMATION_UPDATED, saved.id).await?;
    Ok(saved)
}

/// What it is doing ends on the version that it follows.
pub async fn delete(tx: &mut TenantTx, module: &str, key: &str) -> Result<()> {
    // Nor does anything start to rely on it meanwhile.
    uses::lock(tx).await?;
    let found = find(tx, module, key).await?;
    let setting = Setting {
        kind: AUTOMATION,
        within: module,
        key,
    };
    let mut used_by = uses::of(tx, setting).await?;
    used_by.retain(|one| one.id != found.id);
    if !used_by.is_empty() {
        return Err(Error::conflict(Common::SettingUsed { used_by }));
    }
    sqlx::query("DELETE FROM workflows.automations WHERE id = $1")
        .bind(found.id)
        .execute(tx.conn())
        .await?;
    events::record(tx, AUTOMATION_DELETED, found.id).await
}

fn validated(definition: Definition) -> Result<Definition> {
    let checked = definition.validated();
    let definition = checked.map_err(|error| error.within("definition"))?;
    // Never one that the engine could not follow.
    engine::start(&definition)?;
    Ok(definition)
}

/// What it leads to exists, and its module can use it: the same as for a workflow.
async fn check_uses(
    tx: &mut TenantTx,
    module: &str,
    object: &str,
    definition: &Definition,
) -> Result<()> {
    let checked = check_links(tx, module, object, &definition.as_steps()).await;
    checked.map_err(|error| match error.field().map(path_of) {
        Some(path) => error.on(path),
        None => error,
    })
}

/// Those of its boxes, no further than anyone goes.
fn drawn(places: Places, definition: &Definition) -> Places {
    let near = |at: i32| at.clamp(-FURTHEST, FURTHEST);
    let places = places.into_iter();
    let known = places.filter(|(key, _)| definition.find(key).is_some());
    let near = known.map(|(key, at)| {
        let (x, y) = (near(at.x), near(at.y));
        (key, Place { x, y })
    });
    near.collect()
}

/// Two automations of a module never have the same name, in the same language.
async fn check_names(
    tx: &mut TenantTx,
    module: &str,
    labels: &Labels,
    except: Option<Uuid>,
) -> Result<()> {
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT language, theirs.value
         FROM workflows.automations a, jsonb_each_text(a.labels) theirs (language, value)
         JOIN jsonb_each_text($1) ours (language, value) USING (language)
         WHERE a.module = $2 AND a.id IS DISTINCT FROM $3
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
            let error = Error::conflict(Reason::AutomationExists { name });
            Err(error.on(format!("labels.{language}")))
        }
    }
}

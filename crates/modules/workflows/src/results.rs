//! What the services written in Rust give: an action that comes after reads it, at the place
//! `result.<action>`, as it would read a field of a record.
//!
//! It is known until the record leaves the step or, in an automation, until the run is over.
//! Nothing of it is in the history, which only tells the service and its version.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crm_guards::{Information, Kind, Place};
use crm_kernel::culture::Labels;
use crm_kernel::people::Person;
use crm_kernel::{Result, SettingsState, TenantTx};
use crm_presets::Fill;
use crm_services::{Field, FieldKind, Inputs, RustContent, RustService};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::model::{Action, Definition, Step};

/// In front of the key of the action, in a place.
pub const RESULT: &str = "result.";

/// By key of the action, then of what its service gives.
pub type Results = BTreeMap<String, Inputs>;

/// A service written in Rust that was called, for the history.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, rename = "WorkflowComputed")]
pub struct Computed {
    pub service: Labels,
    pub version: String,
}

/// What the actions of the step where a record is gave so far.
pub async fn of(tx: &mut TenantTx, instance: Uuid) -> Result<Results> {
    let sql = "SELECT given FROM workflows.results WHERE instance_id = $1";
    let found = sqlx::query_scalar(sql).bind(instance);
    let found: Option<Json<Results>> = found.fetch_optional(tx.conn()).await?;
    Ok(found.map(|Json(found)| found).unwrap_or_default())
}

/// The record leaves its step.
pub async fn forget(tx: &mut TenantTx, instance: Uuid) -> Result<()> {
    sqlx::query("DELETE FROM workflows.results WHERE instance_id = $1")
        .bind(instance)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// What it knows of someone goes with them.
pub async fn forget_person(tx: &mut TenantTx, person: &Person) -> Result<()> {
    sqlx::query(
        "DELETE FROM workflows.results r USING workflows.instances i
         WHERE i.id = r.instance_id AND ((i.object = $1 AND i.record_id = $2)
             OR kernel.speaks_of(r.given, $3, $4))",
    )
    .bind(person.object)
    .bind(person.id)
    .bind(&person.emails)
    .bind(&person.phones)
    .execute(tx.conn())
    .await?;
    sqlx::query(
        "UPDATE workflows.progress p SET results = '{}' FROM workflows.runs r
         WHERE r.id = p.run_id AND ((r.object = $1 AND r.record_id = $2)
             OR kernel.speaks_of(p.results, $3, $4))",
    )
    .bind(person.object)
    .bind(person.id)
    .bind(&person.emails)
    .bind(&person.phones)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Keeps what an action that is still to come at this step reads, and nothing else.
pub async fn keep(
    tx: &mut TenantTx,
    instance: Uuid,
    step: &Step,
    mut results: Results,
) -> Result<()> {
    let later = step.timed_actions.iter().chain(&step.exit_actions);
    let read: BTreeSet<&str> = later
        .flat_map(Action::sources)
        .filter_map(|(place, _)| place.strip_prefix(RESULT))
        .collect();
    results.retain(|key, _| read.contains(key.as_str()));
    if results.is_empty() {
        return forget(tx, instance).await;
    }
    sqlx::query(
        "INSERT INTO workflows.results (instance_id, given) VALUES ($1, $2)
         ON CONFLICT (instance_id) DO UPDATE SET given = EXCLUDED.given",
    )
    .bind(instance)
    .bind(Json(results))
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// What a text can show of something that a service gives.
pub fn information(field: &Field) -> Option<Information> {
    let kind = match field.kind {
        FieldKind::Text => Kind::Text,
        FieldKind::Number => Kind::Number,
        FieldKind::Boolean => Kind::Boolean,
        FieldKind::Date => Kind::Date,
        _ => return None,
    };
    Some(Information {
        key: field.key.clone(),
        labels: field.labels.clone(),
        kind,
        list: None,
        choices: crm_kernel::structure::Choices::NONE,
        archived: false,
        property: None,
        of_link: false,
        place: Place::Column(field.key.clone()),
    })
}

/// The services written in Rust, by their full name.
pub struct InRust(HashMap<String, RustContent>);

impl InRust {
    fn new(services: Vec<RustService>) -> Self {
        let services = services.into_iter();
        Self(
            services
                .map(|one| (one.name(), one.definition.0.content))
                .collect(),
        )
    }

    pub async fn all(tx: &mut TenantTx) -> Result<Self> {
        Ok(Self::new(crm_services::rust_services(tx).await?))
    }

    pub fn kept(settings: &SettingsState) -> Result<Self> {
        Ok(Self::new(crm_services::rust_kept(settings)?))
    }

    /// Whether the actions give each service all that it needs and nothing else, and only
    /// read what it gives.
    pub fn suit(&self, definition: &Definition) -> bool {
        definition.actions().all(|(.., action)| {
            self.is_given(action)
                && reads(definition, action)
                    .all(|(service, key)| self.0.get(service).is_some_and(|one| one.gives(key)))
        })
    }

    fn is_given(&self, action: &Action) -> bool {
        if !action.computes() {
            return true;
        }
        let Some(content) = self.0.get(&action.service) else {
            return false;
        };
        let known = |key: &String| content.inputs.iter().any(|one| one.key == *key);
        let mut required = content.inputs.iter().filter(|one| one.required);
        action.values.keys().all(known) && required.all(|one| action.values.contains_key(&one.key))
    }
}

/// What an action reads of the results of others: the service, and the key of what it gives.
fn reads<'a>(
    definition: &'a Definition,
    action: &'a Action,
) -> impl Iterator<Item = (&'a str, &'a str)> {
    action.sources().filter_map(|(place, field)| {
        let of = place.strip_prefix(RESULT)?;
        let mut actions = definition.actions();
        let (.., maker) = actions.find(|(.., one)| one.key == of)?;
        Some((maker.service.as_str(), field?))
    })
}

/// Whether an action reads this, of what this service gives.
pub fn uses_output(definition: &Definition, service: &str, key: &str) -> bool {
    let mut actions = definition.actions();
    actions.any(|(.., action)| reads(definition, action).any(|one| one == (service, key)))
}

/// Whether an action gives something to this input of a service.
pub fn uses_input(definition: &Definition, service: &str, key: &str) -> bool {
    let mut actions = definition.actions();
    actions.any(|(.., one)| one.service == service && one.values.contains_key(key))
}

/// Whether an action always gives it this value of a list. `input`: full name of the service,
/// then a dot and the key of the input.
pub fn uses_choice(definition: &Definition, input: &str, choice: &str) -> bool {
    let Some((service, key)) = input.rsplit_once('.') else {
        return false;
    };
    let mut actions = definition.actions();
    actions.any(|(.., one)| {
        one.service == service
            && matches!(one.values.get(key),
                Some(Fill::Constant { value: Value::String(value) }) if value == choice)
    })
}

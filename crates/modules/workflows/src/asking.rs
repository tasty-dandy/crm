//! What a button asks for before the record goes on: fields of this record, filled in at that
//! moment. Whoever can press it can fill them in, even if they cannot change the record.

use std::collections::HashSet;

use crm_kernel::fields::{Field, Kind};
use crm_kernel::records::{self, RecordType, Values};
use crm_kernel::{Error, Reason as Common, Result, TenantTx, events};
use crm_schemas::{property_key, record_fields, record_values, specialization_key};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::model::Button;
use crate::wrongs::Wrongs;

/// How many fields a button can ask for.
const MAX_ASKED: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowAsked")]
pub struct Asked {
    /// Key of a field of the record: `name`, or `extended.reason`.
    pub field: String,
    /// Nobody goes on without it. A field that the record always needs is anyway.
    #[serde(default)]
    pub required: bool,
    /// It opens with the value that the record has. Otherwise it opens empty, and what is left
    /// empty changes nothing.
    #[serde(default)]
    pub filled: bool,
}

/// What a button asks for about a record, and what is there when it opens.
#[derive(Debug, Default)]
pub struct Asks {
    pub fields: Vec<Field>,
    pub start: Values,
}

/// Whether a button can ask for it. What only some records have is filled in there, and a
/// record of the CRM that a field of its own leads to is chosen on its page.
pub fn can_ask(field: &Field) -> bool {
    specialization_key(&field.key).is_none()
        && (property_key(&field.key).is_some() || field.kind != Kind::Record)
}

/// Those that a button can ask for.
pub async fn offered(tx: &mut TenantTx, record: &RecordType) -> Result<Vec<Field>> {
    let (mut fields, _) = record_fields(tx, record).await?;
    fields.retain(can_ask);
    Ok(fields)
}

/// Twice the same field, or too many.
pub fn clean(asks: &[Asked], path: &str, wrong: &mut Wrongs) {
    if asks.len() > MAX_ASKED {
        let error = Error::invalid(crm_schemas::Reason::TooManyItems { max: MAX_ASKED });
        wrong.add(error.on(format!("{path}.asks")));
    }
    let mut known = HashSet::new();
    for (rank, one) in asks.iter().enumerate() {
        let refused = match one.field.as_str() {
            "" => Error::invalid(Common::Required),
            field if !known.insert(field) => Error::invalid(Reason::AskedTwice),
            _ => continue,
        };
        wrong.add(refused.on(format!("{path}.asks[{rank}].field")));
    }
}

/// What it asks for now. A field that is gone since is no longer asked.
pub async fn asks(
    tx: &mut TenantTx,
    record: &RecordType,
    id: Uuid,
    button: &Button,
) -> Result<Asks> {
    if button.asks.is_empty() {
        return Ok(Asks::default());
    }
    let offered = offered(tx, record).await?;
    let now = crm_schemas::current(tx, record, id).await?;
    let mut all = Asks::default();
    for asked in &button.asks {
        let Some(field) = offered.iter().find(|field| field.key == asked.field) else {
            continue;
        };
        if let Some(value) = now.get(&field.key).filter(|_| asked.filled) {
            all.start.insert(field.key.clone(), value.clone());
        }
        let required = field.required || asked.required;
        all.fields.push(Field {
            required,
            ..field.clone()
        });
    }
    Ok(all)
}

/// Writes the answers on the record. What was not given stays as it opened. Gives the event
/// that tells it, if this changed anything.
pub async fn answer(
    tx: &mut TenantTx,
    record: &RecordType,
    id: Uuid,
    asks: &Asks,
    given: &Values,
) -> Result<Option<Uuid>> {
    // What it has can be a mask, or a value that would be refused now: nobody typed it.
    let stays = |key: &String| match given.get(key) {
        None => asks.start.contains_key(key),
        given => given == asks.start.get(key),
    };
    let fields = asks.fields.iter().filter(|field| !stays(&field.key));
    let fields: Vec<Field> = fields.cloned().collect();
    let given = given.iter().filter(|(key, _)| !stays(key));
    let given = given.map(|(key, value)| (key.clone(), value.clone()));
    let norms = crm_schemas::norms(tx, &crm_schemas::norms_of(&fields)).await?;
    let checked = crm_services::check(&fields, &norms, &given.collect()).map_err(plain)?;
    let emptied = fields.iter().map(|field| &field.key);
    let emptied = emptied.filter(|key| asks.start.contains_key(*key));
    let mut changed: Map<_, _> = emptied.map(|key| (key.clone(), Value::Null)).collect();
    changed.extend(checked);
    if changed.is_empty() {
        return Ok(None);
    }
    records::change(tx, record.object.name, id, &record_values(&changed)).await?;
    events::just_recorded(tx, id).await
}

/// An error about a field, told by its key.
fn plain(error: Error) -> Error {
    let key = error.field().and_then(|at| at.strip_prefix("inputs."));
    match key.map(str::to_owned) {
        Some(key) => error.on(key),
        None => error,
    }
}

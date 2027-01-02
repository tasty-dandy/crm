//! The preset that completes the records that an import makes, as it does for a form.
//!
//! A column wins over it, even when its cell is empty, and so does what the import says for all
//! of them. It is read each time, for whoever imports: what changed in it counts at once. One
//! that was deleted, or whose values are not all accepted any more, is never left out without a
//! word: the import waits for another choice.

use std::collections::{BTreeMap, HashSet};

use crm_kernel::culture::Labels;
use crm_kernel::masks::masked;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{Error, Named, Result, TenantTx};
use crm_presets::Filled;
use crm_schemas::{AskedPeople, Definition};
use serde::Serialize;
use serde_json::{Value, json};
use ts_rs::TS;
use uuid::Uuid;

pub use crm_presets::Filling;

use crate::model::{Object, Settings, extended, extended_name};
use crate::plan::Values;
use crate::reason::Reason;
use crate::slots;
use crate::{IMPORT, RUN, store};

/// A preset, with what it would give to the records that the person would import.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportPreset")]
pub struct Offered {
    pub id: Uuid,
    pub labels: Labels,
    /// In the order of the record.
    pub fields: Vec<Told>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportPresetField")]
pub struct Told {
    /// As the columns write it.
    pub field: String,
    pub labels: Labels,
    /// As the preview tells it: a masked one is only told in part, and someone by their name.
    pub value: Value,
    /// Names of the values of a list, by key.
    pub words: BTreeMap<String, Labels>,
    /// It is read for whoever imports, and can be another one for someone else.
    pub copied: bool,
    /// The field does not take the value of the preset any more.
    pub withdrawn: bool,
}

/// Only what the object has: a field can be archived since.
fn known(object: &Object, mut filling: Filling) -> Filling {
    let has = |name: &str| object.slot(name).is_some() || object.property(name).is_some();
    filling.fields.retain(|one| has(&one.key));
    filling
}

/// The names of the fields that it fills now.
pub fn given(preset: Option<&Filling>) -> impl Iterator<Item = &str> {
    let fields = preset.into_iter().flat_map(|preset| &preset.fields);
    let fields = fields.filter(|one| one.value.is_some());
    fields.map(|one| one.key.as_str())
}

/// Whether nothing of the import says what this field has.
fn is_free(settings: &Settings, name: &str) -> bool {
    let mut columns = settings.columns.iter();
    !settings.fixed.contains_key(name) && !columns.any(|one| one.field.as_deref() == Some(name))
}

/// What it writes in a new record, by key.
pub fn values(preset: Option<&Filling>, settings: &Settings) -> Values {
    let fields = preset.into_iter().flat_map(|preset| &preset.fields);
    let fields = fields.filter(|one| is_free(settings, &one.key));
    let fields = fields.filter_map(|one| {
        let key = extended(&one.key).unwrap_or(&one.key);
        Some((key.to_owned(), one.value.clone()?))
    });
    fields.collect()
}

async fn find(tx: &mut TenantTx, object: &Object, id: Uuid) -> Result<Option<Filling>> {
    let ctx = tx.context().clone();
    let target = object.table().target;
    let found = crm_presets::chosen(tx, &ctx, object.tables(), target, id).await?;
    Ok(found.map(|found| known(object, found)))
}

/// The one of an import as it is now. Refuses when it could not do all that it says.
pub async fn still(
    tx: &mut TenantTx,
    object: &Object,
    settings: &Settings,
) -> Result<Option<Filling>> {
    let Some(id) = settings.preset else {
        return Ok(None);
    };
    let found = find(tx, object, id).await?;
    let found = found.ok_or_else(|| Error::conflict(Reason::PresetGone))?;
    let gone = |one: &&Filled| one.withdrawn && is_free(settings, &one.key);
    if let Some(one) = found.fields.iter().find(gone) {
        return Err(Error::conflict(Reason::PresetValueGone {
            preset: found.labels.clone(),
            name: label(object, &one.key),
        }));
    }
    Ok(Some(found))
}

/// The same when someone saves it. They can only choose one that their profile gives, and keep
/// the one that was there `before`.
pub async fn chosen(
    tx: &mut TenantTx,
    object: &Object,
    settings: &Settings,
    before: Option<Uuid>,
) -> Result<Option<Filling>> {
    let found = still(tx, object, settings).await?;
    if let Some(id) = settings.preset.filter(|_| settings.preset != before) {
        let offered = all(tx, object).await?;
        if !offered.iter().any(|one| one.id == id) {
            return Err(Error::forbidden(Reason::PresetNotOffered));
        }
    }
    Ok(found)
}

async fn all(tx: &mut TenantTx, object: &Object) -> Result<Vec<Filling>> {
    let ctx = tx.context().clone();
    let target = object.table().target;
    let all = crm_presets::offered(tx, &ctx, object.tables(), target).await?;
    Ok(all.into_iter().map(|one| known(object, one)).collect())
}

fn label(object: &Object, name: &str) -> Labels {
    let property = || Some(object.property(name)?.labels.clone());
    object.label(name).or_else(property).unwrap_or_default()
}

/// Those that whoever asks can choose for the new records of an object.
pub async fn offered(tx: &mut TenantTx, object: &Object) -> Result<Vec<Offered>> {
    let mut offered = Vec::new();
    for one in all(tx, object).await? {
        offered.push(tell(tx, object, one).await?);
    }
    Ok(offered)
}

/// The one of an import, for whoever looks at it. `None` once it is not there any more.
pub async fn told(
    tx: &mut TenantTx,
    object: &Object,
    settings: &Settings,
) -> Result<Option<Offered>> {
    let Some(id) = settings.preset else {
        return Ok(None);
    };
    match find(tx, object, id).await? {
        Some(found) => Ok(Some(tell(tx, object, found).await?)),
        None => Ok(None),
    }
}

async fn tell(tx: &mut TenantTx, object: &Object, filling: Filling) -> Result<Offered> {
    let masks = object.masked(tx).await?;
    let own = object.slots.iter().filter(|slot| slot.field.is_none());
    let properties = object.definition.iter();
    let properties = properties.flat_map(Definition::active_fields);
    let order: Vec<String> = own
        .map(|slot| slot.name.clone())
        .chain(properties.map(|field| extended_name(&field.key)))
        .collect();
    let mut all = filling.fields;
    all.sort_by_key(|one| order.iter().position(|name| *name == one.key));
    let mut fields = Vec::new();
    for one in all {
        let value = one.value.unwrap_or_default();
        let property = object.property(&one.key);
        let target = property.and_then(|field| field.target.as_deref());
        let value = match (masks.get(&one.key), target) {
            (Some(shown), _) => masked(&value, *shown),
            (None, Some(target)) => match crm_schemas::names_people(target) {
                Some(who) => people(tx, who, &value).await?,
                None => value,
            },
            (None, None) => value,
        };
        // The screens know the lists of the tenant, and not those of the program.
        let words = match object.slot(&one.key) {
            Some(slot) if slot.field.is_none() => slots::named(tx, slot).await?,
            _ => Vec::new(),
        };
        let words = words.into_iter().filter(|word| value == word.key);
        fields.push(Told {
            words: words.map(|word| (word.key, word.labels)).collect(),
            labels: label(object, &one.key),
            field: one.key,
            value,
            copied: one.copied,
            withdrawn: one.withdrawn,
        });
    }
    Ok(Offered {
        id: filling.id,
        labels: filling.labels,
        fields,
    })
}

/// Ids, with the names of whom they are.
async fn people(tx: &mut TenantTx, who: Named, value: &Value) -> Result<Value> {
    let id = |value: &Value| value.as_str()?.parse::<Uuid>().ok();
    let ids: Vec<Uuid> = match value {
        Value::Array(all) => all.iter().filter_map(id).collect(),
        one => id(one).into_iter().collect(),
    };
    if ids.is_empty() {
        return Ok(Value::Null);
    }
    let found = crm_schemas::people(tx, who, AskedPeople::Ids(&ids)).await?;
    let found = found.iter();
    let named = found.map(|one| json!({ "id": one.id, "name": one.name }));
    let mut named: Vec<Value> = named.collect();
    Ok(match value.is_array() {
        true => named.into(),
        false => named.pop().unwrap_or_default(),
    })
}

/// The imports that complete their records with a preset, among those that whoever asks may
/// know of.
pub async fn users(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    let id = (setting.kind == crm_presets::PRESET).then_some(setting.key);
    let Some(id) = id.and_then(|id| id.parse().ok()) else {
        return Ok(Vec::new());
    };
    if !tx.allows(RUN) {
        return Ok(Vec::new());
    }
    let imports = store::with_preset(tx, id).await?;
    if imports.is_empty() {
        return Ok(Vec::new());
    }
    let written: HashSet<&str> = Object::all(tx).await?.into_iter().collect();
    let seen = imports.into_iter();
    let seen = seen.filter(|import| written.contains(import.object.as_str()));
    let usage = seen.map(|import| Usage {
        object: IMPORT,
        id: import.id,
        labels: Labels::in_every_language(&import.name),
    });
    Ok(usage.collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Column, OnExisting};

    fn filled(key: &str, value: Option<&str>) -> Filled {
        Filled {
            key: key.to_owned(),
            value: value.map(Value::from),
            copied: false,
            withdrawn: false,
        }
    }

    #[test]
    fn a_column_and_what_the_import_says_win_over_the_preset() {
        let preset = Filling {
            id: Uuid::from_u128(1),
            labels: Labels::in_every_language("Salon"),
            fields: vec![
                filled("status", Some("prospect")),
                filled("extended.origin", Some("fair")),
                filled("extended.category", Some("furniture")),
                filled("extended.color", Some("blue")),
                filled("extended.owner", None),
            ],
        };
        let column = Column {
            name: "Famille".to_owned(),
            field: Some("extended.category".to_owned()),
            clear: false,
            form: None,
            words: BTreeMap::new(),
            by: None,
        };
        let settings = Settings {
            sheet: None,
            on_existing: OnExisting::Update,
            columns: vec![column],
            fixed: [("extended.color".to_owned(), "red".to_owned())].into(),
            preset: Some(preset.id),
        };
        let values = Value::Object(values(Some(&preset), &settings));
        // By the keys of the records, and nothing for what it has nothing for.
        assert_eq!(values, json!({ "status": "prospect", "origin": "fair" }));
        let given: Vec<&str> = given(Some(&preset)).collect();
        assert_eq!(given.len(), 4);
        assert!(!given.contains(&"extended.owner"));
        assert!(super::values(None, &settings).is_empty());
    }

    #[test]
    fn the_settings_of_former_runs_have_no_preset() {
        let former = json!({ "sheet": null, "on_existing": "update", "columns": [] });
        let settings: Settings = serde_json::from_value(former).unwrap();
        assert_eq!(settings.preset, None);
    }
}

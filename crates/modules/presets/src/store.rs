use std::collections::{HashMap, HashSet};

use crm_kernel::SettingsState;
use crm_kernel::culture::{self, Labels};
use crm_kernel::elements::{self, Element, Kind, Row};
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Context, Error, Result, TenantTx, auth, events};
use crm_schemas::{Definition, Field, Table};
use serde_json::{Map, Value, json};
use sqlx::types::Json;
use uuid::Uuid;

use crate::fillable::{self, Target};
use crate::model::{
    AvailablePreset, Fill, Fills, GivenPreset, Preset, PresetDetail, PresetInput, PresetProfile,
    PresetUpdate,
};
use crate::source::{self, Reader, Slot, Source};
use crate::{PRESET, Reason, TABLE, objects};

type Values = Map<String, Value>;

/// The fields that always have the same value, with it.
fn constants_in(fills: &Fills) -> Values {
    let constant = |(key, fill): (&String, &Fill)| match fill {
        Fill::Constant { value } => Some((key.clone(), value.clone())),
        _ => None,
    };
    fills.iter().filter_map(constant).collect()
}

/// What each field is given now. A source that has nothing gives nothing.
async fn values_now(
    tx: &mut TenantTx,
    fills: &Fills,
    parent: Option<&'static Table>,
    sources: &[Source],
    reader: &mut Reader<'_>,
) -> Result<Values> {
    let mut values = Values::new();
    for (key, fill) in fills {
        let value = match fill {
            Fill::Constant { value } => Some(value.clone()),
            Fill::Copy { source } => {
                let source = sources.iter().find(|one| one.key == *source);
                match source.zip(parent) {
                    Some((source, parent)) => reader.get(tx, parent, source).await?,
                    // Of a module or of a property that is gone.
                    None => None,
                }
            }
            // Refused when it is saved.
            _ => None,
        };
        values.extend(value.map(|value| (key.clone(), value)));
    }
    Ok(values)
}

/// The first presets had values only: see the migration `0002_fill_modes.sql`. No
/// value is an object.
pub fn upgrade(state: &mut SettingsState) {
    let presets = state.get_mut(TABLE).into_iter().flatten();
    for preset in presets {
        for column in ["fields", "extended"] {
            let fills = preset[column].as_object_mut().into_iter().flatten();
            for (_, fill) in fills.filter(|(_, fill)| !fill.is_object()) {
                *fill = json!({ "mode": "constant", "value": fill.take() });
            }
        }
    }
}

/// Not those of what is archived.
async fn presets(tx: &mut TenantTx) -> Result<Vec<Preset>> {
    let hidden = crm_schemas::hidden_tables(tx).await?;
    let presets = sqlx::query_as(
        "SELECT id, target, labels, fields, extended FROM presets.presets ORDER BY id",
    );
    let mut presets: Vec<Preset> = presets.fetch_all(tx.conn()).await?;
    presets.retain(|preset| !hidden.contains(&preset.target));
    Ok(presets)
}

/// All of them, for « Modules ». They have no key.
pub async fn elements(tx: &mut TenantTx) -> Result<Vec<Element>> {
    let row = Row {
        key: "NULL::text",
        labels: "labels",
        module: "NULL::text",
        archived_at: "schemas.archived_at(target)",
    };
    elements::rows(tx, Kind::Preset, TABLE, row).await
}

/// What uses a preset and keeps working without it: nothing refuses to delete it.
pub async fn users(tx: &mut TenantTx, id: Uuid) -> Result<Vec<Usage>> {
    let key = id.to_string();
    let setting = Setting {
        kind: PRESET,
        within: "",
        key: &key,
    };
    uses::of(tx, setting).await
}

/// With the profiles that have them.
pub async fn all(tx: &mut TenantTx) -> Result<Vec<PresetDetail>> {
    let given: Vec<(Uuid, Uuid, bool)> = sqlx::query_as(
        "SELECT preset_id, profile_id, is_default FROM presets.profile_presets ORDER BY id",
    )
    .fetch_all(tx.conn())
    .await?;
    let mut profiles: HashMap<Uuid, Vec<PresetProfile>> = HashMap::new();
    for (preset, profile_id, is_default) in given {
        profiles.entry(preset).or_default().push(PresetProfile {
            profile_id,
            is_default,
        });
    }
    let mut all = Vec::new();
    for preset in presets(tx).await? {
        all.push(PresetDetail {
            profiles: profiles.remove(&preset.id).unwrap_or_default(),
            used_by: users(tx, preset.id).await?,
            preset,
        });
    }
    Ok(all)
}

pub async fn get(tx: &mut TenantTx, id: Uuid) -> Result<PresetDetail> {
    let mut all = all(tx).await?.into_iter();
    all.find(|detail| detail.preset.id == id)
        .ok_or(Error::NotFound)
}

/// Those of the profile of the person, by age, `only` for this target if there is
/// one. `parent`: the record that a new row of it will belong to. An access token
/// has none.
pub async fn available(
    tx: &mut TenantTx,
    ctx: &Context,
    tables: &[&'static Table],
    only: Option<&str>,
    parent: Option<Uuid>,
) -> Result<Vec<AvailablePreset>> {
    let given = given_to(tx, ctx).await?;
    if given.is_empty() {
        return Ok(Vec::new());
    }
    let mut all = presets(tx).await?;
    all.retain(|preset| given.contains_key(&preset.id));
    all.retain(|preset| only.is_none_or(|only| only == preset.target));
    let parent = parent.filter(|_| only.is_some());
    let found = now(tx, ctx, tables, all, parent).await?.into_iter();
    let found = found.map(|(preset, fields, extended)| AvailablePreset {
        is_default: given[&preset.id],
        id: preset.id,
        target: preset.target,
        labels: preset.labels,
        fields,
        extended,
    });
    Ok(found.collect())
}

/// Those that the profile of whoever asks gives, each with whether it is the usual one.
async fn given_to(tx: &mut TenantTx, ctx: &Context) -> Result<HashMap<Uuid, bool>> {
    let Some(profile) = auth::own_profile(tx, ctx).await? else {
        return Ok(HashMap::new());
    };
    let given: Vec<(Uuid, bool)> = sqlx::query_as(
        "SELECT preset_id, is_default FROM presets.profile_presets WHERE profile_id = $1",
    )
    .bind(profile)
    .fetch_all(tx.conn())
    .await?;
    Ok(given.into_iter().collect())
}

/// Those of a record that whoever asks can choose, for what makes records without a form.
pub async fn offered(
    tx: &mut TenantTx,
    ctx: &Context,
    tables: &[&'static Table],
    target: &str,
) -> Result<Vec<Filling>> {
    let given = given_to(tx, ctx).await?;
    if given.is_empty() {
        return Ok(Vec::new());
    }
    let mut all = presets(tx).await?;
    all.retain(|preset| preset.target == target && given.contains_key(&preset.id));
    let all = now(tx, ctx, tables, all, None).await?;
    Ok(all.into_iter().map(Filling::of).collect())
}

/// The same for one that was chosen already, maybe by someone else: whoever asks does not need
/// to have it. `None` once it is not there any more.
pub async fn chosen(
    tx: &mut TenantTx,
    ctx: &Context,
    tables: &[&'static Table],
    target: &str,
    id: Uuid,
) -> Result<Option<Filling>> {
    let mut all = presets(tx).await?;
    all.retain(|preset| preset.target == target && preset.id == id);
    let all = now(tx, ctx, tables, all, None).await?;
    Ok(all.into_iter().map(Filling::of).next())
}

/// What a preset gives now, field by field.
#[derive(Clone, Debug)]
pub struct Filling {
    pub id: Uuid,
    pub labels: Labels,
    pub fields: Vec<Filled>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Filled {
    /// `status`, or `extended.origin` for a property.
    pub key: String,
    /// `None` when there is nothing to copy, or once it was withdrawn.
    pub value: Option<Value>,
    /// It is not the same for everyone: it comes from a source.
    pub copied: bool,
    /// The preset has a value that its field does not take any more, or takes only in part.
    pub withdrawn: bool,
}

impl Filling {
    fn of((preset, fields, extended): (Preset, Values, Values)) -> Self {
        let own = told(&preset.fields, &fields, "");
        let properties = told(&preset.extended, &extended, "extended.");
        Self {
            fields: own.chain(properties).collect(),
            id: preset.id,
            labels: preset.labels,
        }
    }
}

fn told<'a>(
    fills: &'a Fills,
    now: &'a Values,
    prefix: &'a str,
) -> impl Iterator<Item = Filled> + 'a {
    fills.iter().map(move |(key, fill)| {
        let value = now.get(key);
        let withdrawn = match fill {
            Fill::Constant { value: whole } => match (whole, value) {
                (_, None) => true,
                // Some of the people that it names left.
                (Value::Array(whole), Some(Value::Array(left))) => left.len() < whole.len(),
                _ => false,
            },
            _ => false,
        };
        Filled {
            key: format!("{prefix}{key}"),
            value: value.cloned(),
            copied: matches!(fill, Fill::Copy { .. }),
            withdrawn,
        }
    })
}

/// These presets with what their fields and their properties are given now, without those of a
/// module that is gone.
async fn now(
    tx: &mut TenantTx,
    ctx: &Context,
    tables: &[&'static Table],
    all: Vec<Preset>,
    parent: Option<Uuid>,
) -> Result<Vec<(Preset, Values, Values)>> {
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let mut reader = Reader::new(tx, ctx, parent).await?;
    let properties = crm_schemas::fields_by_target(tx).await?;
    let records = tx.records().await?;
    let mut targets: HashMap<String, Option<Known>> = HashMap::new();
    let mut found = Vec::with_capacity(all.len());
    for preset in all {
        if !targets.contains_key(&preset.target) {
            let target = fillable::find(&records, tables, &preset.target);
            let target = match target {
                Some(target) => Some(Known {
                    sources: source::all(&records, tables, &properties, &target),
                    parent: tables
                        .iter()
                        .copied()
                        .find(|t| t.name == target.table.object),
                    definition: target.table.definition(tx).await?,
                    target,
                }),
                // Of a module that is gone.
                None => None,
            };
            targets.insert(preset.target.clone(), target);
        }
        let Some(known) = &targets[&preset.target] else {
            continue;
        };
        let (parent, sources) = (known.parent, &known.sources);
        let fields = values_now(tx, &preset.fields, parent, sources, &mut reader).await?;
        let extended = values_now(tx, &preset.extended, parent, sources, &mut reader).await?;
        let fields = still_filled(tx, &known.target, &fields).await?;
        let extended = still_extended(tx, known.definition.as_ref(), &extended).await?;
        found.push((preset, fields, extended));
    }
    Ok(found)
}

/// A table that presets fill, and what it takes to do so.
struct Known {
    target: Target,
    definition: Option<Definition>,
    /// The table of the records that its rows belong to, or its own.
    parent: Option<&'static Table>,
    sources: Vec<Source>,
}

/// Without the values withdrawn since: a new record would be refused.
async fn still_filled(tx: &mut TenantTx, target: &Target, fields: &Values) -> Result<Values> {
    let mut left = Values::new();
    for (key, value) in fields {
        let Some(field) = target.field(key) else {
            continue;
        };
        match field.check(tx, value).await {
            Ok(value) => left.extend(value.map(|value| (key.clone(), value))),
            Err(Error::Invalid(_)) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(left)
}

/// The same for the properties: one may be archived, or have a new norm.
async fn still_extended(
    tx: &mut TenantTx,
    definition: Option<&Definition>,
    extended: &Values,
) -> Result<Values> {
    let mut left = Values::new();
    let Some(definition) = definition else {
        return Ok(left);
    };
    let active: HashMap<&str, &Field> = definition
        .active_fields()
        .map(|field| (field.key.as_str(), field))
        .collect();
    for (key, value) in suited(definition, extended.clone()) {
        let field = active.get(key.as_str()).copied();
        if let Some(field) = field.filter(|field| field.names().is_some()) {
            let people = crm_schemas::still_named(tx, field, value).await?;
            left.extend(people.map(|people| (key, people)));
            continue;
        }
        let alone = Values::from_iter([(key, value)]);
        let checked = definition.validate_some(&alone, &Values::new());
        left.extend(checked.unwrap_or_default());
    }
    Ok(left)
}

/// A property may have been given several values since, or a single one.
fn suited(definition: &Definition, mut extended: Values) -> Values {
    for field in definition.active_fields() {
        let Some(value) = extended.get_mut(&field.key) else {
            continue;
        };
        *value = match value.take() {
            Value::Array(items) if !field.multiple => items.into_iter().next().unwrap_or_default(),
            Value::Array(items) => Value::Array(items),
            one if field.multiple => Value::Array(vec![one]),
            one => one,
        };
    }
    extended
}

/// What it fills, checked and cleaned up. What it relies on stays until the end of
/// the transaction. `before`: what it filled already, that stays accepted.
pub async fn checked(
    tx: &mut TenantTx,
    tables: &[&'static Table],
    target: &Target,
    fields: Fills,
    extended: Fills,
    before: Option<&Preset>,
) -> Result<(Json<Fills>, Json<Fills>)> {
    let nothing = Fills::new();
    let (old_fields, old_extended) = match before {
        Some(before) => (&before.fields.0, &before.extended.0),
        None => (&nothing, &nothing),
    };
    // A field that is there is filled.
    let required = |path: String| Error::invalid(crm_kernel::Reason::Required).on(path);
    let unsuited = |path: String| Error::invalid(Reason::UnsuitedPresetSource).on(path);
    let unknown = |path: String| Error::invalid(crm_schemas::Reason::UnknownProperty).on(path);

    let properties = crm_schemas::fields_by_target(tx).await?;
    let sources = source::all(&tx.records().await?, tables, &properties, target);
    // `None` for a field that nothing can be copied to.
    let check_source = |path: String, source: &str, slot: Option<Slot>| {
        if source.is_empty() {
            return Err(required(path));
        }
        let mut sources = sources.iter();
        let source = sources.find(|one| one.key == source && !one.archived);
        match source.zip(slot) {
            Some((source, slot)) if slot.takes(&source.slot) => Ok(()),
            _ => Err(unsuited(path)),
        }
    };

    let mut columns = Fills::new();
    for (key, fill) in fields {
        let path = format!("fields.{key}");
        let field = target.field(&key).ok_or_else(|| unknown(path.clone()))?;
        let fill = match fill {
            same if old_fields.get(&key) == Some(&same) => same,
            Fill::Constant { value } => Fill::Constant {
                value: (field.check(tx, &value).await?).ok_or_else(|| required(path))?,
            },
            Fill::Copy { source } => {
                check_source(path, &source, Some(Slot::of_column(field)))?;
                Fill::Copy { source }
            }
            _ => return Err(unsuited(path)),
        };
        columns.insert(key, fill);
    }

    let definition = target.table.definition(tx).await?;
    let constants = constants_in(&extended);
    let checked = match &definition {
        Some(definition) => {
            let current = suited(definition, constants_in(old_extended));
            definition.validate_some(&constants, &current)?
        }
        None => crm_schemas::validate(None, &constants, &Values::new())?,
    };
    let active: HashMap<&str, &Field> = definition
        .iter()
        .flat_map(Definition::active_fields)
        .filter(|field| !field.is_calculated())
        .map(|field| (field.key.as_str(), field))
        .collect();
    // Those of archived properties come back with them.
    let mut properties = old_extended.clone();
    properties.retain(|key, _| !active.contains_key(key.as_str()));
    for (key, fill) in extended {
        let path = format!("extended.{key}");
        let fill = match fill {
            Fill::Copy { .. } if old_extended.get(&key) == Some(&fill) => fill,
            Fill::Constant { .. } => Fill::Constant {
                value: checked.get(&key).cloned().ok_or_else(|| required(path))?,
            },
            Fill::Copy { source } => {
                let field = active.get(key.as_str());
                let field = field.ok_or_else(|| unknown(path.clone()))?;
                check_source(path, &source, Slot::of_property(field))?;
                Fill::Copy { source }
            }
            _ => return Err(unsuited(path)),
        };
        properties.insert(key, fill);
    }
    Ok((Json(columns), Json(properties)))
}

pub async fn create(
    tx: &mut TenantTx,
    tables: &[&'static Table],
    input: PresetInput,
) -> Result<Uuid> {
    // What it relies on is not deleted meanwhile, nor its name given.
    uses::lock(tx).await?;
    let language = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    let target = fillable::find(&tx.records().await?, tables, &input.target);
    let target = target.map(Target::for_presets);
    let target = target.ok_or_else(|| Error::invalid(Reason::UnknownPresetObject).on("target"))?;
    check_labels(tx, &input.target, &labels, None).await?;
    let (fields, extended) =
        checked(tx, tables, &target, input.fields, input.extended, None).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO presets.presets (id, target, labels, fields, extended)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(&input.target)
    .bind(Json(&labels))
    .bind(fields)
    .bind(extended)
    .execute(tx.conn())
    .await?;
    events::record(tx, objects::PRESET_CREATED, id).await?;
    Ok(id)
}

pub async fn update(
    tx: &mut TenantTx,
    tables: &[&'static Table],
    id: Uuid,
    input: PresetUpdate,
) -> Result<()> {
    uses::lock(tx).await?;
    let language = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    let before = get(tx, id).await?.preset;
    let target = fillable::find(&tx.records().await?, tables, &before.target);
    let target = target.map(Target::for_presets);
    let target = target.ok_or_else(|| Error::conflict(Reason::UnknownPresetObject))?;
    check_labels(tx, &before.target, &labels, Some(id)).await?;
    let (fields, extended) = checked(
        tx,
        tables,
        &target,
        input.fields,
        input.extended,
        Some(&before),
    )
    .await?;
    sqlx::query("UPDATE presets.presets SET labels = $2, fields = $3, extended = $4 WHERE id = $1")
        .bind(id)
        .bind(Json(&labels))
        .bind(fields)
        .bind(extended)
        .execute(tx.conn())
        .await?;
    events::record(tx, objects::PRESET_UPDATED, id).await
}

pub async fn delete(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    uses::lock(tx).await?;
    let gone = sqlx::query("DELETE FROM presets.presets WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    if gone.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    events::record(tx, objects::PRESET_DELETED, id).await
}

/// Two presets for the same object never have the same name.
async fn check_labels(
    tx: &mut TenantTx,
    target: &str,
    labels: &Labels,
    except: Option<Uuid>,
) -> Result<()> {
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT language, theirs.value
         FROM presets.presets, jsonb_each_text(labels) theirs (language, value)
         JOIN jsonb_each_text($1) ours (language, value) USING (language)
         WHERE target = $2 AND id IS DISTINCT FROM $3
             AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
         LIMIT 1",
    )
    .bind(Json(labels))
    .bind(target)
    .bind(except)
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name)) => {
            let error = Error::conflict(Reason::PresetExists { name });
            Err(error.on(format!("labels.{language}")))
        }
    }
}

/// Changes only what differs. Each preset touched tells it in its history.
pub async fn give(tx: &mut TenantTx, profile: Uuid, given: &[GivenPreset]) -> Result<()> {
    uses::lock(tx).await?;
    auth::check_profile(tx, profile, "profile_id").await?;
    let targets: HashMap<Uuid, String> = presets(tx)
        .await?
        .into_iter()
        .map(|preset| (preset.id, preset.target))
        .collect();
    let mut wanted: HashMap<Uuid, bool> = HashMap::new();
    let mut defaults = HashSet::new();
    for GivenPreset {
        preset_id,
        is_default,
    } in given
    {
        let target = targets.get(preset_id);
        let target = target.ok_or_else(|| Error::invalid(Reason::UnknownPreset).on("presets"))?;
        let again = wanted.insert(*preset_id, *is_default).is_some();
        if !again && *is_default && !defaults.insert(target) {
            return Err(Error::invalid(Reason::SeveralDefaultPresets).on("presets"));
        }
    }
    let current: HashMap<Uuid, bool> = sqlx::query_as(
        "SELECT preset_id, is_default FROM presets.profile_presets WHERE profile_id = $1",
    )
    .bind(profile)
    .fetch_all(tx.conn())
    .await?
    .into_iter()
    .collect();
    // Those of what is archived are not shown: they stay as they are.
    let gone = current
        .keys()
        .filter(|id| !wanted.contains_key(id) && targets.contains_key(id));
    let gone: Vec<Uuid> = gone.copied().collect();
    let changed = wanted.iter().filter(|(id, d)| current.get(id) != Some(d));
    let mut changed: Vec<(Uuid, bool)> = changed.map(|(id, d)| (*id, *d)).collect();
    // The former default leaves its place first.
    changed.sort_by_key(|(id, is_default)| (*is_default, *id));
    sqlx::query(
        "DELETE FROM presets.profile_presets WHERE profile_id = $1 AND preset_id = ANY ($2)",
    )
    .bind(profile)
    .bind(&gone)
    .execute(tx.conn())
    .await?;
    for (preset, is_default) in &changed {
        let known = current.contains_key(preset);
        let query = match known {
            true => sqlx::query(
                "UPDATE presets.profile_presets SET is_default = $3
                 WHERE profile_id = $1 AND preset_id = $2",
            ),
            false => sqlx::query(
                "INSERT INTO presets.profile_presets (id, profile_id, preset_id, target, is_default)
                 SELECT $4, $1, id, target, $3 FROM presets.presets WHERE id = $2",
            ),
        };
        let query = query.bind(profile).bind(preset).bind(is_default);
        let query = match known {
            true => query,
            false => query.bind(Uuid::now_v7()),
        };
        query.execute(tx.conn()).await?;
    }
    let touched = gone.into_iter().chain(changed.iter().map(|(id, _)| *id));
    let touched: Vec<Uuid> = touched.collect();
    events::record_all(tx, objects::PRESET_UPDATED, &touched).await?;
    Ok(())
}

/// Kind of a property among the settings that others use.
const PROPERTY: &str = "schema.field";

/// The presets that rely on a property.
pub async fn relying_on(
    tx: &mut TenantTx,
    tables: &'static [Table],
    setting: &Setting<'_>,
) -> Result<Vec<Usage>> {
    if setting.kind != PROPERTY {
        return Ok(Vec::new());
    }
    let presets = presets(tx).await?;
    if presets.is_empty() {
        return Ok(Vec::new());
    }
    let tables = &crm_schemas::tables(tx, tables).await?;
    let properties = crm_schemas::fields_by_target(tx).await?;
    let records = tx.records().await?;
    let targets = fillable::all(&records, tables);
    let relies = |preset: &Preset| {
        let mut targets = targets.iter();
        let target = targets.find(|target| target.table.target == preset.target);
        let filled = preset.target == setting.within && preset.extended.contains_key(setting.key);
        let sources = target.map(|target| source::all(&records, tables, &properties, target));
        let copied = |fill: &Fill| match fill {
            Fill::Copy { source } => (sources.iter().flatten())
                .any(|one| one.key == *source && one.is_property(setting.within, setting.key)),
            _ => false,
        };
        filled
            || preset
                .fields
                .values()
                .chain(preset.extended.values())
                .any(copied)
    };
    let usage = |preset: Preset| Usage {
        object: PRESET,
        id: preset.id,
        labels: preset.labels,
    };
    let relying = presets.into_iter().filter(|preset| relies(preset));
    Ok(relying.map(usage).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preset_tells_what_it_cannot_give_any_more() {
        let constant = |value: Value| Fill::Constant { value };
        let copy = || Fill::Copy {
            source: "user.team".to_owned(),
        };
        let fills = [
            ("origin", constant(json!("fair"))),
            ("size", constant(json!("large"))),
            ("people", constant(json!(["a", "b"]))),
            ("team", copy()),
            ("other", copy()),
        ];
        let fills: Fills = fills.map(|(key, fill)| (key.to_owned(), fill)).into();
        let now = json!({ "origin": "fair", "people": ["a"], "team": "Sales" });
        let all = told(&fills, now.as_object().unwrap(), "extended.");
        let all = all.map(|one| (one.key, one.value, one.copied, one.withdrawn));
        let all: HashMap<String, _> = all.map(|(key, a, b, c)| (key, (a, b, c))).collect();
        let of = |key: &str| all[&format!("extended.{key}")].clone();
        assert_eq!(of("origin"), (Some(json!("fair")), false, false));
        assert_eq!(of("size"), (None, false, true));
        assert_eq!(of("people"), (Some(json!(["a"])), false, true));
        // Nothing to copy is not a mistake.
        assert_eq!(of("team"), (Some(json!("Sales")), true, false));
        assert_eq!(of("other"), (None, true, false));
    }

    #[test]
    fn the_values_of_former_versions_are_constants() {
        let constant = |value: Value| json!({ "mode": "constant", "value": value });
        let mut state = SettingsState::from([(
            TABLE.to_owned(),
            vec![
                json!({ "id": "p", "fields": { "country": "FR" }, "extended": { "tags": ["a"] } }),
            ],
        )]);
        let expected = json!([{
            "id": "p",
            "fields": { "country": constant(json!("FR")) },
            "extended": { "tags": constant(json!(["a"])) },
        }]);
        upgrade(&mut state);
        assert_eq!(json!(state[TABLE]), expected);
        // Those that have the form already are left as they are.
        upgrade(&mut state);
        assert_eq!(json!(state[TABLE]), expected);
    }
}

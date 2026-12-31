//! The records that a module of the tenant brings with it: its reference data.
//!
//! Each one is a setting, that names a record of the table of its object. Whatever changes the settings goes through [`deliver`], that has the
//! records follow: someone who types one here, or a version that reaches another
//! environment. A record that people changed there stays as they made it.

use std::collections::HashMap;

use crm_kernel::culture::Labels;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::{Delivered, DeliveredField, Delivery, Result, SettingsState, TenantTx, quoted};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::lists::VALUES;
use crate::own::{self, OBJECTS, Object, Own};
use crate::structure::Properties;
use crate::{Definition, Field, FieldType, Table, store, values};

/// Full name of the table.
pub const REFERENCE: &str = "schemas.reference";

/// Holds what is being delivered, for a moment.
const DELIVERED: &str = "pg_temp.delivered";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export, rename = "ReferenceRecord")]
pub struct Reference {
    pub id: Uuid,
    #[serde(skip_serializing)]
    #[ts(skip)]
    pub object_id: Uuid,
    /// The record that comes from it.
    pub record_id: Uuid,
    pub name: String,
    /// Values of the fields, by key.
    #[sqlx(json)]
    pub extended: Map<String, Value>,
}

/// The settings that reference data depends on.
#[derive(Clone, Default)]
pub struct Content {
    pub objects: Vec<Object>,
    pub references: Vec<Reference>,
}

impl Content {
    fn of(state: &SettingsState) -> Self {
        Self {
            objects: rows(state, OBJECTS),
            references: rows(state, REFERENCE),
        }
    }

    pub async fn read(tx: &mut TenantTx) -> Result<Self> {
        Ok(Self {
            objects: own::find_all(tx).await?,
            references: sqlx::query_as("SELECT * FROM schemas.reference ORDER BY id")
                .fetch_all(tx.conn())
                .await?,
        })
    }

    fn find(&self, id: Uuid) -> Option<&Reference> {
        self.references.iter().find(|one| one.id == id)
    }

    fn told(&self) -> impl Iterator<Item = (Uuid, &'static Own)> {
        let objects = self.objects.iter();
        objects.filter_map(|object| {
            let own = object.told(crm_kernel::culture::Language::En)?;
            Some((object.id, own))
        })
    }
}

fn rows<T: serde::de::DeserializeOwned>(state: &SettingsState, table: &str) -> Vec<T> {
    let rows = state.get(table).into_iter().flatten();
    rows.filter_map(|row| T::deserialize(row).ok()).collect()
}

/// What a table has, archived fields included.
pub fn definition_in(properties: &Properties, table: &Table) -> Option<Definition> {
    let mut schemas = properties.schemas.iter();
    let schema = schemas.find(|schema| schema.target.as_deref() == Some(table.target))?;
    let mut fields = properties.fields.clone();
    fields.sort_by_key(|field| (field.position, field.id));
    Some(Definition::new(schema.clone(), fields))
}

/// The values that can still be given to the fields of a record: some fields may
/// be gone since they were typed, or have one value instead of several.
pub fn fitted(
    definition: Option<&Definition>,
    extended: &Map<String, Value>,
) -> Map<String, Value> {
    let fields = definition.into_iter().flat_map(Definition::active_fields);
    let fields: Vec<_> = fields.collect();
    definition.map_or_else(Map::new, |definition| fit(definition, &fields, extended))
}

fn fit(
    definition: &Definition,
    fields: &[&Field],
    values: &Map<String, Value>,
) -> Map<String, Value> {
    let fitted = fields.iter().filter_map(|field| {
        let one = |value: &Value| fit_one(definition, field, value);
        let value = match values.get(&field.key)? {
            Value::Array(items) if field.multiple => {
                let items: Vec<_> = items.iter().filter_map(one).collect();
                (!items.is_empty()).then_some(Value::Array(items))
            }
            Value::Array(items) => items.iter().find_map(one),
            value if field.multiple => one(value).map(|value| Value::Array(vec![value])),
            value => one(value),
        };
        Some((field.key.clone(), value?))
    });
    fitted.collect()
}

fn fit_one(definition: &Definition, field: &Field, value: &Value) -> Option<Value> {
    let fits = match field.field_type {
        FieldType::Text | FieldType::List | FieldType::Date => value.is_string(),
        FieldType::Number => value.is_number(),
        FieldType::Boolean => value.is_boolean(),
        FieldType::Object => {
            let nested: Vec<_> = definition.nested(field).iter().collect();
            let values = fit(definition, &nested, value.as_object()?);
            return (!values.is_empty()).then_some(Value::Object(values));
        }
    };
    fits.then(|| value.clone())
}

/// Whether two values are the same for people: 85 is 85.0.
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a == b || a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => same_values(a, b),
        _ => a == b,
    }
}

pub fn same_values(a: &Map<String, Value>, b: &Map<String, Value>) -> bool {
    a.len() == b.len()
        && a.iter()
            .all(|(key, value)| b.get(key).is_some_and(|other| same(value, other)))
}

/// The statements that have the records follow the reference data, once the
/// tables are those of `after`. Nothing happens to a record whose data are gone,
/// nor to one that people changed: neither its name nor its values are those
/// that it was delivered with. Whoever is in charge of it, and whether it is
/// archived, are only up to them.
pub fn deliver(before: &Content, after: &Content, properties: &Properties) -> Vec<String> {
    let mut all = Vec::new();
    for (object, own) in after.told() {
        let definition = definition_in(properties, &own.table);
        let fitted = |values| fitted(definition.as_ref(), values);
        let references = after.references.iter();
        let references = references.filter(|one| one.object_id == object);
        let wanted: Vec<_> = references
            .filter_map(|one| {
                let extended = fitted(&one.extended);
                let old = before.find(one.id);
                let was = old.map(|old| fitted(&old.extended));
                let unchanged = old.is_some_and(|old| old.name == one.name)
                    && was.as_ref().is_some_and(|was| same_values(was, &extended));
                (!unchanged).then(|| {
                    format!(
                        "  {}",
                        json!({
                            "id": one.record_id, "name": one.name, "extended": extended,
                            "old_name": old.map(|old| &old.name), "old": was,
                        })
                    )
                })
            })
            .collect();
        if !wanted.is_empty() {
            let wanted = quoted(&format!("[\n{}\n]", wanted.join(",\n")));
            all.extend(statements(own, definition.as_ref(), &wanted));
        }
    }
    all
}

/// All of them at once for a table: those that are missing, then those that are
/// still as they were delivered.
fn statements(own: &Own, definition: Option<&Definition>, wanted: &str) -> Vec<String> {
    let table = own.table.name;
    let current = values::current(&own.table, definition);
    let [created, updated, ..] = own.object.object.events else {
        return Vec::new();
    };
    vec![
        // The history of a record tells what else changed in the same operation:
        // here, nothing of the settings.
        "SELECT set_config('app.settings_operation', current_setting('app.operation_id'), true);"
            .to_owned(),
        "SELECT set_config('app.operation_id', gen_random_uuid()::text, true);".to_owned(),
        format!(
            "CREATE TEMP TABLE delivered AS
SELECT w.id, w.name, w.extended, r.id IS NULL AS is_new
FROM jsonb_to_recordset({wanted}) w (id uuid, name text, extended jsonb, old_name text, old jsonb)
    LEFT JOIN {table} r ON r.id = w.id
WHERE r.id IS NULL
    OR (r.name = w.old_name AND w.old = {current}
        AND (r.name, {current}) IS DISTINCT FROM (w.name, w.extended));"
        ),
        format!("INSERT INTO {table} (id, name) SELECT id, name FROM {DELIVERED} WHERE is_new;"),
        values::write_all(&own.table, definition, DELIVERED),
        // By itself, it would be refused in the file of a version.
        "DO 'BEGIN LOCK TABLE kernel.events IN SHARE ROW EXCLUSIVE MODE; END';".to_owned(),
        format!(
            "INSERT INTO kernel.events (actor, kind, entity_id, version, related, tracking_id)
SELECT kernel.current_actor(), CASE WHEN is_new THEN {} ELSE {} END, id,
    1, '[]',
    (SELECT last_value FROM kernel.tracking_id_seq)
FROM {DELIVERED};",
            quoted(created.name()),
            quoted(updated.name())
        ),
        format!("DROP TABLE {DELIVERED};"),
        "SELECT set_config('app.operation_id', current_setting('app.settings_operation'), true);"
            .to_owned(),
    ]
}

/// The same between the settings of two versions.
pub fn deliver_version(before: &SettingsState, after: &SettingsState) -> Vec<String> {
    deliver(
        &Content::of(before),
        &Content::of(after),
        &Properties::of(after),
    )
}

/// A record as it is in its table.
struct Found {
    name: String,
    extended: Map<String, Value>,
}

/// What [`deliver_version`] would do to the records of this tenant, that has the
/// settings `before`.
pub async fn deliveries(
    tx: &mut TenantTx,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<Delivery>> {
    let (old, new) = (Content::of(before), Content::of(after));
    let (was, is) = (Properties::of(before), Properties::of(after));
    let labels = value_labels(after);
    let mut deliveries = Vec::new();
    for (object, own) in new.told() {
        let references = new.references.iter();
        let references: Vec<_> = references.filter(|one| one.object_id == object).collect();
        if references.is_empty() {
            continue;
        }
        let known = old.told().any(|(id, _)| id == object);
        let found = if known {
            let ids: Vec<_> = references.iter().map(|one| one.record_id).collect();
            find(tx, own, definition_in(&was, &own.table).as_ref(), &ids).await?
        } else {
            HashMap::new()
        };
        let definition = definition_in(&is, &own.table);
        let definition = definition.as_ref();
        let Some(object) = new.objects.iter().find(|one| one.id == object) else {
            continue;
        };
        let mut delivery = Delivery::new(object.labels.clone(), object.plurals.clone());
        let mut changes = false;
        for one in references {
            let Some(found) = found.get(&one.record_id) else {
                delivery.added.push(Delivered::new(&one.name));
                changes = true;
                continue;
            };
            let current = fitted(definition, &found.extended);
            let wanted = fitted(definition, &one.extended);
            let told = |old_name: &str, old: &_, name: &str, new: &_| Delivered {
                name: name.to_owned(),
                old_name: (old_name != name).then(|| old_name.to_owned()),
                fields: differences(definition, &labels, old, new),
            };
            let was = old.find(one.id);
            let was = was.map(|was| (&was.name, fitted(definition, &was.extended)));
            let is = |name: &str, values: &_| {
                let was = was.as_ref();
                was.is_some_and(|(n, v)| *n == name && same_values(v, values))
            };
            if one.name == found.name && same_values(&current, &wanted) {
                continue;
            }
            changes |= !is(&one.name, &wanted);
            if is(&found.name, &current) {
                let corrected = told(&found.name, &current, &one.name, &wanted);
                delivery.corrected.push(corrected);
            } else {
                // What the module says, and what stays.
                let kept = told(&one.name, &wanted, &found.name, &current);
                delivery.kept.push(kept);
            }
        }
        // Nothing to say of what people changed if the version says nothing new.
        if changes {
            deliveries.push(delivery);
        }
    }
    Ok(deliveries)
}

async fn find(
    tx: &mut TenantTx,
    own: &Own,
    definition: Option<&Definition>,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, Found>> {
    let names: Vec<(Uuid, String)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT id, name FROM {} WHERE id = ANY ($1)",
        own.table.name
    )))
    .bind(ids)
    .fetch_all(tx.conn())
    .await?;
    let mut values = own.table.read_all(tx, ids, definition).await?;
    let found = names.into_iter().map(|(id, name)| {
        let extended = values.remove(&id).unwrap_or_default();
        (id, Found { name, extended })
    });
    Ok(found.collect())
}

/// The names of the values of the lists, by list then by key.
type ValueLabels = HashMap<(String, String), Labels>;

fn value_labels(settings: &SettingsState) -> ValueLabels {
    let rows = settings.get(VALUES).into_iter().flatten();
    let named = rows.filter_map(|row| {
        let text = |key: &str| Some(row[key].as_str()?.to_owned());
        let labels = Labels::deserialize(&row["labels"]).ok()?;
        Some(((text("list")?, text("key")?), labels))
    });
    named.collect()
}

fn differences(
    definition: Option<&Definition>,
    labels: &ValueLabels,
    old: &Map<String, Value>,
    new: &Map<String, Value>,
) -> Vec<DeliveredField> {
    let fields = definition.into_iter().flat_map(Definition::active_fields);
    let differ = fields.filter(|field| match (old.get(&field.key), new.get(&field.key)) {
        (Some(old), Some(new)) => !same(old, new),
        (old, new) => old != new,
    });
    let told = |field: &Field, value: Option<&Value>| {
        let value = value?;
        let list = field.list.as_ref();
        let label = |list: &String| {
            let key = (list.clone(), value.as_str()?.to_owned());
            Some(json!(labels.get(&key)?))
        };
        Some(list.and_then(label).unwrap_or_else(|| value.clone()))
    };
    differ
        .map(|field| {
            // A group, or several values, would take too much room.
            let short = !field.multiple && field.field_type != FieldType::Object;
            let value = |values: &Map<String, Value>| told(field, values.get(&field.key));
            DeliveredField {
                labels: field.labels.clone(),
                kind: field.field_type.name(),
                short,
                before: short.then(|| value(old)).flatten(),
                after: short.then(|| value(new)).flatten(),
            }
        })
        .collect()
}

/// How many reference data have a value for a field, or several ones.
pub struct Uses {
    pub any: i64,
    pub several: i64,
}

/// The reference data with a value for this field, in every group that has it.
pub async fn uses_of_field(tx: &mut TenantTx, id: Uuid) -> Result<Uses> {
    let mut uses = Uses { any: 0, several: 0 };
    each_value(tx, |field, value| {
        if field.id == id {
            uses.any += 1;
            uses.several += i64::from(value.as_array().is_some_and(|items| items.len() > 1));
        }
    })
    .await?;
    Ok(uses)
}

/// Keys of the values of a list that some reference data have, with how many
/// times.
pub async fn uses_of_list(tx: &mut TenantTx, list: &str) -> Result<HashMap<String, i64>> {
    let mut uses = HashMap::new();
    each_value(tx, |field, value| {
        if field.list.as_deref() == Some(list) {
            let one = std::slice::from_ref(value);
            let items = value.as_array().map_or(one, Vec::as_slice);
            for key in items.iter().filter_map(Value::as_str) {
                *uses.entry(key.to_owned()).or_default() += 1;
            }
        }
    })
    .await?;
    Ok(uses)
}

async fn each_value(tx: &mut TenantTx, mut told: impl FnMut(&Field, &Value)) -> Result<()> {
    let content = Content::read(tx).await?;
    if content.references.is_empty() {
        return Ok(());
    }
    let properties = store::properties(tx).await?;
    for (object, own) in content.told() {
        let mut schemas = properties.schemas.iter();
        let schema = schemas.find(|schema| schema.target.as_deref() == Some(own.table.target));
        let Some(schema) = schema else { continue };
        let references = content.references.iter();
        for one in references.filter(|one| one.object_id == object) {
            walk(&properties, schema.id, &one.extended, &mut told);
        }
    }
    Ok(())
}

/// Archived fields included: their values are still there.
fn walk(
    properties: &Properties,
    schema: Uuid,
    values: &Map<String, Value>,
    told: &mut impl FnMut(&Field, &Value),
) {
    for field in properties.fields.iter().filter(|f| f.schema_id == schema) {
        let Some(value) = values.get(&field.key) else {
            continue;
        };
        told(field, value);
        let Some(nested) = field.nested_schema_id else {
            continue;
        };
        let one = std::slice::from_ref(value);
        let items = value.as_array().map_or(one, Vec::as_slice);
        for group in items.iter().filter_map(Value::as_object) {
            walk(properties, nested, group, told);
        }
    }
}

/// The reference data that these records come from, by their ids, with the values that
/// they can have now. Nothing for the others.
pub async fn delivered(
    tx: &mut TenantTx,
    ids: &[Uuid],
    definition: Option<&Definition>,
) -> Result<HashMap<Uuid, Reference>> {
    let found: Vec<Reference> =
        sqlx::query_as("SELECT * FROM schemas.reference WHERE record_id = ANY ($1)")
            .bind(ids)
            .fetch_all(tx.conn())
            .await?;
    let found = found.into_iter().map(|one| {
        let extended = fitted(definition, &one.extended);
        (one.record_id, Reference { extended, ..one })
    });
    Ok(found.collect())
}

crm_kernel::declare_events! { EVENTS:
    REFERENCE_CREATED = "reference_record.created", CREATED;
    REFERENCE_UPDATED = "reference_record.updated", UPDATED;
    REFERENCE_DELETED = "reference_record.deleted", DELETED;
}

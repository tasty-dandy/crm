//! The records that a module of the tenant brings with it: its reference data.
//!
//! Each one is a setting, that names a record of the table of its object. Whatever changes the settings goes through [`deliver`], that has the
//! records follow: someone who types one here, or a version that reaches another
//! environment. A record that people changed there stays as they made it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crm_kernel::culture::{Labels, Language};
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::{Delivered, DeliveredField, Delivery, Result, SettingsState, TenantTx, quoted};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::linked::{self, Linked, OWNER};
use crate::lists::VALUES;
use crate::own::{self, OBJECTS, Object, Own};
use crate::structure::Properties;
use crate::{Definition, Field, FieldType, Table, links, one, store, values};

/// Full name of the table.
pub const REFERENCE: &str = "schemas.reference";

/// Holds what is being delivered, for a moment.
const DELIVERED: &str = "pg_temp.delivered";
/// The same for the rows of one linked table.
const ROWS: &str = "pg_temp.delivered_rows";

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
    /// What it has in the tables linked to its object, by key of the table.
    #[sqlx(json)]
    pub linked: Rows,
}

/// Rows of the linked tables of a record.
pub type Rows = BTreeMap<String, Vec<Row>>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, rename = "ReferenceRow")]
pub struct Row {
    /// The same everywhere too.
    pub id: Uuid,
    pub extended: Map<String, Value>,
}

/// The settings that reference data depends on.
#[derive(Clone, Default)]
pub struct Content {
    pub objects: Vec<Object>,
    pub linked: Vec<Linked>,
    pub references: Vec<Reference>,
}

impl Content {
    fn of(state: &SettingsState) -> Self {
        Self {
            objects: rows(state, OBJECTS),
            linked: linked::only_lines(linked::rows(state)),
            references: rows(state, REFERENCE),
        }
    }

    pub async fn read(tx: &mut TenantTx) -> Result<Self> {
        Ok(Self {
            objects: own::find_all(tx).await?,
            linked: linked::only_lines(linked::find_all(tx).await?),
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
            let own = object.told(Language::En)?;
            Some((object.id, own))
        })
    }

    /// What the records of an object can have, with these fields.
    fn shape(&self, own: &'static Own, properties: &Properties) -> Shape {
        let of = |table: &'static Table| (table, definition_in(properties, table));
        let linked = linked::tell(&self.linked, &[&own.table], Language::En).into_iter();
        Shape {
            table: of(&own.table),
            linked: linked
                .map(|one| (one.part.part.field, of(&one.table)))
                .collect(),
        }
    }
}

/// The table of an object and those linked to it, with their fields.
pub struct Shape {
    table: (&'static Table, Option<Definition>),
    /// By key.
    linked: Vec<(&'static str, (&'static Table, Option<Definition>))>,
}

/// What a record has: its values, then those of its rows in the linked tables, by
/// key of the table then by id. Neither the tables nor the values that have
/// nothing are told.
#[derive(Clone, Default)]
pub struct Whole {
    extended: Map<String, Value>,
    linked: Map<String, Value>,
}

impl Whole {
    fn is(&self, other: &Self) -> bool {
        same_values(&self.extended, &other.extended) && same_values(&self.linked, &other.linked)
    }
}

impl Shape {
    async fn read(tx: &mut TenantTx, own: &'static Own) -> Result<Self> {
        let linked = linked::only_lines(linked::find_all(tx).await?);
        let mut shape = Self {
            table: (&own.table, own.table.definition(tx).await?),
            linked: Vec::new(),
        };
        for one in linked::tell(&linked, &[&own.table], Language::En) {
            let definition = one.table.definition(tx).await?;
            shape
                .linked
                .push((one.part.part.field, (&one.table, definition)));
        }
        Ok(shape)
    }

    /// What a record can still have of what was typed for it.
    fn fitted(&self, one: &Reference) -> Whole {
        let linked = self.linked.iter().filter_map(|(key, (_, definition))| {
            let rows = one.linked.get(*key)?.iter();
            let rows = rows.map(|row| {
                let extended = fitted(definition.as_ref(), &row.extended);
                (row.id.to_string(), Value::Object(extended))
            });
            let rows: Map<_, _> = rows.collect();
            (!rows.is_empty()).then(|| ((*key).to_owned(), Value::Object(rows)))
        });
        Whole {
            extended: fitted(self.table.1.as_ref(), &one.extended),
            linked: linked.collect(),
        }
    }

    /// The same for what the record had with other fields.
    fn refitted(&self, whole: &Whole) -> Whole {
        let linked = self.linked.iter().filter_map(|(key, (_, definition))| {
            let rows = whole.linked.get(*key)?.as_object()?.iter();
            let rows = rows.map(|(id, values)| {
                let values = values.as_object().cloned().unwrap_or_default();
                let extended = fitted(definition.as_ref(), &values);
                (id.clone(), Value::Object(extended))
            });
            Some(((*key).to_owned(), Value::Object(rows.collect())))
        });
        Whole {
            extended: fitted(self.table.1.as_ref(), &whole.extended),
            linked: linked.collect(),
        }
    }

    /// The rows that the record `r` has, as in [`Whole`], in SQL.
    fn current_rows(&self) -> String {
        if self.linked.is_empty() {
            return "'{}'::jsonb".to_owned();
        }
        let tables = self.linked.iter().map(|(key, (table, definition))| {
            let values = values::current(table, definition.as_ref(), "l");
            format!(
                "'{key}', (SELECT jsonb_object_agg(l.id, {values}) FROM {} l
                    WHERE l.{OWNER} = r.id)",
                table.name
            )
        });
        let tables: Vec<_> = tables.collect();
        format!(
            "jsonb_strip_nulls(jsonb_build_object({}))",
            tables.join(", ")
        )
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
    let fields = fields.filter(|field| !field.masked);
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
        FieldType::Text | FieldType::List | FieldType::Date | FieldType::Link | FieldType::File => {
            value.is_string()
        }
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
        let shape = after.shape(own, properties);
        let references = after.references.iter();
        let references = references.filter(|one| one.object_id == object);
        let wanted: Vec<_> = references
            .filter_map(|one| {
                let whole = shape.fitted(one);
                let old = before.find(one.id);
                let was = old.map(|old| shape.fitted(old));
                let unchanged = old.is_some_and(|old| old.name == one.name)
                    && was.as_ref().is_some_and(|was| was.is(&whole));
                (!unchanged).then(|| {
                    format!(
                        "  {}",
                        json!({
                            "id": one.record_id, "name": one.name, "extended": whole.extended,
                            "linked": whole.linked, "old_name": old.map(|old| &old.name),
                            "old": was.as_ref().map(|was| &was.extended),
                            "old_linked": was.as_ref().map(|was| &was.linked),
                        })
                    )
                })
            })
            .collect();
        if !wanted.is_empty() {
            let wanted = quoted(&format!("[\n{}\n]", wanted.join(",\n")));
            all.extend(statements(own, &shape, &wanted));
        }
    }
    all
}

/// All of them at once for a table: those that are missing, then those that are
/// still as they were delivered.
fn statements(own: &Own, shape: &Shape, wanted: &str) -> Vec<String> {
    let table = own.table.name;
    let definition = shape.table.1.as_ref();
    let current = values::current(&own.table, definition, "r");
    let rows = shape.current_rows();
    let [created, updated, ..] = own.object.object.events else {
        return Vec::new();
    };
    let mut all = vec![
        // The history of a record tells what else changed in the same operation:
        // here, nothing of the settings.
        "SELECT set_config('app.settings_operation', current_setting('app.operation_id'), true);"
            .to_owned(),
        "SELECT set_config('app.operation_id', gen_random_uuid()::text, true);".to_owned(),
        format!(
            "CREATE TEMP TABLE delivered AS
SELECT w.id, w.name, w.extended, w.linked, r.id IS NULL AS is_new
FROM jsonb_to_recordset({wanted}) w (id uuid, name text, extended jsonb, linked jsonb,
                                     old_name text, old jsonb, old_linked jsonb)
    LEFT JOIN {table} r ON r.id = w.id
WHERE r.id IS NULL
    OR (r.name = w.old_name AND w.old = {current} AND w.old_linked = {rows}
        AND (r.name, {current}, {rows}) IS DISTINCT FROM (w.name, w.extended, w.linked));"
        ),
        format!("INSERT INTO {table} (id, name) SELECT id, name FROM {DELIVERED} WHERE is_new;"),
        values::write_all(&own.table, definition, DELIVERED),
    ];
    for (key, (table, definition)) in &shape.linked {
        let name = table.name;
        all.extend([
            format!(
                "CREATE TEMP TABLE delivered_rows AS
SELECT w.key::uuid AS id, d.id AS {OWNER}, w.value AS extended
FROM {DELIVERED} d, jsonb_each(d.linked -> '{key}') w;"
            ),
            format!(
                "DELETE FROM {name} r USING {DELIVERED} d
WHERE r.{OWNER} = d.id AND r.id NOT IN (SELECT id FROM {ROWS});"
            ),
            format!(
                "INSERT INTO {name} (id, {OWNER})
SELECT id, {OWNER} FROM {ROWS} WHERE id NOT IN (SELECT id FROM {name});"
            ),
        ]);
        all.extend(one::before_delivery(table, definition.as_ref(), ROWS));
        all.extend([
            values::write_all(table, definition.as_ref(), ROWS),
            format!("DROP TABLE {ROWS};"),
        ]);
    }
    all.extend([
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
    ]);
    all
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
    whole: Whole,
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
    // Those of this version if they changed.
    let names = old.references.iter().chain(&new.references);
    let names: Names = names
        .map(|one| (one.record_id.to_string(), &one.name))
        .collect();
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
            find(tx, own, &old.shape(own, &was), &ids).await?
        } else {
            HashMap::new()
        };
        let shape = new.shape(own, &is);
        let Some(object) = new.objects.iter().find(|one| one.id == object) else {
            continue;
        };
        let new_labels = |key: &str| {
            let mut linked = new.linked.iter();
            let table = linked.find(|one| one.object == own.table.target && one.key == key);
            table.map(|one| one.labels.clone()).unwrap_or_default()
        };
        let mut delivery = Delivery::new(object.labels.clone(), object.plurals.clone());
        let mut changes = false;
        for one in references {
            let Some(found) = found.get(&one.record_id) else {
                delivery.added.push(Delivered::new(&one.name));
                changes = true;
                continue;
            };
            let current = shape.refitted(&found.whole);
            let wanted = shape.fitted(one);
            let told = |old_name: &str, old: &_, name: &str, new: &_| Delivered {
                name: name.to_owned(),
                old_name: (old_name != name).then(|| old_name.to_owned()),
                fields: differences(&shape, &new_labels, (&labels, &names), old, new),
            };
            let was = old.find(one.id);
            let was = was.map(|was| (&was.name, shape.fitted(was)));
            let is = |name: &str, whole: &Whole| {
                let was = was.as_ref();
                was.is_some_and(|(n, was)| *n == name && was.is(whole))
            };
            if one.name == found.name && current.is(&wanted) {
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
    shape: &Shape,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, Found>> {
    let names: Vec<(Uuid, String)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT id, name FROM {} WHERE id = ANY ($1)",
        own.table.name
    )))
    .bind(ids)
    .fetch_all(tx.conn())
    .await?;
    let definition = shape.table.1.as_ref();
    let mut values = own.table.read_all(tx, ids, definition).await?;
    let mut rows = rows_of(tx, shape, ids).await?;
    let found = names.into_iter().map(|(id, name)| {
        let whole = Whole {
            extended: values.remove(&id).unwrap_or_default(),
            linked: rows.remove(&id).unwrap_or_default(),
        };
        (id, Found { name, whole })
    });
    Ok(found.collect())
}

/// What some records have in the linked tables, as in [`Whole`].
async fn rows_of(
    tx: &mut TenantTx,
    shape: &Shape,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, Map<String, Value>>> {
    if shape.linked.is_empty() || ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<(Uuid, Json<Map<String, Value>>)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT r.id, {} FROM {} r WHERE r.id = ANY ($1)",
        shape.current_rows(),
        shape.table.0.name
    )))
    .bind(ids)
    .fetch_all(tx.conn())
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, Json(rows))| (id, rows))
        .collect())
}

/// The names of the values of the lists, by list then by key.
type ValueLabels = HashMap<(String, String), Labels>;

/// The names of the records that come with the modules, by id.
type Names<'a> = HashMap<String, &'a String>;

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
    shape: &Shape,
    tables: &impl Fn(&str) -> Labels,
    (labels, names): (&ValueLabels, &Names),
    old: &Whole,
    new: &Whole,
) -> Vec<DeliveredField> {
    // As for a group, the rows would take too much room.
    let linked = differing(&old.linked, &new.linked).into_iter();
    let linked = linked.map(|key| DeliveredField {
        labels: tables(&key),
        kind: "table",
        short: false,
        before: None,
        after: None,
    });
    let definition = shape.table.1.as_ref();
    let (old, new) = (&old.extended, &new.extended);
    let fields = definition.into_iter().flat_map(Definition::active_fields);
    let differ = fields.filter(|field| match (old.get(&field.key), new.get(&field.key)) {
        (Some(old), Some(new)) => !same(old, new),
        (old, new) => old != new,
    });
    let told = |field: &Field, value: Option<&Value>| {
        let value = value?;
        if field.field_type == FieldType::Link && field.names().is_none() {
            let all = links::items(value).iter();
            let all = all.map(|one| names.get(one.as_str()?).map(|name| name.to_string()));
            return Some(json!(all.collect::<Option<Vec<String>>>()?.join(", ")));
        }
        let list = field.list.as_ref();
        let label = |list: &String| {
            let key = (list.clone(), value.as_str()?.to_owned());
            Some(json!(labels.get(&key)?))
        };
        Some(list.and_then(label).unwrap_or_else(|| value.clone()))
    };
    differ
        .map(|field| {
            // A link that people changed can lead to a record that they alone know.
            let nameless = |values: &Map<String, Value>| {
                let mut all = values.get(&field.key).into_iter().flat_map(links::items);
                all.any(|id| !id.as_str().is_some_and(|id| names.contains_key(id)))
            };
            let short = match field.field_type {
                // It would take too much room, like several values.
                FieldType::Object | FieldType::File => false,
                FieldType::Link => !nameless(old) && !nameless(new),
                _ => !field.multiple,
            };
            let value = |values: &Map<String, Value>| told(field, values.get(&field.key));
            DeliveredField {
                labels: field.labels.clone(),
                kind: match field.field_type {
                    // Its name says it.
                    FieldType::Link => FieldType::Text.name(),
                    other => other.name(),
                },
                short,
                before: short.then(|| value(old)).flatten(),
                after: short.then(|| value(new)).flatten(),
            }
        })
        .chain(linked)
        .collect()
}

/// Keys of what is not the same on both sides.
fn differing(a: &Map<String, Value>, b: &Map<String, Value>) -> BTreeSet<String> {
    let differ = |key: &&String| match (a.get(*key), b.get(*key)) {
        (Some(a), Some(b)) => !same(a, b),
        _ => true,
    };
    let keys = a.keys().chain(b.keys());
    keys.filter(differ).cloned().collect()
}

/// How many reference data have a value for a field, or several ones.
pub struct Uses {
    pub any: i64,
    pub several: i64,
}

/// The reference data with a value for this field, in every group that has it.
pub async fn uses_of_field(tx: &mut TenantTx, id: Uuid) -> Result<Uses> {
    let mut uses = Uses { any: 0, several: 0 };
    each_value(tx, |_, _, field, value| {
        if field.id == id {
            uses.any += 1;
            uses.several += i64::from(value.as_array().is_some_and(|items| items.len() > 1));
        }
    })
    .await?;
    Ok(uses)
}

/// The values of a list that the reference data have: the table of the record,
/// its id, and the key of the value.
pub async fn uses_of_list(tx: &mut TenantTx, list: &str) -> Result<Vec<(String, Uuid, String)>> {
    let mut uses = Vec::new();
    each_value(tx, |table, one, field, value| {
        if field.list.as_deref() == Some(list) {
            let single = std::slice::from_ref(value);
            let items = value.as_array().map_or(single, Vec::as_slice);
            let keys = items.iter().filter_map(Value::as_str);
            uses.extend(keys.map(|key| (table.name.to_owned(), one.record_id, key.to_owned())));
        }
    })
    .await?;
    Ok(uses)
}

/// The name of another one that leads to this one, if any does.
pub async fn linked_to(tx: &mut TenantTx, reference: &Reference) -> Result<Option<String>> {
    let id = reference.record_id.to_string();
    let mut name = None;
    each_value(tx, |_, one, field, value| {
        let mut all = links::items(value).iter();
        let leads = field.field_type == FieldType::Link && all.any(|one| one.as_str() == Some(&id));
        if leads && one.id != reference.id {
            name = Some(one.name.clone());
        }
    })
    .await?;
    Ok(name)
}

/// `told` also gets the table of the records of the object.
async fn each_value(
    tx: &mut TenantTx,
    mut told: impl FnMut(&Table, &Reference, &Field, &Value),
) -> Result<()> {
    let content = Content::read(tx).await?;
    if content.references.is_empty() {
        return Ok(());
    }
    let properties = store::properties(tx).await?;
    let schema = |table: &Table| {
        let mut schemas = properties.schemas.iter();
        let schema = schemas.find(|schema| schema.target.as_deref() == Some(table.target));
        schema.map(|schema| schema.id)
    };
    for (object, own) in content.told() {
        let of = schema(&own.table);
        let linked = linked::tell(&content.linked, &[&own.table], Language::En).into_iter();
        let linked: Vec<_> = linked
            .filter_map(|one| Some((one.part.part.field, schema(&one.table)?)))
            .collect();
        let references = content.references.iter();
        for one in references.filter(|one| one.object_id == object) {
            if let Some(schema) = of {
                walk(&properties, schema, &one.extended, &mut |f, v| {
                    told(&own.table, one, f, v)
                });
            }
            for (key, schema) in &linked {
                for row in one.linked.get(*key).into_iter().flatten() {
                    let mut told =
                        |field: &Field, value: &Value| told(&own.table, one, field, value);
                    walk(&properties, *schema, &row.extended, &mut told);
                }
            }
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

/// What a module says of a record that came with it, with the values that it can
/// have now.
#[derive(Clone)]
pub struct Original {
    pub name: String,
    pub extended: Map<String, Value>,
    /// Keys of the linked tables where the record no longer has the same rows.
    pub changed_tables: BTreeSet<String>,
    /// Keys of the fields that the module says nothing of.
    masked: BTreeSet<String>,
}

impl Original {
    /// Those of these values that the module can have.
    pub fn open(&self, mut values: Map<String, Value>) -> Map<String, Value> {
        values.retain(|key, _| !self.masked.contains(key));
        values
    }
}

/// The keys of the masked fields of a table.
fn masked(definition: Option<&Definition>) -> BTreeSet<String> {
    let fields = definition.into_iter().flat_map(Definition::active_fields);
    let fields = fields.filter(|field| field.masked);
    fields.map(|field| field.key.clone()).collect()
}

/// What the module says of these records, by their ids. Nothing for those that
/// did not come with it.
pub async fn delivered(
    tx: &mut TenantTx,
    own: &'static Own,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, Original>> {
    let found = references_of(tx, ids).await?;
    if found.is_empty() {
        return Ok(HashMap::new());
    }
    let shape = Shape::read(tx, own).await?;
    let ids: Vec<_> = found.iter().map(|one| one.record_id).collect();
    let rows = rows_of(tx, &shape, &ids).await?;
    let nothing = Map::new();
    let found = found.into_iter().map(|one| {
        let whole = shape.fitted(&one);
        let rows = rows.get(&one.record_id).unwrap_or(&nothing);
        let original = Original {
            name: one.name,
            extended: whole.extended,
            changed_tables: differing(rows, &whole.linked),
            masked: masked(shape.table.1.as_ref()),
        };
        (one.record_id, original)
    });
    Ok(found.collect())
}

async fn references_of(tx: &mut TenantTx, ids: &[Uuid]) -> Result<Vec<Reference>> {
    let found = sqlx::query_as("SELECT * FROM schemas.reference WHERE record_id = ANY ($1)");
    Ok(found.bind(ids).fetch_all(tx.conn()).await?)
}

/// Gives back to a record the rows that its module has for it in the linked
/// tables. Whoever calls it records the event.
pub async fn take_back_rows(tx: &mut TenantTx, own: &'static Own, record: Uuid) -> Result<()> {
    let Some(one) = references_of(tx, &[record]).await?.pop() else {
        return Ok(());
    };
    let shape = Shape::read(tx, own).await?;
    let mut wanted = shape.fitted(&one).linked;
    for (key, (table, definition)) in &shape.linked {
        let wanted = wanted.remove(*key);
        let wanted = wanted.as_ref().and_then(Value::as_object);
        let wanted = wanted.into_iter().flatten();
        let wanted: Vec<(Uuid, &Map<String, Value>)> = wanted
            .filter_map(|(id, values)| Some((id.parse().ok()?, values.as_object()?)))
            .collect();
        let ids: Vec<_> = wanted.iter().map(|(id, _)| *id).collect();
        sqlx::query(AssertSqlSafe(format!(
            "DELETE FROM {} WHERE {OWNER} = $1 AND id <> ALL ($2)",
            table.name
        )))
        .bind(record)
        .bind(&ids)
        .execute(tx.conn())
        .await?;
        sqlx::query(AssertSqlSafe(format!(
            "INSERT INTO {} (id, {OWNER}) SELECT id, $1 FROM unnest($2::uuid[]) w (id)
             ON CONFLICT (id) DO NOTHING",
            table.name
        )))
        .bind(record)
        .bind(&ids)
        .execute(tx.conn())
        .await?;
        let Some(definition) = definition else {
            continue;
        };
        let current = table.read_all(tx, &ids, Some(definition)).await?;
        let masked = masked(Some(definition));
        for (id, values) in wanted {
            let mut current = current.get(&id).cloned().unwrap_or_default();
            current.retain(|key, _| !masked.contains(key));
            table.write(tx, id, definition, values, &current).await?;
        }
    }
    Ok(())
}

crm_kernel::declare_events! { EVENTS:
    REFERENCE_CREATED = "reference_record.created", CREATED;
    REFERENCE_UPDATED = "reference_record.updated", UPDATED;
    REFERENCE_DELETED = "reference_record.deleted", DELETED;
}

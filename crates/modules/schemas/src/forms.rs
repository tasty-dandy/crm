//! What a record and the rows that belong to it take, as fields to fill in: see
//! [`crm_kernel::fields`]. The properties of the company come after the fields of the
//! program, each one under `extended.` and its key.

use std::collections::HashMap;

use crm_kernel::auth::identity;
use crm_kernel::deeds::Asks;
use crm_kernel::events::Column;
use crm_kernel::fields::{Choice, Field, Kind};
use crm_kernel::records::{EXTENDED, RecordType, SPECIALIZATIONS, Values};
use crm_kernel::structure::{FieldKind, PartLook, Shown};
use crm_kernel::{IN_CHARGE, Named, Result, TenantTx};
use serde_json::{Map, Value, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::views::specialized_name;
use crate::{Definition, FieldType, Table, definition_of, linked, store, values_of};

/// Type of object of the people of the company.
const USER: &str = "user";

/// What a type of record has, as fields to fill in, with the schema of its properties.
pub async fn record_fields(
    tx: &mut TenantTx,
    record: &RecordType,
) -> Result<(Vec<Field>, Option<Definition>)> {
    let definition = definition_of(tx, record).await?;
    let records = tx.records().await?;
    let mut fields = fields_of(&records, record, definition.as_ref());
    fields.extend(of_specializations(tx, &records, record, None).await?);
    Ok((fields, definition))
}

/// What was given for such fields, as the record takes it: see [`Values`].
pub fn record_values(given: &Map<String, Value>) -> Values {
    let mut values = Values::new();
    let mut extended = Map::new();
    let mut specializations = Map::new();
    for (key, value) in given {
        if let Some((one, key)) = specialization_key(key) {
            let all = specializations
                .entry(one)
                .or_insert_with(|| Value::Object(Map::new()));
            if let Value::Object(all) = all {
                all.insert(key.to_owned(), value.clone());
            }
            continue;
        }
        match property_key(key) {
            Some(key) => extended.insert(key.to_owned(), value.clone()),
            None => values.insert(key.clone(), value.clone()),
        };
    }
    values.insert(EXTENDED.to_owned(), Value::Object(extended));
    if !specializations.is_empty() {
        let all = Value::Object(specializations);
        values.insert(SPECIALIZATIONS.to_owned(), all);
    }
    values
}

/// The specialization of a field of a record, and the key of the property there.
pub fn specialization_key(key: &str) -> Option<(&str, &str)> {
    let key = key.strip_prefix(SPECIALIZATIONS)?.strip_prefix('.')?;
    key.split_once('.')
}

/// The fields of the specializations of a type of record, or of the rows of its linked table
/// `host`. Which ones a record has is only known once it is there: none is required.
async fn of_specializations(
    tx: &mut TenantTx,
    records: &[RecordType],
    record: &RecordType,
    host: Option<&str>,
) -> Result<Vec<Field>> {
    let mut all = Vec::new();
    for shown in record.table.parts {
        let names = match shown.look {
            PartLook::Specialization(names) if host.is_none() => names,
            PartLook::RowSpecialization {
                host: of, names, ..
            } if host == Some(of) => names,
            _ => continue,
        };
        let mut parts = record.object.parts.iter();
        let part = parts.find(|part| part.field == shown.field);
        let Some(target) = part.and_then(|part| part.properties) else {
            continue;
        };
        let definition = store::for_target(tx, target.target).await?;
        let fields = definition.iter().flat_map(Definition::active_fields);
        for field in fields.filter(|one| !one.is_calculated()) {
            let Some(told) = definition
                .as_ref()
                .map(|definition| property_field(records, definition, field))
            else {
                continue;
            };
            let labels = specialized_name(names, &told.labels);
            all.push(Field {
                key: format!("{SPECIALIZATIONS}.{}.{}", shown.field, field.key),
                labels,
                required: false,
                ..told
            });
        }
    }
    Ok(all)
}

/// Keeps what whoever asks may change in a record, or in one of its rows: the specializations
/// can have rights of their own.
pub async fn keep_writable(
    tx: &mut TenantTx,
    record: &RecordType,
    fields: &mut Vec<Field>,
) -> Result<()> {
    let of_record = tx.allows_named(linked::write_of(record.table.read));
    let linked = linked::find_all(tx).await?.into_iter();
    let apart = linked.filter(|one| one.own_rights);
    let apart = apart.filter_map(|one| {
        let table = one.table()?;
        let (_, write) = linked::rights_of(&table);
        Some((table, tx.allows_named(&write)))
    });
    let apart: HashMap<String, bool> = apart.collect();
    fields.retain(|field| {
        let Some((key, _)) = specialization_key(&field.key) else {
            return of_record;
        };
        let mut parts = record.object.parts.iter();
        let part = parts.find(|part| part.field == key);
        let own = part.and_then(|part| apart.get(part.table));
        own.copied().unwrap_or(of_record)
    });
    Ok(())
}

/// What a record has now, by field.
pub async fn current(
    tx: &mut TenantTx,
    record: &RecordType,
    id: Uuid,
) -> Result<Map<String, Value>> {
    // The name of a table comes from the code, or was checked: see `OwnObject`.
    let row: Value = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT to_jsonb(t) FROM {} t WHERE id = $1",
        record.object.table
    )))
    .bind(id)
    .fetch_one(tx.conn())
    .await?;
    let own = record.table.fields.iter().map(|shown| {
        let value = row.get(shown.key).cloned().unwrap_or_default();
        (shown.key.to_owned(), value)
    });
    let mut all: Map<String, Value> = own.collect();
    let properties = values_of(tx, record, id).await?.into_iter();
    all.extend(properties.map(|(key, value)| (format!("{EXTENDED}.{key}"), value)));
    all.retain(|_, value| !value.is_null());
    Ok(all)
}

/// The norms of some fields, and of those inside them.
pub fn norms_of(fields: &[Field]) -> Vec<String> {
    let all = fields.iter().flat_map(|field| {
        let inside = norms_of(&field.fields);
        field.norm.clone().into_iter().chain(inside)
    });
    all.collect()
}

/// The key of a property, among its schema.
pub fn property_key(key: &str) -> Option<&str> {
    key.strip_prefix(EXTENDED)?.strip_prefix('.')
}

/// What someone who adds a record is asked for, and what it has until they say something
/// else. The rest is filled in later, on its page.
pub async fn new_record(tx: &mut TenantTx, record: &RecordType) -> Result<Asks> {
    let (mut fields, _) = record_fields(tx, record).await?;
    keep_writable(tx, record, &mut fields).await?;
    let asked = |key: &str| {
        let mut shown = record.table.fields.iter();
        shown.any(|shown| shown.key == key && shown.is_asked())
    };
    let all = fields.into_iter();
    let (mut fields, later): (Vec<Field>, Vec<Field>) =
        all.partition(|field| field.required || asked(&field.key));
    for field in &mut fields {
        field.required |= record.in_charge.is_some() && field.key == IN_CHARGE.key;
    }
    Ok(Asks {
        fields,
        later,
        start: usual(tx, record).await?,
        target: record.object.properties.map(|one| one.target),
        ..Asks::default()
    })
}

/// What a new record has until someone says something else, without any preset.
pub async fn usual(tx: &mut TenantTx, record: &RecordType) -> Result<Map<String, Value>> {
    let mut usual = Map::new();
    for shown in record.table.fields.iter().filter(|shown| shown.is_asked()) {
        let value = if record.in_charge.is_some() && shown.key == IN_CHARGE.key {
            // A token of the company is nobody.
            tx.context().user_id().map(|id| json!(id))
        } else if shown.kind == FieldKind::Country {
            Some(json!(identity(tx).await?.country))
        } else {
            shown.usual().map(Value::from)
        };
        usual.extend(value.map(|value| (shown.key.to_owned(), value)));
    }
    Ok(usual)
}

/// What a row of a table linked to an object has: an address, an e-mail…
pub async fn row_fields(tx: &mut TenantTx, table: &Table) -> Result<Vec<Field>> {
    let definition = table.definition(tx).await?;
    let records = tx.records().await?;
    let mut all = records.iter();
    let record = all.find(|record| record.object.table == table.object);
    let theirs = match record {
        Some(record) => of_specializations(tx, &records, record, Some(table.target)).await?,
        None => Vec::new(),
    };
    let own = record.into_iter().flat_map(|record| {
        let mut parts = record.object.parts.iter();
        let part = parts.find(|part| part.table == table.name);
        let shown = part.and_then(|part| {
            let mut shown = record.table.parts.iter();
            Some((part, shown.find(|shown| shown.field == part.field)?))
        });
        shown.into_iter().flat_map(move |(part, shown)| {
            // Only a service knows what it found.
            let fields = shown.fields.iter().filter(|one| !one.is_found());
            fields.filter_map(move |one| {
                own_field(record, (part.table, part.columns, part.links), one)
            })
        })
    });
    Ok(own
        .chain(properties(&records, definition.as_ref()))
        .chain(theirs)
        .collect())
}

/// Those of a type of record: its own, then the properties of the company.
fn fields_of(
    records: &[RecordType],
    record: &RecordType,
    definition: Option<&Definition>,
) -> Vec<Field> {
    let object = record.object;
    let from = (object.table, object.fields, object.links);
    let shown = record.table.fields.iter();
    let own = shown.filter_map(|shown| own_field(record, from, shown));
    own.chain(properties(records, definition)).collect()
}

pub(crate) fn properties(
    records: &[RecordType],
    definition: Option<&Definition>,
) -> impl Iterator<Item = Field> {
    definition.into_iter().flat_map(|definition| {
        // Nobody gives those that are worked out.
        let active = definition
            .active_fields()
            .filter(|one| !one.is_calculated());
        active.map(|field| {
            let told = property_field(records, definition, field);
            Field {
                key: format!("{EXTENDED}.{}", field.key),
                ..told
            }
        })
    })
}

/// `from`: the table, with its columns and their links.
fn own_field(
    record: &RecordType,
    (table, columns, links): (&str, &[Column], &[(&str, &str)]),
    shown: &Shown,
) -> Option<Field> {
    let column = columns.iter().find(|column| column.key == shown.key)?;
    let mut lists = record.lists.iter();
    let list = lists.find(|(of, key, _)| *of == table && *key == shown.key);
    let list = list.map(|(.., list)| (*list).to_owned());
    let mut links = links.iter();
    let leads = links.find(|(key, _)| *key == shown.key).map(|(_, to)| *to);
    let kind = match (shown.kind, leads) {
        _ if list.is_some() => Kind::List,
        (_, Some(USER)) => Kind::Member,
        (_, Some(_)) => Kind::Record,
        (FieldKind::Text | FieldKind::Url, _) => Kind::Text,
        (FieldKind::Number, _) => Kind::Number,
        (FieldKind::Boolean, _) => Kind::Boolean,
        (FieldKind::Date, _) => Kind::Date,
        (FieldKind::Choice, _) => Kind::Choice,
        (FieldKind::Country, _) => Kind::Country,
        (FieldKind::Object | FieldKind::Value, None) => return None,
    };
    let choices = shown.choices.iter().map(|choice| Choice {
        key: choice.key.to_owned(),
        labels: choice.names.into(),
    });
    Some(Field {
        required: shown.is_required(),
        list,
        choices: choices.collect(),
        object: leads
            .filter(|_| kind == Kind::Record)
            .map(ToOwned::to_owned),
        ..Field::new(shown.key, column.names, kind)
    })
}

/// What a schema asks for, as fields to fill in.
pub async fn schema_fields(tx: &mut TenantTx, definition: &Definition) -> Result<Vec<Field>> {
    let records = tx.records().await?;
    let fields = definition.active_fields();
    Ok(fields
        .map(|field| property_field(&records, definition, field))
        .collect())
}

fn property_field(records: &[RecordType], definition: &Definition, field: &crate::Field) -> Field {
    let kind = match field.field_type {
        FieldType::Text => Kind::Text,
        FieldType::Number => Kind::Number,
        FieldType::Boolean => Kind::Boolean,
        FieldType::Date => Kind::Date,
        FieldType::List => Kind::List,
        FieldType::Link => match field.names() {
            Some(Named::Member) => Kind::Member,
            Some(Named::Team) => Kind::Team,
            None => Kind::Record,
        },
        FieldType::File => Kind::File,
        FieldType::Object => Kind::Group,
    };
    let leads = |record: &&RecordType| {
        let properties = record.object.properties.as_ref();
        properties.map(|told| told.target) == field.target.as_deref()
    };
    let object = field
        .target
        .as_ref()
        .and_then(|_| records.iter().find(leads));
    let inside = definition.nested(field).iter();
    let inside = inside.filter(|field| field.archived_at.is_none());
    Field {
        multiple: field.multiple,
        required: field.required,
        norm: field.norm.clone(),
        list: field.list.clone(),
        file: field.wanted(),
        object: object.map(|record| record.object.name.to_owned()),
        fields: inside
            .map(|field| property_field(records, definition, field))
            .collect(),
        ..Field::new(field.key.clone(), field.labels.clone(), kind)
    }
}

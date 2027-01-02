//! What can be done from any list and from any record, whatever its type, then how any deed
//! is described and done: see [`crm_kernel::deeds`].

use crm_kernel::building::Wrong;
use crm_kernel::culture::Names;
use crm_kernel::deeds::{self, Asks, Deed, Done, Place};
use crm_kernel::fields::{Choice, Field, Kind};
use crm_kernel::records::{self, EXTENDED, RecordType, SPECIALIZATIONS};
use crm_kernel::{Context, Error, Reason, Result, TenantTx};
use crm_presets::AvailablePreset;
use crm_schemas::{Norm, Table, record_fields, record_values, specialization_key, values_of};
use serde_json::{Map, Value, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::merging::{self, MERGE, MERGES};

pub const CREATE: &str = "create";
pub const EDIT: &str = "edit";
pub const ARCHIVE: &str = "archive";
const RESTORE: &str = "restore";

const PRESET: &str = "preset";

const ADDS: Names = Names::new(
    "Nouvelle fiche",
    "New record",
    "Nueva ficha",
    "Neuer Eintrag",
    "Nuova scheda",
);
const EDITS: Names = Names::new("Modifier", "Edit", "Modificar", "Bearbeiten", "Modifica");
const ARCHIVES: Names = Names::new("Archiver", "Archive", "Archivar", "Archivieren", "Archivia");
const RESTORES: Names = Names::new(
    "Restaurer",
    "Restore",
    "Restaurar",
    "Wiederherstellen",
    "Ripristina",
);
const PRESETS: Names = Names::new("Preset", "Preset", "Preset", "Preset", "Preset");

type Given = Map<String, Value>;

/// Those of this place, whether the person may do them or not.
pub async fn at(tx: &mut TenantTx, place: &Place) -> Result<Vec<Deed>> {
    let record = &place.record;
    let mut all = Vec::new();
    match place.on {
        None => all.extend(record.write.map(|write| {
            let names = record.table.adds.unwrap_or(ADDS);
            place.deed(tx, CREATE, names, write)
        })),
        Some(one) if one.closed => {}
        Some(one) if one.archived => {
            let restore = record.archive;
            all.extend(restore.map(|needs| place.deed(tx, RESTORE, RESTORES, needs)));
        }
        Some(_) => {
            if let Some(mut needs) = record.write {
                if let Some(properties) = record.object.properties {
                    needs = crm_schemas::edit_needs(tx, properties.target, needs).await?;
                }
                all.push(place.deed(tx, EDIT, EDITS, needs));
            }
            let (archive, both) = (record.archive, record.write.zip(record.archive));
            // Whoever lacks one of them does not know that it can be done.
            let merges = record.merge.zip(both).filter(|(merge, (write, archive))| {
                [*merge, *write, *archive].iter().all(|one| tx.allows(*one))
            });
            all.extend(merges.map(|(needs, _)| place.deed(tx, MERGE, MERGES, needs)));
            all.extend(archive.map(|needs| place.deed(tx, ARCHIVE, ARCHIVES, needs)));
        }
    }
    all.extend(deeds::of_modules(tx, place).await?);
    Ok(all)
}

/// What one of them needs.
pub async fn asks(
    tx: &mut TenantTx,
    ctx: &Context,
    tables: &'static [Table],
    place: &Place,
    key: &str,
    given: &Given,
) -> Result<Asks> {
    let of_module = deeds::asks(tx, place, key, given).await?;
    let mut asks = match (key, place.on) {
        (CREATE, None) => {
            let mut asks = crm_schemas::new_record(tx, &place.record).await?;
            // What a module adds to its own records: the e-mails of a contact.
            asks.fields
                .extend(of_module.into_iter().flat_map(|more| more.fields));
            asks
        }
        (EDIT, Some(one)) => {
            let (mut fields, _) = record_fields(tx, &place.record).await?;
            let mut start = current(tx, &place.record, one.id).await?;
            let tables = crm_schemas::tables(tx, tables).await?;
            let object = place.record.object.table;
            let object = tables.iter().find(|table| table.name == object);
            let all = match object {
                Some(object) => crm_schemas::specializations(tx, object, one.id).await?,
                None => Vec::new(),
            };
            let active = |field: &str| match specialization_key(field) {
                Some((key, _)) => all.iter().any(|one| one.active && one.key == key),
                None => true,
            };
            fields.retain(|field| active(&field.key));
            crm_schemas::keep_writable(tx, &place.record, &mut fields).await?;
            // What waits for someone to accept it is not asked again.
            let of_record = object.map(|object| object.target);
            for (target, key) in crm_schemas::coming(tx, one.id).await? {
                let key = match all.iter().find(|one| one.table == target) {
                    Some(one) => format!("{SPECIALIZATIONS}.{}.{key}", one.key),
                    None if of_record == Some(target.as_str()) => format!("{EXTENDED}.{key}"),
                    None => continue,
                };
                for field in fields.iter_mut().filter(|field| field.key == key) {
                    field.required = false;
                }
            }
            for one in all.iter().filter(|one| one.active) {
                let values = one.extended.iter();
                start.extend(values.map(|(key, value)| {
                    let key = format!("{SPECIALIZATIONS}.{}.{key}", one.key);
                    (key, value.clone())
                }));
            }
            return Ok(Asks {
                start,
                version: Some(one.version.to_string()),
                fields,
                ..Asks::default()
            });
        }
        (ARCHIVE | RESTORE, Some(_)) => return Ok(Asks::default()),
        (MERGE, Some(_)) => return merging::asks(tx, ctx, tables, place, given).await,
        _ => of_module.ok_or_else(|| Error::Internal(format!("no module knows the deed {key}")))?,
    };
    if let Some(target) = asks.target {
        let parent = place.on.map(|one| one.id);
        let tables = crm_schemas::tables(tx, tables).await?;
        let presets = crm_presets::available(tx, ctx, &tables, Some(target), parent).await?;
        fill(&mut asks, presets, given);
    }
    Ok(asks)
}

/// The choice of a preset, if there is one, and what the chosen one fills.
fn fill(asks: &mut Asks, presets: Vec<AvailablePreset>, given: &Given) {
    let usual = presets.iter().find(|preset| preset.is_default);
    let chosen = match given.get(PRESET) {
        None => usual,
        // One that is not there is refused with the other values.
        Some(key) => {
            let mut all = presets.iter();
            all.find(|preset| json!(preset.id) == *key)
        }
    };
    if let Some(preset) = chosen {
        let own = preset.fields.clone().into_iter();
        let properties = preset.extended.clone().into_iter();
        let all = own.chain(properties.map(|(key, value)| (format!("{EXTENDED}.{key}"), value)));
        for (key, value) in all {
            if let Some(at) = asks.later.iter().position(|field| field.key == key) {
                asks.fields.push(asks.later.remove(at));
            }
            if asks.fields.iter().any(|field| field.key == key) {
                asks.start.insert(key, value);
            }
        }
    }
    let is_choice = match &presets[..] {
        [] => false,
        [only] => !only.is_default,
        _ => true,
    };
    if is_choice {
        let choices = presets.iter().map(|preset| Choice {
            key: preset.id.to_string(),
            labels: preset.labels.clone(),
        });
        let field = Field {
            choices: choices.collect(),
            ..Field::new(PRESET, PRESETS, Kind::Choice)
        };
        asks.fields.insert(0, field);
        let start = usual.map(|preset| (PRESET.to_owned(), json!(preset.id)));
        asks.start.extend(start);
    }
}

/// What a record has now, by field.
pub async fn current(tx: &mut TenantTx, record: &RecordType, id: Uuid) -> Result<Given> {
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
    let mut all: Given = own.collect();
    let properties = values_of(tx, record, id).await?.into_iter();
    all.extend(properties.map(|(key, value)| (format!("{EXTENDED}.{key}"), value)));
    all.retain(|_, value| !value.is_null());
    Ok(all)
}

/// Nobody else changes this record until the end of the transaction.
pub async fn hold(tx: &mut TenantTx, record: &RecordType, id: Uuid) -> Result<()> {
    deeds::hold(tx, id).await?;
    sqlx::query(AssertSqlSafe(format!(
        "SELECT 1 FROM {} WHERE id = $1 FOR UPDATE",
        record.object.table
    )))
    .bind(id)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Does one of them, with all its values. Whoever calls undoes it if it fails.
async fn act(
    tx: &mut TenantTx,
    tables: &'static [Table],
    place: &Place,
    key: &str,
    values: &Given,
) -> Result<Done> {
    let object = place.object();
    let mut values = values.clone();
    values.remove(PRESET);
    if let Some(done) = deeds::act(tx, place, key, &values).await? {
        return Ok(done);
    }
    if key == MERGE {
        return merging::act(tx, tables, place, &values).await;
    }
    let id = match (key, place.on) {
        (CREATE, None) => records::create(tx, object, &record_values(&values)).await?,
        (EDIT, Some(one)) => {
            records::change(tx, object, one.id, &record_values(&values)).await?;
            one.id
        }
        (ARCHIVE | RESTORE, Some(one)) => {
            records::set_archived(tx, object, one.id, key == ARCHIVE).await?;
            one.id
        }
        _ => return Err(Error::Internal(format!("no module does {key}"))),
    };
    Ok(Done::new(object, id))
}

/// For a program: each error with its field.
pub fn wrongs_told(all: Vec<Wrong>) -> Vec<Value> {
    let all = all.into_iter().map(|Wrong { field, error }| {
        let mut told = error.told();
        told.insert("field".to_owned(), field.into());
        Value::Object(told)
    });
    all.collect()
}

pub enum Outcome {
    Done(Done),
    /// Nothing is kept: whoever calls undoes the transaction.
    Wrong(Vec<Wrong>),
}

/// The key of the field that an error of [`crm_services::check`] is about.
fn checked_at(error: &Error) -> Option<&str> {
    error.field()?.strip_prefix("inputs.")
}

/// A value that suits its field, and the fields inside it if it is a group.
pub fn check(
    field: &Field,
    norms: &[Norm],
    value: Value,
) -> std::result::Result<Value, Box<Wrong>> {
    let one = Given::from_iter([(field.key.clone(), value)]);
    let kept = crm_services::check(std::slice::from_ref(field), norms, &one);
    let mut value = match kept {
        Ok(mut kept) => kept.remove(&field.key).unwrap_or_default(),
        Err(error) => {
            return Err(Box::new(Wrong {
                field: checked_at(&error).unwrap_or(&field.key).to_owned(),
                error,
            }));
        }
    };
    if field.kind == Kind::Group {
        let items = match &mut value {
            Value::Array(items) => items.iter_mut().enumerate().collect(),
            Value::Null => Vec::new(),
            one => vec![(0, one)],
        };
        for (i, item) in items {
            let Value::Object(given) = item else { continue };
            let at = match field.multiple {
                true => format!("{}[{i}]", field.key),
                false => field.key.clone(),
            };
            match crm_services::check(&field.fields, norms, given) {
                Ok(kept) => *given = kept,
                Err(error) => {
                    let inside = checked_at(&error).unwrap_or_default();
                    return Err(Box::new(Wrong {
                        field: format!("{at}.{inside}"),
                        error,
                    }));
                }
            }
        }
    }
    Ok(value)
}

/// The norms of some fields, and of those inside them.
pub fn norms_of(fields: &[Field]) -> Vec<String> {
    let all = fields.iter().flat_map(|field| {
        let inside = norms_of(&field.fields);
        field.norm.clone().into_iter().chain(inside)
    });
    all.collect()
}

/// The values that suit the fields, and what is wrong with the others. What was not given
/// stays as it starts.
pub fn checked(asks: &Asks, norms: &[Norm], given: &Given) -> (Given, Vec<Wrong>) {
    let mut wrong = Vec::new();
    let mut values = asks.start.clone();
    for field in &asks.fields {
        let key = &field.key;
        let start = asks.start.get(key);
        let value = match given.get(key) {
            // A record can keep what it has, even if it would be refused now.
            value if value.is_none() || value == start => {
                if start.is_none() && field.required {
                    let error = Error::invalid(Reason::Required);
                    wrong.push(Wrong {
                        field: key.clone(),
                        error,
                    });
                }
                continue;
            }
            Some(value) => value.clone(),
            None => continue,
        };
        match check(field, norms, value) {
            Ok(kept) => {
                values.insert(key.clone(), kept);
            }
            Err(error) => wrong.push(*error),
        }
    }
    (values, wrong)
}

/// The field that an error is about: `extended.size` for `extended.size[0]`.
fn blamed<'a>(fields: &'a [Field], error: &Error) -> Option<&'a Field> {
    let at = error.field()?;
    let about = |field: &&Field| {
        let rest = at.strip_prefix(field.key.as_str());
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
    };
    fields.iter().find(about)
}

/// Does it, or tells everything that is wrong at once. What only the record can tell comes
/// one error at a time: each value that it refuses is put back as it was, to hear about the
/// next one.
pub async fn run(
    tx: &mut TenantTx,
    tables: &'static [Table],
    place: &Place,
    key: &str,
    asks: &Asks,
    given: &Given,
) -> Result<Outcome> {
    let norms = norms_of(&asks.fields);
    let norms = crm_schemas::norms(tx, &norms).await?;
    let (mut values, mut wrong) = checked(asks, &norms, given);
    let mut harmless: Vec<String> = Vec::new();
    for field in &asks.fields {
        if wrong.iter().any(|one| one.field.starts_with(&field.key)) {
            harmless.push(field.key.clone());
            put_back(&mut values, asks, field);
        }
    }
    loop {
        point(tx, "SAVEPOINT deed").await?;
        let error = match act(tx, tables, place, key, &values).await {
            Ok(done) if wrong.is_empty() => return Ok(Outcome::Done(done)),
            Ok(_) => return Ok(Outcome::Wrong(wrong)),
            Err(error) => error,
        };
        point(tx, "ROLLBACK TO SAVEPOINT deed").await?;
        if error.reason().is_none() {
            // Once something is wrong, this is only to hear about the rest: what was put
            // back can be too little to go on.
            return match wrong.is_empty() {
                true => Err(error),
                false => Ok(Outcome::Wrong(wrong)),
            };
        }
        let field = blamed(&asks.fields, &error);
        let Some(field) = field.filter(|field| !harmless.contains(&field.key)) else {
            return if wrong.is_empty() {
                Err(error)
            } else {
                Ok(Outcome::Wrong(wrong))
            };
        };
        wrong.push(Wrong {
            field: error.field().unwrap_or(&field.key).to_owned(),
            error,
        });
        harmless.push(field.key.clone());
        put_back(&mut values, asks, field);
    }
}

/// As it starts, or with a text that is only there to hear about the others.
fn put_back(values: &mut Given, asks: &Asks, field: &Field) {
    let value = match asks.start.get(&field.key) {
        Some(value) => value.clone(),
        None if field.required && field.kind == Kind::Text => "-".into(),
        None => Value::Null,
    };
    values.insert(field.key.clone(), value);
}

pub async fn point(tx: &mut TenantTx, sql: &'static str) -> Result<()> {
    sqlx::query(sql).execute(tx.conn()).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asks() -> Asks {
        let field = |key: &str, kind| Field::new(key, PRESETS, kind);
        Asks {
            fields: vec![
                field("name", Kind::Text).required(),
                field("size", Kind::Number),
                field("day", Kind::Date),
            ],
            start: Given::from_iter([("size".to_owned(), json!(3))]),
            ..Asks::default()
        }
    }

    fn given(value: Value) -> Given {
        value.as_object().cloned().unwrap()
    }

    #[test]
    fn what_is_not_given_stays_as_it_starts() {
        let (values, wrong) = checked(&asks(), &[], &given(json!({ "name": "Ada" })));
        assert!(wrong.is_empty());
        assert_eq!(Value::Object(values), json!({ "name": "Ada", "size": 3 }));
        let (values, _) = checked(&asks(), &[], &given(json!({ "name": "Ada", "size": null })));
        assert_eq!(values["size"], Value::Null);
    }

    #[test]
    fn everything_wrong_is_told_at_once() {
        let (_, wrong) = checked(&asks(), &[], &given(json!({ "size": "x", "day": "x" })));
        let fields: Vec<_> = wrong.iter().map(|one| one.field.as_str()).collect();
        assert_eq!(fields, ["name", "size", "day"]);
    }
}

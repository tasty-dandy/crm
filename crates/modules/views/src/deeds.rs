//! What can be done from any list and from any record, whatever its type, then how any deed
//! is described and done: see [`crm_kernel::deeds`].

use crm_kernel::auth::identity;
use crm_kernel::culture::Names;
use crm_kernel::deeds::{self, Asks, Deed, Done, Place};
use crm_kernel::fields::{Choice, Field, Kind};
use crm_kernel::records::{self, EXTENDED, RecordType};
use crm_kernel::{Context, Error, IN_CHARGE, Reason, Result, TenantTx};
use crm_schemas::{Table, values_of};
use crm_services::{record_fields, record_values};
use serde_json::{Map, Value, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

pub const CREATE: &str = "create";
pub const EDIT: &str = "edit";
const ARCHIVE: &str = "archive";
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
        Some(one) if one.archived => {
            let restore = record.archive;
            all.extend(restore.map(|needs| place.deed(tx, RESTORE, RESTORES, needs)));
        }
        Some(_) => {
            let edit = record.write;
            all.extend(edit.map(|needs| place.deed(tx, EDIT, EDITS, needs)));
            let archive = record.archive;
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
    tables: &[&'static Table],
    place: &Place,
    key: &str,
    given: &Given,
) -> Result<Asks> {
    match (key, place.on) {
        (CREATE, None) => asks_to_create(tx, ctx, tables, &place.record, given).await,
        (EDIT, Some(one)) => {
            let (fields, _) = record_fields(tx, &place.record).await?;
            Ok(Asks {
                start: current(tx, &place.record, one.id).await?,
                version: Some(one.version),
                fields,
                ..Asks::default()
            })
        }
        (ARCHIVE | RESTORE, Some(_)) => Ok(Asks::default()),
        _ => deeds::asks(tx, place, key, given).await,
    }
}

/// What a new record has until someone says something else, without any preset.
pub async fn usual(tx: &mut TenantTx, ctx: &Context, record: &RecordType) -> Result<Given> {
    let mut usual = Given::new();
    for shown in record.table.fields.iter().filter(|shown| shown.is_asked()) {
        let value = if record.in_charge.is_some() && shown.key == IN_CHARGE.key {
            // A token of the company is nobody.
            ctx.user_id().map(|id| json!(id))
        } else if shown.kind == crm_kernel::structure::FieldKind::Country {
            Some(json!(identity(tx).await?.country))
        } else {
            shown.usual().map(Value::from)
        };
        usual.extend(value.map(|value| (shown.key.to_owned(), value)));
    }
    Ok(usual)
}

async fn asks_to_create(
    tx: &mut TenantTx,
    ctx: &Context,
    tables: &[&'static Table],
    record: &RecordType,
    given: &Given,
) -> Result<Asks> {
    let mut start = usual(tx, ctx, record).await?;
    let (mut fields, _) = record_fields(tx, record).await?;
    let target = record.object.properties.map(|one| one.target);
    let presets = match target {
        Some(target) => crm_presets::available(tx, ctx, tables, Some(target), None).await?,
        None => Vec::new(),
    };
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
        start.extend(preset.fields.clone());
        let properties = preset.extended.clone().into_iter();
        start.extend(properties.map(|(key, value)| (format!("{EXTENDED}.{key}"), value)));
    }
    // The rest is filled in later, on its page.
    let asked = |key: &str| {
        let mut shown = record.table.fields.iter();
        shown.any(|shown| shown.key == key && shown.is_asked())
    };
    fields.retain(|field| field.required || asked(&field.key) || start.contains_key(&field.key));
    for field in &mut fields {
        field.required |= record.in_charge.is_some() && field.key == IN_CHARGE.key;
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
        fields.insert(0, field);
        start.extend(usual.map(|preset| (PRESET.to_owned(), json!(preset.id))));
    }
    Ok(Asks {
        fields,
        start,
        ..Asks::default()
    })
}

/// What a record has now, by field.
async fn current(tx: &mut TenantTx, record: &RecordType, id: Uuid) -> Result<Given> {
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
async fn act(tx: &mut TenantTx, place: &Place, key: &str, values: &Given) -> Result<Done> {
    let object = place.object();
    let id = match (key, place.on) {
        (CREATE, None) => {
            let mut values = values.clone();
            values.remove(PRESET);
            records::create(tx, object, &record_values(&values)).await?
        }
        (EDIT, Some(one)) => {
            records::change(tx, object, one.id, &record_values(values)).await?;
            one.id
        }
        (ARCHIVE | RESTORE, Some(one)) => {
            records::set_archived(tx, object, one.id, key == ARCHIVE).await?;
            one.id
        }
        _ => return deeds::act(tx, place, key, values).await,
    };
    Ok(Done {
        object: object.to_owned(),
        id,
    })
}

/// A value that is refused.
#[derive(Debug)]
pub struct Wrong {
    pub field: String,
    pub error: Error,
}

pub enum Outcome {
    Done(Done),
    /// Nothing is kept: whoever calls undoes the transaction.
    Wrong(Vec<Wrong>),
}

/// The values that suit the fields, and what is wrong with the others. What was not given
/// stays as it starts.
fn checked(asks: &Asks, norms: &[crm_schemas::Norm], given: &Given) -> (Given, Vec<Wrong>) {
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
        let one = Given::from_iter([(key.clone(), value)]);
        match crm_services::check(std::slice::from_ref(field), norms, &one) {
            Ok(mut kept) => {
                values.insert(key.clone(), kept.remove(key).unwrap_or_default());
            }
            Err(error) => {
                let at = error.field().and_then(|at| at.strip_prefix("inputs."));
                wrong.push(Wrong {
                    field: at.unwrap_or(key).to_owned(),
                    error,
                });
            }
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
    place: &Place,
    key: &str,
    asks: &Asks,
    given: &Given,
) -> Result<Outcome> {
    let norms: Vec<String> = asks
        .fields
        .iter()
        .filter_map(|one| one.norm.clone())
        .collect();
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
        let error = match act(tx, place, key, &values).await {
            Ok(done) if wrong.is_empty() => return Ok(Outcome::Done(done)),
            Ok(_) => return Ok(Outcome::Wrong(wrong)),
            Err(error) => error,
        };
        point(tx, "ROLLBACK TO SAVEPOINT deed").await?;
        if error.reason().is_none() {
            return Err(error);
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

async fn point(tx: &mut TenantTx, sql: &'static str) -> Result<()> {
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

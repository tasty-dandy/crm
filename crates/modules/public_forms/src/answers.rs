//! What someone outside answers: right for the fields that are asked, before anything is
//! kept. Nothing here looks for a record: whatever is told, or the time that it takes, says
//! nothing of those that are there.

use std::collections::BTreeMap;

use crm_kernel::fields::{Field, Kind};
use crm_kernel::text::optional;
use crm_kernel::{Error, Reason as Common, Result, TenantTx, countries};
use crm_schemas::{Definition, property_key};
use crm_transactions::{Base, apart};
use serde_json::{Map, Value};

use crate::Reason;
use crate::asking::Record;
use crate::form::Form;
use crate::store::target;

/// Each value as the record will have it, by the name of its field.
pub async fn checked(
    tx: &mut TenantTx,
    record: &Record,
    values: &Map<String, Value>,
) -> Result<Map<String, Value>> {
    let mut all = Map::new();
    for (key, value) in values {
        let field = record.field(key);
        let field = field.ok_or_else(|| Error::invalid(Reason::FieldNotAsked).on(key))?;
        let (definition, name) = match record.linked_of(key) {
            Some((linked, name)) => (&linked.definition, name),
            None => (&record.definition, key.as_str()),
        };
        let value = match property_key(name) {
            Some(own) => {
                property(definition.as_ref(), own, value).map_err(|error| match name == key {
                    true => error,
                    false => error.on(key),
                })?
            }
            None => standard(tx, field, value).await?,
        };
        all.extend(value.map(|value| (key.clone(), value)));
    }
    // Those of an account have formats of their own, that depend on its country.
    if let Some(base) = target(record).and_then(Base::of) {
        let mut own = all.clone();
        own.retain(|key, _| base.is_own(key));
        base.kept(&own)?;
    }
    // So do an e-mail, and an address.
    let (_, rows) = apart(&all);
    for (table, values) in &rows {
        let linked = record.linked.iter().find(|one| one.table.key == table);
        if let Some(base) = linked.and_then(|one| Base::of(one.table.table.target)) {
            let mut own = values.clone();
            own.retain(|key, _| base.is_own(key));
            let kept = base.kept(&own);
            kept.map_err(|error| {
                let field = error.field().unwrap_or_default().to_owned();
                error.on(format!("{table}.{field}"))
            })?;
        }
    }
    Ok(all)
}

fn property(definition: Option<&Definition>, key: &str, value: &Value) -> Result<Option<Value>> {
    let Some(definition) = definition else {
        return Ok(None);
    };
    let one = Map::from_iter([(key.to_owned(), value.clone())]);
    Ok(definition.validate_some(&one, &Map::new())?.remove(key))
}

/// A field of the program.
async fn standard(tx: &mut TenantTx, field: &Field, value: &Value) -> Result<Option<Value>> {
    let refused = |why| Err(Error::invalid(why).on(&field.key));
    let text = match value {
        Value::Null => return Ok(None),
        Value::Bool(_) if field.kind == Kind::Boolean => return Ok(Some(value.clone())),
        Value::String(text) => text.clone(),
        _ => return refused(crm_schemas::Reason::TextExpected),
    };
    let Some(text) = optional(&field.key, Some(text))? else {
        return Ok(None);
    };
    match field.kind {
        Kind::Text => {}
        Kind::Country => countries::check(tx, &field.key, &text).await?,
        Kind::Choice if field.choices.iter().any(|one| one.key == text) => {}
        Kind::Choice => return refused(crm_schemas::Reason::UnknownValue),
        // The program has no other kind among those that are asked.
        _ => return refused(crm_schemas::Reason::TextExpected),
    }
    Ok(Some(text.into()))
}

/// Whether a visitor answered nothing. A box that has to be ticked is not, either.
pub fn is_missing(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null | Value::Bool(false)) => true,
        Some(Value::String(text)) => text.trim().is_empty(),
        Some(Value::Array(all)) => all.is_empty(),
        Some(_) => false,
    }
}

/// All the answers to a form, or what is wrong with each one.
pub async fn of_form(
    tx: &mut TenantTx,
    record: &Record,
    form: &Form,
    given: &Map<String, Value>,
) -> Result<std::result::Result<Map<String, Value>, Faults>> {
    let (mut all, mut faults) = (Map::new(), Faults::new());
    for question in &form.questions {
        let key = &question.field;
        // Its field is gone since: nobody can answer it.
        if record.field(key).is_none() {
            continue;
        }
        let value = given.get(key);
        if is_missing(value) {
            if question.required {
                faults.insert(key.clone(), Error::invalid(Common::Required).told());
            }
            continue;
        }
        let one = value.map(|value| (key.clone(), value.clone()));
        match checked(tx, record, &one.into_iter().collect()).await {
            Ok(value) => all.extend(value),
            Err(error) => match error.reason() {
                Some(_) => drop(faults.insert(key.clone(), error.told())),
                None => return Err(error),
            },
        }
    }
    if faults.is_empty() {
        // Together: the format of one can depend on another.
        if let Err(error) = checked(tx, record, &all).await {
            match (error.reason(), error.field()) {
                (Some(_), Some(field)) => drop(faults.insert(field.to_owned(), error.told())),
                _ => return Err(error),
            }
        }
    }
    Ok(match faults.is_empty() {
        true => Ok(all),
        false => Err(faults),
    })
}

/// The reason of each refusal, by field.
pub type Faults = BTreeMap<String, Map<String, Value>>;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn nothing_is_not_an_answer() {
        for nothing in [
            json!(null),
            json!(""),
            json!("  \n"),
            json!([]),
            json!(false),
        ] {
            assert!(is_missing(Some(&nothing)), "{nothing}");
        }
        assert!(is_missing(None));
        for answer in [json!("x"), json!(0), json!(true), json!(["a"])] {
            assert!(!is_missing(Some(&answer)), "{answer}");
        }
    }
}

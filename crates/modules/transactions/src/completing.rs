//! Finds a record or makes it, and only fills in what it does not have yet: whatever comes
//! from outside never replaces what someone knows already. Written once, for the public
//! forms and for whatever else brings people or companies in.

use crm_kernel::events::StepFailure;
use crm_kernel::records::EXTENDED;
use crm_kernel::{Error, Result, TenantTx};
use crm_schemas::{Definition, DuplicateRule, Own, Reason};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::base::Base;
use crate::playing::{IN_CHARGE, Unwritten, put, put_base, take_turn};
use crate::store::NAME;

/// What is looked for, or else made.
pub struct Wanted<'a> {
    /// Type of the record: `account`, `m_sales:lead`.
    pub object: &'a str,
    /// Key of the exact duplicate rule that finds it. Without one, a record is always made.
    pub rule: Option<&'a str>,
    /// Side by side: the name, the person in charge and the properties.
    pub values: &'a Map<String, Value>,
}

/// What became of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completed {
    pub id: Uuid,
    pub created: bool,
    /// The fields of a record that was there, that were empty.
    pub filled: Vec<String>,
    /// The archived ones that are the same one: nothing is ever written in them.
    pub archived: Vec<Uuid>,
}

enum Target {
    Own(&'static Own),
    Base(Base),
}

impl Target {
    async fn find(tx: &mut TenantTx, object: &str) -> Result<Self> {
        let is_it = |base: &Base| base.parent().is_none() && base.object().name == object;
        if let Some(base) = Base::ALL.into_iter().find(is_it) {
            return Ok(Self::Base(base));
        }
        let mut own = crm_schemas::own_objects(tx).await?.into_iter();
        let own = own.find(|own| own.object.object.name == object);
        let missing = || Error::conflict(Reason::UnknownRecord);
        own.map(Self::Own).ok_or_else(missing)
    }

    fn table(&self) -> &'static crm_schemas::Table {
        match self {
            Self::Own(own) => &own.table,
            Self::Base(base) => base.table(),
        }
    }

    /// As the record has them once they are saved, by the name of each field in a rule.
    fn kept(
        &self,
        definition: Option<&Definition>,
        values: &Map<String, Value>,
    ) -> Result<Map<String, Value>> {
        let mut kept = match self {
            Self::Base(base) => base.kept(values)?,
            Self::Own(_) => {
                let name = values.get(NAME).and_then(Value::as_str).map(str::trim);
                let name = name.filter(|name| !name.is_empty());
                let name = name.map(|name| (NAME.to_owned(), name.into()));
                name.into_iter().collect()
            }
        };
        if let Some(definition) = definition {
            let mut own = values.clone();
            own.retain(|key, _| definition.active_fields().any(|field| field.key == *key));
            for (key, value) in definition.validate_some(&own, &Map::new())? {
                kept.insert(format!("{EXTENDED}.{key}"), value);
            }
        }
        Ok(kept)
    }

    /// All that a record has, without its empty fields.
    async fn current(
        &self,
        tx: &mut TenantTx,
        definition: Option<&Definition>,
        id: Uuid,
    ) -> Result<Map<String, Value>> {
        match self {
            Self::Base(base) => {
                let mut there = base.read(tx, definition, &[id]).await?;
                Ok(there.remove(&id).ok_or(Error::NotFound)?.values)
            }
            Self::Own(own) => {
                let mut values = own.table.read(tx, id, definition).await?;
                let record = crm_records::get(tx, own, id).await?;
                values.insert(NAME.to_owned(), record.name.into());
                if let Some(someone) = record.assigned_user_id {
                    values.insert(IN_CHARGE.to_owned(), someone.to_string().into());
                }
                Ok(values)
            }
        }
    }

    async fn put(
        &self,
        tx: &mut TenantTx,
        id: Option<Uuid>,
        values: Map<String, Value>,
    ) -> std::result::Result<Uuid, Unwritten> {
        match self {
            Self::Own(own) => put(tx, own, id, values).await,
            Self::Base(base) => put_base(tx, *base, id, &values, Vec::new()).await,
        }
    }
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.trim().is_empty(),
        Value::Array(all) => all.is_empty(),
        _ => false,
    }
}

/// What a record does not have yet, among what is given.
fn missing_in(current: &Map<String, Value>, given: &Map<String, Value>) -> Map<String, Value> {
    let lacks = |key: &str| current.get(key).is_none_or(is_empty);
    let given = given.iter();
    let given = given.filter(|(key, value)| !is_empty(value) && lacks(key));
    given
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// Finds the record and fills in its empty fields, or makes it. The same checks, the same
/// events and the same history as for any other record: see [`put`]. When it is not done,
/// the transaction is to be let go.
pub async fn complete(
    tx: &mut TenantTx,
    wanted: Wanted<'_>,
) -> std::result::Result<Completed, Unwritten> {
    let target = Target::find(tx, wanted.object).await?;
    let table = target.table();
    // Two of them never make the same record.
    take_turn(tx, table.name).await?;
    let mut given = wanted.values.clone();
    given.retain(|_, value| !is_empty(value));
    let definition = table.definition(tx).await?;
    let rules = crm_schemas::duplicate_rules_of(tx, table.target).await?;
    let rule = rules
        .into_iter()
        .find(|rule| Some(rule.key.as_str()) == wanted.rule);
    let (found, archived) = match rule {
        None => (Vec::new(), Vec::new()),
        Some(rule) => same(tx, &target, definition.as_ref(), &rule, &given).await?,
    };
    match found[..] {
        [] => Ok(Completed {
            id: target.put(tx, None, given).await?,
            created: true,
            filled: Vec::new(),
            archived,
        }),
        [id] => {
            let current = target.current(tx, definition.as_ref(), id).await?;
            let missing = missing_in(&current, &given);
            let filled = missing.keys().cloned().collect();
            if !missing.is_empty() {
                target.put(tx, Some(id), missing).await?;
            }
            Ok(Completed {
                id,
                created: false,
                filled,
                archived,
            })
        }
        _ => Err(Unwritten::Failed(StepFailure::Several)),
    }
}

/// The records that the rule finds, then the archived ones.
async fn same(
    tx: &mut TenantTx,
    target: &Target,
    definition: Option<&Definition>,
    rule: &DuplicateRule,
    given: &Map<String, Value>,
) -> Result<(Vec<Uuid>, Vec<Uuid>)> {
    let kept = target.kept(definition, given)?;
    let found = crm_schemas::same_as(tx, rule, &kept).await?;
    let records = found.map(|found| found.records).unwrap_or_default();
    let of = |wanted: bool| {
        let records = records.iter().filter(move |(_, active)| *active == wanted);
        records.map(|(id, _)| *id).collect()
    };
    Ok((of(true), of(false)))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn object(value: Value) -> Map<String, Value> {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn only_what_is_missing_is_given() {
        let current = object(json!({
            "name": "Ada", "city": " ", "tags": [], "called": false, "size": 0,
        }));
        let given = object(json!({
            "name": "Other", "city": "Lyon", "tags": ["new"], "called": true, "size": 3,
            "phone": "0601020304", "note": "", "job": null,
        }));
        assert_eq!(
            Value::Object(missing_in(&current, &given)),
            json!({ "city": "Lyon", "tags": ["new"], "phone": "0601020304" })
        );
    }
}

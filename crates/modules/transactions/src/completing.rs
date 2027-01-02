//! Finds a record or makes it, and only fills in what it does not have yet: whatever comes
//! from outside never replaces what someone knows already. Written once, for the public
//! forms and for whatever else brings people or companies in.

use crm_kernel::events::StepFailure;
use crm_kernel::records::RecordType;
use crm_kernel::{Error, Result, TenantTx};
use crm_schemas::{Definition, Own, Reason, Table, is_empty};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::base::{Along, Base};
use crate::playing::{IN_CHARGE, Unwritten, check_now, put, put_base, take_turn};
use crate::rows::{self, Rows, complete_rows};
use crate::same::{ByRule, same_as};
use crate::store::NAME;

/// What is looked for, or else made.
pub struct Wanted<'a> {
    /// Type of the record: `account`, `m_sales:lead`.
    pub object: &'a str,
    /// Key of the exact duplicate rule that finds it, after that of its table for one of a
    /// linked table: `emails.email`. Without one, a record is always made.
    pub rule: Option<&'a str>,
    /// Side by side: the name, the person in charge and the properties.
    pub values: &'a Map<String, Value>,
    /// A row at most for each of its linked tables.
    pub rows: &'a Rows,
}

/// What became of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completed {
    pub id: Uuid,
    pub created: bool,
    /// The fields of a record that was there, that were empty. With those of its new rows.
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
        own.map(Self::Own).ok_or_else(missing)
    }

    fn table(&self) -> &'static Table {
        match self {
            Self::Own(own) => &own.table,
            Self::Base(base) => base.table(),
        }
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
        along: Vec<Along>,
    ) -> std::result::Result<Uuid, Unwritten> {
        match self {
            Self::Own(own) => put(tx, own, id, values).await,
            Self::Base(base) => put_base(tx, *base, id, &values, along).await,
        }
    }
}

fn missing() -> Error {
    Error::conflict(Reason::UnknownRecord)
}

async fn type_of(tx: &mut TenantTx, object: &str) -> Result<RecordType> {
    let records = tx.records().await?;
    let mut all = records.iter();
    let record = all.find(|record| record.object.name == object);
    record.cloned().ok_or_else(missing)
}

/// What a record does not have yet, among what is given.
pub(crate) fn missing_in(
    current: &Map<String, Value>,
    given: &Map<String, Value>,
) -> Map<String, Value> {
    let lacks = |key: &str| current.get(key).is_none_or(is_empty);
    let given = given.iter();
    let given = given.filter(|(key, value)| !is_empty(value) && lacks(key));
    given
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// Finds the record and fills in its empty fields, or makes it, with the rows that go with it.
/// The same checks, the same events and the same history as for any other record: see [`put`].
/// When it is not done, the transaction is to be let go: a record is never left without its
/// rows.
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
    let record = type_of(tx, wanted.object).await?;
    let rows = rows::given(tx, &record, wanted.rows).await?;
    let (found, archived) = match wanted.rule {
        None => (None, Vec::new()),
        Some(rule) => {
            let theirs = rows.iter().map(|row| (row.linked.table, &row.values));
            let looked: Vec<_> = std::iter::once((table, &given)).chain(theirs).collect();
            let all = same_as(tx, &looked).await?;
            let (linked, key) = match rule.split_once('.') {
                Some((linked, key)) => {
                    let mut rows = rows.iter().map(|row| row.linked);
                    (
                        rows.find(|one| one.key == linked)
                            .map(|one| one.table.target),
                        key,
                    )
                }
                None => (Some(table.target), rule),
            };
            let is_it = |one: &ByRule| Some(one.target) == linked && one.key == key;
            chosen(&all, is_it).map_err(Unwritten::Failed)?
        }
    };
    let Some(id) = found else {
        let (along, after) = rows::split(rows);
        let id = target.put(tx, None, given, along).await?;
        complete_rows(tx, table.name, id, after).await?;
        check_now(tx).await.map_err(Error::from)?;
        return Ok(Completed {
            id,
            created: true,
            filled: Vec::new(),
            archived,
        });
    };
    let definition = table.definition(tx).await?;
    let current = target.current(tx, definition.as_ref(), id).await?;
    let missing = missing_in(&current, &given);
    let mut filled: Vec<_> = missing.keys().cloned().collect();
    if !missing.is_empty() {
        target.put(tx, Some(id), missing, Vec::new()).await?;
    }
    filled.extend(complete_rows(tx, table.name, id, rows).await?);
    check_now(tx).await.map_err(Error::from)?;
    Ok(Completed {
        id,
        created: false,
        filled,
        archived,
    })
}

/// The record that the chosen rule finds, then the archived ones. The other rules never find
/// one by themselves, but what two of them say cannot be about two people: then nobody knows
/// which one it is.
fn chosen(
    all: &[ByRule],
    is_it: impl Fn(&ByRule) -> bool,
) -> std::result::Result<(Option<Uuid>, Vec<Uuid>), StepFailure> {
    let Some(rule) = all.iter().find(|one| is_it(one)) else {
        return Ok((None, Vec::new()));
    };
    let found = match rule.records(true)[..] {
        [] => None,
        [id] => Some(id),
        _ => return Err(StepFailure::Several),
    };
    if let Some(id) = found {
        let mut others = all.iter().flat_map(|one| one.records(true));
        if others.any(|other| other != id) {
            return Err(StepFailure::Several);
        }
    }
    Ok((found, rule.records(false)))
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
    #[test]
    fn two_rules_that_find_two_records_find_none() {
        let id = Uuid::from_u128;
        let rule = |key: &str, records: &[(u128, bool)]| ByRule {
            target: "contacts",
            key: key.to_owned(),
            same: (Uuid::nil(), Vec::new()),
            records: (records.iter())
                .map(|(one, active)| (id(*one), *active))
                .collect(),
            rows: Vec::new(),
            merged: None,
        };
        let of = |all: &[ByRule]| chosen(all, |one| one.key == "a");
        let both = [rule("a", &[(1, true)]), rule("b", &[(2, true)])];
        assert_eq!(of(&both), Err(StepFailure::Several));
        // What is archived, or what only the other rule finds, is another matter.
        let old = [
            rule("a", &[(1, true), (3, false)]),
            rule("b", &[(2, false)]),
        ];
        assert_eq!(of(&old), Ok((Some(id(1)), vec![id(3)])));
        let other = [rule("a", &[]), rule("b", &[(2, true)])];
        assert_eq!(of(&other), Ok((None, Vec::new())));
        assert_eq!(of(&[rule("b", &[(2, true)])]), Ok((None, Vec::new())));
    }
}

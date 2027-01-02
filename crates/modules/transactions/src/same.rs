//! Which record is the same one as what is about to be written, by the duplicate rules of the
//! company: those of its own table, and those of the tables linked to it. A contact is so
//! found by one of its e-mails.
//!
//! Written once, for all that brings records in: the steps of a message, the public forms and
//! the workflows. Only the exact rules say something here.

use crm_kernel::records::EXTENDED;
use crm_kernel::{Result, TenantTx};
use crm_schemas::{Definition, Table, property_key};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::base::Base;
use crate::store::NAME;

/// What makes a record the same one as another: a rule, and what it compares.
pub(crate) type Same = (Uuid, Vec<u8>);

/// What a duplicate rule finds.
pub(crate) struct ByRule {
    /// Name in the schemas of the table that it compares, and its key there.
    pub target: &'static str,
    pub key: String,
    pub same: Same,
    /// With whether each one is active.
    pub records: Vec<(Uuid, bool)>,
    /// See [`crm_schemas::Same::rows`].
    pub rows: Vec<Uuid>,
    /// The fields of the rule, when they are those of records that were merged into these.
    /// None of them is a field of the record for a rule of a linked table.
    pub merged: Option<Vec<String>>,
}

impl ByRule {
    /// It finds a record by what it has itself.
    pub fn is_direct(&self) -> bool {
        self.merged.is_none() && !self.records.is_empty()
    }

    /// The records that it finds, active or archived. Each one once.
    pub fn records(&self, active: bool) -> Vec<Uuid> {
        let found = self.records.iter().filter(|(_, is)| *is == active);
        let mut found: Vec<_> = found.map(|(id, _)| *id).collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    /// The row of this record that has the same values, for a rule of a linked table.
    pub fn row_of(&self, record: Uuid) -> Option<Uuid> {
        let mut all = self.records.iter().zip(&self.rows);
        all.find(|((id, _), _)| *id == record).map(|(_, row)| *row)
    }
}

/// What each exact rule of these tables finds for the values of a record, then for those of the
/// rows that go with it. Only the rules whose fields are all filled in say something: an empty
/// e-mail is nobody's. The values are side by side, as what was typed.
pub(crate) async fn same_as(
    tx: &mut TenantTx,
    looked: &[(&'static Table, &Map<String, Value>)],
) -> Result<Vec<ByRule>> {
    let mut all = Vec::new();
    for (table, values) in looked {
        let rules = crm_schemas::duplicate_rules_of(tx, table.target).await?;
        if rules.is_empty() {
            continue;
        }
        let definition = table.definition(tx).await?;
        let kept = kept(table, definition.as_ref(), values)?;
        for rule in rules {
            let Some(found) = crm_schemas::same_as(tx, &rule, &kept).await? else {
                continue;
            };
            let fields = rule.fields.into_iter().filter(|_| table.owner.is_none());
            let fields = fields.map(|field| match property_key(&field) {
                Some(key) => key.to_owned(),
                None => field,
            });
            all.push(ByRule {
                target: table.target,
                key: rule.key,
                same: (rule.id, found.hash),
                records: found.records,
                rows: found.rows,
                merged: found.merged.then(|| fields.collect()),
            });
        }
    }
    Ok(all)
}

/// Whether these values can be those of a row. What is wrong is told when it is written: nobody
/// is found by it.
pub(crate) async fn is_comparable(
    tx: &mut TenantTx,
    table: &Table,
    values: &Map<String, Value>,
) -> Result<bool> {
    let definition = table.definition(tx).await?;
    match kept(table, definition.as_ref(), values) {
        Ok(_) => Ok(true),
        Err(error) if error.reason().is_some() => Ok(false),
        Err(error) => Err(error),
    }
}

/// Values as the records have them once they are saved, by the name of each field in a rule.
pub(crate) fn kept(
    table: &Table,
    definition: Option<&Definition>,
    values: &Map<String, Value>,
) -> Result<Map<String, Value>> {
    let mut kept = match Base::of(table.target) {
        Some(base) => base.kept(values)?,
        // A row only has what the company added to it.
        None if table.owner.is_some() => Map::new(),
        None => {
            let name = values.get(NAME).and_then(Value::as_str).map(str::trim);
            let name = name.filter(|name| !name.is_empty());
            let name = name.map(|name| (NAME.to_owned(), name.into()));
            name.into_iter().collect()
        }
    };
    if let Some(definition) = definition {
        let mut own = values.clone();
        // A wrong field is told when the record is written.
        let can_have = |key: &str| {
            let mut fields = definition.active_fields();
            fields.any(|field| field.key == key && !field.is_calculated())
        };
        own.retain(|key, _| can_have(key));
        for (key, value) in definition.validate_some(&own, &Map::new())? {
            kept.insert(format!("{EXTENDED}.{key}"), value);
        }
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(records: &[(u128, bool)], merged: bool) -> ByRule {
        let ids = records.iter().enumerate();
        ByRule {
            target: "contacts.emails",
            key: "email".to_owned(),
            same: (Uuid::nil(), Vec::new()),
            records: (records.iter())
                .map(|(id, active)| (Uuid::from_u128(*id), *active))
                .collect(),
            rows: ids
                .map(|(rank, _)| Uuid::from_u128(100 + rank as u128))
                .collect(),
            merged: merged.then(Vec::new),
        }
    }

    #[test]
    fn a_record_whose_rows_are_the_same_is_found_once() {
        let one = found(&[(2, true), (1, false), (1, false)], false);
        assert_eq!(one.records(true), [Uuid::from_u128(2)]);
        assert_eq!(one.records(false), [Uuid::from_u128(1)]);
        assert_eq!(one.row_of(Uuid::from_u128(1)), Some(Uuid::from_u128(101)));
        assert_eq!(one.row_of(Uuid::from_u128(3)), None);
        assert!(one.is_direct());
        assert!(!found(&[], false).is_direct());
        assert!(!found(&[(1, true)], true).is_direct());
    }
}

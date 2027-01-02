//! What is done to records, told to the modules just before, for them to refuse it: « not as
//! long as the customer is blocked ». Whoever writes a record calls [`check`], whatever asks
//! for it: a screen, a program, a message or a workflow.
//!
//! What the company does because it has to goes through without it: making someone anonymous,
//! and giving the records of a member who leaves to others.

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::culture::Labels;
use crate::records::{EXTENDED, SPECIALIZATIONS};
use crate::{Error, Reason, Result, TenantTx, merging};

pub const CREATE: &str = "create";
/// Its fields, and the rows linked to it.
pub const EDIT: &str = "edit";
pub const ARCHIVE: &str = "archive";
pub const RESTORE: &str = "restore";
/// With [`Act::other`], that joins the record.
pub const MERGE: &str = "merge";

/// Before the key of a table linked to a type of record, among [`Act::fields`].
const PART: &str = "parts.";

/// Something about to be done to a record.
#[derive(Clone, Copy, Debug)]
pub struct Act<'a> {
    /// Its type.
    pub object: &'a str,
    /// As it is before. A new one is there already, with all that it is given.
    pub record: Uuid,
    /// One of those above, or one that [`crate::Module::acts`] tells.
    pub key: &'a str,
    /// What changes, for [`EDIT`]: « status », « extended.size » for a property, and
    /// « parts.addresses » for the rows of a linked table.
    pub fields: &'a [String],
    /// The record that joins this one, for [`MERGE`].
    pub other: Option<Uuid>,
}

/// What one transaction did so far. An operation often writes a record in several times: all
/// of it is judged on what the record was before.
#[derive(Debug, Default)]
pub(crate) struct Acts {
    created: HashSet<Uuid>,
    judged: HashMap<Uuid, Vec<(Uuid, bool)>>,
}

/// How [`Act::fields`] names the rows of a linked table.
pub fn part(field: &str) -> String {
    format!("{PART}{field}")
}

/// Refuses it if a module does, and whatever is done to a record that was merged into another.
pub async fn check(tx: &mut TenantTx, act: Act<'_>) -> Result<()> {
    match act.key {
        CREATE => drop(tx.acts.created.insert(act.record)),
        // Its rows are a part of what makes it.
        EDIT if tx.acts.created.contains(&act.record) => return Ok(()),
        _ if merging::merged(tx, act.record).await?.is_some() => {
            return Err(Error::conflict(Reason::RecordMerged));
        }
        _ => {}
    }
    let settings = tx.settings();
    for module in settings.modules() {
        module.check_act(tx, &act).await?;
    }
    Ok(())
}

/// The same for some rows of a linked table.
pub async fn check_rows(tx: &mut TenantTx, object: &str, record: Uuid, field: &str) -> Result<()> {
    let act = Act {
        object,
        record,
        key: EDIT,
        fields: &[part(field)],
        other: None,
    };
    check(tx, act).await
}

/// What a record has, for [`check_fields`]: itself as its module saves it, and its properties.
pub type State<'a, T> = (&'a T, &'a Map<String, Value>);

/// The same for the fields of a record: what it has now, and what it is to have. `parts`:
/// its linked tables that change with it.
pub async fn check_fields<B: Serialize, A: Serialize>(
    tx: &mut TenantTx,
    object: &str,
    record: Uuid,
    before: State<'_, B>,
    after: State<'_, A>,
    parts: &[String],
) -> Result<()> {
    let own = (
        serde_json::to_value(before.0)?,
        serde_json::to_value(after.0)?,
    );
    let mut fields = changed((&own.0, before.1), (&own.1, after.1));
    fields.extend(parts.iter().map(|one| part(one)));
    let act = Act {
        object,
        record,
        key: EDIT,
        fields: &fields,
        other: None,
    };
    check(tx, act).await
}

/// The same when it is archived or restored.
pub async fn check_archiving(
    tx: &mut TenantTx,
    object: &str,
    record: Uuid,
    archived: bool,
) -> Result<()> {
    let act = Act {
        object,
        record,
        key: if archived { ARCHIVE } else { RESTORE },
        fields: &[],
        other: None,
    };
    check(tx, act).await
}

/// The same for a new record, once it is written with all that it is given.
pub async fn check_new(tx: &mut TenantTx, object: &str, record: Uuid) -> Result<()> {
    let act = Act {
        object,
        record,
        key: CREATE,
        fields: &[],
        other: None,
    };
    check(tx, act).await
}

/// The same when `other` is about to join it.
pub async fn check_merging(
    tx: &mut TenantTx,
    object: &str,
    record: Uuid,
    other: Uuid,
) -> Result<()> {
    let act = Act {
        object,
        record,
        key: MERGE,
        fields: &[],
        other: Some(other),
    };
    check(tx, act).await
}

/// What starts now is another operation: it is judged on what the records are by now.
pub fn next(tx: &mut TenantTx) {
    tx.acts = Acts::default();
}

/// What was found about the record before this operation changed it: the rules that refuse to
/// edit it, each with whether it is broken.
pub fn judged(tx: &TenantTx, record: Uuid) -> Option<Vec<(Uuid, bool)>> {
    tx.acts.judged.get(&record).cloned()
}

pub fn note_judged(tx: &mut TenantTx, record: Uuid, found: Vec<(Uuid, bool)>) {
    tx.acts.judged.insert(record, found);
}

/// What a module adds to what can be done to any record of this type.
pub async fn of_modules(tx: &mut TenantTx, object: &str) -> Result<Vec<(String, Labels)>> {
    let settings = tx.settings();
    let mut all = Vec::new();
    for module in settings.modules() {
        all.extend(module.acts(tx, object).await?);
    }
    Ok(all)
}

/// The fields that are not the same. What is not to be saved does not change.
fn changed(
    (before, had): (&Value, &Map<String, Value>),
    (after, has): (&Value, &Map<String, Value>),
) -> Vec<String> {
    let after = after.as_object().into_iter().flatten();
    let own = after.filter(|(key, value)| {
        let apart = [EXTENDED, SPECIALIZATIONS].contains(&key.as_str());
        !apart && before.get(key).unwrap_or(&Value::Null) != *value
    });
    let given = has
        .iter()
        .filter(|(key, value)| had.get(*key) != Some(value));
    let emptied = had.iter().filter(|(key, _)| !has.contains_key(*key));
    let properties = given.chain(emptied);
    own.map(|(key, _)| key.clone())
        .chain(properties.map(|(key, _)| format!("{EXTENDED}.{key}")))
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn properties(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn only_what_changes_is_told() {
        let before = json!({ "id": 1, "version": 4, "name": "Norelia", "status": "customer" });
        let after = json!({ "name": "Norelia", "status": "former", "parent_id": null,
                            "extended": { "ignored": 1 }, "specializations": { "a": {} } });
        let had = properties(json!({ "size": 3, "tags": ["a"] }));
        let has = properties(json!({ "tags": ["a"], "rating": 2 }));
        assert_eq!(
            changed((&before, &had), (&after, &has)),
            ["status", "extended.rating", "extended.size"]
        );
        let same = json!({ "name": "Norelia" });
        assert!(changed((&before, &had), (&same, &had)).is_empty());
    }
}

//! What goes with a record and is on its row of the file: the address of an account, the
//! e-mails, the phones and the account of a contact.
//!
//! Nothing that a record already has is taken away: a new e-mail goes beside the others.
//! Undoing the import takes back what it added, and gives back what it changed.

use std::collections::HashMap;

use crm_kernel::{Result, TenantTx};
use crm_transactions::{Along, Base};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::model::Settings;
use crate::plan::Values;
use crate::slots::Slot;

/// A row that goes with a record, as it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub of: Base,
    pub id: Uuid,
    pub values: Values,
}

/// What an import did to such a row, as it is kept to be undone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    /// Name of its table in the schemas.
    of: String,
    id: Uuid,
    /// What the fields that changed had. Nothing for a row that was added.
    before: Option<Values>,
}

/// Those of the record that a row of the file is about: the others stay as they are.
#[derive(Clone, Copy, Debug, Default)]
pub struct Chosen {
    pub address: Option<Uuid>,
    pub link: Option<Uuid>,
}

/// All those of a record, the oldest first for each table.
pub async fn read(tx: &mut TenantTx, base: Base, id: Uuid) -> Result<Vec<Row>> {
    let mut all = Vec::new();
    for of in Base::ALL {
        if of.parent() != Some(base) {
            continue;
        }
        let ids = of.rows(tx, id).await?;
        if ids.is_empty() {
            continue;
        }
        let mut states = of.read(tx, None, &ids).await?;
        all.extend(ids.into_iter().filter_map(|id| {
            let values = states.remove(&id)?.values;
            Some(Row { of, id, values })
        }));
    }
    Ok(all)
}

/// What was added and what changed between these two.
pub fn changes(before: &[Row], after: &[Row]) -> Vec<Change> {
    let before: HashMap<Uuid, &Row> = before.iter().map(|row| (row.id, row)).collect();
    let changes = after.iter().filter_map(|row| {
        let was = before.get(&row.id).map(|row| &row.values);
        let was = was.map(|was| crate::work::changed(was, &row.values));
        let same = was.as_ref().is_some_and(Values::is_empty);
        (!same).then(|| Change {
            of: row.of.table().target.to_owned(),
            id: row.id,
            before: was,
        })
    });
    changes.collect()
}

/// The ones that a row of the file wrote: those that it found, or those that it added.
pub fn chosen(along: &Chosen, before: &[Row], after: &[Row]) -> Chosen {
    let added = |of: Base| {
        let mut added = after
            .iter()
            .filter(|row| row.of == of && !before.iter().any(|one| one.id == row.id));
        added.next().map(|row| row.id)
    };
    Chosen {
        address: along.address.or_else(|| added(Base::Address)),
        link: along.link.or_else(|| added(Base::Link)),
    }
}

/// Takes back what was added, and gives what is to be written again.
pub async fn undo(tx: &mut TenantTx, record: Uuid, changes: Vec<Change>) -> Result<Vec<Along>> {
    let mut along = Vec::new();
    for change in changes {
        let Some(of) = Base::of(&change.of) else {
            continue;
        };
        match change.before {
            None => of.remove(tx, (record, change.id)).await?,
            Some(values) => along.push(Along {
                of,
                id: Some(change.id),
                values,
            }),
        }
    }
    Ok(along)
}

/// Whether what the import fills is told with the record: each type of e-mail on its own, and
/// an address or an account as a whole.
pub fn is_filled(slot: &Slot, settings: &Settings) -> bool {
    let Some((of, _)) = &slot.part else {
        return true;
    };
    let mut columns = settings.columns.iter();
    columns.any(|column| {
        let field = column.field.as_deref().unwrap_or_default();
        match (of, slot.name.split_once('.')) {
            (Base::Address | Base::Link, Some((group, _))) => {
                field.split_once('.').is_some_and(|(one, _)| one == group)
            }
            _ => field == slot.name,
        }
    })
}

/// These rows, as fields of their record. `chosen`: the address and the account that are
/// told. Without them, they are the main one and the oldest.
pub fn flat<'a>(
    slots: impl Iterator<Item = &'a Slot>,
    rows: &[Row],
    chosen: Option<Chosen>,
) -> Values {
    let find = |of: Base, id: Option<Uuid>, usual: &dyn Fn(&Row) -> bool| {
        let mut all = rows.iter().filter(|row| row.of == of);
        match id {
            Some(id) => all.find(|row| row.id == id),
            None => {
                let all: Vec<_> = all.collect();
                let found = all.iter().find(|row| usual(row));
                found.or(all.first()).copied()
            }
        }
    };
    let chosen = chosen.unwrap_or_default();
    let is_main = |row: &Row| row.values.get("is_primary") == Some(&Value::Bool(true));
    let address = find(Base::Address, chosen.address, &is_main);
    let link = find(Base::Link, chosen.link, &|_| true);
    let mut values = Values::new();
    for slot in slots {
        let Some((of, field)) = &slot.part else {
            continue;
        };
        let value = match of {
            Base::Address => address.and_then(|row| row.values.get(field)).cloned(),
            Base::Link => link.and_then(|row| row.values.get(field)).cloned(),
            _ => {
                let rows = rows.iter().filter(|row| row.of == *of);
                let rows = rows
                    .filter(|row| row.values.get("kind").and_then(Value::as_str) == Some(field));
                let all: Vec<&str> = rows
                    .filter_map(|row| row.values.get("value")?.as_str())
                    .collect();
                (!all.is_empty()).then(|| all.join(", ").into())
            }
        };
        if let Some(value) = value {
            values.insert(slot.key.clone(), value);
        }
    }
    values
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn row(of: Base, id: u128, values: Value) -> Row {
        Row {
            of,
            id: Uuid::from_u128(id),
            values: serde_json::from_value(values).unwrap(),
        }
    }

    #[test]
    fn only_what_the_import_did_is_kept_to_be_undone() {
        let email = row(Base::Email, 1, json!({ "kind": "work", "value": "a@b.fr" }));
        let main = row(
            Base::Address,
            2,
            json!({ "city": "Lyon", "is_primary": true }),
        );
        let other = row(
            Base::Address,
            2,
            json!({ "city": "Lyon", "is_primary": false }),
        );
        let added = row(
            Base::Address,
            3,
            json!({ "city": "Paris", "is_primary": true }),
        );
        let before = [email.clone(), main];
        let after = [email, other, added];
        assert!(changes(&before, &before).is_empty());
        let told = serde_json::to_value(changes(&before, &after)).unwrap();
        let (two, three) = (Uuid::from_u128(2), Uuid::from_u128(3));
        assert_eq!(
            told,
            json!([
                { "of": "accounts.addresses", "id": two, "before": { "is_primary": true } },
                { "of": "accounts.addresses", "id": three, "before": null },
            ])
        );
        let written = chosen(&Chosen::default(), &before, &after);
        assert_eq!(written.address, Some(three));
        assert_eq!(written.link, None);
    }
}

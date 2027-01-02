//! The values that are only told in part, such as the last characters of an IBAN. Whoever
//! reads one gets the mask in its place, as any other text: only what asks for the whole
//! value, and notes it, has it.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value};

use crate::{Result, TenantTx};

/// What stands for the characters that are not told, however many there are.
pub const HIDDEN: &str = "••••";

/// The end of a value, if that is not all of it.
pub fn mask(value: &str, shown: usize) -> String {
    let count = value.chars().count();
    if shown == 0 || count <= shown {
        return HIDDEN.to_owned();
    }
    let end: String = value.chars().skip(count - shown).collect();
    format!("{HIDDEN} {end}")
}

/// The same as [`mask`] in SQL, for what reads whole tables. `value` is the SQL of a text.
pub fn mask_sql(value: &str, shown: usize) -> String {
    let told = match shown {
        0 => format!("'{HIDDEN}'"),
        _ => format!(
            "CASE WHEN length({value}) <= {shown} THEN '{HIDDEN}'
                  ELSE '{HIDDEN} ' || right({value}, {shown}) END"
        ),
    };
    format!("(CASE WHEN {value} IS NOT NULL THEN {told} END)")
}

/// Whether this is a mask, and not a value.
pub fn is_mask(value: &Value) -> bool {
    value.as_str().is_some_and(|text| text.contains(HIDDEN))
}

/// The same for the value of a field. What is not a text is not told at all.
pub fn masked(value: &Value, shown: usize) -> Value {
    match value {
        Value::Null => Value::Null,
        Value::String(text) => mask(text, shown).into(),
        _ => HIDDEN.into(),
    }
}

/// What is told of a masked value that changed. Two values that end the same way would look
/// like one that did not change: only the last one tells its end then.
pub fn change(before: &Value, after: &Value, shown: usize) -> (Value, Value) {
    let (was, now) = (masked(before, shown), masked(after, shown));
    match was == now && before != after {
        true => (HIDDEN.into(), now),
        false => (was, now),
    }
}

/// A column whose values are masked, past ones included. Its name is that of no other.
#[derive(Clone, Debug)]
pub struct MaskedColumn {
    pub column: String,
    /// How many characters are told, the last ones.
    pub shown: usize,
}

/// All those of a tenant, and the tables that whoever asks may know nothing of.
#[derive(Debug, Default)]
pub struct Masks {
    columns: HashMap<String, usize>,
    unseen: HashSet<String>,
}

impl Masks {
    pub async fn of(tx: &mut TenantTx) -> Result<Self> {
        let settings = tx.settings();
        let mut all = HashMap::new();
        let mut unseen = HashSet::new();
        for module in settings.modules() {
            let masked = module.masked(tx).await?.into_iter();
            all.extend(masked.map(|one| (one.column, one.shown)));
            unseen.extend(module.unseen(tx).await?);
        }
        Ok(Self {
            columns: all,
            unseen,
        })
    }

    /// The tables that whoever asks may know nothing of.
    pub fn unseen(&self) -> &HashSet<String> {
        &self.unseen
    }

    pub(crate) fn is_masked(&self, column: &str) -> bool {
        self.columns.contains_key(column)
    }

    /// How much is told of this column of a table, if it is masked.
    fn shown(&self, table: &str, column: &str) -> Option<usize> {
        // A table that has the values of a field that had several has its name.
        let name = match column {
            "value" => table.rsplit_once('.')?.1.trim_matches('"'),
            _ => column,
        };
        self.columns.get(name).copied()
    }

    /// Masks the values of a row of this table, by column.
    pub fn hide(&self, table: &str, row: &mut Map<String, Value>) {
        if self.columns.is_empty() {
            return;
        }
        for (column, value) in row.iter_mut() {
            if let Some(shown) = self.shown(table, column) {
                *value = masked(value, shown);
            }
        }
    }

    /// The same for a row before and after a change.
    pub fn hide_change(&self, table: &str, before: &mut Option<Value>, after: &mut Option<Value>) {
        if self.columns.is_empty() {
            return;
        }
        let rows = [&*before, &*after].into_iter().flatten();
        let columns = rows.filter_map(Value::as_object).flat_map(Map::keys);
        let mut columns: Vec<_> = columns.cloned().collect();
        columns.sort_unstable();
        columns.dedup();
        for column in columns {
            let value = |row: &Option<Value>| {
                let value = row.as_ref().and_then(|row| row.get(&column));
                value.cloned().unwrap_or(Value::Null)
            };
            let (old, new) = (value(before), value(after));
            let Some((old, new)) = self.change(table, &column, &old, &new) else {
                continue;
            };
            for (row, value) in [(&mut *before, old), (&mut *after, new)] {
                if let Some(there) = row.as_mut().and_then(|row| row.get_mut(&column)) {
                    *there = value;
                }
            }
        }
    }

    /// The same as [`change`], or `None` if the column is not masked.
    pub fn change(
        &self,
        table: &str,
        column: &str,
        before: &Value,
        after: &Value,
    ) -> Option<(Value, Value)> {
        Some(change(before, after, self.shown(table, column)?))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn only_the_end_of_a_long_value_is_told() {
        for (value, shown, expected) in [
            ("FR7630006000011234567890189", 4, "•••• 0189"),
            ("12345", 4, "•••• 2345"),
            ("1234", 4, "••••"),
            ("12", 4, "••••"),
            ("éàü€x", 2, "•••• €x"),
            ("12345", 0, "••••"),
        ] {
            assert_eq!(mask(value, shown), expected, "{value}");
        }
        assert!(is_mask(&json!("•••• 0189")));
        assert!(!is_mask(&json!("0189")));
    }

    #[test]
    fn a_change_is_told_without_the_values() {
        let masks = Masks {
            columns: HashMap::from([("x_iban".to_owned(), 4)]),
            unseen: HashSet::new(),
        };
        let change = |before: Value, after: Value| {
            let row = |value: Value| Some(json!({ "id": 1, "x_iban": value }));
            let (mut before, mut after) = (row(before), row(after));
            masks.hide_change("accounts.accounts", &mut before, &mut after);
            [before, after].map(|row| row.unwrap()["x_iban"].clone())
        };
        let told = change(json!("FR760001"), json!("FR760002"));
        assert_eq!(told, ["•••• 0001", "•••• 0002"]);
        // They would look the same.
        let told = change(json!("FR760001"), json!("DE760001"));
        assert_eq!(told, ["••••", "•••• 0001"]);
        let told = change(json!("FR760001"), json!("FR760001"));
        assert_eq!(told, ["•••• 0001", "•••• 0001"]);
        let told = change(Value::Null, json!("FR760001"));
        assert_eq!(told, [Value::Null, json!("•••• 0001")]);
        let (mut none, mut row) = (None, Some(json!({ "id": 1 })));
        masks.hide_change("accounts.accounts", &mut none, &mut row);
        assert_eq!((none, row), (None, Some(json!({ "id": 1 }))));
        // It had several values once: they were in a table of their own.
        let mut row = json!({ "id": 1, "value": "FR760001" });
        let row = row.as_object_mut().unwrap();
        masks.hide("accounts.x_other", row);
        assert_eq!(row["value"], "FR760001");
        masks.hide("accounts.x_iban", row);
        assert_eq!(row["value"], "•••• 0001");
    }
}

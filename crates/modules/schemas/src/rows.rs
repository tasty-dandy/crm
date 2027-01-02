//! What can be done with the rows that belong to a record, all of them the same way: to add
//! one, to change it and to remove it. See [`crm_kernel::deeds`].

use crm_kernel::culture::{Labels, Names};
use crm_kernel::deeds::{Asks, Deed, Place};
use crm_kernel::fields::{Choice, Field, Kind};
use crm_kernel::records::{EXTENDED, SPECIALIZATIONS, Values};
use crm_kernel::{Error, Permission, Result, TenantTx};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::{Table, forms, one};

/// Which row, among the values of a deed.
pub const LINE: &str = "line";

/// The rows of a kind: `address` has `add_address`, `edit_address` and `remove_address`.
#[derive(Clone, Debug)]
pub struct Rows {
    pub name: String,
    pub adds: Labels,
    pub edits: Labels,
    pub removes: Labels,
    /// To do any of it.
    pub needs: Permission,
    /// To change something of a row: see [`edit_needs`](crate::edit_needs).
    pub edit: Permission,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    Add,
    Edit,
    Remove,
}

/// A row as it is now.
#[derive(Debug)]
pub struct Line {
    pub id: Uuid,
    /// What tells it from the others.
    pub name: String,
    /// What it has, by field.
    pub values: Values,
}

impl Doing {
    /// What the deed with this key does to the rows with this name.
    pub fn of(key: &str, name: &str) -> Option<Self> {
        let all = [
            ("add_", Self::Add),
            ("edit_", Self::Edit),
            ("remove_", Self::Remove),
        ];
        let mut all = all.into_iter();
        let (_, doing) = all.find(|(start, _)| key.strip_prefix(start) == Some(name))?;
        Some(doing)
    }
}

impl Rows {
    /// Only an open record has them. `any`: there is a row to change already.
    pub fn deeds(self, tx: &TenantTx, place: &Place, any: bool) -> Vec<Deed> {
        let Self {
            name, needs, edit, ..
        } = self;
        let mut all = vec![place.deed(tx, format!("add_{name}"), self.adds, needs)];
        if any {
            all.push(place.deed(tx, format!("edit_{name}"), self.edits, edit));
            all.push(place.deed(tx, format!("remove_{name}"), self.removes, needs));
        }
        all
    }
}

impl Line {
    /// `row` holds its fields, with those of the company under `extended`, and what only some
    /// rows have under `specializations`.
    pub fn new(id: Uuid, name: String, row: &impl Serialize) -> Result<Self> {
        let Value::Object(mut row) = serde_json::to_value(row)? else {
            return Err(Error::Internal("a row without fields".to_owned()));
        };
        let extended = row.remove(EXTENDED);
        let extended = extended.and_then(|all| all.as_object().cloned());
        let extended = extended.unwrap_or_default().into_iter();
        row.extend(extended.map(|(key, value)| (format!("{EXTENDED}.{key}"), value)));
        let theirs = row.remove(SPECIALIZATIONS).unwrap_or_default();
        let theirs = theirs.as_array().cloned().unwrap_or_default();
        for one in theirs {
            let (Some(key), Some(values)) = (one["key"].as_str(), one[EXTENDED].as_object()) else {
                continue;
            };
            row.extend(values.iter().map(|(field, value)| {
                let key = format!("{SPECIALIZATIONS}.{key}.{field}");
                (key, value.clone())
            }));
        }
        Ok(Self {
            id,
            name,
            values: row,
        })
    }
}

impl Doing {
    /// What it needs from someone who chose it. `name`: one of the rows. `start`: what a new
    /// one has until they say something else. `given`: what they said so far, which tells
    /// the row.
    pub async fn asks(
        self,
        tx: &mut TenantTx,
        table: &'static Table,
        name: Names,
        lines: Vec<Line>,
        start: Values,
        given: &Values,
    ) -> Result<Asks> {
        let chosen = given.get(LINE).and_then(Value::as_str);
        let chosen = lines
            .iter()
            .position(|line| Some(&*line.id.to_string()) == chosen);
        let fields = match (self, chosen) {
            (Self::Remove, Some(chosen)) => one::asks(tx, table, &lines[chosen], &lines).await?,
            (Self::Remove, None) => Vec::new(),
            (Self::Add | Self::Edit, _) => forms::row_fields(tx, table).await?,
        };
        if self == Self::Add {
            let fields = writable(tx, table, fields).await?;
            return Ok(Asks {
                fields,
                start,
                target: Some(table.target),
                ..Asks::default()
            });
        }
        let choices = lines.iter().map(|line| Choice {
            key: line.id.to_string(),
            labels: Labels::in_every_language(&line.name),
        });
        let which = Field {
            choices: choices.collect(),
            ..Field::new(LINE, name, Kind::Choice).required()
        };
        let chosen = chosen.and_then(|rank| lines.into_iter().nth(rank));
        let mut asks = edited(which, fields, chosen.map(|line| line.values));
        if self == Self::Edit {
            // The others keep what they start with.
            let fields = asks.fields.split_off(1);
            asks.fields.extend(writable(tx, table, fields).await?);
        }
        Ok(asks)
    }
}

/// Those of a row of this table that whoever asks may change.
pub async fn writable(
    tx: &mut TenantTx,
    table: &Table,
    mut fields: Vec<Field>,
) -> Result<Vec<Field>> {
    let records = tx.records().await?;
    let mut all = records.iter();
    if let Some(record) = all.find(|one| one.object.table == table.object) {
        forms::keep_writable(tx, record, &mut fields).await?;
    }
    Ok(fields)
}

/// To change a row that `which` tells, and that has these values once it is known.
pub fn edited(which: Field, mut fields: Vec<Field>, now: Option<Values>) -> Asks {
    if now.is_none() {
        // It keeps what it has.
        fields.iter_mut().for_each(|field| field.required = false);
    }
    let mut start = now.unwrap_or_default();
    start.retain(|key, value| !value.is_null() && fields.iter().any(|field| field.key == *key));
    fields.insert(0, which);
    Asks {
        fields,
        start,
        ..Asks::default()
    }
}

/// The row that the values tell.
pub fn line_of(values: &Values) -> Result<Uuid> {
    let id = values.get(LINE).and_then(Value::as_str);
    let id = id.and_then(|id| id.parse().ok());
    id.ok_or_else(|| Error::Internal("a row that nothing tells".to_owned()))
}

/// What a row takes, from the values of its fields: the empty ones are not there, but for
/// those of a specialization, which would stay as it is.
pub fn row_input<T: DeserializeOwned>(values: &Values) -> Result<T> {
    let given = values.iter();
    let given = given.filter(|(key, value)| {
        *key != LINE && (!value.is_null() || forms::specialization_key(key).is_some())
    });
    let given: Map<_, _> = given.map(|(k, v)| (k.clone(), v.clone())).collect();
    Ok(serde_json::from_value(Value::Object(
        forms::record_values(&given),
    ))?)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_deed_is_about_the_rows_that_its_key_names() {
        assert_eq!(Doing::of("add_address", "address"), Some(Doing::Add));
        assert_eq!(Doing::of("edit_address", "address"), Some(Doing::Edit));
        assert_eq!(Doing::of("remove_phone", "address"), None);
        assert_eq!(Doing::of("edit", "address"), None);
    }

    #[test]
    fn a_row_that_is_not_chosen_yet_requires_nothing_else() {
        let names = Names::new("X", "X", "X", "X", "X");
        let field = |key| Field::new(key, names, Kind::Text).required();
        let asks = edited(field(LINE), vec![field("city")], None);
        let required: Vec<_> = asks.fields.iter().map(|one| one.required).collect();
        assert_eq!(required, [true, false]);
        let row = json!({ "id": 1, "city": "Lyon", "line2": null });
        let asks = edited(field(LINE), vec![field("city")], row.as_object().cloned());
        assert!(asks.fields.iter().all(|one| one.required));
        assert_eq!(Value::Object(asks.start), json!({ "city": "Lyon" }));
    }

    #[test]
    fn the_empty_fields_of_a_row_are_left_out() {
        let values = json!({ "line": "x", "city": "Lyon", "line2": null, "extended.floor": 2 });
        let input: Value = row_input(values.as_object().unwrap()).unwrap();
        assert_eq!(input, json!({ "city": "Lyon", "extended": { "floor": 2 } }));
    }

    #[test]
    fn what_only_some_rows_have_is_told_then_taken_back() {
        let row = json!({
            "city": "Lyon", "extended": {},
            "specializations": [{ "key": "site", "extended": { "siret": "1" } }],
        });
        let line = Line::new(Uuid::nil(), "Lyon".to_owned(), &row).unwrap();
        let told = json!({ "city": "Lyon", "specializations.site.siret": "1" });
        assert_eq!(Value::Object(line.values), told);
        let emptied = json!({ "specializations.site.siret": null });
        let input: Value = row_input(emptied.as_object().unwrap()).unwrap();
        assert_eq!(
            input["specializations"],
            json!({ "site": { "siret": null } })
        );
    }
}

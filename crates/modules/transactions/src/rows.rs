//! The rows that come with a record: the e-mail of a contact, the address of an account, a row
//! of a table that the company linked to one of its objects. A form or a workflow gives one row
//! at most in each of these tables, by fields that start with the key of the table:
//! `emails.value`, `visits.extended.city`.
//!
//! Nothing that a record has is ever replaced: a row that is not there yet is added, and one
//! that is there already only gets what it lacks.

use std::collections::{BTreeMap, BTreeSet};

use crm_kernel::culture::{Labels, Names};
use crm_kernel::fields::Field;
use crm_kernel::records::{EXTENDED, RecordType, SPECIALIZATIONS};
use crm_kernel::structure::PartLook;
use crm_kernel::{Error, Result, TenantTx};
use crm_schemas::{Definition, LinkedKind, Table, is_empty, property_key, specialization_key};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::base::{Along, Base};
use crate::completing::missing_in;
use crate::same::{ByRule, is_comparable, same_as};

/// Those of the program that the company can add fields to.
pub const TABLES: &[Table] = &[
    crm_accounts::TABLE,
    crm_accounts::ADDRESSES,
    crm_contacts::TABLE,
    crm_contacts::EMAIL_TABLE,
    crm_contacts::PHONE_TABLE,
    crm_contacts::LINKS,
];

/// The type of an e-mail, of a phone or of an address.
const KIND: &str = "kind";
/// What an e-mail or a phone is.
const VALUE: &str = "value";
/// One row says yes for all those of its record: whoever adds one never takes it from another.
const PRIMARY: &str = "is_primary";

/// What is given for a row of each table, by the key of the table then by field. The values are
/// side by side.
pub type Rows = BTreeMap<String, Map<String, Value>>;

/// `emails.value` is the field `value` of the table `emails`. `None` for a field of the record
/// itself.
pub fn row_field(key: &str) -> Option<(&str, &str)> {
    let (table, field) = key.split_once('.')?;
    (table != EXTENDED && table != SPECIALIZATIONS).then_some((table, field))
}

/// What is given for a record, and for the rows that go with it, by the name of each field.
pub fn apart(values: &Map<String, Value>) -> (Map<String, Value>, Rows) {
    let (mut own, mut rows) = (Map::new(), Rows::new());
    for (key, value) in values {
        match row_field(key) {
            None => drop(own.insert(key.clone(), value.clone())),
            Some((table, field)) => {
                let row = rows.entry(table.to_owned()).or_default();
                let field = property_key(field).unwrap_or(field);
                row.insert(field.to_owned(), value.clone());
            }
        }
    }
    (own, rows)
}

/// A table whose rows can come with a record: several rows for each, and no link to others.
#[derive(Clone, Copy)]
pub struct LinkedTable {
    /// Among those of its object: `emails`.
    pub key: &'static str,
    pub table: &'static Table,
    /// `None` for a table of the company.
    base: Option<Base>,
}

impl LinkedTable {
    /// Those of a type of record, in the order of the screens.
    pub async fn of(tx: &mut TenantTx, record: &RecordType) -> Result<Vec<Self>> {
        let linked = crm_schemas::linked_tables(tx, TABLES).await?;
        let mut all = Vec::new();
        for shown in record.table.parts {
            let mut parts = record.object.parts.iter();
            let part = parts.find(|part| part.field == shown.field);
            let Some(part) = part.filter(|_| matches!(shown.look, PartLook::Table(_))) else {
                continue;
            };
            let base = Base::ALL.into_iter();
            let base = base
                .filter(|one| one.parent().is_some() && *one != Base::Link)
                .find(|one| one.table().name == part.table);
            let own = || {
                let mut linked = linked.iter();
                let own = linked
                    .find(|own| own.table.name == part.table && own.kind == LinkedKind::Lines)?;
                Some(&own.table)
            };
            if let Some(table) = base.map(Base::table).or_else(own) {
                all.push(Self {
                    key: shown.field,
                    table,
                    base,
                });
            }
        }
        Ok(all)
    }

    /// What can be given for one of its rows, each with the name that it has among the fields
    /// of its record: `emails.value`.
    pub async fn fields(&self, tx: &mut TenantTx) -> Result<Vec<Field>> {
        let definition = self.table.definition(tx).await?;
        // What one row at most can have, and what the CRM fills in, are nobody's to give.
        let is_kept = |key: &str| {
            let mut fields = definition.iter().flat_map(Definition::active_fields);
            fields.any(|field| field.key == key && (field.only_one || field.is_given()))
        };
        let mut fields = crm_schemas::row_fields(tx, self.table).await?;
        fields.retain(|field| {
            specialization_key(&field.key).is_none()
                && field.key != PRIMARY
                && !property_key(&field.key).is_some_and(is_kept)
        });
        for field in &mut fields {
            // Without one, it is the first of the list, as on the screens.
            field.required &= field.key != KIND;
            // An e-mail or a phone is its value: nobody has to read more.
            field.labels = match self.is_people() && field.key == VALUE {
                true => self.table.one.into(),
                false => named(self.table.one, &field.labels),
            };
            field.key = format!("{}.{}", self.key, field.key);
        }
        Ok(fields)
    }

    /// The type that a row has when nobody tells it, as on the screens.
    async fn usual_kind(&self, tx: &mut TenantTx) -> Result<Option<Value>> {
        let Some(base) = self.base.filter(|base| base.requires(KIND)) else {
            return Ok(None);
        };
        let fields = crm_schemas::row_fields(tx, base.table()).await?;
        let list = fields.into_iter().find(|field| field.key == KIND);
        let Some(list) = list.and_then(|field| field.list) else {
            return Ok(None);
        };
        let values = crm_schemas::listed(tx, &list).await?;
        let first = values.into_iter().find(|value| !value.archived);
        Ok(first.map(|value| value.key.into()))
    }

    /// The rows that a record has, the oldest first, without their empty fields.
    async fn there(
        &self,
        tx: &mut TenantTx,
        record: Uuid,
    ) -> Result<Vec<(Uuid, Map<String, Value>)>> {
        let definition = self.table.definition(tx).await?;
        if let Some(base) = self.base {
            let ids = base.rows(tx, record).await?;
            let mut there = base.read(tx, definition.as_ref(), &ids).await?;
            let rows = ids.into_iter();
            return Ok(rows
                .filter_map(|id| Some((id, there.remove(&id)?.values)))
                .collect());
        }
        let place = crm_linked::find(tx, TABLES, self.table.target).await?;
        let ids = crm_linked::ids(tx, &place, record).await?;
        let mut there = (self.table).read_all(tx, &ids, definition.as_ref()).await?;
        let rows = ids.into_iter();
        Ok(rows
            .map(|id| (id, there.remove(&id).unwrap_or_default()))
            .collect())
    }

    fn is_people(&self) -> bool {
        matches!(self.base, Some(Base::Email | Base::Phone))
    }

    /// An error about a field of a row, told with the name that it has here.
    fn told(&self, error: Error) -> Error {
        let Some(field) = error.field().map(str::to_owned) else {
            return error;
        };
        match field.split_once('.') {
            // By its type: see [`Along`]. Its value is what can be wrong.
            Some((table, _)) if table == self.key && self.is_people() => {
                error.on(format!("{table}.{VALUE}"))
            }
            // Its table is already told.
            Some((table, _)) if table == self.key => error,
            _ => error.on(format!("{}.{field}", self.key)),
        }
    }
}

/// « E-mail – Type »: the name of a field of a linked table among those of its record, in the
/// languages that it has a name in.
fn named(table: Names, field: &Labels) -> Labels {
    let names = field.iter();
    names
        .map(|(language, field)| (language, format!("{} – {field}", table.get(language))))
        .collect()
}

/// A row that comes with a record, as it is to be written.
pub(crate) struct Row {
    pub linked: LinkedTable,
    /// Without its empty fields.
    pub values: Map<String, Value>,
    /// Nobody told its type: it says nothing of the row.
    kind_is_usual: bool,
}

impl Row {
    /// Whether a row that is there says all that this one does.
    fn is_in(&self, there: &Map<String, Value>) -> bool {
        let mut given = self.values.iter();
        given.all(|(key, value)| {
            let is_usual = self.kind_is_usual && key == KIND;
            is_usual || there.get(key).is_some_and(|there| is_same(there, value))
        })
    }

    /// An e-mail and a phone are the same one whatever their type is.
    fn is_reached(&self, there: &Map<String, Value>) -> bool {
        let of = |values: &Map<String, Value>| {
            let value = values.get(VALUE)?.as_str()?.trim();
            Some(match self.linked.base {
                Some(Base::Email) => value.to_lowercase(),
                _ => value.chars().filter(|one| !is_between(*one)).collect(),
            })
        };
        self.linked.is_people() && of(&self.values).is_some_and(|value| of(there) == Some(value))
    }
}

/// What is put between the digits of a phone.
fn is_between(one: char) -> bool {
    one.is_whitespace() || matches!(one, '.' | '-' | '/' | '(' | ')')
}

/// The same text with other capitals or other spaces is the same.
fn is_same(one: &Value, other: &Value) -> bool {
    match (one, other) {
        (Value::String(one), Value::String(other)) => {
            let words = |text: &str| text.to_lowercase().split_whitespace().collect::<String>();
            words(one) == words(other)
        }
        (Value::Number(one), Value::Number(other)) => one.as_f64() == other.as_f64(),
        _ => one == other,
    }
}

/// The rows that are really given: one whose fields are all empty is none, and so is a type
/// alone. Refused if a table is not there any more.
pub(crate) async fn given(tx: &mut TenantTx, record: &RecordType, rows: &Rows) -> Result<Vec<Row>> {
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let linked = LinkedTable::of(tx, record).await?;
    let mut all = Vec::new();
    for (key, values) in rows {
        let mut values = values.clone();
        values.retain(|_, value| !is_empty(value));
        let linked = linked.iter().find(|one| one.key == key).copied();
        let has_kind = linked.is_some_and(|one| one.base.is_some()) && values.contains_key(KIND);
        if values.len() <= usize::from(has_kind) {
            continue;
        }
        let linked =
            linked.ok_or_else(|| Error::conflict(crm_schemas::Reason::UnknownProperty).on(key))?;
        let mut kind_is_usual = false;
        if !has_kind && let Some(kind) = linked.usual_kind(tx).await? {
            values.insert(KIND.to_owned(), kind);
            kind_is_usual = true;
        }
        all.push(Row {
            linked,
            values,
            kind_is_usual,
        });
    }
    Ok(all)
}

/// What a new record is made with: the rows that go with it at once, then those that are only
/// added to it once it is there.
pub(crate) fn split(rows: Vec<Row>) -> (Vec<Along>, Vec<Row>) {
    let (mut along, mut after) = (Vec::new(), Vec::new());
    for row in rows {
        match row.linked.base {
            Some(of) => along.push(Along {
                of,
                id: None,
                values: row.values,
            }),
            None => after.push(row),
        }
    }
    (along, after)
}

/// Gives these rows to a record: each one is added, unless it is there already. Returns the
/// names of the fields that were empty.
pub(crate) async fn complete_rows(
    tx: &mut TenantTx,
    object: &str,
    record: Uuid,
    rows: Vec<Row>,
) -> Result<Vec<String>> {
    let mut filled = Vec::new();
    for row in rows {
        let linked = row.linked;
        let done = complete_row(tx, record, row).await;
        filled.extend(done.map_err(|error| linked.told(error))?);
    }
    if !filled.is_empty() {
        crm_schemas::refuse_duplicates(tx, object, None, record).await?;
    }
    Ok(filled)
}

/// Gives a record that is there the rows that go with it, as [`complete`](crate::complete)
/// does. Each refusal is told with the name of its field: `emails.value`.
pub async fn add_rows(
    tx: &mut TenantTx,
    record: &RecordType,
    id: Uuid,
    rows: &Rows,
) -> Result<Vec<String>> {
    let rows = given(tx, record, rows).await?;
    complete_rows(tx, record.object.table, id, rows).await
}

/// The active records that the exact duplicate rules find for a record that is about to be
/// made with these rows. Several when two rules are not about the same one. Nothing is said
/// of values that are wrong: they are refused when they are written.
pub async fn known(
    tx: &mut TenantTx,
    record: &RecordType,
    values: &Map<String, Value>,
    rows: &Rows,
) -> Result<BTreeSet<Uuid>> {
    let table = TABLES.iter().find(|one| one.name == record.object.table);
    let table = match table {
        Some(table) => Some(table),
        None => {
            let own = crm_schemas::own_objects(tx).await?;
            let mut own = own.into_iter().map(|own| &own.table);
            own.find(|table| table.name == record.object.table)
        }
    };
    let Some(table) = table else {
        return Ok(BTreeSet::new());
    };
    let values = values.iter();
    let values: Map<String, Value> = values
        .map(|(key, value)| (property_key(key).unwrap_or(key).to_owned(), value.clone()))
        .collect();
    let rows = match given(tx, record, rows).await {
        Err(error) if error.reason().is_some() => return Ok(BTreeSet::new()),
        rows => rows?,
    };
    let theirs = rows.iter().map(|row| (row.linked.table, &row.values));
    let mut looked = Vec::new();
    for (table, values) in std::iter::once((table, &values)).chain(theirs) {
        if is_comparable(tx, table, values).await? {
            looked.push((table, values));
        }
    }
    let found = same_as(tx, &looked).await?;
    let has = found.iter().any(ByRule::is_direct);
    let found = found.iter().filter(|one| !has || one.is_direct());
    Ok(found.flat_map(|one| one.records(true)).collect())
}

async fn complete_row(tx: &mut TenantTx, record: Uuid, row: Row) -> Result<Vec<String>> {
    // Nobody adds the same one meanwhile.
    crm_schemas::hold_rows(tx, record).await?;
    let (linked, kind_is_usual) = (row.linked, row.kind_is_usual);
    let there = linked.there(tx, record).await?;
    let same = match there.is_empty() {
        true => None,
        false => {
            let rules = same_as(tx, &[(linked.table, &row.values)]).await?;
            let by_rule = rules.iter().find_map(|one| one.row_of(record));
            let of_rule = there.iter().find(|(id, _)| Some(*id) == by_rule);
            let reached = || there.iter().find(|(_, values)| row.is_reached(values));
            let whole = || there.iter().find(|(_, values)| row.is_in(values));
            of_rule.or_else(reached).or_else(whole)
        }
    };
    let (id, values) = match same {
        Some((id, values)) => (Some(*id), missing_in(values, &row.values)),
        None => (None, row.values),
    };
    if values.is_empty() {
        return Ok(Vec::new());
    }
    // A type that nobody gave is not told.
    let filled = values.keys().filter(|key| !kind_is_usual || *key != KIND);
    let filled = filled.map(|key| format!("{}.{key}", linked.key)).collect();
    match linked.base {
        Some(of) => Along { of, id, values }.write(tx, record).await?,
        None => {
            let place = crm_linked::find(tx, TABLES, linked.table.target).await?;
            match id {
                Some(id) => drop(crm_linked::change(tx, &place, (record, id), &values).await?),
                None => crm_linked::put(tx, &place, (record, Uuid::now_v7()), &values).await?,
            }
            crm_linked::tell(tx, &place, record).await?;
        }
    }
    Ok(filled)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn object(value: Value) -> Map<String, Value> {
        serde_json::from_value(value).unwrap()
    }

    fn row(base: Base, kind_is_usual: bool, values: Value) -> Row {
        Row {
            linked: LinkedTable {
                key: "rows",
                table: base.table(),
                base: Some(base),
            },
            values: object(values),
            kind_is_usual,
        }
    }

    #[test]
    fn a_field_says_which_table_it_is_of() {
        assert_eq!(row_field("emails.value"), Some(("emails", "value")));
        assert_eq!(
            row_field("visits.extended.city"),
            Some(("visits", "extended.city"))
        );
        for own in ["name", "extended.city", "specializations.bill.city"] {
            assert_eq!(row_field(own), None);
        }
        let (own, rows) = apart(&object(json!({
            "last_name": "Byron", "extended.city": "Lyon",
            "emails.value": "ada@example.com", "emails.extended.note": "x",
        })));
        assert_eq!(
            Value::Object(own),
            json!({ "last_name": "Byron", "extended.city": "Lyon" })
        );
        assert_eq!(
            json!(rows),
            json!({ "emails": { "value": "ada@example.com", "note": "x" } })
        );
    }

    #[test]
    fn a_field_has_a_name_only_where_it_had_one() {
        let field: Labels = serde_json::from_value(json!({ "fr": "Lieu" })).unwrap();
        let table = Names::new("Carte", "Card", "Tarjeta", "Karte", "Carta");
        assert_eq!(json!(named(table, &field)), json!({ "fr": "Carte – Lieu" }));
    }

    #[test]
    fn an_e_mail_or_a_phone_is_the_same_whatever_its_type() {
        let email = row(
            Base::Email,
            false,
            json!({ "kind": "home", "value": "Ada@Example.com" }),
        );
        let there = object(json!({ "kind": "work", "value": "ada@example.com" }));
        assert!(email.is_reached(&there) && !email.is_in(&there));
        let phone = row(Base::Phone, true, json!({ "value": "06 01.02-03 04" }));
        assert!(phone.is_reached(&object(json!({ "kind": "work", "value": "0601020304" }))));
        assert!(!phone.is_reached(&object(json!({ "kind": "work", "value": "0601020305" }))));
        assert!(!phone.is_reached(&Map::new()));
        // Nothing but its whole says what an address is.
        let address = row(Base::Address, true, json!({ "value": "x" }));
        assert!(!address.is_reached(&object(json!({ "value": "x" }))));
    }

    #[test]
    fn an_address_that_says_something_else_is_another_one() {
        let given = json!({ "kind": "work", "line1": "1 rue  Haute", "city": "LYON" });
        let there = |kind: &str, city: &str| {
            object(json!({ "kind": kind, "line1": "1 Rue Haute", "city": city, "country": "FR" }))
        };
        let usual = row(Base::Address, true, given.clone());
        assert!(usual.is_in(&there("work", "Lyon")) && usual.is_in(&there("bill", "Lyon")));
        assert!(!usual.is_in(&there("work", "Paris")));
        // Someone told its type.
        let told = row(Base::Address, false, given);
        assert!(told.is_in(&there("work", "Lyon")) && !told.is_in(&there("bill", "Lyon")));
    }
}

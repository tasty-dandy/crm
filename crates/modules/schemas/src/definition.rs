use std::collections::{HashMap, HashSet};
use std::time::Duration;

use crm_kernel::culture::Labels;
use crm_kernel::{Error, Reason as Common, Result, masks};
use serde_json::{Map, Number, Value};
use uuid::Uuid;

use crate::rules::{self, Budget, Norm, Rule, When};
use crate::{Field, FieldType, Reason, Schema};

/// Of a text property.
pub const MAX_TEXT: usize = 10_000;
const MAX_ITEMS: usize = 1_000;
const MAX_FILES: usize = 50;
/// Given to the norms for a whole record: they usually take a thousand times less.
const MAX_TIME: Duration = Duration::from_millis(250);

/// A schema with its fields and those of every schema nested in it.
pub struct Definition {
    pub schema: Schema,
    /// Sorted for display, by schema.
    fields: HashMap<Uuid, Vec<Field>>,
    /// Those of the lists used, by list then by key: whether each one is
    /// archived.
    values: HashMap<String, HashMap<String, bool>>,
    /// Those that the fields respect, by key.
    norms: HashMap<String, Norm>,
}

/// What goes with the checks of the values of a record.
struct Checks<'a> {
    /// The values that it has already, by property. Nothing is asked of them:
    /// the value of a list may be archived since, and the norm may be new.
    held: HashSet<(Uuid, &'a Value)>,
    budget: Budget,
}

impl Definition {
    pub(crate) fn new(schema: Schema, all_fields: Vec<Field>) -> Self {
        let mut fields: HashMap<Uuid, Vec<Field>> = HashMap::new();
        for field in all_fields {
            fields.entry(field.schema_id).or_default().push(field);
        }
        Self {
            schema,
            fields,
            values: HashMap::new(),
            norms: HashMap::new(),
        }
    }

    /// Keys of the norms used, at any depth.
    pub(crate) fn norms(&self) -> Vec<String> {
        let fields = self.fields.values().flatten();
        let norms: HashSet<_> = fields.filter_map(|field| field.norm.clone()).collect();
        norms.into_iter().collect()
    }

    pub(crate) fn set_norms(&mut self, norms: Vec<Norm>) {
        let norms = norms.into_iter().map(|norm| (norm.key.clone(), norm));
        self.norms.extend(norms);
    }

    /// Keys of the lists used, at any depth.
    pub(crate) fn lists(&self) -> Vec<String> {
        let fields = self.fields.values().flatten();
        let lists: HashSet<_> = fields.filter_map(|field| field.list.clone()).collect();
        lists.into_iter().collect()
    }

    /// `values` are those of these lists: the list, the key, and whether it is
    /// archived.
    pub(crate) fn set_values(&mut self, values: Vec<(String, String, bool)>) {
        for (list, key, archived) in values {
            self.values.entry(list).or_default().insert(key, archived);
        }
    }

    /// What comes with a module can have links that lead nowhere yet: nothing of
    /// the program comes with one. Neither do the files that it had somewhere else.
    pub(crate) fn without_required_links(mut self) -> Self {
        for field in self.fields.values_mut().flatten() {
            field.required &= !matches!(field.field_type, FieldType::Link | FieldType::File);
        }
        self
    }

    /// What comes with a module never has a value for a masked field, nor for one that is
    /// worked out.
    pub(crate) fn without_masked(mut self) -> Self {
        for fields in self.fields.values_mut() {
            fields.retain(|field| !field.masked && !field.is_calculated());
        }
        self
    }

    /// Masks what is not to be told of these values, by property key.
    pub(crate) fn hide(&self, values: &mut Map<String, Value>) {
        for (key, shown) in self.masked() {
            if let Some(value) = values.get_mut(key) {
                *value = masks::masked(value, shown);
            }
        }
    }

    /// The masked fields, each with how many characters are told.
    fn masked(&self) -> impl Iterator<Item = (&String, usize)> {
        let fields = self.every_field();
        fields.filter_map(|field| Some((&field.key, field.shown()?)))
    }

    pub fn active_fields(&self) -> impl Iterator<Item = &Field> {
        self.fields_of(self.schema.id)
            .iter()
            .filter(|field| field.archived_at.is_none())
    }

    /// The archived ones too.
    pub(crate) fn every_field(&self) -> impl Iterator<Item = &Field> {
        self.fields_of(self.schema.id).iter()
    }

    /// Those of these values that a new record can have, and the names of the fields of the
    /// others.
    pub(crate) fn fitting(&self, values: &Map<String, Value>) -> (Map<String, Value>, Vec<Labels>) {
        let nothing = Map::new();
        let mut checks = self.checks(&nothing);
        let (mut kept, mut left) = (Map::new(), Vec::new());
        for field in self.active_fields().filter(|field| !field.is_calculated()) {
            let Some(value) = values.get(&field.key) else {
                continue;
            };
            match self.check(field, Some(value), &field.key, &mut checks) {
                Ok(Some(value)) => {
                    kept.insert(field.key.clone(), value);
                }
                Ok(None) => {}
                Err(_) => left.push(field.labels.clone()),
            }
        }
        (kept, left)
    }

    /// Whether another schema is nested in this one, at any depth.
    pub(crate) fn contains(&self, schema_id: Uuid) -> bool {
        self.fields
            .values()
            .flatten()
            .any(|field| field.nested_schema_id == Some(schema_id))
    }

    pub(crate) fn fields_of(&self, schema_id: Uuid) -> &[Field] {
        self.fields.get(&schema_id).map_or(&[], Vec::as_slice)
    }

    /// The fields of a group.
    pub fn nested(&self, field: &Field) -> &[Field] {
        field
            .nested_schema_id
            .map_or(&[], |schema| self.fields_of(schema))
    }

    /// Checks values against the schema and returns them cleaned up: absent
    /// and empty ones are left out.
    ///
    /// A value equal to its `current` one is accepted as is, so that changing
    /// a schema never prevents from editing the rest of an existing record. One that is worked
    /// out stays as it is, and can be left out.
    pub fn validate(
        &self,
        values: &Map<String, Value>,
        current: &Map<String, Value>,
    ) -> Result<Map<String, Value>> {
        self.validate_but(values, current, &[])
    }

    /// The same when these required fields can be empty: a value waits for them.
    pub(crate) fn validate_but(
        &self,
        values: &Map<String, Value>,
        current: &Map<String, Value>,
        coming: &[Uuid],
    ) -> Result<Map<String, Value>> {
        for key in values.keys() {
            if !self.active_fields().any(|field| field.key == *key) {
                return Err(unknown(&format!("extended.{key}")));
            }
        }
        let mut checks = self.checks(current);
        let mut result = Map::new();
        for field in self.active_fields() {
            let value = values.get(&field.key);
            let value = match value {
                Some(value) if current.get(&field.key) == Some(value) => Some(value.clone()),
                None | Some(Value::Null) if field.is_calculated() => {
                    current.get(&field.key).cloned()
                }
                // 20 and 20.0 are the same.
                Some(Value::Number(number))
                    if field.is_calculated()
                        && current.get(&field.key).and_then(Value::as_f64) == number.as_f64() =>
                {
                    current.get(&field.key).cloned()
                }
                None | Some(Value::Null) if coming.contains(&field.id) => None,
                _ => self.check(
                    field,
                    value,
                    &format!("extended.{}", field.key),
                    &mut checks,
                )?,
            };
            if let Some(value) = value {
                result.insert(field.key.clone(), value);
            }
        }
        Ok(result)
    }

    /// Checks only these values, as they would be now if they were typed. The empty ones
    /// stay null.
    pub(crate) fn validate_these(&self, values: &Map<String, Value>) -> Result<Map<String, Value>> {
        let nothing = Map::new();
        let mut checks = self.checks(&nothing);
        let mut result = Map::new();
        for field in self.active_fields() {
            if let Some(value) = values.get(&field.key) {
                let path = format!("extended.{}", field.key);
                let value = self.check(field, Some(value), &path, &mut checks)?;
                result.insert(field.key.clone(), value.unwrap_or_default());
            }
        }
        Ok(result)
    }

    /// Checks values that a record could have, as [`Definition::validate`] does,
    /// without asking for the others. Groups and links are not accepted.
    pub fn validate_some(
        &self,
        values: &Map<String, Value>,
        current: &Map<String, Value>,
    ) -> Result<Map<String, Value>> {
        let mut checks = self.checks(current);
        let mut result = Map::new();
        for (key, value) in values {
            let path = format!("extended.{key}");
            let mut fields = self.active_fields();
            let field = fields.find(|f| f.key == *key && !beyond(f));
            let field = field.ok_or_else(|| unknown(&path))?;
            let nothing = match value {
                Value::Null => true,
                Value::String(text) => text.trim().is_empty(),
                Value::Array(items) => items.is_empty(),
                _ => false,
            };
            if nothing {
                continue;
            }
            let value = match current.get(key) == Some(value) {
                true => Some(value.clone()),
                false => self.check(field, Some(value), &path, &mut checks)?,
            };
            result.extend(value.map(|value| (key.clone(), value)));
        }
        Ok(result)
    }

    /// Whether the values of a property can tell its record from the others.
    pub fn is_key(field: &Field) -> bool {
        // Whoever looks for a value would learn whether it is there.
        let kind = !matches!(field.field_type, FieldType::Object | FieldType::File);
        let told = !field.masked && !field.multiple && kind;
        told && field.archived_at.is_none()
    }

    /// A value of such a property as the records have it once it is saved, in text: the
    /// same one is always written the same way. `None` if it is empty.
    pub fn key_value(&self, key: &str, value: &Value) -> Result<Option<String>> {
        let path = format!("extended.{key}");
        let mut fields = self.active_fields();
        let field = fields.find(|field| field.key == key && Self::is_key(field));
        let field = field.ok_or_else(|| unknown(&path))?;
        let nothing = Map::new();
        let mut checks = self.checks(&nothing);
        let checked = match value {
            Value::Null => None,
            value => self.check_one(field, value, &path, &mut checks)?,
        };
        Ok(checked.map(|value| match value {
            Value::String(text) => text,
            Value::Number(number) => plain(&number),
            value => value.to_string(),
        }))
    }

    /// Nothing is asked of the `current` values.
    fn checks<'a>(&self, current: &'a Map<String, Value>) -> Checks<'a> {
        let mut checks = Checks {
            held: HashSet::new(),
            budget: Budget::new(MAX_TIME),
        };
        for field in self.active_fields() {
            if let Some(value) = current.get(&field.key) {
                self.hold(field, value, &mut checks);
            }
        }
        checks
    }

    fn hold<'a>(&self, field: &Field, value: &'a Value, checks: &mut Checks<'a>) {
        match value {
            Value::Array(items) => {
                for item in items {
                    self.hold(field, item, checks);
                }
            }
            Value::Object(object) => {
                for field in self.nested(field) {
                    if let Some(value) = object.get(&field.key) {
                        self.hold(field, value, checks);
                    }
                }
            }
            _ => {
                checks.held.insert((field.id, value));
            }
        }
    }

    /// `path` locates the value in error messages, e.g.
    /// `extended.sites[2].city`.
    fn check(
        &self,
        field: &Field,
        value: Option<&Value>,
        path: &str,
        checks: &mut Checks,
    ) -> Result<Option<Value>> {
        if field.is_calculated() && value.is_some() {
            return Err(Error::invalid(Reason::Calculated).on(path));
        }
        let checked = match value {
            None | Some(Value::Null) => None,
            Some(Value::Array(items)) if field.multiple => {
                let max = match field.field_type {
                    FieldType::File => MAX_FILES,
                    _ => MAX_ITEMS,
                };
                if items.len() > max {
                    return Err(Error::invalid(Reason::TooManyItems { max }).on(path));
                }
                let mut checked = Vec::with_capacity(items.len());
                for (i, item) in items.iter().enumerate() {
                    let path = format!("{path}[{i}]");
                    let item = self.check_one(field, item, &path, checks)?;
                    if matches!(
                        field.field_type,
                        FieldType::List | FieldType::Link | FieldType::File
                    ) && item.as_ref().is_some_and(|item| checked.contains(item))
                    {
                        return Err(Error::invalid(Reason::DuplicateValue).on(path));
                    }
                    checked.extend(item);
                }
                (!checked.is_empty()).then_some(Value::Array(checked))
            }
            Some(_) if field.multiple => {
                return Err(Error::invalid(Reason::ListExpected).on(path));
            }
            Some(value) => self.check_one(field, value, path, checks)?,
        };
        // Archived fields can still be found in nested structures.
        if checked.is_none() && field.required && field.archived_at.is_none() {
            return Err(Error::invalid(Common::Required).on(path));
        }
        Ok(checked)
    }

    fn check_one(
        &self,
        field: &Field,
        value: &Value,
        path: &str,
        checks: &mut Checks,
    ) -> Result<Option<Value>> {
        let checked = self.typed(field, value, path, checks)?;
        if field.masked && checked.as_ref().is_some_and(masks::is_mask) {
            return Err(Error::invalid(Reason::MaskTyped).on(path));
        }
        let norm = field.norm.as_ref().and_then(|key| self.norms.get(key));
        let Some((value, rule)) = checked.as_ref().zip(Rule::of(field, norm)) else {
            return Ok(checked);
        };
        if checks.held.contains(&(field.id, value)) {
            return Ok(checked);
        }
        let respected = rule.check(value, When::Typed, &mut checks.budget);
        let respected = respected.map_err(|reason| Error::invalid(reason).on(path))?;
        Ok(Some(respected))
    }

    /// Checks that a value is one of its type.
    fn typed(
        &self,
        field: &Field,
        value: &Value,
        path: &str,
        checks: &mut Checks,
    ) -> Result<Option<Value>> {
        let expected = |reason: Reason| Err(Error::invalid(reason).on(path));
        Ok(match (field.field_type, value) {
            (_, Value::Null) => None,
            (FieldType::Text, Value::String(text)) => {
                let text = text.trim();
                if text.chars().count() > MAX_TEXT {
                    return Err(Error::invalid(Common::TooLong { max: MAX_TEXT }).on(path));
                }
                if text
                    .chars()
                    .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
                {
                    return Err(Error::invalid(Common::ForbiddenCharacter).on(path));
                }
                (!text.is_empty()).then(|| text.into())
            }
            (FieldType::Text, _) => return expected(Reason::TextExpected),
            (FieldType::Number, Value::Number(_)) => Some(value.clone()),
            (FieldType::Number, _) => return expected(Reason::NumberExpected),
            (FieldType::Boolean, Value::Bool(_)) => Some(value.clone()),
            (FieldType::Boolean, _) => return expected(Reason::BooleanExpected),
            (FieldType::Date, _) => match rules::date(value) {
                Some(date) => Some(date.to_string().into()),
                None => return expected(Reason::DateExpected),
            },
            (FieldType::List, _) => {
                let key = value.as_str().unwrap_or_default();
                let values = field.list.as_ref().and_then(|list| self.values.get(list));
                match values.and_then(|values| values.get(key)) {
                    Some(false) => Some(value.clone()),
                    Some(true) if checks.held.contains(&(field.id, value)) => Some(value.clone()),
                    Some(true) => return expected(Reason::ValueArchived),
                    None => return expected(Reason::UnknownValue),
                }
            }
            // Where it leads is checked in the database: see `links`.
            (FieldType::Link, _) => match value.as_str().map(Uuid::parse_str) {
                Some(Ok(id)) => Some(id.to_string().into()),
                _ => return expected(Reason::UnknownRecord),
            },
            // The same for its file: see `held`.
            (FieldType::File, _) => match value.as_str().map(Uuid::parse_str) {
                Some(Ok(id)) => Some(id.to_string().into()),
                _ => return expected(Reason::FileExpected),
            },
            (FieldType::Object, Value::Object(object)) => {
                let nested = self.nested(field);
                if let Some(key) = object
                    .keys()
                    .find(|key| !nested.iter().any(|field| field.key == **key))
                {
                    return Err(unknown(&format!("{path}.{key}")));
                }
                let mut result = Map::new();
                for field in nested {
                    let path = format!("{path}.{}", field.key);
                    if let Some(value) = self.check(field, object.get(&field.key), &path, checks)? {
                        result.insert(field.key.clone(), value);
                    }
                }
                (!result.is_empty()).then_some(Value::Object(result))
            }
            (FieldType::Object, _) => return expected(Reason::GroupExpected),
        })
    }
}

/// `1.0` and `1` are the same number, as for the database.
fn plain(number: &Number) -> String {
    match number.as_f64() {
        Some(value) if !number.is_f64() || value.fract() != 0.0 => number.to_string(),
        Some(value) => format!("{value:.0}"),
        None => number.to_string(),
    }
}

/// Whether a value would not be enough by itself.
fn beyond(field: &Field) -> bool {
    matches!(
        field.field_type,
        FieldType::Object | FieldType::Link | FieldType::File
    )
}

fn unknown(path: &str) -> Error {
    Error::invalid(Reason::UnknownProperty).on(path)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_number_is_always_written_the_same_way() {
        for (number, expected) in [
            (json!(1), "1"),
            (json!(1.0), "1"),
            (json!(-2.50), "-2.5"),
            (json!(9_007_199_254_740_993_u64), "9007199254740993"),
        ] {
            assert_eq!(plain(number.as_number().unwrap()), expected);
        }
    }
}

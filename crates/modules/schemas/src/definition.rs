use std::collections::HashMap;

use chrono::{Datelike, NaiveDate};
use crm_kernel::{Error, Reason as Common, Result};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::{Field, FieldType, Reason, Schema};

const MAX_TEXT: usize = 10_000;
const MAX_ITEMS: usize = 1_000;

/// A schema with its fields and those of every schema nested in it.
pub struct Definition {
    pub schema: Schema,
    /// Sorted for display, by schema.
    fields: HashMap<Uuid, Vec<Field>>,
}

impl Definition {
    pub(crate) fn new(schema: Schema, all_fields: Vec<Field>) -> Self {
        let mut fields: HashMap<Uuid, Vec<Field>> = HashMap::new();
        for field in all_fields {
            fields.entry(field.schema_id).or_default().push(field);
        }
        Self { schema, fields }
    }

    pub fn active_fields(&self) -> impl Iterator<Item = &Field> {
        self.fields_of(self.schema.id)
            .iter()
            .filter(|field| field.archived_at.is_none())
    }

    /// Whether another schema is nested in this one, at any depth.
    pub(crate) fn contains(&self, schema_id: Uuid) -> bool {
        self.fields
            .values()
            .flatten()
            .any(|field| field.nested_schema_id == Some(schema_id))
    }

    fn fields_of(&self, schema_id: Uuid) -> &[Field] {
        self.fields.get(&schema_id).map_or(&[], Vec::as_slice)
    }

    /// The fields of a group.
    pub(crate) fn nested(&self, field: &Field) -> &[Field] {
        field
            .nested_schema_id
            .map_or(&[], |schema| self.fields_of(schema))
    }

    /// Checks values against the schema and returns them cleaned up: absent
    /// and empty ones are left out.
    ///
    /// A value equal to its `current` one is accepted as is, so that changing
    /// a schema never prevents from editing the rest of an existing record.
    pub fn validate(
        &self,
        values: &Map<String, Value>,
        current: &Map<String, Value>,
    ) -> Result<Map<String, Value>> {
        for key in values.keys() {
            if !self.active_fields().any(|field| field.key == *key) {
                return Err(unknown(&format!("extended.{key}")));
            }
        }
        let mut result = Map::new();
        for field in self.active_fields() {
            let value = values.get(&field.key);
            let value = match value {
                Some(value) if current.get(&field.key) == Some(value) => Some(value.clone()),
                _ => self.check(field, value, &format!("extended.{}", field.key))?,
            };
            if let Some(value) = value {
                result.insert(field.key.clone(), value);
            }
        }
        Ok(result)
    }

    /// `path` locates the value in error messages, e.g.
    /// `extended.sites[2].city`.
    fn check(&self, field: &Field, value: Option<&Value>, path: &str) -> Result<Option<Value>> {
        let checked = match value {
            None | Some(Value::Null) => None,
            Some(Value::Array(items)) if field.multiple => {
                if items.len() > MAX_ITEMS {
                    return Err(Error::invalid(Reason::TooManyItems { max: MAX_ITEMS }).on(path));
                }
                let mut checked = Vec::with_capacity(items.len());
                for (i, item) in items.iter().enumerate() {
                    checked.extend(self.check_one(field, item, &format!("{path}[{i}]"))?);
                }
                (!checked.is_empty()).then_some(Value::Array(checked))
            }
            Some(_) if field.multiple => {
                return Err(Error::invalid(Reason::ListExpected).on(path));
            }
            Some(value) => self.check_one(field, value, path)?,
        };
        // Archived fields can still be found in nested structures.
        if checked.is_none() && field.required && field.archived_at.is_none() {
            return Err(Error::invalid(Common::Required).on(path));
        }
        Ok(checked)
    }

    fn check_one(&self, field: &Field, value: &Value, path: &str) -> Result<Option<Value>> {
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
            (FieldType::Date, _) => match value.as_str().map(str::parse::<NaiveDate>) {
                Some(Ok(date)) if (1..=9999).contains(&date.year()) => {
                    Some(date.to_string().into())
                }
                _ => return expected(Reason::DateExpected),
            },
            (FieldType::Choice, _) => match value.as_str() {
                Some(choice) if field.options.iter().any(|option| option.value == choice) => {
                    Some(value.clone())
                }
                _ => return expected(Reason::ChoiceExpected),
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
                    if let Some(value) = self.check(field, object.get(&field.key), &path)? {
                        result.insert(field.key.clone(), value);
                    }
                }
                (!result.is_empty()).then_some(Value::Object(result))
            }
            (FieldType::Object, _) => return expected(Reason::GroupExpected),
        })
    }
}

fn unknown(path: &str) -> Error {
    Error::invalid(Reason::UnknownProperty).on(path)
}

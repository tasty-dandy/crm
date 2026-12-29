use chrono::{DateTime, Utc};
use crm_kernel::culture::{Labels, Language};
use crm_kernel::text::required;
use crm_kernel::{Error, Result};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Schema {
    pub id: Uuid,
    /// Type of record it extends; none for a structure nested in others.
    pub target: Option<String>,
    /// For whoever reads the data: people see the name of its properties.
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub archived_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SchemaInput {
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[ts(export)]
pub enum FieldType {
    Text,
    Number,
    Boolean,
    /// `YYYY-MM-DD`
    Date,
    /// One of `options`.
    Choice,
    /// A structure described by another schema.
    Object,
}

/// One value of a choice.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Choice {
    /// Stored in the records. Its names may change, not this.
    pub value: String,
    pub labels: Labels,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Field {
    pub id: Uuid,
    pub schema_id: Uuid,
    /// Name used in the data. Never changes.
    pub key: String,
    /// Column of the records that holds its value, or name of the table that
    /// holds its values: a change in the history bears this name. None inside a
    /// structure. Never changes.
    pub column_name: Option<String>,
    /// Name shown to people.
    #[sqlx(json)]
    pub labels: Labels,
    #[serde(rename = "type")]
    #[sqlx(rename = "type")]
    pub field_type: FieldType,
    /// The value is a list.
    pub multiple: bool,
    pub required: bool,
    #[sqlx(json)]
    pub options: Vec<Choice>,
    pub nested_schema_id: Option<Uuid>,
    pub position: i32,
    pub archived_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct FieldInput {
    pub key: String,
    pub labels: Labels,
    #[serde(rename = "type")]
    pub field_type: FieldType,
    #[serde(default)]
    pub multiple: bool,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub options: Vec<Choice>,
    /// For an object. A new empty structure by default.
    pub nested_schema_id: Option<Uuid>,
    /// Last by default.
    pub position: Option<i32>,
}

impl FieldInput {
    pub fn validated(mut self, reference: Language) -> Result<Self> {
        let well_formed = self.key.len() <= 63
            && self.key.starts_with(|c: char| c.is_ascii_lowercase())
            && self
                .key
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        if !well_formed {
            return Err(Error::invalid(Reason::KeyFormat).on("key"));
        }
        self.labels = self.labels.validated("labels", reference)?;
        self.options = validated_options(self.field_type, self.options, reference)?;
        if self.field_type != FieldType::Object && self.nested_schema_id.is_some() {
            return Err(Error::invalid(Reason::NestedOnlyInGroups).on("nested_schema_id"));
        }
        Ok(self)
    }
}

/// What may change once a field exists. Its key, type and structure may not:
/// the values already stored would lose their meaning.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct FieldUpdate {
    pub labels: Labels,
    /// Back to a single value only if no record has several.
    pub multiple: bool,
    pub required: bool,
    #[serde(default)]
    pub options: Vec<Choice>,
    pub position: i32,
}

pub fn validated_options(
    field_type: FieldType,
    options: Vec<Choice>,
    reference: Language,
) -> Result<Vec<Choice>> {
    if (field_type == FieldType::Choice) == options.is_empty() {
        return Err(Error::invalid(Reason::OptionsMismatch).on("options"));
    }
    let mut result: Vec<Choice> = Vec::with_capacity(options.len());
    for (i, option) in options.into_iter().enumerate() {
        let field = format!("options[{i}]");
        let option = Choice {
            value: required(&format!("{field}.value"), option.value)?,
            labels: option
                .labels
                .validated(&format!("{field}.labels"), reference)?,
        };
        let duplicate = |name: &str| {
            let name = name.to_owned();
            Err(Error::invalid(Reason::DuplicateOption { name }).on(&field))
        };
        for other in &result {
            if other.value == option.value {
                return duplicate(&option.value);
            }
            let mut names = option.labels.iter();
            if let Some((_, name)) = names.find(|(l, name)| other.labels.get(*l) == Some(name)) {
                return duplicate(name);
            }
        }
        result.push(option);
    }
    Ok(result)
}

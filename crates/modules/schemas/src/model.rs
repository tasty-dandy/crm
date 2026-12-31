use chrono::{DateTime, Utc};
use crm_kernel::culture::{Labels, Language};
use crm_kernel::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

use crate::{Reason, rules};

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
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
    /// The key of a value of its `list`.
    List,
    /// The id of a record of its `target`.
    Link,
    /// A structure described by another schema.
    Object,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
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
    /// Key of the list whose values can be chosen.
    pub list: Option<String>,
    /// Name of the object that a link leads to. Never changes.
    pub target: Option<String>,
    /// Key of the norm that a text respects.
    pub norm: Option<String>,
    /// For a number, a number. For a date, `YYYY-MM-DD`, or `today` for the day
    /// when it is typed.
    pub minimum: Option<Value>,
    pub maximum: Option<Value>,
    pub nested_schema_id: Option<Uuid>,
    pub position: i32,
    pub archived_at: Option<DateTime<Utc>>,
}

impl FieldType {
    /// As it is told to people's screens.
    pub fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::Boolean => "boolean",
            Self::Date => "date",
            Self::List => "list",
            Self::Link => "link",
            Self::Object => "object",
        }
    }
}

impl Field {
    /// Where the values of a property of the records of this table are when there
    /// can be several: one row for each, with its record in `parent_id` and the
    /// value in `value`. `None` for a single value, a column of the records.
    pub fn values_table(&self, records: &str) -> Option<String> {
        let (module, _) = records.split_once('.')?;
        let column = self.column_name.as_ref()?;
        (self.multiple && self.field_type != FieldType::Object)
            .then(|| format!("{module}.\"{column}\""))
    }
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
    /// Key of an existing list, for a list.
    #[ts(optional = nullable)]
    pub list: Option<String>,
    /// Or a new list, made with the field.
    #[ts(optional = nullable)]
    pub new_list: Option<ListInput>,
    /// Name of an object within reach, for a link.
    #[ts(optional = nullable)]
    pub target: Option<String>,
    /// Key of a norm, for a text.
    #[ts(optional = nullable)]
    pub norm: Option<String>,
    /// For a number or a date.
    #[ts(optional = nullable)]
    pub minimum: Option<Value>,
    #[ts(optional = nullable)]
    pub maximum: Option<Value>,
    /// For an object. A new empty structure by default.
    pub nested_schema_id: Option<Uuid>,
    /// Last by default.
    pub position: Option<i32>,
}

/// A list of values that the tenant makes. Empty at first.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ValueListInput")]
pub struct ListInput {
    /// Made from its name by default.
    #[ts(optional)]
    pub key: Option<String>,
    pub labels: Labels,
    /// Its values can be parts of others.
    #[serde(default)]
    pub tree: bool,
}

/// What may change once a list exists.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ValueListUpdate")]
pub struct ListUpdate {
    pub labels: Labels,
}

/// Lowercase letters, digits and underscores.
pub fn is_key(key: &str) -> bool {
    (1..=63).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

impl FieldInput {
    pub fn validated(mut self, reference: Language) -> Result<Self> {
        if !is_key(&self.key) || !self.key.starts_with(|c: char| c.is_ascii_lowercase()) {
            return Err(Error::invalid(Reason::KeyFormat).on("key"));
        }
        self.labels = self.labels.validated("labels", reference)?;
        let lists = usize::from(self.list.is_some()) + usize::from(self.new_list.is_some());
        if lists != usize::from(self.field_type == FieldType::List) {
            return Err(Error::invalid(Reason::ListMismatch).on("list"));
        }
        if self.target.is_some() != (self.field_type == FieldType::Link) {
            return Err(Error::invalid(Reason::LinkMismatch).on("target"));
        }
        check_multiple(self.field_type, self.multiple)?;
        if self.field_type != FieldType::Object && self.nested_schema_id.is_some() {
            return Err(Error::invalid(Reason::NestedOnlyInGroups).on("nested_schema_id"));
        }
        if self.field_type != FieldType::Text && self.norm.is_some() {
            return Err(Error::invalid(Reason::RuleMismatch).on("norm"));
        }
        rules::clean_limits(self.field_type, &mut self.minimum, &mut self.maximum)?;
        rules::check_order(&self.minimum, &self.maximum)?;
        Ok(self)
    }
}

/// A link only leads to one record.
pub fn check_multiple(field_type: FieldType, multiple: bool) -> Result<()> {
    if multiple && field_type == FieldType::Link {
        return Err(Error::invalid(Reason::SingleLink).on("multiple"));
    }
    Ok(())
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
    /// Key of a norm, for a text.
    #[ts(optional = nullable)]
    pub norm: Option<String>,
    /// For a number or a date.
    #[ts(optional = nullable)]
    pub minimum: Option<Value>,
    #[ts(optional = nullable)]
    pub maximum: Option<Value>,
    pub position: i32,
}

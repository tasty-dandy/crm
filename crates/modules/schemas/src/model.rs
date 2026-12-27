use chrono::{DateTime, Utc};
use crm_kernel::text::required;
use crm_kernel::{Error, Result};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Schema {
    pub id: Uuid,
    /// Type of record it extends; none for a structure nested in others.
    pub target: Option<String>,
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

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Field {
    pub id: Uuid,
    pub schema_id: Uuid,
    /// Name used in the data. Never changes.
    pub key: String,
    /// Name shown to people.
    pub label: String,
    #[serde(rename = "type")]
    #[sqlx(rename = "type")]
    pub field_type: FieldType,
    /// The value is a list.
    pub multiple: bool,
    pub required: bool,
    pub options: Vec<String>,
    pub nested_schema_id: Option<Uuid>,
    pub position: i32,
    pub archived_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct FieldInput {
    pub key: String,
    pub label: String,
    #[serde(rename = "type")]
    pub field_type: FieldType,
    #[serde(default)]
    pub multiple: bool,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub options: Vec<String>,
    /// For an object. A new empty structure by default.
    pub nested_schema_id: Option<Uuid>,
    /// Last by default.
    pub position: Option<i32>,
}

impl FieldInput {
    pub fn validated(mut self) -> Result<Self> {
        let well_formed = self.key.len() <= 63
            && self.key.starts_with(|c: char| c.is_ascii_lowercase())
            && self
                .key
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        if !well_formed {
            return Err(Error::invalid(
                "key : minuscules, chiffres et _ uniquement, en commençant par une lettre",
            ));
        }
        self.label = required("label", self.label)?;
        self.options = validated_options(self.field_type, self.options)?;
        if self.field_type != FieldType::Object && self.nested_schema_id.is_some() {
            return Err(Error::invalid("nested_schema_id : réservé au type object"));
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
    pub label: String,
    pub required: bool,
    #[serde(default)]
    pub options: Vec<String>,
    pub position: i32,
}

pub fn validated_options(field_type: FieldType, options: Vec<String>) -> Result<Vec<String>> {
    if (field_type == FieldType::Choice) == options.is_empty() {
        return Err(Error::invalid(
            "options : à indiquer pour le type choice, et lui seul",
        ));
    }
    let mut result: Vec<String> = Vec::with_capacity(options.len());
    for option in options {
        let option = required("options", option)?;
        if result.contains(&option) {
            return Err(Error::invalid(format!("options : « {option} » en double")));
        }
        result.push(option);
    }
    Ok(result)
}

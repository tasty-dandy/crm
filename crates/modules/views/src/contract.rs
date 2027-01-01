//! What programs receive. Each field is a promise: once published, none is taken out nor
//! changes its meaning. A comment here is what the developer of the program reads.

use std::borrow::Cow;
use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use crm_kernel::views::{Column, Kind};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Serialize;
use serde_json::{Map, Value};
use uuid::Uuid;

/// The views that the owner of the key sees, in the order of the menu.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Views {
    pub views: Vec<ViewSummary>,
}

/// A list of records that is in the menu of the CRM.
#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct ViewSummary {
    /// Technical name, for the other calls. It never changes.
    pub name: String,
    /// What people read in the menu.
    pub label: String,
    /// The entry of the menu that it is under, as people read it.
    pub group: Option<String>,
    /// Rank in the menu, from 1.
    pub position: usize,
}

/// What a view shows, and what it can be asked.
#[derive(Debug, Serialize, JsonSchema)]
pub struct View {
    #[serde(flatten)]
    pub summary: ViewSummary,
    /// The columns, in the order of the screen: each record has their values.
    pub columns: Vec<Field>,
    /// What can be given to only read some of the records.
    pub filters: Vec<Filter>,
    /// The orders that the records can be read in. The first one is the usual one.
    pub sorts: Vec<Sort>,
}

/// How to read a value.
#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct Field {
    /// Technical name. It never changes.
    pub name: String,
    /// What people read.
    pub label: String,
    #[serde(rename = "type")]
    pub kind: FieldType,
    /// The value is a list of values of this type.
    pub multiple: bool,
    /// What each value of a `group` is made of.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<Field>>,
}

/// What a value is. An empty one is always null.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FieldType {
    Text,
    Url,
    Number,
    Boolean,
    /// A day: `2027-01-31`.
    Date,
    /// A day and a time, with the time zone: `2027-01-31T09:30:00Z`.
    DateTime,
    /// A value among some others: see `Choice`.
    Choice,
    /// A country: `key` is its ISO 3166 code in two letters. See `Choice`.
    Country,
    /// A member of the company: see `Person`.
    Person,
    /// Another record: see `LinkedRecord`.
    Record,
    /// Several values together: an object with the `fields` of this one.
    Group,
    /// Anything else, as the screen has it.
    Any,
}

/// See [`FieldType`]: the contract tells them all.
struct AnyValue;

impl JsonSchema for AnyValue {
    fn schema_name() -> Cow<'static, str> {
        "Value".into()
    }

    fn json_schema(schemas: &mut SchemaGenerator) -> Schema {
        let named = [
            schemas.subschema_for::<Choice>(),
            schemas.subschema_for::<Person>(),
            schemas.subschema_for::<LinkedRecord>(),
        ];
        let [choice, person, record] = named;
        json_schema!({
            "description": "What the `type` of the field says, or a list of it when the field \
                is `multiple`. Null when it is empty.",
            "anyOf": [
                choice,
                person,
                record,
                { "type": ["string", "number", "boolean", "object", "array", "null"] },
            ],
        })
    }
}

/// The value of a field of the type `choice` or `country`.
#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct Choice {
    /// It never changes.
    pub key: String,
    /// What people read.
    pub text: String,
}

/// The value of a field of the type `person`.
#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct Person {
    pub key: Uuid,
    pub name: Option<String>,
}

/// The value of a field of the type `record`.
#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct LinkedRecord {
    pub key: Uuid,
    /// Null if the owner of the API key does not see this record.
    pub name: Option<String>,
    /// The view to open it with. Null if none shows such records.
    pub view: Option<String>,
}

/// A parameter of the address that reads only some records: `?status=customer`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Filter {
    /// Name of the parameter.
    pub name: String,
    /// What people read.
    pub label: String,
    /// The type of the value. The `key` is given for a choice, a person or a record.
    #[serde(rename = "type")]
    pub kind: FieldType,
    /// Those that can be given. Null when they are not among a few ones.
    pub values: Option<Vec<FilterValue>>,
    /// The view that has the records whose `key` can be given.
    pub view: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct FilterValue {
    /// To give as the value of the parameter.
    pub key: String,
    /// What people read.
    pub text: String,
    /// The value that contains this one, when they have levels. A filter on a value also
    /// finds what those below it have.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Sort {
    /// To give as `sort`. A « - » puts the last ones first.
    pub name: String,
    /// What people read.
    pub label: String,
}

/// A page of the records of a view.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Records {
    pub records: Vec<Line>,
    /// How many there are in all with these filters.
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

/// A record as a line, or any other line of a section.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Line {
    /// Opens the record, when the line is one. Null for a total.
    pub key: Option<Uuid>,
    /// By the name of the column.
    #[schemars(with = "BTreeMap<String, AnyValue>")]
    pub values: BTreeMap<String, Value>,
}

/// A record, with the fields and the sections of its page.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Record {
    /// The view that it was opened with.
    pub view: String,
    /// It never changes.
    pub key: Uuid,
    pub name: String,
    /// It changes each time the record does.
    pub version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Null unless the record is archived.
    pub archived_at: Option<DateTime<Utc>>,
    /// What is at the top of the page.
    pub fields: Vec<FieldValue>,
    /// What is below, in the order of the page.
    pub sections: Vec<Section>,
}

/// A field with its value.
#[derive(Debug, Serialize, JsonSchema)]
pub struct FieldValue {
    #[serde(flatten)]
    pub field: Field,
    #[schemars(with = "AnyValue")]
    pub value: Value,
}

/// A part of the page of a record.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Section {
    /// Technical name, to read the rest of its lines.
    pub name: String,
    /// What people read above it.
    pub label: String,
    /// The names of what contains it on the page, such as a tab, from the outside.
    pub within: Vec<String>,
    #[serde(rename = "type")]
    pub kind: SectionType,
    /// Of a section of the type `fields`.
    pub fields: Vec<FieldValue>,
    /// Of a section of the type `lines`.
    pub columns: Vec<Field>,
    /// The first ones, or those asked for.
    pub lines: Vec<Line>,
    /// How many lines there are in all.
    pub total: i64,
    /// The view to open its lines with, when they are records.
    pub view: Option<String>,
    /// It cannot be shown until someone sets it again in the CRM.
    pub broken: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SectionType {
    Fields,
    Lines,
}

/// Why a call is refused. Some refusals have more fields, such as `limit`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Problem {
    /// Kind of failure: `unauthorized`, `forbidden`, `not_found`, `invalid`,
    /// `too_many_calls`, `too_slow`, `unavailable`, `internal`, and maybe others later.
    pub code: String,
    /// What is refused more precisely.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The parameter that is refused.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// The same in English, for whoever writes the program.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// What could be given instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub known: Option<Vec<String>>,
    /// Seconds to wait before the next call.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after: Option<u64>,
}

impl FieldType {
    pub fn of(kind: &Kind) -> Self {
        match kind {
            Kind::Text | Kind::Labels => Self::Text,
            Kind::Url => Self::Url,
            Kind::Number => Self::Number,
            Kind::Boolean => Self::Boolean,
            Kind::Date => Self::Date,
            Kind::Moment => Self::DateTime,
            Kind::Choice(_) | Kind::List(_) | Kind::Named => Self::Choice,
            Kind::Country => Self::Country,
            Kind::Person => Self::Person,
            Kind::Record(_) => Self::Record,
            Kind::Group(_) => Self::Group,
            Kind::Raw => Self::Any,
        }
    }
}

/// The value of a column, `null` when it is missing.
pub fn value_of(column: &Column, values: &Map<String, Value>) -> Value {
    values.get(&column.key).cloned().unwrap_or_default()
}

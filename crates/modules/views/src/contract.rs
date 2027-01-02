//! What programs receive. Each field is a promise: once published, none is taken out nor
//! changes its meaning. A comment here is what the developer of the program reads.

use std::borrow::Cow;
use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use crm_kernel::files::{Accepts, Wanted};
use crm_kernel::views::{Column, Kind};
use crm_schemas::StoredFile;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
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
    /// Rank in the menu, from 1. 0 for the records of an object that is not there, which the
    /// view `modules` leads to.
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
    /// What can be done from this view.
    pub actions: Vec<ActionSummary>,
    /// Only for the view `modules`: whether what the CRM is built from can be changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub batch: Option<Batch>,
}

/// The settings of a test copy are changed together, from when someone starts until a person
/// says that it is over.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Batch {
    /// Someone started: the settings can be changed.
    pub open: bool,
    /// Opens it with the same view, to read all that changed. Null unless it is open.
    pub key: Option<Uuid>,
    /// Who started, if this is known.
    pub opened_by: Option<String>,
    /// The connection that did it for them, if they did not do it on the screen.
    pub opened_through: Option<String>,
    pub opened_at: Option<DateTime<Utc>>,
    /// What changed since.
    pub changes: Section,
    /// What to do now, and what only a person can do.
    pub note: String,
}

/// A button that the person has on the screen. One that they never see is not there.
#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct ActionSummary {
    /// Technical name, to describe it and to do it. It never changes.
    pub name: String,
    /// What people read on the button.
    pub label: String,
    /// Null when it can be done. Otherwise why it cannot for now.
    pub unavailable: Option<Unavailable>,
}

/// Why an action cannot be done for now. Some reasons have more fields.
#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct Unavailable {
    /// What a call would be refused with, such as `records_paused`.
    pub reason: String,
    /// What people read, when the screen has a text for it.
    pub text: Option<String>,
}

/// An action, with what it takes. Nothing is done yet.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Action {
    #[serde(flatten)]
    pub summary: ActionSummary,
    /// What can be given. One that is not given has its `value`.
    pub parameters: Vec<Parameter>,
    /// What the screen asks the person before it does this.
    pub confirmation: Option<String>,
    /// To give back with the values. The same one sent again never does it twice.
    pub request: String,
}

/// Something to give to an action.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Parameter {
    /// Technical name.
    pub name: String,
    /// What people read.
    pub label: String,
    /// The type of the value. The `key` is given for a choice, a country, a person, a
    /// record or a file, and a group is an object.
    #[serde(rename = "type")]
    pub kind: FieldType,
    /// The value is a list of values of this type.
    pub multiple: bool,
    pub required: bool,
    /// What it is when it is not given, in the same form as it is given. Null when it is
    /// empty.
    #[schemars(with = "AnyValue")]
    pub value: Value,
    /// Those that can be given. Null when they are not among a few ones.
    pub values: Option<Vec<FilterValue>>,
    /// The view that has the records whose `key` can be given.
    pub view: Option<String>,
    /// How to send a `file`, before its `key` is given here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upload: Option<Upload>,
    /// What a `group` is made of.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<Parameter>>,
    /// The title that the screen shows above it, when its label says little without it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// What the screen explains below it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    /// What it stands for, such as the objects of a module.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub detail: Vec<String>,
    /// Only told: it cannot be given. Not there if it can.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub read_only: bool,
    /// Why it cannot be chosen now. Not there if it can.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<Unavailable>,
}

/// What an action led to: the record to open.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Done {
    /// The view to open it with. Null if none shows such records.
    pub view: Option<String>,
    pub key: Uuid,
    /// Technical name of what was made or changed in the view `modules`. It never changes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What became of what it contains, by technical name or by key, when this was given too. Not there
    /// when the same `request` is given again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parts: Option<DoneParts>,
    /// What to tell the person about it. Not there when the same `request` is given again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// What was only tried or looked for: nothing was saved. What came of it, such as the data
    /// that it would receive, when there is any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tried: Option<Section>,
    /// It was just added, and these archived records have the same values, for a duplicate
    /// rule. The last one archived comes first. Not there if there is none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub archived_duplicates: Vec<ArchivedDuplicate>,
    /// These records look like what was just saved, for a duplicate rule: it may be one of
    /// them. The nearest comes first, and there are five at most. Not there if there is none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub similar: Vec<SimilarRecord>,
    /// The whole value of a masked field, for the action `reveal`: the history of the record
    /// says who asked for it. Not there when the same `request` is given again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
}

/// A record that looks like the one that was saved.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SimilarRecord {
    /// The view to open it with. Null if none shows such records.
    pub view: Option<String>,
    pub key: Uuid,
    pub name: String,
    pub archived: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DoneParts {
    pub added: Vec<String>,
    pub changed: Vec<String>,
    /// Given as they were, or left out: nothing else is taken away for not being given.
    pub kept: Vec<String>,
    /// Left out of what is always given whole, such as the columns of a widget: that alone
    /// takes them away.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<String>,
}

/// An archived record that could have been restored instead.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ArchivedDuplicate {
    pub view: Option<String>,
    pub key: Uuid,
    pub name: String,
    pub archived_at: DateTime<Utc>,
}

/// The values to do an action with.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Doing {
    /// By the name of each parameter. One that is not there keeps the `value` that the
    /// description told, and null empties it. Without any parameter: `{}`.
    pub values: Map<String, Value>,
    /// The one that the description told. It is needed to change a record.
    pub request: Option<String>,
    /// Why the action is done in spite of a rule of the company that refuses it. Only once it
    /// was refused, and for someone who may: the history keeps it with their name.
    pub override_reason: Option<String>,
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
    /// A file: see `File`. To give one, send it first: see `upload` of the parameter.
    File,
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
            schemas.subschema_for::<File>(),
        ];
        let [choice, person, record, file] = named;
        json_schema!({
            "description": "What the `type` of the field says, or a list of it when the field \
                is `multiple`. Null when it is empty.",
            "anyOf": [
                choice,
                person,
                record,
                file,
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

/// The value of a field of the type `file`.
#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct File {
    /// `/files/{key}` gives what it holds. It never changes.
    pub key: Uuid,
    pub state: FileState,
    /// As whoever sent it called it. Empty unless it is `here`, or erased since.
    pub name: String,
    /// `image/jpeg`, `application/pdf`…
    pub media_type: String,
    pub bytes: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FileState {
    Here,
    /// What it held is gone for good.
    Erased,
    /// It did not follow: this is a copy of the company, or its module came without it.
    NotCopied,
}

/// How to send a file before giving its `key` to an action.
#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct Upload {
    /// Where to send it, with its name: `POST {address}?name=photo.jpg`, and what it holds as
    /// the body, without any form around. The answer has its `key`. Without an action that
    /// gives it to a record, it is soon erased.
    pub address: String,
    pub accepts: AcceptedFiles,
    /// The largest one, in megabytes.
    pub max_size: i32,
}

/// Programs, scripts, web pages and SVG images are always refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AcceptedFiles {
    Images,
    /// PDF, Word, Excel, PowerPoint, LibreOffice, text and CSV.
    Documents,
    Any,
}

impl From<Wanted> for Upload {
    fn from(wanted: Wanted) -> Self {
        Self {
            address: format!("/files/{}", wanted.field),
            accepts: match wanted.accepts {
                Accepts::Images => AcceptedFiles::Images,
                Accepts::Documents => AcceptedFiles::Documents,
                Accepts::Any => AcceptedFiles::Any,
            },
            max_size: wanted.max_size,
        }
    }
}

impl From<&StoredFile> for File {
    fn from(file: &StoredFile) -> Self {
        Self {
            key: file.id,
            state: match file.state {
                // A record of the past can still have it.
                crm_schemas::FileState::Here | crm_schemas::FileState::Removed => FileState::Here,
                crm_schemas::FileState::Erased => FileState::Erased,
                crm_schemas::FileState::NotCopied => FileState::NotCopied,
            },
            name: file.name.clone(),
            media_type: file.media_type.clone(),
            bytes: file.bytes,
        }
    }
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
    /// Why it cannot be given now, such as a widget that cannot go on a page. Not there when it
    /// can.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<Unavailable>,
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
    /// The key that was asked for, when that record was merged into this one: this is the one
    /// to keep. Null otherwise.
    pub merged_key: Option<Uuid>,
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
    /// What can be done with this record.
    pub actions: Vec<ActionSummary>,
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
    /// Everything that is refused in the values of an action. Nothing was saved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub errors: Option<Vec<WrongValue>>,
    /// The action described again, to correct the values or to start from those of now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<Action>,
    /// Seconds to wait before the next call.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after: Option<u64>,
}

/// A value that is refused. Some reasons have more fields, such as `max`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct WrongValue {
    /// The name of the parameter, or a part of it: `extended.sizes[0]`.
    pub field: String,
    /// Why, such as `required`.
    pub reason: String,
}

impl FieldType {
    pub fn of_field(kind: crm_kernel::fields::Kind) -> Self {
        use crm_kernel::fields::Kind;
        match kind {
            Kind::Text => Self::Text,
            Kind::Number => Self::Number,
            Kind::Boolean => Self::Boolean,
            Kind::Date => Self::Date,
            Kind::Choice | Kind::List => Self::Choice,
            Kind::Country => Self::Country,
            Kind::Record => Self::Record,
            Kind::Member => Self::Person,
            Kind::Team => Self::Choice,
            Kind::File => Self::File,
            Kind::Group => Self::Group,
            Kind::Any => Self::Any,
        }
    }

    pub fn of(kind: &Kind) -> Self {
        match kind {
            Kind::Text | Kind::Labels => Self::Text,
            Kind::Url => Self::Url,
            Kind::Number | Kind::Duration => Self::Number,
            Kind::Boolean => Self::Boolean,
            Kind::Date => Self::Date,
            Kind::Moment => Self::DateTime,
            Kind::Choice(_) | Kind::List(_) | Kind::Named | Kind::Team => Self::Choice,
            Kind::Country => Self::Country,
            Kind::Person => Self::Person,
            Kind::Record(_) => Self::Record,
            Kind::File => Self::File,
            Kind::Group(_) => Self::Group,
            Kind::Raw => Self::Any,
        }
    }
}

/// The value of a column, `null` when it is missing.
pub fn value_of(column: &Column, values: &Map<String, Value>) -> Value {
    values.get(&column.key).cloned().unwrap_or_default()
}

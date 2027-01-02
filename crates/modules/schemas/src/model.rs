use chrono::{DateTime, Utc};
use crm_kernel::culture::{Labels, Language};
use crm_kernel::files::{self, Accepts, Wanted};
use crm_kernel::{Error, Reason as Common, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

use crate::formula::Piece;
use crate::numbers::{Numbering, NumberingInput};
use crate::{Reason, calculated, rules};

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
    /// The id of a file: see [`crm_kernel::files`].
    File,
    /// A structure described by another schema.
    Object,
}

/// How the values of a field are typed and shown. Each type has its own: see
/// [`FieldType::formats`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export)]
pub enum FieldFormat {
    SingleLine,
    Multiline,
    /// The text of a diagram, which is drawn: https://mermaid.js.org
    Mermaid,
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
    /// structure. Another one when the type changes: the history still holds the
    /// values of the former one.
    pub column_name: Option<String>,
    /// Name shown to people.
    #[sqlx(json)]
    pub labels: Labels,
    #[serde(rename = "type")]
    #[sqlx(rename = "type")]
    pub field_type: FieldType,
    /// One of those of its type. `None` if it has none.
    pub format: Option<FieldFormat>,
    /// It tells who someone is, and so does all that is inside it if it is a group: see
    /// [`Personal`](crate::Personal). In the record of a person, it is emptied once they
    /// are anonymised.
    pub personal: bool,
    /// The search of the whole CRM looks in its values: see [`crate::searchable`].
    #[serde(default)]
    pub searchable: bool,
    /// Its value is only told in part: see [`crate::whole`].
    #[serde(default)]
    pub masked: bool,
    /// How many of its characters are told then, the last ones.
    #[serde(default = "visible_characters")]
    pub visible_characters: i32,
    /// The roles that can see the whole value. An administrator always can.
    #[serde(default)]
    pub seen_by: Vec<Uuid>,
    /// A change only counts once someone else accepts it: see [`crate::approvals`].
    #[serde(default)]
    pub needs_approval: bool,
    /// The roles that can accept it. An administrator always can, but for their own.
    #[serde(default)]
    pub approvers: Vec<Uuid>,
    /// The only team whose people are offered, for a link to a member.
    #[serde(default)]
    pub among_team: Option<Uuid>,
    /// Whoever it names sees the record: see `named`.
    #[serde(default)]
    pub opens_record: bool,
    /// For a link to a record: the history of what it leads to is told with that of the record
    /// that has it. See [`crate::sources`].
    #[serde(default)]
    pub tells_history: bool,
    /// For a yes or no of a linked table: a single row of each record has it at yes. See
    /// [`crate::one`].
    #[serde(default)]
    pub only_one: bool,
    /// And one of them always has it, as long as there is any row.
    #[serde(default)]
    pub always_one: bool,
    /// The value is a list.
    pub multiple: bool,
    pub required: bool,
    /// Key of the list whose values can be chosen.
    pub list: Option<String>,
    /// Name of the object that a link leads to.
    pub target: Option<String>,
    /// Key of the norm that a text respects.
    pub norm: Option<String>,
    /// For a number, a number. For a date, `YYYY-MM-DD`, or `today` for the day
    /// when it is typed.
    pub minimum: Option<Value>,
    pub maximum: Option<Value>,
    /// Key of a guard that the record of a link has to meet, each time the one
    /// that has it is saved.
    pub guard: Option<String>,
    /// The same for the records that the search of a link offers, and only for
    /// them: nothing is refused.
    pub search_guard: Option<String>,
    /// What a file can be, and how large, in megabytes. None for anything else.
    #[serde(default)]
    pub accepts: Option<Accepts>,
    #[serde(default)]
    pub max_size: Option<i32>,
    /// What its value is worked out from, if nobody types it: see [`crate::calculated`].
    #[serde(default)]
    #[sqlx(json(nullable))]
    pub formula: Option<Vec<Piece>>,
    /// For a text that the CRM fills in with a number: see [`crate::numbers`].
    #[serde(default)]
    #[sqlx(json(nullable))]
    pub numbering: Option<Numbering>,
    pub nested_schema_id: Option<Uuid>,
    pub position: i32,
    pub archived_at: Option<DateTime<Utc>>,
}

const MAX_VISIBLE: i32 = 8;

/// As many as on a bank card.
pub fn visible_characters() -> i32 {
    4
}

impl FieldType {
    /// Those to choose from. The first one is that of a field that says nothing.
    pub fn formats(self) -> &'static [FieldFormat] {
        match self {
            Self::Text => &[
                FieldFormat::SingleLine,
                FieldFormat::Multiline,
                FieldFormat::Mermaid,
            ],
            _ => &[],
        }
    }

    /// As it is told to people's screens.
    pub fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::Boolean => "boolean",
            Self::Date => "date",
            Self::List => "list",
            Self::Link => "link",
            Self::File => "file",
            Self::Object => "object",
        }
    }
}

impl Field {
    /// Nobody types its value: it is worked out from others.
    pub fn is_calculated(&self) -> bool {
        self.formula.is_some()
    }

    /// How many characters of its value are told, if it is masked.
    pub fn shown(&self) -> Option<usize> {
        self.masked
            .then(|| usize::try_from(self.visible_characters).unwrap_or(0))
    }

    /// The files that it can have. None for a field of another type.
    pub fn wanted(&self) -> Option<Wanted> {
        (self.field_type == FieldType::File).then(|| Wanted {
            field: self.id,
            accepts: self.accepts.unwrap_or(Accepts::Any),
            max_size: self.max_size.unwrap_or(files::USUAL_SIZE),
        })
    }

    /// Whether the values of this field, as it was, are still those of the
    /// other, as it is now. If not, none of them stays.
    pub fn keeps_values(&self, now: &Self) -> bool {
        (self.field_type, &self.list, &self.target) == (now.field_type, &now.list, &now.target)
    }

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
    /// One of those of its type: the first one by default.
    #[ts(optional = nullable)]
    pub format: Option<FieldFormat>,
    /// See [`Field`]. By default, it is for a contact and for an event, and only there.
    #[ts(optional = nullable)]
    pub personal: Option<bool>,
    /// The search of the whole CRM looks in its values.
    #[ts(optional = nullable)]
    pub searchable: Option<bool>,
    /// See [`Field`].
    #[ts(optional = nullable)]
    pub masked: Option<bool>,
    #[ts(optional = nullable)]
    pub visible_characters: Option<i32>,
    #[ts(optional = nullable)]
    pub seen_by: Option<Vec<Uuid>>,
    #[ts(optional = nullable)]
    pub needs_approval: Option<bool>,
    #[ts(optional = nullable)]
    pub approvers: Option<Vec<Uuid>>,
    /// See [`Field`].
    #[ts(optional = nullable)]
    pub among_team: Option<Uuid>,
    #[ts(optional = nullable)]
    pub opens_record: Option<bool>,
    /// See [`Field`].
    #[ts(optional = nullable)]
    pub tells_history: Option<bool>,
    /// See [`Field`].
    #[ts(optional = nullable)]
    pub only_one: Option<bool>,
    #[ts(optional = nullable)]
    pub always_one: Option<bool>,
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
    /// Keys of guards on the object that a link leads to: see [`Field`].
    #[ts(optional = nullable)]
    pub guard: Option<String>,
    #[ts(optional = nullable)]
    pub search_guard: Option<String>,
    /// For a file: anything, up to ten megabytes, by default. See [`Field`].
    #[ts(optional = nullable)]
    pub accepts: Option<Accepts>,
    #[ts(optional = nullable)]
    pub max_size: Option<i32>,
    /// For a field that is worked out from others. Typed by hand by default.
    #[serde(default)]
    #[ts(as = "Option<Vec<Piece>>", optional)]
    pub formula: Vec<Piece>,
    /// The CRM fills it in with a number, that nobody types. So it is if `numbering` is there.
    #[ts(optional = nullable)]
    pub numbered: Option<bool>,
    /// With what: as usual by default.
    #[ts(optional = nullable)]
    pub numbering: Option<NumberingInput>,
    /// For an object. A new empty structure by default.
    pub nested_schema_id: Option<Uuid>,
    /// Last by default.
    pub position: Option<i32>,
    /// Whoever asks knows what sends an event without this required field.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub confirmed: bool,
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
        let lists = [self.list.is_some(), self.new_list.is_some()];
        check_choice(self.field_type, lists, self.target.is_some())?;
        if self.field_type != FieldType::Object && self.nested_schema_id.is_some() {
            return Err(Error::invalid(Reason::NestedOnlyInGroups).on("nested_schema_id"));
        }
        let usual = self.field_type.formats().first().copied();
        self.format = self.format.or(usual);
        check_format(self.field_type, self.format)?;
        check_norm(self.field_type, self.format, &self.norm)?;
        check_link_guards(self.field_type, &self.guard, &self.search_guard)?;
        let masked = self.masked.unwrap_or_default();
        check_masked(masked, self.field_type, self.format, self.multiple)?;
        check_file(self.field_type, self.accepts, self.max_size)?;
        rules::clean_limits(self.field_type, &mut self.minimum, &mut self.maximum)?;
        rules::check_order(&self.minimum, &self.maximum)?;
        if !self.formula.is_empty() {
            check_calculated(
                self.field_type,
                [
                    (self.multiple, "multiple"),
                    (self.required, "required"),
                    (self.needs_approval.unwrap_or_default(), "needs_approval"),
                    (self.only_one.unwrap_or_default(), "only_one"),
                    (self.norm.is_some(), "norm"),
                    (self.minimum.is_some(), "minimum"),
                    (self.maximum.is_some(), "maximum"),
                ],
            )?;
        }
        Ok(self)
    }
}

/// Nobody types a value that is worked out: nothing is asked of it.
pub fn check_calculated(field_type: FieldType, asked: [(bool, &str); 7]) -> Result<()> {
    if calculated::kind_of(field_type).is_none() {
        return Err(Error::invalid(Reason::RuleMismatch).on("formula"));
    }
    match asked.into_iter().find(|(given, _)| *given) {
        Some((_, name)) => Err(Error::invalid(Reason::NotWithFormula).on(name)),
        None => Ok(()),
    }
}

/// A list needs one of values, existing or new, and a link an object. No other
/// type has any.
pub fn check_choice(field_type: FieldType, lists: [bool; 2], target: bool) -> Result<()> {
    let lists = lists.into_iter().filter(|given| *given).count();
    if lists != usize::from(field_type == FieldType::List) {
        return Err(Error::invalid(Reason::ListMismatch).on("list"));
    }
    if target != (field_type == FieldType::Link) {
        return Err(Error::invalid(Reason::LinkMismatch).on("target"));
    }
    Ok(())
}

pub fn check_format(field_type: FieldType, format: Option<FieldFormat>) -> Result<()> {
    let known = format.is_none_or(|format| field_type.formats().contains(&format));
    if !known {
        return Err(Error::invalid(Reason::RuleMismatch).on("format"));
    }
    Ok(())
}

/// Only a text respects a norm, unless it is that of a diagram.
pub fn check_norm(
    field_type: FieldType,
    format: Option<FieldFormat>,
    norm: &Option<String>,
) -> Result<()> {
    let free = field_type == FieldType::Text && format != Some(FieldFormat::Mermaid);
    if norm.is_some() && !free {
        return Err(Error::invalid(Reason::RuleMismatch).on("norm"));
    }
    Ok(())
}

/// Only the record of a link meets guards.
pub fn check_link_guards(
    field_type: FieldType,
    guard: &Option<String>,
    search_guard: &Option<String>,
) -> Result<()> {
    for (given, name) in [(guard, "guard"), (search_guard, "search_guard")] {
        if given.is_some() && field_type != FieldType::Link {
            return Err(Error::invalid(Reason::RuleMismatch).on(name));
        }
    }
    Ok(())
}

/// Only a single text that is not that of a diagram is masked.
pub fn check_masked(
    masked: bool,
    field_type: FieldType,
    format: Option<FieldFormat>,
    multiple: bool,
) -> Result<()> {
    let text = field_type == FieldType::Text && format != Some(FieldFormat::Mermaid);
    if masked && (!text || multiple) {
        return Err(Error::invalid(Reason::NotMaskable).on("masked"));
    }
    Ok(())
}

pub fn check_visible(characters: i32) -> Result<()> {
    if !(0..=MAX_VISIBLE).contains(&characters) {
        let (min, max) = (0, i64::from(MAX_VISIBLE));
        return Err(Error::invalid(Common::OutOfRange { min, max }).on("visible_characters"));
    }
    Ok(())
}

/// Only a file is of some kind, and not too large.
pub fn check_file(
    field_type: FieldType,
    accepts: Option<Accepts>,
    max_size: Option<i32>,
) -> Result<()> {
    if field_type != FieldType::File {
        for (given, name) in [
            (accepts.is_some(), "accepts"),
            (max_size.is_some(), "max_size"),
        ] {
            if given {
                return Err(Error::invalid(Reason::RuleMismatch).on(name));
            }
        }
    }
    if max_size.is_some_and(|size| !(1..=files::MAX_SIZE).contains(&size)) {
        let (min, max) = (1, i64::from(files::MAX_SIZE));
        return Err(Error::invalid(Common::OutOfRange { min, max }).on("max_size"));
    }
    Ok(())
}

/// What a field of this type has: what was said, or what is usual.
pub fn file_rules(
    field_type: FieldType,
    accepts: Option<Accepts>,
    max_size: Option<i32>,
) -> (Option<Accepts>, Option<i32>) {
    let is_file = field_type == FieldType::File;
    (
        is_file.then(|| accepts.unwrap_or(Accepts::Any)),
        is_file.then(|| max_size.unwrap_or(files::USUAL_SIZE)),
    )
}

/// What becomes of the changes that wait for a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "SettledChanges")]
pub enum Settled {
    Accept,
    Cancel,
}

/// What may change once a field exists. Its key may not. Its type, with its list
/// or its object, only does while nothing has a value for it.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct FieldUpdate {
    pub labels: Labels,
    /// As it is by default, with its list or its object.
    #[serde(rename = "type")]
    #[ts(optional = nullable)]
    pub field_type: Option<FieldType>,
    /// As it is by default, or the first one of a new type.
    #[ts(optional = nullable)]
    pub format: Option<FieldFormat>,
    /// As it is by default.
    #[ts(optional = nullable)]
    pub personal: Option<bool>,
    /// The search of the whole CRM looks in its values.
    #[ts(optional = nullable)]
    pub searchable: Option<bool>,
    /// As they are by default, as the two below.
    #[ts(optional = nullable)]
    pub masked: Option<bool>,
    #[ts(optional = nullable)]
    pub visible_characters: Option<i32>,
    #[ts(optional = nullable)]
    pub seen_by: Option<Vec<Uuid>>,
    #[ts(optional = nullable)]
    pub needs_approval: Option<bool>,
    #[ts(optional = nullable)]
    pub approvers: Option<Vec<Uuid>>,
    /// Anyone in the company if missing.
    #[ts(optional = nullable)]
    pub among_team: Option<Uuid>,
    #[ts(optional = nullable)]
    pub opens_record: Option<bool>,
    /// See [`Field`].
    #[ts(optional = nullable)]
    pub tells_history: Option<bool>,
    /// See [`Field`].
    #[ts(optional = nullable)]
    pub only_one: Option<bool>,
    #[ts(optional = nullable)]
    pub always_one: Option<bool>,
    /// What becomes of the changes that wait, once none has to be accepted any more.
    #[ts(optional = nullable)]
    pub waiting_changes: Option<Settled>,
    /// With a type: as for a new field.
    #[ts(optional = nullable)]
    pub list: Option<String>,
    #[ts(optional = nullable)]
    pub new_list: Option<ListInput>,
    #[ts(optional = nullable)]
    pub target: Option<String>,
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
    /// Keys of guards on the object that a link leads to: see [`Field`].
    #[ts(optional = nullable)]
    pub guard: Option<String>,
    #[ts(optional = nullable)]
    pub search_guard: Option<String>,
    /// For a file, as they are by default. What is there already stays.
    #[ts(optional = nullable)]
    pub accepts: Option<Accepts>,
    #[ts(optional = nullable)]
    pub max_size: Option<i32>,
    /// As it is by default. An empty one for a field that is typed by hand again: it keeps the
    /// last values.
    #[ts(optional = nullable)]
    pub formula: Option<Vec<Piece>>,
    /// As it is by default, with what it is numbered with. The numbers stay when it is no longer.
    #[ts(optional = nullable)]
    pub numbered: Option<bool>,
    #[ts(optional = nullable)]
    pub numbering: Option<NumberingInput>,
    pub position: i32,
    /// As for a new field, or how many values a formula replaces, or how many records get a
    /// number.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub confirmed: bool,
}

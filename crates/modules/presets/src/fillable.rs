//! What a preset can fill: the columns that the modules declare, but those that
//! lead to a person or to a record. The properties of the tenant come on top, and
//! their schemas tell them.

use crm_kernel::culture::Names;
use crm_kernel::events::Column;
use crm_kernel::records::RecordType;
use crm_kernel::structure::{Choice, FieldKind, Shown};
use crm_kernel::{Error, Result, TenantTx, countries, text};
use crm_schemas::{Reason, Table};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::source::Source;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "PresetFieldKind")]
pub enum Kind {
    Text,
    Number,
    Boolean,
    Date,
    /// Among those of the program.
    Choice,
    Country,
    /// A value of a list.
    List,
    /// The id of someone, or of a team. Only properties have them.
    Person,
    Team,
}

/// A column that a preset can fill.
#[derive(Debug)]
pub struct Fillable {
    pub key: &'static str,
    pub names: Names,
    pub kind: Kind,
    /// Key of the list of its values.
    pub list: Option<&'static str>,
    pub choices: &'static [Choice],
    /// Only what a service finds fills it: see [`Shown::found`].
    pub found: bool,
}

/// A table that presets can fill.
#[derive(Debug)]
pub struct Target {
    pub table: &'static Table,
    /// One of its rows.
    pub one: Names,
    pub fields: Vec<Fillable>,
}

impl Target {
    /// Only what a preset can give.
    pub fn for_presets(mut self) -> Self {
        self.fields.retain(|field| !field.found);
        self
    }

    pub fn field(&self, key: &str) -> Option<&Fillable> {
        self.fields.iter().find(|field| field.key == key)
    }
}

/// Those of the installed modules, in the order of `tables`.
pub fn all(records: &[RecordType], tables: &[&'static Table]) -> Vec<Target> {
    tables.iter().filter_map(|t| target(records, t)).collect()
}

/// The one with this name in the schemas.
pub fn find(records: &[RecordType], tables: &[&'static Table], name: &str) -> Option<Target> {
    let table = tables.iter().copied().find(|table| table.target == name)?;
    target(records, table)
}

fn target(records: &[RecordType], table: &'static Table) -> Option<Target> {
    let mut records = records.iter();
    let record = records.find(|record| record.object.table == table.object)?;
    let (object, shown) = (record.object, record.table);
    if table.name == table.object {
        return Some(Target {
            table,
            one: object.names,
            fields: fields(record, table, object.fields, object.links, shown.fields),
        });
    }
    let part = object.parts.iter().find(|part| part.table == table.name)?;
    let shown = shown.parts.iter().find(|shown| shown.field == part.field)?;
    Some(Target {
        table,
        one: part.names,
        fields: fields(record, table, part.columns, part.links, shown.fields),
    })
}

fn fields(
    record: &RecordType,
    table: &Table,
    columns: &[Column],
    links: &[(&str, &str)],
    shown: &[Shown],
) -> Vec<Fillable> {
    let one = |shown: &Shown| {
        let column = columns.iter().find(|column| column.key == shown.key)?;
        let mut lists = record.lists.iter();
        let list = lists.find(|(name, key, _)| *name == table.name && *key == shown.key);
        let list = list.map(|(.., list)| *list);
        let kind = match shown.kind {
            _ if list.is_some() => Kind::List,
            _ if links.iter().any(|(key, _)| *key == shown.key) => return None,
            FieldKind::Text | FieldKind::Url => Kind::Text,
            FieldKind::Number => Kind::Number,
            FieldKind::Boolean => Kind::Boolean,
            FieldKind::Date => Kind::Date,
            FieldKind::Choice => Kind::Choice,
            FieldKind::Country => Kind::Country,
            FieldKind::Object | FieldKind::Value => return None,
        };
        Some(Fillable {
            key: shown.key,
            names: column.names,
            kind,
            list,
            choices: shown.choices,
            found: shown.is_found(),
        })
    };
    shown.iter().filter_map(one).collect()
}

impl Fillable {
    /// The value, cleaned up, or nothing for an empty one.
    pub async fn check(&self, tx: &mut TenantTx, value: &Value) -> Result<Option<Value>> {
        let path = format!("fields.{}", self.key);
        let refused = |reason: Reason| Err(Error::invalid(reason).on(path.as_str()));
        if value.is_null() {
            return Ok(None);
        }
        match (self.kind, value) {
            (Kind::Number, Value::Number(_)) | (Kind::Boolean, Value::Bool(_)) => {
                return Ok(Some(value.clone()));
            }
            (Kind::Number, _) => return refused(Reason::NumberExpected),
            (Kind::Boolean, _) => return refused(Reason::BooleanExpected),
            _ => {}
        }
        let Value::String(typed) = value else {
            return refused(Reason::TextExpected);
        };
        let Some(typed) = text::optional(&path, Some(typed.clone()))? else {
            return Ok(None);
        };
        match self.kind {
            Kind::Choice if !self.choices.iter().any(|choice| choice.key == typed) => {
                return refused(Reason::UnknownValue);
            }
            Kind::Country => countries::check(tx, &path, &typed).await?,
            Kind::Date if typed.parse::<chrono::NaiveDate>().is_err() => {
                return refused(Reason::DateExpected);
            }
            Kind::List => {
                let list = self.list.unwrap_or_default();
                let values = crm_schemas::listed(tx, list).await?;
                match values.iter().find(|value| value.key == typed) {
                    None => return refused(Reason::UnknownValue),
                    Some(value) if value.archived => return refused(Reason::ValueArchived),
                    Some(_) => {}
                }
            }
            _ => {}
        }
        Ok(Some(typed.into()))
    }
}

/// A table that presets can fill, for the screens.
#[derive(Serialize, TS)]
#[ts(export, rename = "PresetObject")]
pub struct TargetView {
    /// Its name in the schemas, which tell its properties.
    target: &'static str,
    /// One of its rows.
    one: Names,
    names: Names,
    fields: Vec<FieldView>,
    /// What can be copied there.
    sources: Vec<Source>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "PresetField")]
struct FieldView {
    key: &'static str,
    names: Names,
    kind: Kind,
    /// Key of the list of its values.
    list: Option<&'static str>,
    choices: Vec<ChoiceView>,
    /// Only for what a service finds: no preset gives it.
    found: bool,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "PresetChoice")]
struct ChoiceView {
    key: &'static str,
    names: Names,
}

impl TargetView {
    pub fn new(target: Target, sources: Vec<Source>) -> Self {
        let Target { table, one, fields } = target;
        let choice = |&Choice { key, names }: &Choice| ChoiceView { key, names };
        let field = |field: Fillable| FieldView {
            key: field.key,
            names: field.names,
            kind: field.kind,
            list: field.list,
            choices: field.choices.iter().map(choice).collect(),
            found: field.found,
        };
        Self {
            target: table.target,
            one,
            names: table.names,
            fields: fields.into_iter().map(field).collect(),
            sources,
        }
    }
}

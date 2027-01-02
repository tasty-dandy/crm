//! What can be given: to a service, or to an action on a record. It is told the same way
//! whatever asks for it, so that whoever fills it in only has to know this.

use serde::Serialize;
use ts_rs::TS;

use crate::culture::Labels;
use crate::files::Wanted;

/// What a field takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ServiceFieldType")]
pub enum Kind {
    Text,
    Number,
    Boolean,
    /// `YYYY-MM-DD`
    Date,
    /// Among its `choices`.
    Choice,
    Country,
    /// The key of a value of its `list`.
    List,
    /// The id of a record of its `object`.
    Record,
    /// The id of someone of the company.
    Member,
    /// The id of one of its teams.
    Team,
    /// The id of a file.
    File,
    /// Its own `fields`.
    Group,
    /// What is set on a page of the CRM, as its API has it.
    Any,
}

#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "ServiceChoice")]
pub struct Choice {
    pub key: String,
    pub labels: Labels,
}

/// Something to give.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "ServiceField")]
pub struct Field {
    /// `name`, or `extended.priority` for a property.
    pub key: String,
    pub labels: Labels,
    #[serde(rename = "type")]
    pub kind: Kind,
    /// The value is a list.
    pub multiple: bool,
    pub required: bool,
    /// Key of the norm that a text respects.
    pub norm: Option<String>,
    pub list: Option<String>,
    pub choices: Vec<Choice>,
    /// Type of the record.
    pub object: Option<String>,
    /// What a file can be, and the field that it is sent for.
    pub file: Option<Wanted>,
    pub fields: Vec<Field>,
    /// Only for programs: the screens have their own way to say it.
    #[serde(skip)]
    pub help: Option<Labels>,
}

impl Field {
    pub fn new(key: impl Into<String>, labels: impl Into<Labels>, kind: Kind) -> Self {
        Self {
            key: key.into(),
            labels: labels.into(),
            kind,
            multiple: false,
            required: false,
            norm: None,
            list: None,
            choices: Vec::new(),
            object: None,
            file: None,
            fields: Vec::new(),
            help: None,
        }
    }

    pub fn help(self, help: impl Into<Labels>) -> Self {
        Self {
            help: Some(help.into()),
            ..self
        }
    }

    pub fn required(self) -> Self {
        Self {
            required: true,
            ..self
        }
    }
}

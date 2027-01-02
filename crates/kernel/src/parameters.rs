//! What an action asks for: the lines of a grid on the screen, and the parameters
//! of the same action for a program. They are told once, here on the server.

use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::Error;
use crate::culture::{Labels, Names};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ParameterKind {
    Text,
    LongText,
    /// One of several that can be taken together.
    Check,
    YesNo,
    /// One of its `choices`.
    Choice,
    /// Several of its `choices`, in the order given: whoever gives them gives them all.
    Choices,
    Number,
    /// `YYYY-MM-DD`
    Date,
    /// What a field is worked out from: a sequence of pieces, as the API has them.
    Formula,
    /// A file of code, as it was written. Only for programs, in lines.
    #[serde(skip)]
    Code,
    /// Several lines, each with the `columns`. Only for programs: on the screen each line has a
    /// grid of its own.
    #[serde(skip)]
    Lines,
}

#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct ParameterChoice {
    pub value: String,
    pub names: Labels,
    /// What it is listed under, if it is.
    pub group: Option<Labels>,
    /// Told once it is the one chosen.
    pub help: Option<Labels>,
    /// Why it cannot be chosen now, as in a refusal. Only for programs: the screen tells those
    /// apart.
    #[serde(skip)]
    pub off: Option<Map<String, Value>>,
}

impl ParameterChoice {
    pub fn new(value: impl Into<String>, names: impl Into<Labels>) -> Self {
        Self {
            value: value.into(),
            names: names.into(),
            group: None,
            help: None,
            off: None,
        }
    }

    /// `off`: what refuses it.
    pub fn off(self, off: Option<&Error>) -> Self {
        Self {
            off: off.map(Error::told),
            ..self
        }
    }

    pub fn group(self, group: impl Into<Labels>) -> Self {
        Self {
            group: Some(group.into()),
            ..self
        }
    }

    pub fn help(self, help: impl Into<Labels>) -> Self {
        Self {
            help: Some(help.into()),
            ..self
        }
    }
}

/// Another parameter has to have one of these values, or any other one if they are excepted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct When {
    pub key: &'static str,
    pub values: &'static [&'static str],
    pub except: bool,
}

#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct Parameter {
    /// Never changes. What is refused bears it, e.g. `labels.fr`.
    pub key: String,
    pub names: Labels,
    /// Key of its [`ParameterGroup`].
    pub group: &'static str,
    pub kind: ParameterKind,
    /// Shown, but not asked.
    pub read_only: bool,
    pub required: bool,
    /// Not in the languages where it would say nothing new.
    pub help: Option<Labels>,
    /// What it stands for, e.g. the objects of a module.
    pub detail: Vec<Labels>,
    pub choices: Vec<ParameterChoice>,
    /// It is only asked when all of this is so.
    pub when: Vec<When>,
    /// Of the lines.
    #[serde(skip)]
    pub columns: Vec<Parameter>,
    /// Why it cannot be chosen now, as in a refusal. `None` if it can.
    #[ts(type = "{ reason: string } | null")]
    pub off: Option<Map<String, Value>>,
}

impl Parameter {
    pub fn new(
        key: impl Into<String>,
        names: impl Into<Labels>,
        group: &'static str,
        kind: ParameterKind,
    ) -> Self {
        Self {
            key: key.into(),
            names: names.into(),
            group,
            kind,
            read_only: false,
            required: false,
            help: None,
            detail: Vec::new(),
            choices: Vec::new(),
            when: Vec::new(),
            columns: Vec::new(),
            off: None,
        }
    }

    pub fn read_only(self) -> Self {
        Self {
            read_only: true,
            ..self
        }
    }

    pub fn required(self) -> Self {
        Self {
            required: true,
            ..self
        }
    }

    pub fn help(self, help: impl Into<Labels>) -> Self {
        Self {
            help: Some(help.into()),
            ..self
        }
    }

    pub fn detail(self, detail: Vec<Labels>) -> Self {
        Self { detail, ..self }
    }

    pub fn choices(self, choices: Vec<ParameterChoice>) -> Self {
        Self { choices, ..self }
    }

    pub fn when(mut self, key: &'static str, values: &'static [&'static str]) -> Self {
        self.when.push(When {
            key,
            values,
            except: false,
        });
        self
    }

    /// Asked while this other one has any value but these.
    pub fn unless(mut self, key: &'static str, values: &'static [&'static str]) -> Self {
        self.when.push(When {
            key,
            values,
            except: true,
        });
        self
    }

    /// Whether it is asked, with these values for the others.
    pub fn applies(&self, values: &Map<String, Value>) -> bool {
        self.when.iter().all(|when| {
            let value = match values.get(when.key) {
                Some(Value::String(text)) => text,
                Some(Value::Bool(true)) => "true",
                Some(Value::Bool(false)) => "false",
                _ => return false,
            };
            when.values.contains(&value) != when.except
        })
    }

    pub fn columns(self, columns: Vec<Self>) -> Self {
        Self { columns, ..self }
    }

    /// `off`: what would refuse it.
    pub fn off(self, off: Option<&Error>) -> Self {
        Self {
            off: off.map(Error::told),
            ..self
        }
    }
}

/// In the order shown.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct ParameterGroup {
    pub key: &'static str,
    pub names: Names,
    /// What all of it is for.
    pub help: Option<Names>,
}

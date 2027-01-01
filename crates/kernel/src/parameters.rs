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

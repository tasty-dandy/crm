//! The services written in Rust that a module has: see `sdk/GUIDE.md` and [`crm_sandbox`].
//!
//! - One is a file of a registry that whoever administers the CRM allows, a version of it, and
//!   which service of the file. What it takes and gives is told by the file: nobody types it.
//! - It only computes. It leaves nothing outside of the CRM and changes nothing in it: it is
//!   done in its turn, in the transaction of whoever calls.
//! - The file is kept bit for bit by its digest, in the system database. What the registry
//!   becomes changes nothing, and every copy and production of a company has the same one.
//! - The version only changes when a person decides so, in a copy, and not as long as something
//!   uses what the new one does not have any more: see `changes`.

pub(crate) mod building;
mod changes;
pub(crate) mod routes;
mod running;
pub(crate) mod store;
mod words;

use crm_kernel::OWN_PREFIX;
use crm_kernel::culture::{Labels, Language};
use crm_sandbox as sandbox;
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::base::{Choice, Field, Kind};

pub(crate) use changes::RustChange;
pub(crate) use running::{RustTrial, compute, computed, tried};

/// Kind of a service written in Rust, among the settings that others use and the objects.
pub const RUST: &str = "rust_service";
/// Kind of what one takes, within its full name.
pub const INPUT: &str = "rust_service.input";
/// Kind of a value of a list that one takes, within `m_sales.rust:price.country`.
pub const INPUT_CHOICE: &str = "rust_service.input.choice";
/// Kind of what one gives, within its full name.
pub const OUTPUT: &str = "rust_service.output";

pub(crate) const RUST_SERVICES: &str = "services.rust_services";

/// Between the module and the key, in its full name.
const SORT: &str = "rust";

/// Full name of a service written in Rust: `m_sales.rust:calculate_price`.
pub fn name_of(module: &str, key: &str) -> String {
    format!("{}{module}.{SORT}:{key}", OWN_PREFIX)
}

/// Whether this is the full name of a service written in Rust.
pub fn is_rust(name: &str) -> bool {
    let sort = name.split_once('.').map(|(_, rest)| rest);
    name.starts_with(OWN_PREFIX)
        && sort.is_some_and(|rest| rest.split_once(':').is_some_and(|(sort, _)| sort == SORT))
}

/// What a value is, as the file tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RustKind {
    Text,
    Number,
    Amount,
    Percentage,
    Date,
    YesNo,
    Choice,
}

impl From<sandbox::Kind> for RustKind {
    fn from(kind: sandbox::Kind) -> Self {
        match kind {
            sandbox::Kind::Text => Self::Text,
            sandbox::Kind::Number => Self::Number,
            sandbox::Kind::Amount => Self::Amount,
            sandbox::Kind::Percentage => Self::Percentage,
            sandbox::Kind::Date => Self::Date,
            sandbox::Kind::YesNo => Self::YesNo,
            sandbox::Kind::Choice => Self::Choice,
        }
    }
}

impl RustKind {
    /// What the fields of the CRM call it.
    fn field(self) -> Kind {
        match self {
            Self::Text => Kind::Text,
            Self::Number | Self::Amount | Self::Percentage => Kind::Number,
            Self::Date => Kind::Date,
            Self::YesNo => Kind::Boolean,
            Self::Choice => Kind::Choice,
        }
    }
}

/// Something with a key and its names: a value of a list, or a refusal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct RustNamed {
    pub key: String,
    pub labels: Labels,
}

/// Something that a service takes, or gives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct RustField {
    pub key: String,
    pub labels: Labels,
    #[serde(rename = "type")]
    pub kind: RustKind,
    pub required: bool,
    /// Of a list.
    #[serde(default)]
    pub choices: Vec<RustNamed>,
}

/// What a service tells of itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RustContent {
    /// Among those of its file.
    pub service: String,
    pub description: Labels,
    pub inputs: Vec<RustField>,
    pub outputs: Vec<RustField>,
    /// What it can answer instead of a result.
    pub refusals: Vec<RustNamed>,
}

/// Where a service comes from, and what its file tells.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RustDefinition {
    /// Address of the registry.
    pub registry: String,
    pub package: String,
    pub version: String,
    /// The SHA-256 of the file: it is this one that is called, always.
    pub digest: String,
    #[serde(flatten)]
    pub content: RustContent,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct RustService {
    pub id: Uuid,
    /// Key of its module.
    pub module: String,
    pub key: String,
    #[sqlx(json)]
    pub labels: Labels,
    #[ts(as = "RustDefinition")]
    pub definition: Json<RustDefinition>,
}

/// The texts of a file, in every language of the CRM: one that it lacks is told in English, or
/// in the first one that it has.
fn labels_of(texts: &sandbox::Texts) -> Labels {
    let first = texts.values().next();
    let any = texts.get(Language::En.code()).or(first);
    let Some(any) = any else {
        return Labels::default();
    };
    Labels::in_each(|language| texts.get(language.code()).unwrap_or(any).clone())
}

impl From<&sandbox::Field> for RustField {
    fn from(field: &sandbox::Field) -> Self {
        let choices = field.choices.iter();
        Self {
            key: field.key.clone(),
            labels: labels_of(&field.label),
            kind: field.kind.into(),
            required: field.required,
            choices: choices
                .map(|one| RustNamed {
                    key: one.key.clone(),
                    labels: labels_of(&one.label),
                })
                .collect(),
        }
    }
}

impl From<&sandbox::Service> for RustContent {
    fn from(service: &sandbox::Service) -> Self {
        let refusals = service.refusals.iter();
        Self {
            service: service.key.clone(),
            description: labels_of(&service.description),
            inputs: service.inputs.iter().map(RustField::from).collect(),
            outputs: service.outputs.iter().map(RustField::from).collect(),
            refusals: refusals
                .map(|one| RustNamed {
                    key: one.key.clone(),
                    labels: labels_of(&one.label),
                })
                .collect(),
        }
    }
}

impl RustContent {
    /// The text that someone types, if it can fill what they create with no more: the only
    /// one that is required or, without any, the only text.
    pub fn typed(&self) -> Option<&RustField> {
        let required: Vec<_> = self.inputs.iter().filter(|one| one.required).collect();
        let mut texts = self.inputs.iter().filter(|one| one.kind == RustKind::Text);
        match required[..] {
            [] => texts.next().filter(|_| texts.next().is_none()),
            [only] => (only.kind == RustKind::Text).then_some(only),
            _ => None,
        }
    }

    pub fn gives(&self, key: &str) -> bool {
        self.outputs.iter().any(|one| one.key == key)
    }

    /// What to give it, as the other services say it.
    pub fn fields(&self) -> Vec<Field> {
        let inputs = self.inputs.iter();
        inputs
            .map(|one| Field {
                required: one.required,
                choices: (one.choices.iter())
                    .map(|choice| Choice {
                        key: choice.key.clone(),
                        labels: choice.labels.clone(),
                    })
                    .collect(),
                ..Field::new(one.key.clone(), one.labels.clone(), one.kind.field())
            })
            .collect()
    }

    /// What it gives, as a record has its own. Its lists are not those of the CRM: a value of
    /// one is told by its key.
    pub fn results(&self) -> Vec<Field> {
        let outputs = self.outputs.iter();
        outputs
            .map(|one| {
                let kind = match one.kind {
                    RustKind::Choice => Kind::Text,
                    kind => kind.field(),
                };
                Field::new(one.key.clone(), one.labels.clone(), kind)
            })
            .collect()
    }
}

impl RustService {
    pub fn name(&self) -> String {
        name_of(&self.module, &self.key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_tells_that_it_is_in_rust() {
        let name = name_of("sales", "calculate_price");
        assert_eq!(name, "m_sales.rust:calculate_price");
        assert_eq!(crm_schemas::module_of(&name), Some("sales"));
        assert!(is_rust(&name));
        for other in [
            "m_sales:rust",
            "m_sales.automation:one",
            "crm:fill_field",
            "m_sales.rust",
        ] {
            assert!(!is_rust(other), "{other}");
        }
    }

    #[test]
    fn a_language_that_the_file_lacks_is_told_in_english() {
        let texts = |all: &[(&str, &str)]| -> sandbox::Texts {
            let all = all.iter();
            all.map(|(code, text)| ((*code).to_owned(), (*text).to_owned()))
                .collect()
        };
        let labels = labels_of(&texts(&[("fr", "Prix"), ("en", "Price")]));
        assert_eq!(labels.get(Language::Fr), Some("Prix"));
        assert_eq!(labels.get(Language::De), Some("Price"));
        let labels = labels_of(&texts(&[("pt", "Preço")]));
        assert_eq!(labels.get(Language::It), Some("Preço"));
    }
}

use std::collections::HashSet;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::{FORMAT, Kind};

/// A text in each language that the author wrote, by its code: `fr`, `en`.
pub type Texts = IndexMap<String, String>;

/// What a file tells about itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Description {
    pub format: u32,
    /// What the file wants to be given while it runs. Nothing can be given yet: the place is
    /// kept, so that a file made later is refused with a clear reason.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
    pub services: Vec<Service>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Service {
    pub key: String,
    pub label: Texts,
    #[serde(default, skip_serializing_if = "Texts::is_empty")]
    pub description: Texts,
    #[serde(default)]
    pub inputs: Vec<Field>,
    #[serde(default)]
    pub outputs: Vec<Field>,
    #[serde(default)]
    pub refusals: Vec<Refusal>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Field {
    pub key: String,
    pub label: Texts,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub required: bool,
    /// Only for [`Kind::Choice`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Choice>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub key: String,
    pub label: Texts,
}

/// An answer that the service can give instead of its result, and that people read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refusal {
    pub key: String,
    pub label: Texts,
}

/// Why a description cannot be used.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unreadable {
    #[error("the description is not the expected JSON: {0}")]
    Json(String),
    /// Made with a later version of the library.
    #[error("format {0} is newer than this program")]
    Newer(u32),
    #[error("the file needs something that cannot be given: {}", .0.join(", "))]
    Needs(Vec<String>),
    #[error("the file holds no service")]
    Empty,
    #[error("too many services, fields, values or refusals: {0}")]
    TooMany(String),
    /// Not lowercase letters, digits and `_`, or too long.
    #[error("bad key: {0:?}")]
    Key(String),
    #[error("key used twice: {0}")]
    Twice(String),
    #[error("text missing or too long: {0}")]
    Text(String),
    #[error("a list without value, or values outside of a list: {0}")]
    Choices(String),
}

const MAX_SERVICES: usize = 50;
const MAX_FIELDS: usize = 100;
const MAX_CHOICES: usize = 500;
const MAX_KEY: usize = 60;
const MAX_LABEL: usize = 200;
const MAX_DESCRIPTION: usize = 2000;

impl Description {
    pub(crate) fn read(json: &[u8]) -> Result<Self, Unreadable> {
        /// Read first: the rest may have changed in a later format.
        #[derive(Deserialize)]
        struct Head {
            format: u32,
        }
        let unreadable = |error: serde_json::Error| Unreadable::Json(error.to_string());
        let head: Head = serde_json::from_slice(json).map_err(unreadable)?;
        if head.format == 0 || head.format > FORMAT {
            return Err(Unreadable::Newer(head.format));
        }
        let description: Self = serde_json::from_slice(json).map_err(unreadable)?;
        description.check()?;
        Ok(description)
    }

    pub fn service(&self, key: &str) -> Option<&Service> {
        self.services.iter().find(|service| service.key == key)
    }

    fn check(&self) -> Result<(), Unreadable> {
        if !self.needs.is_empty() {
            return Err(Unreadable::Needs(self.needs.clone()));
        }
        if self.services.is_empty() {
            return Err(Unreadable::Empty);
        }
        check_keys("", self.services.iter().map(|one| &one.key), MAX_SERVICES)?;
        for service in &self.services {
            let at = &service.key;
            check_label(at, &service.label)?;
            check_texts(at, &service.description, MAX_DESCRIPTION)?;
            check_fields(at, &service.inputs)?;
            check_fields(at, &service.outputs)?;
            let refusals = &service.refusals;
            check_keys(at, refusals.iter().map(|one| &one.key), MAX_FIELDS)?;
            for refusal in refusals {
                check_label(&format!("{at}.{}", refusal.key), &refusal.label)?;
            }
        }
        Ok(())
    }
}

fn check_fields(at: &str, fields: &[Field]) -> Result<(), Unreadable> {
    check_keys(at, fields.iter().map(|one| &one.key), MAX_FIELDS)?;
    for field in fields {
        let at = format!("{at}.{}", field.key);
        check_label(&at, &field.label)?;
        if (field.kind == Kind::Choice) == field.choices.is_empty() {
            return Err(Unreadable::Choices(at));
        }
        check_keys(&at, field.choices.iter().map(|one| &one.key), MAX_CHOICES)?;
        for choice in &field.choices {
            check_label(&format!("{at}.{}", choice.key), &choice.label)?;
        }
    }
    Ok(())
}

fn check_keys<'a>(
    at: &str,
    keys: impl ExactSizeIterator<Item = &'a String>,
    max: usize,
) -> Result<(), Unreadable> {
    if keys.len() > max {
        return Err(Unreadable::TooMany(at.to_owned()));
    }
    let mut seen = HashSet::new();
    for key in keys {
        let lower = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_';
        let letter = key
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_lowercase());
        if !letter || key.len() > MAX_KEY || !key.bytes().all(lower) {
            return Err(Unreadable::Key(key.chars().take(MAX_KEY).collect()));
        }
        if !seen.insert(key) {
            return Err(Unreadable::Twice(key.clone()));
        }
    }
    Ok(())
}

fn check_label(at: &str, label: &Texts) -> Result<(), Unreadable> {
    if label.is_empty() {
        return Err(Unreadable::Text(at.to_owned()));
    }
    check_texts(at, label, MAX_LABEL)
}

fn check_texts(at: &str, texts: &Texts, max: usize) -> Result<(), Unreadable> {
    let language = |code: &str| code.len() == 2 && code.bytes().all(|b| b.is_ascii_lowercase());
    let right = (texts.iter()).all(|(code, text)| {
        language(code) && !text.trim().is_empty() && text.chars().count() <= max
    });
    (right.then_some(())).ok_or_else(|| Unreadable::Text(at.to_owned()))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn read(description: &Value) -> Result<Description, Unreadable> {
        Description::read(description.to_string().as_bytes())
    }

    fn field(key: &str, kind: &str) -> Value {
        json!({"key": key, "label": {"en": "A field"}, "type": kind, "required": true})
    }

    fn with(inputs: Value) -> Value {
        json!({"format": 1, "services": [
            {"key": "one", "label": {"en": "One"}, "inputs": inputs},
        ]})
    }

    #[test]
    fn a_description_is_read_back_as_written() {
        let mut choice = field("country", "choice");
        choice["choices"] = json!([{"key": "fr", "label": {"fr": "France"}}]);
        let read = read(&with(json!([field("total", "amount"), choice]))).unwrap();
        assert_eq!(read.services[0].inputs[0].kind, Kind::Amount);
        assert_eq!(read.services[0].inputs[1].choices[0].label["fr"], "France");
        let again = serde_json::to_vec(&read).unwrap();
        assert_eq!(Description::read(&again).unwrap(), read);
    }

    #[test]
    fn what_comes_later_is_refused_with_its_reason() {
        // Even when nothing else is readable.
        let newer = json!({"format": 2, "services": "elsewhere"});
        assert_eq!(read(&newer), Err(Unreadable::Newer(2)));
        let mut asking = with(json!([]));
        asking["needs"] = json!(["records"]);
        assert_eq!(
            read(&asking),
            Err(Unreadable::Needs(vec!["records".into()]))
        );
    }

    #[test]
    fn bad_descriptions_are_refused() {
        let empty = json!({"format": 1, "services": []});
        assert_eq!(read(&empty), Err(Unreadable::Empty));
        let bad = with(json!([field("Total", "amount")]));
        assert_eq!(read(&bad), Err(Unreadable::Key("Total".into())));
        let twice = with(json!([field("total", "amount"), field("total", "text")]));
        assert_eq!(read(&twice), Err(Unreadable::Twice("total".into())));
        let no_value = with(json!([field("country", "choice")]));
        let at = "one.country".to_owned();
        assert_eq!(read(&no_value), Err(Unreadable::Choices(at)));
        let mut unnamed = with(json!([]));
        unnamed["services"][0]["label"] = json!({});
        assert_eq!(read(&unnamed), Err(Unreadable::Text("one".into())));
        let unknown = with(json!([field("total", "money")]));
        assert!(matches!(read(&unknown), Err(Unreadable::Json(_))));
    }
}

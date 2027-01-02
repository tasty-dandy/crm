//! A form as it is kept and as the API has it, and what it has to be.

use std::collections::{HashMap, HashSet};

use crm_guards::Kind;
use crm_kernel::culture::{Labels, Language};
use crm_kernel::uses::Usage;
use crm_kernel::{Error, OWN_PREFIX, Reason as Common, Result, SettingsState};
use crm_schemas::ToldAction;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use super::code::Files;
use super::rights::Right;
use crate::Reason;
use crate::component::{Accepted, Component, FormOf, NAMING, Place, Reading};
use crate::model::Plug;

/// Full name of the table.
pub const FORMS: &str = "widgets.forms";

/// Of a key: the name of its first file is made with it.
const MAX_KEY: usize = 40;
const MAX_PLACES: usize = 12;
const MAX_FILES: usize = 20;
const MAX_FILE_NAME: usize = 80;
/// Of all the files together, in bytes.
pub const MAX_SIZE: usize = 1 << 20;

/// Every form belongs to a module.
pub fn in_modules(settings: &SettingsState) -> HashMap<String, String> {
    crm_schemas::rows_told(settings, FORMS, "module")
}

/// What a place receives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "FormPlaceType")]
pub enum PlaceType {
    /// Anything that names something.
    Text,
    Number,
    Date,
    Boolean,
}

impl PlaceType {
    fn accepts(self) -> &'static [Accepted] {
        match self {
            Self::Text => NAMING,
            Self::Number => &[Accepted::Information(Kind::Number)],
            Self::Date => &[Accepted::Information(Kind::Date)],
            Self::Boolean => &[Accepted::Information(Kind::Boolean)],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct FormPlace {
    /// Made from its name in English. The code reads it by that.
    pub key: String,
    pub labels: Labels,
    #[serde(rename = "type")]
    pub kind: PlaceType,
    /// Every widget must put something there.
    pub required: bool,
}

/// All that the rest of the module needs: the code stays where it is.
#[derive(Clone, Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Form {
    pub id: Uuid,
    /// Key of its module.
    pub module: String,
    pub key: String,
    #[sqlx(json)]
    pub labels: Labels,
    #[ts(as = "Vec<FormPlace>")]
    pub places: Json<Vec<FormPlace>>,
    /// Keys of its [`Right`]s.
    #[ts(as = "Vec<Right>")]
    pub rights: Vec<String>,
    /// Full names of the outside services that it may have called.
    pub services: Vec<String>,
    /// SHA-256 of its files.
    pub fingerprint: String,
    /// What it is now, to give back when it is saved.
    pub version: String,
}

/// For who changes it.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct FormDetail {
    #[serde(flatten)]
    pub form: Form,
    pub files: Files,
    /// The widgets that have it.
    pub used_by: Vec<Usage>,
    /// To change it, then to delete it.
    pub actions: [ToldAction; 2],
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct FormInput {
    /// Neither the module nor the key ever changes.
    pub module: String,
    pub key: String,
    pub labels: Labels,
    pub places: Vec<FormPlace>,
    pub rights: Vec<Right>,
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub services: Vec<String>,
    /// The one named after its key comes first, and can import the others.
    pub files: Files,
    /// Saves even if some widgets lose what they had in a place, or lack something in
    /// a new one.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub confirmed: bool,
}

/// A form as someone is writing it, with something to show.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct FormDraft {
    pub key: String,
    pub places: Vec<FormPlace>,
    pub files: Files,
    /// Type of the records to try it with, and what goes in its places.
    pub object: String,
    pub plugs: std::collections::BTreeMap<String, Vec<Plug>>,
}

/// Name of the file that comes first.
pub fn main_of(key: &str) -> String {
    format!("{key}.ts")
}

/// SHA-256 of the names and of the contents. The length of each one goes first: two
/// different sets never give the same.
pub fn fingerprint(files: &Files) -> String {
    let mut hash = Sha256::new();
    for text in files.iter().flat_map(|(name, content)| [name, content]) {
        hash.update((text.len() as u64).to_be_bytes());
        hash.update(text.as_bytes());
    }
    hex::encode(hash.finalize())
}

fn is_name(key: &str) -> bool {
    crm_schemas::is_key(key) && key.starts_with(|c: char| c.is_ascii_lowercase())
}

pub fn check_key(key: &str) -> Result<()> {
    let refused = if key.is_empty() {
        Error::invalid(Common::Required)
    } else if key.len() > MAX_KEY {
        Error::invalid(Common::TooLong { max: MAX_KEY })
    } else if !is_name(key) {
        Error::invalid(crm_schemas::Reason::KeyFormat)
    } else {
        return Ok(());
    };
    Err(refused.on("key"))
}

pub fn check_places(places: Vec<FormPlace>, language: Language) -> Result<Vec<FormPlace>> {
    if places.is_empty() {
        return Err(Error::invalid(Common::Required).on("places"));
    }
    if places.len() > MAX_PLACES {
        return Err(Error::invalid(Reason::TooManyInPlace { max: MAX_PLACES }).on("places"));
    }
    let mut keys = HashSet::new();
    let places = places.into_iter().enumerate().map(|(i, place)| {
        let within = |error: Error| error.within(&format!("places[{i}]"));
        check_key(&place.key).map_err(within)?;
        if !keys.insert(place.key.clone()) {
            let error = Error::invalid(Reason::ElementTwice { key: place.key });
            return Err(within(error.on("key")));
        }
        let labels = place.labels.validated("labels", language).map_err(within)?;
        Ok(FormPlace { labels, ..place })
    });
    places.collect()
}

/// Their names are those of files in a git repository.
fn is_file_name(name: &str) -> bool {
    let (end, dot) = (
        name.rsplit_once('.').map(|(_, end)| end),
        name.starts_with('.'),
    );
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    !dot && name.len() <= MAX_FILE_NAME
        && matches!(end, Some("ts" | "js" | "mjs"))
        && name.chars().all(plain)
}

pub fn check_files(files: &Files, key: &str) -> Result<()> {
    let refuse = |reason| Err(Error::invalid(reason).on("files"));
    if files.len() > MAX_FILES {
        return refuse(Reason::TooManyFiles { max: MAX_FILES });
    }
    let mut size = 0;
    for (name, content) in files {
        if !is_file_name(name) {
            return refuse(Reason::FileName { name: name.clone() });
        }
        if content.contains('\0') {
            return Err(Error::invalid(Common::ForbiddenCharacter).on(format!("files.{name}")));
        }
        size += content.len();
    }
    if size > MAX_SIZE {
        return refuse(Reason::CodeTooLong { max: MAX_SIZE });
    }
    let main = main_of(key);
    match files.get(&main) {
        Some(content) if !content.trim().is_empty() => Ok(()),
        _ => Err(Error::invalid(Common::Required).on(format!("files.{main}"))),
    }
}

/// What widgets are made with. No key of the program has a colon.
pub fn component_of(module: &str, key: &str) -> String {
    format!("{OWN_PREFIX}{module}:{key}")
}

impl Form {
    pub fn component(&self) -> Component {
        Component {
            key: component_of(&self.module, &self.key),
            names: self.labels.clone(),
            places: places(&self.places),
            form: Some(FormOf {
                id: self.id,
                module: self.module.clone(),
            }),
            ..blank()
        }
    }
}

/// One that nobody saved yet.
pub fn drafted(key: &str, drawn: &[FormPlace]) -> Component {
    Component {
        key: key.to_owned(),
        places: places(drawn),
        ..blank()
    }
}

/// Several records, in the order that the widget tells. Its code opens them, if it may.
fn blank() -> Component {
    Component {
        key: String::new(),
        names: Labels::default(),
        reading: Reading::Many,
        places: Vec::new(),
        opens: false,
        sorted: None,
        form: None,
    }
}

fn places(places: &[FormPlace]) -> Vec<Place> {
    let places = places.iter().map(|place| Place {
        key: place.key.clone(),
        names: place.labels.clone(),
        least: usize::from(place.required),
        most: 1,
        accepts: place.kind.accepts(),
    });
    places.collect()
}

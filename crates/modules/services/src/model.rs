//! A service as it is kept and as the API has it, and what it has to be.

use std::collections::{BTreeMap, HashSet};

use crm_kernel::actions::Action;
use crm_kernel::culture::{Labels, Language, Names};
use crm_kernel::services::{ServiceAccess, ServiceFailure};
use crm_kernel::uses::Usage;
use crm_kernel::{Code, Error, OWN_PREFIX, Reason as Common, Result, Sends};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::native::RECORD;
use crate::way::Way;

pub(crate) const MAX_KEY: usize = 40;
const MAX_INPUTS: usize = 10;

/// How a service is made. The only one for now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ServiceType")]
pub enum ServiceType {
    /// Calls a method of an outside contract.
    OpenApi,
}

/// What it does there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ServiceEffect")]
pub enum Effect {
    /// Only asks: a copy really calls it.
    Reads,
    /// Sends or changes something: a copy has the answer that the contract announces,
    /// unless someone says otherwise there.
    Changes,
}

/// What an outside service can be given: its scripts have it as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ServiceInputType")]
pub enum InputType {
    #[default]
    Text,
    Number,
    Boolean,
    /// `YYYY-MM-DD`
    Date,
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// Something that whoever uses the service gives. What it does not say is left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ServiceInputPart")]
pub struct Input {
    pub key: String,
    pub labels: Labels,
    /// A text by default.
    #[serde(rename = "type", default, skip_serializing_if = "is_default")]
    #[ts(optional, as = "Option<InputType>")]
    pub input_type: InputType,
    #[serde(default, skip_serializing_if = "is_default")]
    #[ts(optional, as = "Option<bool>")]
    pub required: bool,
    /// Key of the norm that a text respects.
    #[serde(default, skip_serializing_if = "is_default")]
    #[ts(optional)]
    pub norm: Option<String>,
}

/// Its scripts are in JSLT. The first two have the record and what is given, at the top;
/// the last one has the answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ServiceDefinition")]
pub struct Definition {
    #[serde(rename = "type")]
    pub service_type: ServiceType,
    pub effect: Effect,
    /// Full name of a contract: `m_messaging:sms`.
    pub contract: String,
    /// Key of a method there: `POST /messages`.
    pub method: String,
    /// Type of the record that it works on, if it needs one.
    pub object: Option<String>,
    pub inputs: Vec<Input>,
    /// Gives what goes in the address and the headers, by name. Empty if nothing does.
    pub parameters: String,
    /// Gives the JSON that is sent. Empty if nothing is.
    pub body: String,
    /// Gives what is kept: an object, or a list for several results. Empty to keep nothing.
    pub keep: String,
    /// Types of the other records that its scripts read. The CRM works them out.
    #[serde(default)]
    pub reads: Vec<String>,
    /// Names of what is kept, as far as they can be told. Worked out too.
    #[serde(default)]
    pub gives: Vec<String>,
}

fn check_key(field: String, key: &str) -> Result<()> {
    let refused = if key.is_empty() {
        Error::invalid(Common::Required)
    } else if key.len() > MAX_KEY {
        Error::invalid(Common::TooLong { max: MAX_KEY })
    } else if !crm_schemas::is_key(key) || !key.starts_with(|c: char| c.is_ascii_lowercase()) {
        Error::invalid(crm_schemas::Reason::KeyFormat)
    } else {
        return Ok(());
    };
    Err(refused.on(field))
}

impl Definition {
    /// Whether it can fill what someone creates: they type one text, and nothing
    /// changes elsewhere while they do.
    pub fn suits_a_table(&self) -> bool {
        self.effect == Effect::Reads
            && self.object.is_none()
            && matches!(&self.inputs[..], [one] if one.input_type == InputType::Text)
    }

    /// Keys of the norms that its texts respect.
    pub fn norms(&self) -> Vec<String> {
        let norms = self.inputs.iter().filter_map(|input| input.norm.clone());
        norms.collect()
    }

    /// Everything that it relies on and that has a module, by full name.
    pub fn relies_on(&self) -> impl Iterator<Item = &str> {
        let others = self.object.iter().chain(&self.reads);
        others.chain([&self.contract]).map(String::as_str)
    }

    /// Cleaned up. What its contract and its scripts say of it is checked elsewhere.
    pub fn checked(mut self, language: Language) -> Result<Self> {
        for (field, value) in [
            ("definition.contract", &self.contract),
            ("definition.method", &self.method),
        ] {
            if value.is_empty() {
                return Err(Error::invalid(Common::Required).on(field));
            }
        }
        if self.inputs.len() > MAX_INPUTS {
            let error = Error::invalid(Reason::TooManyParts { max: MAX_INPUTS });
            return Err(error.on("definition.inputs"));
        }
        let mut keys = HashSet::new();
        for (i, input) in self.inputs.iter_mut().enumerate() {
            let field = format!("definition.inputs[{i}]");
            check_key(format!("{field}.key"), &input.key)?;
            // The record has this one.
            if input.key == RECORD || !keys.insert(input.key.clone()) {
                let key = input.key.clone();
                let error = Error::invalid(Reason::PartKeyTwice { key });
                return Err(error.on(format!("{field}.key")));
            }
            let labels = std::mem::take(&mut input.labels);
            let labels = labels.validated("labels", language);
            input.labels = labels.map_err(|error| error.within(&field))?;
            if input.norm.is_some() && input.input_type != InputType::Text {
                let error = Error::invalid(crm_schemas::Reason::RuleMismatch);
                return Err(error.on(format!("{field}.norm")));
            }
        }
        for script in [&mut self.parameters, &mut self.body, &mut self.keep] {
            if script.trim().is_empty() {
                script.clear();
            }
        }
        Ok(self)
    }

    /// SHA-256 of all that tells where a request goes and what it has, its contract
    /// included, and of what is kept of the answer. What is asked of a value sends
    /// nothing more.
    fn fingerprint(&self, way: Option<&Way>) -> Result<String> {
        let asked = |input: &Input| Input {
            required: false,
            norm: None,
            ..input.clone()
        };
        let inputs: Vec<_> = self.inputs.iter().map(asked).collect();
        let said = serde_json::to_vec(&(
            self.service_type,
            self.effect,
            &self.object,
            &inputs,
            way,
            &self.parameters,
            &self.body,
            &self.keep,
        ))?;
        Ok(hex::encode(Sha256::digest(said)))
    }

    fn scripts(&self) -> BTreeMap<String, String> {
        let all = [
            ("parameters", &self.parameters),
            ("body", &self.body),
            ("keep", &self.keep),
        ];
        let all = all.into_iter().filter(|(_, script)| !script.is_empty());
        all.map(|(name, script)| (name.to_owned(), script.clone()))
            .collect()
    }
}

/// All of it but its key, that nobody sees.
#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Service {
    pub id: Uuid,
    /// Key of its module.
    pub module: String,
    pub key: String,
    #[sqlx(json)]
    pub labels: Labels,
    #[ts(as = "Definition")]
    pub definition: Json<Definition>,
}

/// Full name of a service.
pub fn name_of(module: &str, key: &str) -> String {
    format!("{OWN_PREFIX}{module}:{key}")
}

impl Service {
    pub fn name(&self) -> String {
        name_of(&self.module, &self.key)
    }

    /// What an administrator accepts. `way`: what its contract says now. `asks`: the
    /// production needs its key now.
    pub fn code(&self, way: Option<&Way>, module: Labels, asks: bool) -> Result<Code> {
        let definition = &self.definition.0;
        let inputs = definition.inputs.iter();
        Ok(Code {
            id: self.id,
            labels: self.labels.clone(),
            module,
            fingerprint: definition.fingerprint(way)?,
            rights: Vec::new(),
            files: BTreeMap::new(),
            sends: Some(Sends {
                site: way.map(Way::origin).unwrap_or_default(),
                what: inputs.map(|input| input.labels.clone()).collect(),
                changes: definition.effect == Effect::Changes,
                needs_key: asks && way.is_some_and(Way::needs_key),
                scripts: definition.scripts(),
            }),
        })
    }
}

/// Some values that a service gives, by the names that its last script gives them.
/// In its order: the first ones tell the most.
pub type Found = IndexMap<String, String>;

/// Why a service gives nothing, for who sets it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "ServiceTrouble")]
pub struct Trouble {
    pub failure: ServiceFailure,
    /// The words of the engine about a script, in French.
    pub detail: Option<String>,
}

impl From<ServiceFailure> for Trouble {
    fn from(failure: ServiceFailure) -> Self {
        Self {
            failure,
            detail: None,
        }
    }
}

/// What goes to a site, without the key.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, rename = "ServiceRequest")]
pub struct Leaving {
    pub verb: String,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    #[ts(type = "unknown")]
    pub body: Option<Value>,
}

/// What comes of trying a service.
#[derive(Debug, Default, Serialize, TS)]
#[ts(export)]
pub struct ServiceTrial {
    /// Why nothing leaves, or nothing came back.
    pub trouble: Option<Trouble>,
    /// What leaves, or would. `null` if nobody gave what it takes.
    pub request: Option<Leaving>,
    /// Nothing was called: the answer is the one that the contract announces.
    pub example: bool,
    #[ts(type = "unknown")]
    pub answer: Option<Value>,
    /// Why nothing is kept of this answer.
    pub unread: Option<Trouble>,
    pub results: Vec<Found>,
}

/// Which field of a table receives what the service gives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "FilledField")]
pub struct Filled {
    pub output: String,
    /// `line1`, or `extended.floor` for a property.
    pub field: String,
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct FillInput {
    /// Full name of the service: `m_postal:find_address`.
    pub service: String,
    pub fields: Vec<Filled>,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct ServiceFill {
    pub id: Uuid,
    /// Name of the table in the schemas.
    pub target: String,
    pub service: String,
    #[ts(as = "Vec<Filled>")]
    pub fields: Json<Vec<Filled>>,
}

/// For who fills in a new row.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct FillView {
    #[serde(flatten)]
    pub fill: ServiceFill,
    /// Names of the service, and of what it is given.
    pub labels: Labels,
    pub input: Labels,
    /// The only countries that it knows, or none if it does not say.
    pub countries: Vec<String>,
}

/// A result of a service, as values of a new row.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "FillProposal")]
pub struct Proposal {
    pub title: String,
    #[ts(type = "Record<string, unknown>")]
    pub fields: Map<String, Value>,
    #[ts(type = "Record<string, unknown>")]
    pub extended: Map<String, Value>,
}

/// With what this environment has for it.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ServiceView {
    #[serde(flatten)]
    pub service: Service,
    /// What it is now, to give back when it is saved.
    pub version: String,
    /// Where it goes: `https://api.example.com`. `null` if its contract does not have its
    /// method any more.
    pub site: Option<String>,
    pub access: ServiceAccess,
    /// It works with a key.
    pub takes_key: bool,
    /// This environment has a key for this site, or can do without.
    pub has_key: bool,
    /// In a production: nobody accepted what it sends now.
    pub stopped: bool,
    pub used_by: Vec<Usage>,
    pub actions: Vec<Action<ServiceAction>>,
}

/// A service of the CRM that can fill a table, as whoever chooses one sees it.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct NativeFiller {
    pub name: String,
    pub labels: Labels,
    /// What it is for.
    pub category: Labels,
    /// Keys of what it gives.
    pub gives: Vec<String>,
}

/// Those that exist, and what can be done without any of them.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Services {
    pub services: Vec<Service>,
    /// Those of the CRM that can fill a table.
    pub native: Vec<NativeFiller>,
    pub add: Action<ServiceAction>,
    pub try_out: Action<ServiceAction>,
}

/// What can be done with the services: the buttons of the screens, and what a program is
/// given. Not their keys: only people have them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ServiceAction")]
pub enum ServiceAction {
    Add,
    Change,
    Delete,
    /// Shows what leaves, and calls.
    Try,
    /// Whether a copy really calls it.
    SetLive,
}

impl ServiceAction {
    /// `off`: what would refuse it now.
    pub fn told(self, off: Option<&Error>) -> Action<Self> {
        let names = match self {
            Self::Add => Names::new(
                "Ajouter le service",
                "Add the service",
                "Añadir el servicio",
                "Dienst hinzufügen",
                "Aggiungere il servizio",
            ),
            Self::Change => Names::new(
                "Modifier le service",
                "Change the service",
                "Modificar el servicio",
                "Dienst ändern",
                "Modificare il servizio",
            ),
            Self::Delete => Names::new(
                "Supprimer le service",
                "Delete the service",
                "Eliminar el servicio",
                "Dienst löschen",
                "Eliminare il servizio",
            ),
            Self::Try => Names::new("Essayer", "Try", "Probar", "Ausprobieren", "Provare"),
            Self::SetLive => Names::new(
                "Appeler vraiment le site",
                "Really call the site",
                "Llamar de verdad al sitio",
                "Website wirklich aufrufen",
                "Chiamare davvero il sito",
            ),
        };
        Action::new(self, names, off)
    }
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ServiceInput {
    /// Neither the module nor the key ever changes.
    pub module: String,
    pub key: String,
    pub labels: Labels,
    pub definition: Definition,
    /// Saves even if something uses it.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub confirmed: bool,
}

/// What a service is tried with.
#[derive(Debug, Default, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ServiceTry {
    /// As whatever calls it would give them: `record` for the record. `null`: only what is
    /// kept of the answer is looked at.
    #[ts(type = "Record<string, unknown> | null")]
    pub inputs: Option<Map<String, Value>>,
    /// Calls the site. Otherwise, only shows what would leave.
    pub call: bool,
    /// What the site answered before, if nobody calls it now. Otherwise, what its contract
    /// announces.
    #[serde(default)]
    #[ts(optional, type = "unknown")]
    pub answer: Option<Value>,
}

/// A service that nobody saved yet, with something to try it with.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ServiceDraft {
    /// Key of its module.
    pub module: String,
    /// The one that is being changed: its key is used, for the same site.
    #[ts(optional)]
    pub service: Option<Uuid>,
    pub definition: Definition,
    /// Typed, and not saved yet.
    #[ts(optional)]
    pub access_key: Option<String>,
    pub asked: ServiceTry,
}

pub fn check_service_key(key: &str) -> Result<()> {
    check_key("key".to_owned(), key)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A production only calls what was accepted.
    #[test]
    fn all_that_leaves_is_accepted() {
        let of = |change: &dyn Fn(&mut Definition)| {
            let mut definition: Definition = serde_json::from_value(json!({
                "type": "open_api", "effect": "changes", "contract": "m_sms:sms",
                "method": "POST /messages", "object": "account",
                "inputs": [{ "key": "text", "labels": { "fr": "Texte" } }],
                "parameters": "", "body": "{ \"to\": $.phone }", "keep": "",
            }))
            .unwrap();
            change(&mut definition);
            definition.fingerprint(None).unwrap()
        };
        let accepted = of(&|_| ());
        assert_eq!(accepted, of(&|one| one.inputs[0].required = true));
        assert_eq!(accepted, of(&|one| one.gives = vec!["a".to_owned()]));
        assert_ne!(accepted, of(&|one| one.body.push(' ')));
        assert_ne!(accepted, of(&|one| one.keep.push('1')));
        assert_ne!(accepted, of(&|one| one.object = None));
        assert_ne!(
            accepted,
            of(&|one| one.inputs[0].input_type = InputType::Number)
        );
    }
}

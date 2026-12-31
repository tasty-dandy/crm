//! A service as it is kept and as the API has it, and what it has to be.

use std::collections::{BTreeMap, HashSet};

use axum::http::HeaderName;
use crm_kernel::culture::{Labels, Language};
use crm_kernel::services::{Caller, ServiceAccess, ServiceFailure, Url};
use crm_kernel::uses::Usage;
use crm_kernel::{Code, Error, OWN_PREFIX, Reason as Common, Result, Sends, text};
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use serde_json::Map;
use sha2::{Digest, Sha256};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;

const MAX_KEY: usize = 40;
const MAX_ADDRESS: usize = 1000;
const MAX_INPUTS: usize = 10;
const MAX_SENT: usize = 30;
const MAX_OUTPUTS: usize = 20;
const MAX_DEPTH: usize = 10;

/// What it does there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ServiceEffect")]
pub enum Effect {
    /// Only asks: a copy really calls it.
    Reads,
    /// Sends or changes something: a copy gives the example, unless someone says
    /// otherwise there.
    Changes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "UPPERCASE")]
#[ts(export, rename = "ServiceMethod")]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl Method {
    pub fn told(self) -> axum::http::Method {
        match self {
            Self::Get => axum::http::Method::GET,
            Self::Post => axum::http::Method::POST,
            Self::Put => axum::http::Method::PUT,
            Self::Patch => axum::http::Method::PATCH,
            Self::Delete => axum::http::Method::DELETE,
        }
    }

    fn has_body(self) -> bool {
        matches!(self, Self::Post | Self::Put | Self::Patch)
    }
}

/// How the body is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ServiceBody")]
pub enum Body {
    Json,
    Form,
}

/// What an outside service can be given: it goes in a request as it is.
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

/// Something that whoever uses the service gives. What it does not say is left out, so
/// that those saved before there was more than a text stay the same, to the letter.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "SentPlace")]
pub enum Place {
    /// A parameter of the address: `?q=`.
    Query,
    /// Takes the place of `{name}` in the address.
    Path,
    Header,
    Body,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "SentValue")]
pub enum Value {
    /// Key of what is given.
    Input(String),
    /// Always the same.
    Text(String),
}

/// A value that the request has, with the name that the site knows it by.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ServiceSent")]
pub struct Sent {
    pub place: Place,
    pub name: String,
    pub value: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "KeyPlace")]
pub enum KeyPlace {
    /// `Authorization: Bearer`.
    Bearer,
    Header,
    Query,
}

/// Where the key goes. The key itself is not a setting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ServiceKeyPlace")]
pub struct Access {
    pub place: KeyPlace,
    /// Of the header or of the parameter. Empty for the first one.
    #[serde(default)]
    pub name: String,
}

/// Something of the answer that is kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ServiceOutput")]
pub struct Output {
    pub key: String,
    pub labels: Labels,
    /// The names that lead there from each result. A number is a place in a list.
    pub path: Vec<String>,
    /// What a copy gives instead of calling, for a service that changes something.
    #[serde(default)]
    pub example: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ServiceDefinition")]
pub struct Definition {
    pub effect: Effect,
    /// Gives several results, or a single one.
    pub several: bool,
    pub inputs: Vec<Input>,
    pub method: Method,
    /// `https://api.example.com/cities/{code}`, without parameters.
    pub address: String,
    pub body: Body,
    pub sent: Vec<Sent>,
    pub access: Option<Access>,
    /// The names that lead to the results in the answer. Empty if it is them.
    pub rows: Vec<String>,
    pub outputs: Vec<Output>,
}

/// Headers that a service cannot have: the CRM writes them, or they would change
/// where the request goes or how long it is.
const RESERVED: [&str; 12] = [
    "accept-encoding",
    "authorization",
    "connection",
    "content-length",
    "content-type",
    "cookie",
    "expect",
    "host",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

fn check_header(name: &str, of_key: bool) -> Result<()> {
    let reserved = |header: &HeaderName| {
        let known = header.as_str();
        !(of_key && known == "authorization")
            && (RESERVED.contains(&known) || known.starts_with("proxy-"))
    };
    match HeaderName::from_bytes(name.as_bytes()) {
        Ok(header) if !reserved(&header) => Ok(()),
        _ => Err(Error::invalid(Reason::HeaderRefused {
            name: name.to_owned(),
        })),
    }
}

/// The parts of the path of an address, as whoever wrote it did.
pub fn segments(url: &Url) -> Vec<String> {
    let segments = url.path_segments().into_iter().flatten();
    let written = |one| percent_decode_str(one).decode_utf8_lossy().into_owned();
    segments.map(written).collect()
}

/// The names between braces in the path of an address.
pub fn placeholders(url: &Url) -> Vec<String> {
    let segments = segments(url);
    let names = segments.iter().flat_map(|one| {
        let parts = one.split('{').skip(1);
        parts.filter_map(|part| Some(part.split_once('}')?.0.to_owned()))
    });
    names.collect()
}

/// The site of an address: `https://api.example.com`.
pub fn site(url: &Url) -> String {
    url.origin().ascii_serialization()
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

fn check_count(field: &str, count: usize, max: usize) -> Result<()> {
    if count > max {
        return Err(Error::invalid(Reason::TooManyParts { max }).on(field));
    }
    Ok(())
}

fn check_path(field: &str, path: &[String]) -> Result<()> {
    check_count(field, path.len(), MAX_DEPTH)?;
    for name in path {
        // As the site writes it, spaces included.
        text::required(field, name.clone())?;
    }
    Ok(())
}

impl Definition {
    pub fn input(&self, key: &str) -> Option<&Input> {
        self.inputs.iter().find(|input| input.key == key)
    }

    pub fn output(&self, key: &str) -> Option<&Output> {
        self.outputs.iter().find(|output| output.key == key)
    }

    /// Whether it can fill what someone creates: they type one text, and nothing
    /// changes elsewhere while they do.
    pub fn suits_a_table(&self) -> bool {
        self.effect == Effect::Reads
            && matches!(&self.inputs[..], [one] if one.input_type == InputType::Text)
    }

    /// Keys of the norms that its texts respect.
    pub fn norms(&self) -> Vec<String> {
        let norms = self.inputs.iter().filter_map(|input| input.norm.clone());
        norms.collect()
    }

    pub fn url(&self) -> Result<Url> {
        let refused = |reason| Error::invalid(reason).on("definition.address");
        let url = Url::parse(&self.address).map_err(|_| refused(Reason::AddressUnreadable))?;
        if url.host_str().is_none_or(str::is_empty) || url.cannot_be_a_base() {
            return Err(refused(Reason::AddressUnreadable));
        }
        let full = !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some();
        if full {
            return Err(refused(Reason::AddressTooFull));
        }
        Ok(url)
    }

    /// The same, refused if it is no address that the CRM calls. Its name is looked
    /// up: to call without any transaction open.
    pub async fn check_address(&self, caller: &Caller) -> Result<Url> {
        let url = self.url()?;
        let refused = |reason| Err(Error::invalid(reason).on("definition.address"));
        if !caller.allows(&url) {
            return refused(match url.scheme() {
                "https" => Reason::AddressNotPublic,
                _ => Reason::AddressNotSecure,
            });
        }
        if !caller.is_public(&url).await {
            return refused(Reason::AddressNotPublic);
        }
        Ok(url)
    }

    /// Cleaned up, without asking for what someone writing it may not know yet.
    pub fn drafted(mut self, language: Language) -> Result<Self> {
        self.address = self.address.trim().to_owned();
        if self.address.is_empty() {
            return Err(Error::invalid(Common::Required).on("definition.address"));
        }
        if self.address.len() > MAX_ADDRESS {
            let error = Error::invalid(Common::TooLong { max: MAX_ADDRESS });
            return Err(error.on("definition.address"));
        }
        check_count("definition.inputs", self.inputs.len(), MAX_INPUTS)?;
        check_count("definition.sent", self.sent.len(), MAX_SENT)?;
        check_count("definition.outputs", self.outputs.len(), MAX_OUTPUTS)?;
        check_path("definition.rows", &self.rows)?;
        let (mut inputs, mut outputs) = (HashSet::new(), HashSet::new());
        let keys = (self.inputs.iter().enumerate())
            .map(|(i, input)| (format!("definition.inputs[{i}]"), &input.key))
            .map(|(field, key)| (field, key, inputs.insert(key.clone())));
        let kept = (self.outputs.iter().enumerate())
            .map(|(i, output)| (format!("definition.outputs[{i}]"), &output.key))
            .map(|(field, key)| (field, key, outputs.insert(key.clone())));
        for (field, key, new) in keys.chain(kept) {
            check_key(format!("{field}.key"), key)?;
            if !new {
                let error = Error::invalid(Reason::PartKeyTwice { key: key.clone() });
                return Err(error.on(format!("{field}.key")));
            }
        }
        for (i, input) in self.inputs.iter_mut().enumerate() {
            let labels = std::mem::take(&mut input.labels);
            let field = format!("definition.inputs[{i}]");
            let labels = labels.validated("labels", language);
            input.labels = labels.map_err(|error| error.within(&field))?;
            if input.norm.is_some() && input.input_type != InputType::Text {
                let error = Error::invalid(crm_schemas::Reason::RuleMismatch);
                return Err(error.on(format!("{field}.norm")));
            }
        }
        for (i, output) in self.outputs.iter_mut().enumerate() {
            let field = format!("definition.outputs[{i}]");
            let labels = std::mem::take(&mut output.labels);
            let labels = labels.validated("labels", language);
            output.labels = labels.map_err(|error| error.within(&field))?;
            let example = std::mem::take(&mut output.example);
            let example = text::optional(&format!("{field}.example"), Some(example))?;
            output.example = example.unwrap_or_default();
            if output.path.is_empty() {
                return Err(Error::invalid(Common::Required).on(format!("{field}.path")));
            }
            check_path(&format!("{field}.path"), &output.path)?;
        }
        self.check_sent()?;
        Ok(self)
    }

    fn check_sent(&self) -> Result<()> {
        let names = placeholders(&self.url()?);
        let mut seen = HashSet::new();
        for (i, sent) in self.sent.iter().enumerate() {
            let at = |error: Error, part: &str| error.on(format!("definition.sent[{i}].{part}"));
            let name = &sent.name;
            text::required(&format!("definition.sent[{i}].name"), name.clone())?;
            match sent.place {
                Place::Path if !names.contains(name) => {
                    let name = name.clone();
                    return Err(at(
                        Error::invalid(Reason::PlaceholderUnknown { name }),
                        "name",
                    ));
                }
                Place::Header => check_header(name, false).map_err(|error| at(error, "name"))?,
                Place::Body if !self.method.has_body() => {
                    return Err(at(Error::invalid(Reason::BodyRefused), "place"));
                }
                _ => {}
            }
            // The names of headers have no case.
            let same = match sent.place {
                Place::Header => name.to_ascii_lowercase(),
                _ => name.clone(),
            };
            if !seen.insert((sent.place, same)) {
                let name = name.clone();
                return Err(at(Error::invalid(Reason::SentTwice { name }), "name"));
            }
            match &sent.value {
                Value::Input(key) if self.input(key).is_none() => {
                    let key = key.clone();
                    return Err(at(Error::invalid(Reason::UnknownInput { key }), "value"));
                }
                Value::Input(_) => {}
                Value::Text(text) => {
                    text::required(&format!("definition.sent[{i}].value"), text.clone())?;
                }
            }
        }
        for name in names {
            if !seen.contains(&(Place::Path, name.clone())) {
                let error = Error::invalid(Reason::PlaceholderEmpty { name });
                return Err(error.on("definition.address"));
            }
        }
        let Some(access) = &self.access else {
            return Ok(());
        };
        let taken = match access.place {
            KeyPlace::Bearer => return Ok(()),
            KeyPlace::Header => {
                check_header(&access.name, true)
                    .map_err(|error| error.on("definition.access.name"))?;
                (Place::Header, access.name.to_ascii_lowercase())
            }
            KeyPlace::Query => {
                text::required("definition.access.name", access.name.clone())?;
                (Place::Query, access.name.clone())
            }
        };
        if seen.contains(&taken) {
            let name = access.name.clone();
            return Err(Error::invalid(Reason::SentTwice { name }).on("definition.access.name"));
        }
        Ok(())
    }

    /// The same, for one that others will use.
    pub fn complete(self, language: Language) -> Result<Self> {
        let checked = self.drafted(language)?;
        if checked.outputs.is_empty() && checked.effect == Effect::Reads {
            return Err(Error::invalid(Common::Required).on("definition.outputs"));
        }
        Ok(checked)
    }

    /// SHA-256 of all that tells where a request goes and what it has: what is kept
    /// of the answer stays in the CRM, and what is asked of a value sends nothing more.
    fn fingerprint(&self) -> Result<String> {
        let asked = |input: &Input| Input {
            required: false,
            norm: None,
            ..input.clone()
        };
        let inputs: Vec<_> = self.inputs.iter().map(asked).collect();
        let said = serde_json::to_vec(&(
            self.effect,
            &inputs,
            self.method,
            &self.address,
            self.body,
            &self.sent,
            &self.access,
        ))?;
        Ok(hex::encode(Sha256::digest(said)))
    }

    /// What someone types that leaves the CRM.
    fn told(&self) -> Vec<Labels> {
        let sent = |input: &&Input| {
            let mut all = self.sent.iter();
            all.any(|sent| sent.value == Value::Input(input.key.clone()))
        };
        let inputs = self.inputs.iter().filter(sent);
        inputs.map(|input| input.labels.clone()).collect()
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

    /// What an administrator accepts. `asks`: the production needs its key now.
    pub fn code(&self, module: Labels, asks: bool) -> Result<Code> {
        let definition = &self.definition.0;
        Ok(Code {
            id: self.id,
            labels: self.labels.clone(),
            module,
            fingerprint: definition.fingerprint()?,
            rights: Vec::new(),
            files: BTreeMap::new(),
            sends: Some(Sends {
                site: site(&definition.url()?),
                what: definition.told(),
                changes: definition.effect == Effect::Changes,
                needs_key: asks && definition.access.is_some(),
            }),
        })
    }
}

/// Some values that a service gives, by the keys of its outputs.
pub type Found = BTreeMap<String, String>;

/// What comes of trying a service.
#[derive(Debug, Default, Serialize, TS)]
#[ts(export)]
pub struct ServiceTrial {
    pub failure: Option<ServiceFailure>,
    /// Nothing was called: this is the example.
    pub example: bool,
    pub results: Vec<Found>,
    /// What leads to the results in the answer, and what the first one has: to choose
    /// from.
    pub rows: Vec<String>,
    pub received: Vec<Received>,
}

/// A value of the first result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "ServiceReceived")]
pub struct Received {
    pub path: Vec<String>,
    pub sample: String,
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
}

/// A result of a service, as values of a new row.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "FillProposal")]
pub struct Proposal {
    pub title: String,
    #[ts(type = "Record<string, unknown>")]
    pub fields: Map<String, serde_json::Value>,
    #[ts(type = "Record<string, unknown>")]
    pub extended: Map<String, serde_json::Value>,
}

/// With what this environment has for it.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ServiceView {
    #[serde(flatten)]
    pub service: Service,
    /// What it is now, to give back when it is saved.
    pub version: String,
    /// Where its key goes: `https://api.example.com`.
    pub site: String,
    pub access: ServiceAccess,
    /// This environment has a key for this site, or it needs none.
    pub has_key: bool,
    /// In a production: nobody accepted what it sends now.
    pub stopped: bool,
    pub used_by: Vec<Usage>,
}

#[derive(Debug, Deserialize, TS)]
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

/// A service that nobody saved yet, with something to try it with.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ServiceDraft {
    /// The one that is being changed: its key is used, for the same site.
    #[ts(optional)]
    pub service: Option<Uuid>,
    pub definition: Definition,
    /// Typed, and not saved yet.
    #[ts(optional)]
    pub access_key: Option<String>,
    #[ts(type = "Record<string, unknown>")]
    pub inputs: Map<String, serde_json::Value>,
}

pub fn check_service_key(key: &str) -> Result<()> {
    check_key("key".to_owned(), key)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A production only calls what was accepted: those of before the types have to stay
    /// what they were.
    #[test]
    fn a_service_of_before_is_the_same() {
        let kept = concat!(
            r#"{"effect":"reads","several":true,"#,
            r#""inputs":[{"key":"text","labels":{"fr":"Texte"}}],"#,
            r#""method":"GET","address":"https://api.example.com/search","body":"json","#,
            r#""sent":[{"place":"query","name":"q","value":{"input":"text"}}],"access":null,"#,
            r#""rows":[],"outputs":[{"key":"city","labels":{"fr":"Ville"},"path":["city"],"example":""}]}"#
        );
        let mut definition: Definition = serde_json::from_str(kept).unwrap();
        assert_eq!(serde_json::to_string(&definition).unwrap(), kept);
        let accepted = hex::encode(Sha256::digest(concat!(
            r#"["reads",[{"key":"text","labels":{"fr":"Texte"}}],"GET","#,
            r#""https://api.example.com/search","json","#,
            r#"[{"place":"query","name":"q","value":{"input":"text"}}],null]"#
        )));
        assert_eq!(definition.fingerprint().unwrap(), accepted);
        definition.inputs[0].required = true;
        definition.inputs[0].norm = Some("schemas.siret".to_owned());
        assert_eq!(definition.fingerprint().unwrap(), accepted);
        definition.inputs[0].input_type = InputType::Number;
        assert_ne!(definition.fingerprint().unwrap(), accepted);
    }
}

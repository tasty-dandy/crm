//! What a program does when it is called: the section `paths` of its contract.

use std::collections::HashSet;

use crm_kernel::services::Url;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    Model, Place, Reader, Shape, Source, Stop, Told, is_version, json_of, media_name, missing,
    version,
};
use crate::Reason;
use crate::document::Node;

/// In the same unit as that of the messages: these contracts are longer.
const MAX_WORK: usize = 64 * 1024 * 1024;
/// Those that a service can use.
const VERBS: [&str; 5] = ["get", "post", "put", "patch", "delete"];
/// Of the sites that one contract can name.
const MAX_SITES: usize = 50;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Calls {
    pub title: Option<String>,
    pub version: Option<String>,
    /// The sites that can be called, without any `/` at the end.
    pub sites: Vec<String>,
    /// In the order of the contract.
    pub methods: Vec<Operation>,
    /// Those that the methods lead to. None when only the names were asked for.
    pub models: Vec<Model>,
}

/// One thing that can be asked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "ContractOperation")]
pub struct Operation {
    /// What a service keeps to find it again: `POST /messages`.
    pub key: String,
    /// `POST`
    pub verb: String,
    /// `/messages/{id}`
    pub path: String,
    pub summary: Option<String>,
    pub documentation: Option<String>,
    /// The site says not to use it any more.
    pub deprecated: bool,
    pub parameters: Vec<Parameter>,
    pub body: Option<Body>,
    /// When all goes well.
    pub answer: Option<Answer>,
    pub access: Option<Access>,
    /// It is not on the same site as the others.
    pub site: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "ContractParameter")]
pub struct Parameter {
    pub place: ParameterPlace,
    pub name: String,
    pub required: bool,
    pub documentation: Option<String>,
    pub shape: Shape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ContractParameterPlace")]
pub enum ParameterPlace {
    Path,
    Query,
    Header,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "ContractBody")]
pub struct Body {
    pub required: bool,
    pub writing: Writing,
    /// As the contract names it: `application/json`.
    pub media: String,
    pub shape: Option<Shape>,
}

/// How a body is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ContractWriting")]
pub enum Writing {
    Json,
    Form,
    /// Not known here, such as a file.
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "ContractAnswer")]
pub struct Answer {
    /// `200`, `2XX` or `default`.
    pub status: String,
    pub documentation: Option<String>,
    /// `null`: no JSON comes back, or the contract does not say what is in it.
    pub shape: Option<Shape>,
}

/// What a site asks to let someone in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "ContractAccess")]
pub struct Access {
    pub place: KeyPlace,
    /// It answers without it too.
    pub optional: bool,
}

/// Where the key goes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "place", rename_all = "snake_case")]
#[ts(export, rename = "ContractKeyPlace")]
pub enum KeyPlace {
    /// `Authorization: Bearer …`
    Bearer,
    /// `Authorization: Basic …`, of a name and a password: `name:password`.
    Basic,
    Header {
        name: String,
    },
    Query {
        name: String,
    },
    /// A way that the CRM does not know.
    Unknown {
        name: String,
    },
}

/// How much is told of each method.
#[derive(Clone, Copy)]
enum What<'k> {
    All,
    /// What a list shows of them.
    Names,
    /// Only one.
    One(&'k str),
}

impl Told for Calls {
    /// Some have hundreds of methods.
    const MAX_SIZE: usize = 3 * 1024 * 1024;

    fn read(sources: &[Source]) -> Result<Self, Stop> {
        read(sources, What::All)
    }
}

/// Without what the methods ask for and answer: much faster.
pub fn names(sources: &[Source]) -> Result<Calls, Stop> {
    read(sources, What::Names)
}

/// Only this method, if the contract still has it.
pub fn one(sources: &[Source], key: &str) -> Result<Calls, Stop> {
    read(sources, What::One(key))
}

fn read(sources: &[Source], what: What<'_>) -> Result<Calls, Stop> {
    let main = sources.first().ok_or(Reason::ContractWithoutMethod)?;
    let found = version(&main.content);
    let is_known = |found: &str| is_version(found, "3.1") || is_version(found, "3.0");
    if !found.as_deref().is_some_and(is_known) {
        return Err(Reason::CallsVersion { found }.into());
    }
    let top = Place::top(&main.content);
    let mut reader = Reader::new(sources, MAX_WORK);
    let mut calls = Calls {
        sites: sites(&main.content, main.address.as_ref()),
        ..Calls::default()
    };
    if let Some(info) = main.content.get("info") {
        calls.title = reader.told(info.text("title"))?;
        calls.version = match info.get("version") {
            // `version: 2.1`, without quotes.
            Some(Node::Number(number)) => Some(number.to_string()),
            _ => reader.told(info.text("version"))?,
        };
    }
    let paths = top.at("paths");
    let names = main.content.map("paths").into_iter().flatten();
    for (path, _) in names.filter(|(path, _)| path.starts_with('/')) {
        let place = paths.as_ref().and_then(|paths| paths.at(path));
        let item = reader.follow(place.ok_or_else(|| missing(path))?)?;
        for verb in VERBS {
            let Some(place) = item.at(verb) else { continue };
            let key = format!("{} {path}", verb.to_uppercase());
            if matches!(what, What::One(wanted) if wanted != key) {
                continue;
            }
            let of = Of {
                path,
                item: &item,
                main,
            };
            let method = reader.operation(key, of, &place, !matches!(what, What::Names))?;
            calls.methods.push(method);
        }
    }
    if calls.methods.is_empty() && !matches!(what, What::One(_)) {
        return Err(Reason::ContractWithoutMethod.into());
    }
    reader.read_models()?;
    calls.models = reader.found.into_values().collect();
    Ok(calls)
}

/// The sites that are told there, as whole addresses. One that only someone else could
/// complete is left out.
fn sites(node: &Node, address: Option<&Url>) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    let servers = node.list("servers");
    let told = servers.iter().take(MAX_SITES).filter_map(|server| {
        let mut url = server.text("url")?.trim().to_owned();
        for (name, variable) in server.map("variables").into_iter().flatten() {
            let usual = match variable.get("default") {
                Some(Node::Text(text)) => text.clone(),
                Some(Node::Number(number)) => number.to_string(),
                _ => continue,
            };
            url = url.replace(&format!("{{{name}}}"), &usual);
        }
        site(&url, address)
    });
    for site in told {
        if !all.contains(&site) {
            all.push(site);
        }
    }
    // Without any, it is the one that publishes the contract.
    if servers.is_empty() {
        all.extend(site("/", address));
    }
    all
}

fn site(written: &str, address: Option<&Url>) -> Option<String> {
    if written.contains(['{', '}', '?', '#']) {
        return None;
    }
    let url = match address {
        Some(address) => address.join(written),
        None => Url::parse(written),
    };
    let url = url.ok()?;
    let plain = url.username().is_empty() && url.password().is_none();
    if !plain || url.host_str().is_none() || !matches!(url.scheme(), "https" | "http") {
        return None;
    }
    Some(url.as_str().trim_end_matches('/').to_owned())
}

/// Where a method is in its contract.
struct Of<'p, 'a> {
    path: &'p str,
    item: &'p Place<'a>,
    main: &'a Source,
}

impl<'a> Reader<'a> {
    fn operation(
        &mut self,
        key: String,
        of: Of<'_, 'a>,
        place: &Place<'a>,
        whole: bool,
    ) -> Result<Operation, Stop> {
        let Of { path, item, main } = of;
        self.spend(key.len())?;
        let text = |name| place.node.text(name).or_else(|| item.node.text(name));
        let (summary, documentation) = (text("summary"), text("description"));
        let own = [place.node, item.node].into_iter();
        let site = (own
            .map(|node| sites_of(node, main))
            .find(|all| !all.is_empty()))
        .and_then(|all| all.into_iter().next());
        let verb = key.split(' ').next().unwrap_or_default().to_owned();
        let mut told = Operation {
            verb,
            path: path.to_owned(),
            summary: self.told(summary)?,
            documentation: self.told(documentation.filter(|long| Some(*long) != summary))?,
            deprecated: place.node.get("deprecated") == Some(&Node::Bool(true)),
            parameters: Vec::new(),
            body: None,
            answer: None,
            access: self.access(place.node, &main.content)?,
            site,
            key,
        };
        if whole {
            told.parameters = self.parameters(item, place, path)?;
            told.body = self.body(place)?;
            told.answer = self.answer(place)?;
        }
        Ok(told)
    }

    /// Where each one is described. Those of the method take the place of those of its path.
    pub(super) fn places_of(
        &mut self,
        item: &Place<'a>,
        place: &Place<'a>,
    ) -> Result<IndexMap<(ParameterPlace, String), Place<'a>>, Stop> {
        let mut all = IndexMap::new();
        let mut places = item.items("parameters");
        places.extend(place.items("parameters"));
        for place in places {
            let place = self.follow(place)?;
            let node = place.node;
            let (Some(name), Some(written)) = (node.text("name"), node.text("in")) else {
                continue;
            };
            let to = match written {
                "path" => ParameterPlace::Path,
                "query" => ParameterPlace::Query,
                // The CRM writes these itself.
                "header" if !is_own_header(name) => ParameterPlace::Header,
                _ => continue,
            };
            self.spend(name.len())?;
            all.insert((to, name.to_owned()), place);
        }
        Ok(all)
    }

    fn parameters(
        &mut self,
        item: &Place<'a>,
        place: &Place<'a>,
        path: &str,
    ) -> Result<Vec<Parameter>, Stop> {
        let mut all: IndexMap<(ParameterPlace, String), Parameter> = IndexMap::new();
        for ((to, name), place) in self.places_of(item, place)? {
            let parameter = Parameter {
                place: to,
                name: self.told(Some(&name))?.unwrap_or_default(),
                required: is_required(to, &place),
                documentation: self.told(place.node.text("description"))?,
                shape: match schema_of(&place) {
                    Some(schema) => self.shape(schema)?,
                    None => Shape::default(),
                },
            };
            all.insert((to, name), parameter);
        }
        // Some forget to describe a part of the address.
        for name in parts_of(path) {
            self.spend(name.len())?;
            let key = (ParameterPlace::Path, name.to_owned());
            all.entry(key).or_insert_with(|| Parameter {
                place: ParameterPlace::Path,
                name: name.to_owned(),
                required: true,
                documentation: None,
                shape: Shape::default(),
            });
        }
        Ok(all.into_values().collect())
    }

    /// Its body, and the way to write it that the CRM uses.
    pub(super) fn media_of(
        &mut self,
        place: &Place<'a>,
    ) -> Result<Option<(Place<'a>, Writing)>, Stop> {
        let Some(content) = place.at("content") else {
            return Ok(None);
        };
        let Node::Map(types) = content.node else {
            return Ok(None);
        };
        let form = |name: &&String| media_name(name) == "application/x-www-form-urlencoded";
        let (media, writing) = match (json_of(&content), types.keys().find(form)) {
            (Some(json), _) => (Some(json), Writing::Json),
            (None, Some(form)) => (content.at(form), Writing::Form),
            (None, None) => {
                let first = types.keys().next().and_then(|name| content.at(name));
                (first, Writing::Other)
            }
        };
        Ok(media.map(|media| (media, writing)))
    }

    fn body(&mut self, place: &Place<'a>) -> Result<Option<Body>, Stop> {
        let Some(body) = place.at("requestBody") else {
            return Ok(None);
        };
        let body = self.follow(body)?;
        let Some((media, writing)) = self.media_of(&body)? else {
            return Ok(None);
        };
        let name = media.path.rsplit('/').next().unwrap_or_default();
        let name = name.replace("~1", "/").replace("~0", "~");
        let schema = self.follow(media)?.at("schema");
        Ok(Some(Body {
            required: body.node.get("required") == Some(&Node::Bool(true)),
            writing,
            media: name,
            shape: schema.map(|schema| self.shape(schema)).transpose()?,
        }))
    }

    /// The answer when all goes well, with its place among the others.
    pub(super) fn good_answer(
        &mut self,
        place: &Place<'a>,
    ) -> Result<Option<(String, Place<'a>)>, Stop> {
        let (Some(all), Some(names)) = (place.at("responses"), place.node.map("responses")) else {
            return Ok(None);
        };
        let good = names.keys().find(|status| status.starts_with('2'));
        let good = good.or_else(|| names.keys().find(|status| *status == "default"));
        let Some(status) = good else { return Ok(None) };
        let answer = all.at(status).ok_or_else(|| missing(status))?;
        Ok(Some((status.clone(), self.follow(answer)?)))
    }

    fn answer(&mut self, place: &Place<'a>) -> Result<Option<Answer>, Stop> {
        let Some((status, answer)) = self.good_answer(place)? else {
            return Ok(None);
        };
        let media = answer.at("content").and_then(|content| json_of(&content));
        let schema = match media {
            Some(media) => self.follow(media)?.at("schema"),
            None => None,
        };
        Ok(Some(Answer {
            status,
            documentation: self.told(answer.node.text("description"))?,
            shape: schema.map(|schema| self.shape(schema)).transpose()?,
        }))
    }

    /// Any of the ways that are told is enough: the first that the CRM knows is used.
    fn access(&mut self, operation: &Node, main: &'a Node) -> Result<Option<Access>, Stop> {
        let asked = match operation.get("security") {
            Some(Node::List(asked)) => asked,
            _ => main.list("security"),
        };
        let mut optional = false;
        let mut other = None;
        for way in asked {
            let Node::Map(schemes) = way else { continue };
            let Some((name, _)) = schemes.first() else {
                optional = true;
                continue;
            };
            self.spend(name.len())?;
            let known = match schemes.len() {
                1 => self.key_place(name, main)?,
                // Several keys at the same time.
                _ => None,
            };
            match known {
                Some(place) => {
                    optional |= asked.iter().any(is_nothing);
                    return Ok(Some(Access { place, optional }));
                }
                None => other = other.or_else(|| Some(name.clone())),
            }
        }
        Ok(other.map(|name| Access {
            place: KeyPlace::Unknown { name },
            optional,
        }))
    }

    fn key_place(&mut self, name: &str, main: &'a Node) -> Result<Option<KeyPlace>, Stop> {
        let all = Place::top(main)
            .at("components")
            .and_then(|parts| parts.at("securitySchemes"));
        let Some(scheme) = all.and_then(|all| all.at(name)) else {
            return Ok(None);
        };
        let node = self.follow(scheme)?.node;
        let text = |key| node.text(key).unwrap_or_default();
        let named = text("name").to_owned();
        let http = text("scheme").to_ascii_lowercase();
        Ok(match (text("type"), text("in"), http.as_str()) {
            ("http", _, "bearer") => Some(KeyPlace::Bearer),
            ("http", _, "basic") => Some(KeyPlace::Basic),
            // What they give in the end goes there.
            ("oauth2" | "openIdConnect", ..) => Some(KeyPlace::Bearer),
            ("apiKey", "header", _) if !named.is_empty() => Some(KeyPlace::Header { name: named }),
            ("apiKey", "query", _) if !named.is_empty() => Some(KeyPlace::Query { name: named }),
            _ => None,
        })
    }
}

/// An address without one of its parts leads nowhere.
pub(super) fn is_required(to: ParameterPlace, place: &Place<'_>) -> bool {
    to == ParameterPlace::Path || place.node.get("required") == Some(&Node::Bool(true))
}

/// Of a parameter, that can also be described like a body.
pub(super) fn schema_of<'a>(place: &Place<'a>) -> Option<Place<'a>> {
    place.at("schema").or_else(|| {
        let content = place.at("content")?;
        json_of(&content)?.at("schema")
    })
}

/// A method in its contract, after what is common to those of its path.
pub(super) fn placed<'a>(
    reader: &mut Reader<'a>,
    sources: &'a [Source],
    key: &str,
) -> Result<Option<(Place<'a>, Place<'a>)>, Stop> {
    let (Some(main), Some((verb, path))) = (sources.first(), key.split_once(' ')) else {
        return Ok(None);
    };
    let paths = Place::top(&main.content).at("paths");
    let Some(item) = paths.and_then(|paths| paths.at(path)) else {
        return Ok(None);
    };
    let item = reader.follow(item)?;
    let verb = verb.to_ascii_lowercase();
    let known = VERBS.contains(&verb.as_str());
    let place = item.at(&verb).filter(|_| known);
    Ok(place.map(|place| (item, place)))
}

fn sites_of(node: &Node, main: &Source) -> Vec<String> {
    match node.list("servers") {
        [] => Vec::new(),
        _ => sites(node, main.address.as_ref()),
    }
}

fn is_nothing(way: &Node) -> bool {
    matches!(way, Node::Map(schemes) if schemes.is_empty())
}

/// OpenAPI says not to look at them among the parameters.
fn is_own_header(name: &str) -> bool {
    ["accept", "content-type", "authorization"].contains(&name.to_ascii_lowercase().as_str())
}

/// `id` and `line` for `/orders/{id}/lines/{line}`.
pub fn parts_of(path: &str) -> impl Iterator<Item = &str> {
    let parts = path.split('{').skip(1);
    parts.filter_map(|part| part.split_once('}').map(|(name, _)| name))
}

impl Calls {
    pub fn method(&self, key: &str) -> Option<&Operation> {
        self.methods.iter().find(|method| method.key == key)
    }

    /// The methods that are not the same in another reading of this contract: those that
    /// ask for something else, answer something else, are new or are gone. Their words
    /// for people do not count, nor do their examples.
    pub fn changes(&self, after: &Self) -> Vec<Change> {
        let (before, after) = (self.without_words(), after.without_words());
        let models = |calls: &Self| -> IndexMap<String, Model> {
            let models = calls.models.iter();
            models
                .map(|model| (model.key.clone(), model.clone()))
                .collect()
        };
        let (old, new) = (models(&before), models(&after));
        let keys: HashSet<&String> = old.keys().chain(new.keys()).collect();
        let altered: HashSet<&String> = (keys.into_iter())
            .filter(|key| old.get(*key) != new.get(*key))
            .collect();
        let mut changes = Vec::new();
        for method in &before.methods {
            let what = match after.method(&method.key) {
                None => ChangeKind::Gone,
                Some(now) if now != method => ChangeKind::Changed,
                Some(now) if leads_to(method, &old, &altered) || leads_to(now, &new, &altered) => {
                    ChangeKind::Changed
                }
                Some(_) => continue,
            };
            changes.push(Change {
                method: method.key.clone(),
                what,
            });
        }
        let new = after.methods.iter();
        let new = new.filter(|method| before.method(&method.key).is_none());
        changes.extend(new.map(|method| Change {
            method: method.key.clone(),
            what: ChangeKind::New,
        }));
        changes
    }

    fn without_words(&self) -> Self {
        let mut plain = self.clone();
        for method in &mut plain.methods {
            method.summary = None;
            method.documentation = None;
            method.deprecated = false;
            for parameter in &mut method.parameters {
                parameter.documentation = None;
                parameter.shape.example = None;
            }
            if let Some(answer) = &mut method.answer {
                answer.documentation = None;
            }
            let body = method.body.as_mut().and_then(|body| body.shape.as_mut());
            let answer = (method.answer.as_mut()).and_then(|answer| answer.shape.as_mut());
            for shape in body.into_iter().chain(answer) {
                shape.example = None;
            }
        }
        for model in &mut plain.models {
            model.documentation = None;
            model.name = None;
            for field in &mut model.fields {
                field.documentation = None;
                field.shape.example = None;
            }
        }
        plain
    }
}

/// Of a method, in another reading of its contract.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "ContractChange")]
pub struct Change {
    pub method: String,
    pub what: ChangeKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ContractChangeKind")]
pub enum ChangeKind {
    New,
    Changed,
    Gone,
}

fn leads_to(
    method: &Operation,
    models: &IndexMap<String, Model>,
    altered: &HashSet<&String>,
) -> bool {
    let parameters = method.parameters.iter().map(|parameter| &parameter.shape);
    let body = method.body.iter().filter_map(|body| body.shape.as_ref());
    let answer = (method.answer.iter()).filter_map(|answer| answer.shape.as_ref());
    let shapes = parameters.chain(body).chain(answer);
    let mut waiting: Vec<&String> = shapes.flat_map(|shape| &shape.models).collect();
    let mut seen = HashSet::new();
    while let Some(key) = waiting.pop() {
        if altered.contains(key) {
            return true;
        }
        if let Some(model) = models.get(key).filter(|_| seen.insert(key)) {
            waiting.extend(&model.parts);
            waiting.extend(model.fields.iter().flat_map(|field| &field.shape.models));
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document;

    const MESSAGING: &str = r##"
openapi: 3.0.3
info: { title: Messagerie, version: 2.1 }
servers:
  - url: https://{region}.example.com/v2/
    variables: { region: { default: eu, enum: [eu, us] } }
  - url: /v2
  - url: https://test.example.com/v2
security: [{ key: [] }]
paths:
  /messages/{id}:
    parameters:
      - { name: id, in: path, required: true, schema: { type: string } }
      - { name: lang, in: query, schema: { type: string } }
    get:
      summary: Lire un message
      security: [{}, { token: [] }]
      parameters:
        - { name: lang, in: query, required: true, schema: { type: integer } }
        - { name: Accept, in: header, schema: { type: string } }
        - { name: X-Team, in: header, schema: { type: string } }
      responses:
        404: { description: Perdu }
        200:
          description: Le message
          content: { application/json: { schema: { $ref: "#/components/schemas/Message" } } }
    head: {}
  /messages:
    post:
      summary: Envoyer un message
      requestBody:
        required: true
        content:
          application/json: { schema: { $ref: "#/components/schemas/Message" } }
      responses: { default: { description: Parti } }
  /files:
    servers: [{ url: https://files.example.com }]
    post:
      deprecated: true
      security: [{ key: [], token: [] }]
      requestBody: { content: { multipart/form-data: { schema: { type: object } } } }
  /lists/{list}:
    delete: { security: [] }
components:
  securitySchemes:
    key: { type: apiKey, in: header, name: X-Api-Key }
    token: { type: http, scheme: Bearer }
  schemas:
    Message:
      type: object
      required: [to]
      properties:
        to: { type: string }
        subject: { type: string, nullable: true }
"##;

    fn sources(text: &str, address: Option<&str>) -> Vec<Source> {
        let mut sources = vec![Source {
            address: address.map(|address| Url::parse(address).unwrap()),
            content: document::read(text).unwrap(),
        }];
        crate::old::renew(&mut sources);
        sources
    }

    fn told(text: &str) -> Calls {
        Calls::read(&sources(text, Some("https://docs.example.com/api.yaml"))).unwrap()
    }

    fn refused(text: &str) -> Reason {
        match Calls::read(&sources(text, None)) {
            Err(Stop::Refused(reason)) => reason,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_contract_tells_what_can_be_called() {
        let calls = told(MESSAGING);
        assert_eq!(calls.title.as_deref(), Some("Messagerie"));
        assert_eq!(calls.version.as_deref(), Some("2.1"));
        assert_eq!(
            calls.sites,
            [
                "https://eu.example.com/v2",
                "https://docs.example.com/v2",
                "https://test.example.com/v2",
            ]
        );
        let keys: Vec<_> = (calls.methods.iter())
            .map(|method| method.key.as_str())
            .collect();
        assert_eq!(
            keys,
            [
                "GET /messages/{id}",
                "POST /messages",
                "POST /files",
                "DELETE /lists/{list}"
            ]
        );

        let read = &calls.methods[0];
        let parameters: Vec<_> = (read.parameters.iter())
            .map(|one| (one.place, one.name.as_str(), one.required))
            .collect();
        assert_eq!(
            parameters,
            [
                (ParameterPlace::Path, "id", true),
                (ParameterPlace::Query, "lang", true),
                (ParameterPlace::Header, "X-Team", false),
            ]
        );
        let bearer = Access {
            place: KeyPlace::Bearer,
            optional: true,
        };
        assert_eq!(read.access, Some(bearer));
        let answer = read.answer.as_ref().unwrap();
        assert_eq!(answer.status, "200");
        let message = "#/components/schemas/Message";
        assert_eq!(answer.shape.as_ref().unwrap().models, [message]);

        let send = &calls.methods[1];
        let body = send.body.as_ref().unwrap();
        assert_eq!(
            (body.required, body.writing, body.media.as_str()),
            (true, Writing::Json, "application/json")
        );
        let key = KeyPlace::Header {
            name: "X-Api-Key".to_owned(),
        };
        assert_eq!(send.access.as_ref().unwrap().place, key);
        assert_eq!(send.site, None);

        let file = &calls.methods[2];
        assert!(file.deprecated);
        assert_eq!(file.body.as_ref().unwrap().writing, Writing::Other);
        assert_eq!(file.site.as_deref(), Some("https://files.example.com"));
        let unknown = matches!(
            file.access.as_ref().unwrap().place,
            KeyPlace::Unknown { .. }
        );
        assert!(unknown);

        // Nobody described the part of its address.
        let delete = &calls.methods[3];
        assert_eq!(delete.parameters[0].name, "list");
        assert_eq!(delete.access, None);

        assert_eq!(calls.models.len(), 1);
        assert!(calls.models[0].fields[1].shape.nullable);
    }

    #[test]
    fn less_is_told_when_less_is_asked() {
        let sources = sources(MESSAGING, None);
        let calls = names(&sources).unwrap();
        assert_eq!((calls.methods.len(), calls.models.len()), (4, 0));
        assert_eq!(calls.methods[0].summary.as_deref(), Some("Lire un message"));
        // What is next to nothing cannot be found.
        assert_eq!(calls.sites.len(), 2);
        let calls = one(&sources, "POST /messages").unwrap();
        assert_eq!((calls.methods.len(), calls.models.len()), (1, 1));
        assert_eq!(one(&sources, "POST /none").unwrap().methods, []);
    }

    #[test]
    fn what_cannot_be_called_is_refused() {
        let version = |found: Option<&str>| Reason::CallsVersion {
            found: found.map(str::to_owned),
        };
        assert_eq!(refused("hello"), version(None));
        assert_eq!(refused("swagger: '2.0'"), version(Some("2.0")));
        for none in [
            "openapi: 3.0",
            "openapi: 3.1.0\nwebhooks: { a: {} }",
            "openapi: 3.0.1\npaths: { /a: { head: {} } }",
        ] {
            assert_eq!(refused(none), Reason::ContractWithoutMethod, "{none}");
        }
        let lost = "openapi: 3.1.0\npaths: { /a: { get: { parameters: [{ $ref: '#/b' }] } } }";
        let part = Reason::ContractPartMissing {
            part: "#/b".to_owned(),
        };
        assert_eq!(refused(lost), part);
    }

    #[test]
    fn a_site_that_is_not_told_is_that_of_the_contract() {
        let text = "openapi: 3.1.0\npaths: { /a: { get: {} } }";
        assert_eq!(told(text).sites, ["https://docs.example.com"]);
        assert_eq!(
            Calls::read(&sources(text, None)).unwrap().sites,
            [""; 0] as [&str; 0]
        );
        let hidden = format!("{text}\nservers: [{{ url: 'https://me:pass@a.example.com' }}]");
        assert!(told(&hidden).sites.is_empty());
    }

    #[test]
    fn what_changes_is_told_by_method() {
        let before = told(MESSAGING);
        let changes = |text: &str| {
            let changes = before.changes(&told(text)).into_iter();
            changes
                .map(|change| format!("{:?} {}", change.what, change.method))
                .collect::<Vec<_>>()
        };
        assert_eq!(changes(MESSAGING), [""; 0]);
        // Only words.
        let words = MESSAGING.replace("Lire un message", "Relire un message");
        assert_eq!(changes(&words), [""; 0]);
        // Through what they share.
        let model = MESSAGING.replace("required: [to]", "required: [to, subject]");
        assert_eq!(
            changes(&model),
            ["Changed GET /messages/{id}", "Changed POST /messages"]
        );
        let moved = MESSAGING.replace("  /files:", "  /documents:");
        assert_eq!(changes(&moved), ["Gone POST /files", "New POST /documents"]);
    }
}

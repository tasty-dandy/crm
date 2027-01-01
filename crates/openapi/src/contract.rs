//! What a contract says: its methods, and the models that they send.
//!
//! Each model is told once, with the properties that lead to others: what contains
//! itself has no end, and what many methods share would be told as many times. Who shows
//! it goes as deep as it wants.

pub mod calls;
pub mod check;
pub mod compare;
pub mod personal;
pub mod sample;

use std::collections::{HashMap, HashSet, VecDeque};

use crm_kernel::events::FIELDS;
use crm_kernel::services::Url;
use indexmap::{IndexMap, IndexSet};
use serde::Serialize;
use serde_json::{Value, json};
use ts_rs::TS;

use crate::Reason;
use crate::document::Node;

/// Bytes of what is told, with a few more for each step taken to tell it. A small
/// contract can lead to the same things in many ways.
const MAX_WORK: usize = 8 * 1024 * 1024;
const STEP: usize = 32;
/// Of a reference that leads to a reference.
const MAX_LEAPS: usize = 32;
/// Characters of an example: a longer one teaches nothing more.
const MAX_EXAMPLE: usize = 200;
/// The same for the version that it gives itself.
pub const MAX_VERSION: usize = 100;
/// The first that a method has is the one that is told.
const OPERATIONS: [&str; 6] = ["post", "put", "patch", "delete", "get", "query"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[ts(export, rename = "WebhookContract")]
pub struct Contract {
    pub title: Option<String>,
    /// The one that it gives itself: `4.2.0`.
    pub version: Option<String>,
    /// In the order of the contract.
    pub methods: Vec<Method>,
    pub models: Vec<Model>,
    /// Properties at the top of a message that have the name of a field of the CRM.
    pub reserved: Vec<Reserved>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "WebhookMethod")]
pub struct Method {
    pub name: String,
    pub documentation: Option<String>,
    /// `null`: the contract describes no JSON for it.
    pub body: Option<Shape>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "WebhookReserved")]
pub struct Reserved {
    pub method: String,
    pub field: String,
}

/// What a value is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "ContractShape")]
pub struct Shape {
    /// What it is in, from the outside: a list of lists has two.
    pub wraps: Vec<Wrap>,
    /// Several if it can be one or another. None if the contract does not say.
    pub kinds: Vec<Kind>,
    /// Of a text: `email`, `date-time`… as the contract says it.
    pub format: Option<String>,
    /// It can be `null` too.
    pub nullable: bool,
    /// Keys of the models that an object can have.
    pub models: Vec<String>,
    /// A value that it can have, if the contract gives one: a text, a number, yes or no.
    /// Of what is inside, for a list.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub example: Option<Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ContractWrap")]
pub enum Wrap {
    List,
    /// An object whose names are free, all of the same shape.
    Map,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ContractKind")]
pub enum Kind {
    Text,
    Number,
    Integer,
    Boolean,
    Object,
    List,
}

/// An object that the contract describes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "ContractModel")]
pub struct Model {
    /// Where it is in the contract. The marks are kept under it.
    pub key: String,
    /// `null`: the contract gives it none.
    pub name: Option<String>,
    pub documentation: Option<String>,
    pub fields: Vec<Field>,
    /// Keys of other models whose properties it has too.
    pub parts: Vec<String>,
    /// Properties of its parts that are required here.
    pub requires: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "ContractField")]
pub struct Field {
    pub key: String,
    pub required: bool,
    pub documentation: Option<String>,
    pub shape: Shape,
}

/// A file of the contract, read. The first is the contract itself.
pub struct Source {
    /// `None` for a file that someone gave: nothing can be next to it.
    pub address: Option<Url>,
    pub content: Node,
}

/// Why a contract is not told.
#[derive(Debug, PartialEq)]
pub enum Stop {
    /// It leads to a file that is not there yet.
    Missing(Url),
    Refused(Reason),
}

impl From<Reason> for Stop {
    fn from(reason: Reason) -> Self {
        Self::Refused(reason)
    }
}

/// What is told of a contract, from its files.
pub trait Told: Sized + Send + 'static {
    /// Bytes of the contract, with all its files.
    const MAX_SIZE: usize;

    fn read(sources: &[Source]) -> Result<Self, Stop>;
}

impl Told for Contract {
    const MAX_SIZE: usize = 1024 * 1024;

    fn read(sources: &[Source]) -> Result<Self, Stop> {
        read(sources)
    }
}

pub fn read(sources: &[Source]) -> Result<Contract, Stop> {
    let Some(main) = sources.first() else {
        return Err(Reason::ContractWithoutWebhook.into());
    };
    let version = version(&main.content);
    if !version.as_deref().is_some_and(|it| is_version(it, "3.1")) {
        return Err(Reason::ContractVersion { found: version }.into());
    }
    let webhooks = main.content.map("webhooks");
    let webhooks = webhooks
        .filter(|all| !all.is_empty())
        .ok_or(Reason::ContractWithoutWebhook)?;
    let mut reader = Reader::new(sources, MAX_WORK);
    let top = Place::top(&main.content);
    let all = top
        .child("webhooks", &main.content)
        .ok_or(missing("#/webhooks"))?;
    let mut methods = Vec::with_capacity(webhooks.len());
    for name in webhooks.keys() {
        let place = all.child(name, all.node).ok_or(missing(name))?;
        methods.push(reader.method(name, place)?);
    }
    reader.read_models()?;
    let info = main.content.get("info");
    let title = info.and_then(|info| info.text("title"));
    let version = match info.and_then(|info| info.get("version")) {
        Some(Node::Text(text)) => Some(text.trim().chars().take(MAX_VERSION).collect()),
        // `version: 4`, without quotes.
        Some(Node::Number(number)) => Some(number.to_string()),
        _ => None,
    };
    let reserved = reserved(&methods, &reader.found);
    Ok(Contract {
        title: title.map(str::to_owned),
        version: version.filter(|version: &String| !version.is_empty()),
        methods,
        models: reader.found.into_values().collect(),
        reserved,
    })
}

/// The one that a contract says it has.
fn version(contract: &Node) -> Option<String> {
    let version = |key| match contract.get(key) {
        Some(Node::Text(text)) => Some(text.chars().take(20).collect()),
        // `openapi: 3.1`, without quotes.
        Some(Node::Number(number)) => Some(number.to_string()),
        _ => None,
    };
    version("openapi").or_else(|| version("swagger"))
}

fn is_version(found: &str, wanted: &str) -> bool {
    let rest = found.strip_prefix(wanted);
    // `openapi: 3.0`, without quotes, is the number 3.
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        || wanted == "3.0" && found == "3"
}

/// One that [`crate::old`] has to turn into the version that is read.
pub fn is_old(contract: &Node) -> bool {
    version(contract).is_some_and(|found| is_version(&found, "3.0"))
}

fn missing(part: &str) -> Reason {
    Reason::ContractPartMissing {
        part: part.chars().take(200).collect(),
    }
}

/// The first simple value that the contract gives for this, if it does.
fn example(node: &Node) -> Option<Value> {
    let simple = |node: &Node| match node {
        Node::Text(text) if text.chars().nth(MAX_EXAMPLE).is_none() => Some(json!(text)),
        Node::Number(number) if number.fract() == 0.0 && number.abs() < 1e15 => {
            Some(json!(*number as i64))
        }
        Node::Number(number) => Some(json!(number)),
        Node::Bool(value) => Some(json!(value)),
        _ => None,
    };
    let one = |key| node.get(key).and_then(simple);
    let first = |key| node.list(key).iter().find_map(simple);
    one("const")
        .or_else(|| one("example"))
        .or_else(|| first("examples"))
        .or_else(|| one("default"))
        .or_else(|| first("enum"))
}

/// At the top of a message only: what the CRM adds goes there.
fn reserved(methods: &[Method], models: &IndexMap<String, Model>) -> Vec<Reserved> {
    let mut all = Vec::new();
    for method in methods {
        let body = method.body.iter().filter(|body| body.wraps.is_empty());
        let mut waiting: Vec<&String> = body.flat_map(|body| &body.models).collect();
        let mut seen = HashSet::new();
        let mut names = IndexSet::new();
        while let Some(key) = waiting.pop() {
            if let Some(model) = models.get(key).filter(|_| seen.insert(key)) {
                let keys = model.fields.iter().map(|field| field.key.as_str());
                names.extend(keys.filter(|key| FIELDS.contains(key)));
                waiting.extend(&model.parts);
            }
        }
        all.extend(names.into_iter().map(|field| Reserved {
            method: method.name.clone(),
            field: field.to_owned(),
        }));
    }
    all
}

/// A part of a file, and how to find it again.
#[derive(Clone)]
struct Place<'a> {
    file: usize,
    /// `/components/schemas/Client`
    path: String,
    node: &'a Node,
}

impl<'a> Place<'a> {
    fn top(node: &'a Node) -> Self {
        Self {
            file: 0,
            path: String::new(),
            node,
        }
    }

    /// `of`: this place, or what it has.
    fn child(&self, name: &str, of: &'a Node) -> Option<Self> {
        let node = of.get(name)?;
        let mut path = String::with_capacity(self.path.len() + name.len() + 1);
        path.push_str(&self.path);
        path.push('/');
        path.push_str(&name.replace('~', "~0").replace('/', "~1"));
        Some(Self {
            path,
            node,
            ..*self
        })
    }

    fn at(&self, name: &str) -> Option<Self> {
        self.child(name, self.node)
    }

    fn items(&self, name: &str) -> Vec<Self> {
        let items = self.node.list(name).iter().enumerate();
        let place = |(rank, node)| Self {
            file: self.file,
            path: format!("{}/{name}/{rank}", self.path),
            node,
        };
        items.map(place).collect()
    }

    /// The name that the contract gives it, if it is where the models are.
    fn name(&self) -> Option<String> {
        let own = self.path.strip_prefix("/components/schemas/");
        let own = own.filter(|name| !name.contains('/'));
        own.map(|name| name.replace("~1", "/").replace("~0", "~"))
            .or_else(|| self.node.text("title").map(str::to_owned))
    }
}

struct Reader<'a> {
    sources: &'a [Source],
    left: usize,
    /// By their keys, in the order they are met. Empty until they are read.
    found: IndexMap<String, Model>,
    waiting: VecDeque<(String, Place<'a>)>,
    /// What is being told: a list of itself has no end.
    inside: Vec<(usize, String)>,
}

impl<'a> Reader<'a> {
    /// `left`: what it may take.
    fn new(sources: &'a [Source], left: usize) -> Self {
        Self {
            sources,
            left,
            found: IndexMap::new(),
            waiting: VecDeque::new(),
            inside: Vec::new(),
        }
    }

    /// All those that were met, and those that they lead to.
    fn read_models(&mut self) -> Result<(), Stop> {
        while let Some((key, place)) = self.waiting.pop_front() {
            let model = self.model(&key, &place)?;
            self.found.insert(key, model);
        }
        Ok(())
    }

    fn spend(&mut self, bytes: usize) -> Result<(), Stop> {
        let left = self.left.checked_sub(bytes + STEP);
        self.left = left.ok_or(Reason::ContractTooComplex)?;
        Ok(())
    }

    fn told(&mut self, text: Option<&str>) -> Result<Option<String>, Stop> {
        let text = text.map(str::trim).filter(|text| !text.is_empty());
        self.spend(text.map_or(0, str::len))?;
        Ok(text.map(str::to_owned))
    }

    fn key(&self, place: &Place) -> String {
        // The file that has the contract can move without any change to what it says.
        let address = (place.file > 0).then(|| self.sources[place.file].address.as_ref());
        match address.flatten() {
            Some(address) => format!("{address}#{}", place.path),
            None => format!("#{}", place.path),
        }
    }

    /// Where a reference leads, or the place itself.
    fn follow(&mut self, mut place: Place<'a>) -> Result<Place<'a>, Stop> {
        for _ in 0..MAX_LEAPS {
            let Some(reference) = place.node.text("$ref") else {
                return Ok(place);
            };
            self.spend(reference.len())?;
            place = self.target(&place, reference)?;
        }
        Err(missing(place.node.text("$ref").unwrap_or_default()).into())
    }

    fn target(&mut self, from: &Place<'a>, reference: &str) -> Result<Place<'a>, Stop> {
        let (address, path) = reference.split_once('#').unwrap_or((reference, ""));
        let file = if address.is_empty() {
            from.file
        } else {
            let base = self.sources[from.file].address.as_ref();
            let url = match base {
                Some(base) => base.join(address),
                None => Url::parse(address),
            };
            let mut url = url.map_err(|_| missing(reference))?;
            url.set_fragment(None);
            let known = |source: &Source| source.address.as_ref() == Some(&url);
            match self.sources.iter().position(known) {
                Some(file) => file,
                None => return Err(Stop::Missing(url)),
            }
        };
        let path = decoded(path).ok_or_else(|| missing(reference))?;
        let mut node = &self.sources[file].content;
        // A name alone, `#client`, would be an anchor: hardly anyone writes them.
        if !path.is_empty() && !path.starts_with('/') {
            return Err(missing(reference).into());
        }
        for token in path.split('/').skip(1) {
            let token = token.replace("~1", "/").replace("~0", "~");
            let next = match node {
                Node::List(items) => token.parse().ok().and_then(|rank: usize| items.get(rank)),
                _ => node.get(&token),
            };
            node = next.ok_or_else(|| missing(reference))?;
        }
        Ok(Place { file, path, node })
    }

    fn method(&mut self, name: &str, place: Place<'a>) -> Result<Method, Stop> {
        self.spend(name.len())?;
        let item = self.follow(place)?;
        let operation = OPERATIONS.iter().find_map(|name| item.at(name));
        let of = |place: &Place<'a>, what| place.node.text(what);
        let told = operation.iter().chain([&item]).find_map(|place| {
            match (of(place, "summary"), of(place, "description")) {
                (Some(short), Some(long)) if !long.contains(short) => {
                    Some(format!("{short}\n\n{long}"))
                }
                (short, long) => long.or(short).map(str::to_owned),
            }
        });
        let documentation = self.told(told.as_deref())?;
        let schema = self.schema_of(&item)?;
        Ok(Method {
            name: name.to_owned(),
            documentation,
            body: schema.map(|schema| self.shape(schema)).transpose()?,
        })
    }

    /// Where the contract tells what the messages of a method are, in JSON. `item`: its
    /// place among the webhooks, with no reference left.
    fn schema_of(&mut self, item: &Place<'a>) -> Result<Option<Place<'a>>, Stop> {
        let operation = OPERATIONS.iter().find_map(|name| item.at(name));
        let body = match operation.and_then(|operation| operation.at("requestBody")) {
            Some(body) => self.follow(body)?.at("content"),
            None => None,
        };
        let schema = body.and_then(|content| json_of(&content));
        Ok(match schema {
            Some(media) => self.follow(media)?.at("schema"),
            None => None,
        })
    }

    /// The model of this place, to be read later if it is new.
    fn meet(&mut self, place: Place<'a>) -> Result<String, Stop> {
        let key = self.key(&place);
        self.spend(key.len())?;
        if !self.found.contains_key(&key) {
            self.found.insert(key.clone(), Model::default());
            self.waiting.push_back((key.clone(), place));
        }
        Ok(key)
    }

    fn shape(&mut self, place: Place<'a>) -> Result<Shape, Stop> {
        self.spend(0)?;
        // What a property adds to what it refers to is for people, not for its shape.
        let place = match place.node.get("$ref") {
            Some(_) if !has_fields(place.node) => self.follow(place)?,
            _ => place,
        };
        let here = (place.file, place.path.clone());
        if self.inside.contains(&here) {
            return Ok(Shape::default());
        }
        self.inside.push(here);
        let shape = self.shape_of(&place);
        self.inside.pop();
        shape
    }

    fn shape_of(&mut self, place: &Place<'a>) -> Result<Shape, Stop> {
        let node = place.node;
        let mut shape = Shape {
            kinds: kinds(node),
            format: self.told(node.text("format"))?,
            nullable: types(node).contains(&"null"),
            example: example(node),
            ..Shape::default()
        };
        if let Some(Value::String(text)) = &shape.example {
            self.spend(text.len())?;
        }
        if has_fields(node) {
            if !shape.kinds.contains(&Kind::Object) {
                shape.kinds.push(Kind::Object);
            }
            shape.models.push(self.meet(place.clone())?);
            return Ok(shape);
        }
        // One of several, or the same as another with some words more.
        let mut others = Vec::new();
        for way in ["oneOf", "anyOf", "allOf"] {
            others.extend(place.items(way));
        }
        if !others.is_empty() {
            return self.any_of(shape, others);
        }
        if shape.kinds.len() > 1 {
            return Ok(shape);
        }
        let (wrap, inside) = match shape.kinds.first() {
            Some(Kind::List) => {
                let mut several = place.items("prefixItems");
                several.extend(place.at("items"));
                (Wrap::List, several)
            }
            Some(Kind::Object) => {
                let others = place.at("additionalProperties");
                let others = others.filter(|others| matches!(others.node, Node::Map(_)));
                (Wrap::Map, others.into_iter().collect())
            }
            _ => return Ok(shape),
        };
        if inside.is_empty() {
            return Ok(shape);
        }
        let inside = self.any_of(Shape::default(), inside)?;
        let mut wraps = vec![wrap];
        wraps.extend(inside.wraps);
        Ok(Shape {
            wraps,
            kinds: inside.kinds,
            format: inside.format,
            models: inside.models,
            nullable: shape.nullable,
            example: inside.example,
        })
    }

    /// `known`: what is said of all of them.
    fn any_of(&mut self, known: Shape, places: Vec<Place<'a>>) -> Result<Shape, Stop> {
        let mut nullable = known.nullable;
        let mut all = Vec::new();
        for place in places {
            let shape = self.shape(place)?;
            nullable |= shape.nullable;
            // Some only say that it can be empty, or how long it is.
            if shape.kinds.is_empty() && shape.wraps.is_empty() {
                continue;
            }
            all.push(shape);
        }
        let mut all = all.into_iter();
        let Some(mut first) = all.next() else {
            return Ok(Shape { nullable, ..known });
        };
        for shape in all {
            self.spend(STEP * shape.models.len())?;
            if shape.wraps != first.wraps {
                // A text or a list of them: what the list has is told by its models only.
                for side in [&mut first, &mut shape.clone()] {
                    if let Some(wrap) = side.wraps.first() {
                        side.kinds = vec![match wrap {
                            Wrap::List => Kind::List,
                            Wrap::Map => Kind::Object,
                        }];
                    }
                }
                let outer = shape.wraps.first().map(|wrap| match wrap {
                    Wrap::List => Kind::List,
                    Wrap::Map => Kind::Object,
                });
                first.wraps.clear();
                first.example = None;
                add(
                    &mut first.kinds,
                    outer.map_or(shape.kinds, |kind| vec![kind]),
                );
            } else {
                add(&mut first.kinds, shape.kinds);
            }
            if first.format != shape.format {
                first.format = None;
            }
            add(&mut first.models, shape.models);
        }
        first.nullable = nullable;
        first.format = first.format.or(known.format);
        first.example = known.example.or(first.example);
        Ok(first)
    }

    fn model(&mut self, key: &str, place: &Place<'a>) -> Result<Model, Stop> {
        let name = place.name();
        let mut model = Model {
            key: key.to_owned(),
            name: self.told(name.as_deref())?,
            documentation: self.told(place.node.text("description"))?,
            ..Model::default()
        };
        let mut required = HashSet::new();
        let mut fields = IndexMap::new();
        self.gather(place, &mut model.parts, &mut required, &mut fields, 0)?;
        for (key, mut field) in fields {
            field.required = required.remove(key.as_str());
            model.fields.push(field);
        }
        model.parts.retain(|part| part != key);
        // In the order of a name: nothing else puts them in one.
        model.requires = required.into_iter().map(str::to_owned).collect();
        model.requires.sort_unstable();
        Ok(model)
    }

    /// The properties of a model, with those of what it is made of. What has a name of
    /// its own stays apart: its marks are its own too.
    fn gather(
        &mut self,
        place: &Place<'a>,
        parts: &mut Vec<String>,
        required: &mut HashSet<&'a str>,
        fields: &mut IndexMap<String, Field>,
        depth: usize,
    ) -> Result<(), Stop> {
        self.spend(0)?;
        let node = place.node;
        for name in node.list("required") {
            if let Node::Text(name) = name {
                self.spend(name.len())?;
                required.insert(name);
            }
        }
        if let (Some(properties), Some(all)) = (node.map("properties"), place.at("properties")) {
            for key in properties.keys() {
                let Some(property) = all.at(key) else {
                    continue;
                };
                self.spend(2 * key.len() + property.path.len())?;
                let own = self.told(property.node.text("description"))?;
                let shape = self.shape(property.clone())?;
                let documentation = match own {
                    Some(own) => Some(own),
                    // A model says what it is in its own place.
                    None if !shape.models.is_empty() => None,
                    None => {
                        let target = self.follow(property)?;
                        self.told(target.node.text("description"))?
                    }
                };
                let field = Field {
                    key: key.clone(),
                    required: false,
                    documentation,
                    shape,
                };
                fields.insert(key.clone(), field);
            }
        }
        let mut others = Vec::new();
        for way in ["allOf", "oneOf", "anyOf"] {
            others.extend(place.items(way).into_iter().map(|other| (way, other)));
        }
        if node.get("$ref").is_some() {
            let target = self.follow(place.clone())?;
            others.push(("$ref", target));
        }
        for (way, other) in others {
            let alone = other.node.get("$ref").is_none() && way == "allOf";
            if alone && depth < MAX_LEAPS {
                self.gather(&other, parts, required, fields, depth + 1)?;
                continue;
            }
            for model in self.shape(other)?.models {
                if !parts.contains(&model) {
                    parts.push(model);
                }
            }
        }
        Ok(())
    }
}

/// The one in JSON, among the ways to write something.
fn json_of<'a>(content: &Place<'a>) -> Option<Place<'a>> {
    let Node::Map(types) = content.node else {
        return None;
    };
    let json = types.keys().find(|name| is_json(name));
    let any = || (types.keys()).find(|name| *name == "*/*" || *name == "application/*");
    content.at(json.or_else(any)?)
}

fn is_json(media: &str) -> bool {
    let name = media_name(media);
    name == "application/json" || name.ends_with("+json")
}

/// Without what follows: `; charset=utf-8`.
fn media_name(media: &str) -> String {
    let name = media.split(';').next().unwrap_or_default();
    name.trim().to_ascii_lowercase()
}

/// Whether it is an object with names of its own.
fn has_fields(node: &Node) -> bool {
    node.map("properties").is_some_and(|all| !all.is_empty())
        // Made of several: it is none of them.
        || node.list("allOf").len() > 1
            && node.list("allOf").iter().any(|part| {
                part.get("$ref").is_some() || part.map("properties").is_some() || has_fields(part)
            })
}

fn types(node: &Node) -> Vec<&str> {
    match node.get("type") {
        Some(Node::Text(one)) => vec![one],
        Some(Node::List(several)) => {
            fn text(one: &Node) -> Option<&str> {
                match one {
                    Node::Text(one) => Some(one),
                    _ => None,
                }
            }
            several.iter().filter_map(text).collect()
        }
        _ => Vec::new(),
    }
}

fn kinds(node: &Node) -> Vec<Kind> {
    let mut kinds = Vec::new();
    for name in types(node) {
        let kind = match name {
            "string" => Kind::Text,
            "number" => Kind::Number,
            "integer" => Kind::Integer,
            "boolean" => Kind::Boolean,
            "object" => Kind::Object,
            "array" => Kind::List,
            _ => continue,
        };
        add(&mut kinds, vec![kind]);
    }
    if !kinds.is_empty() || node.get("type").is_some() {
        return kinds;
    }
    // Some leave it to be understood.
    if node.get("items").is_some() || node.get("prefixItems").is_some() {
        return vec![Kind::List];
    }
    let values = node.list("enum").iter().chain(node.get("const"));
    for value in values {
        let kind = match value {
            Node::Text(_) => Kind::Text,
            Node::Number(number) if number.fract() == 0.0 => Kind::Integer,
            Node::Number(_) => Kind::Number,
            Node::Bool(_) => Kind::Boolean,
            _ => continue,
        };
        add(&mut kinds, vec![kind]);
    }
    kinds
}

fn add<T: PartialEq>(all: &mut Vec<T>, more: Vec<T>) {
    for one in more {
        if !all.contains(&one) {
            all.push(one);
        }
    }
}

/// What follows the `#` of a reference: `%7Bid%7D`.
fn decoded(path: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.bytes();
    while let Some(byte) = rest.next() {
        if byte != b'%' {
            bytes.push(byte);
            continue;
        }
        let digit = |byte: Option<u8>| char::from(byte?).to_digit(16);
        let (high, low) = (digit(rest.next())?, digit(rest.next())?);
        bytes.push(u8::try_from(high * 16 + low).ok()?);
    }
    String::from_utf8(bytes).ok()
}

impl Contract {
    /// Only these methods, and the models that they lead to.
    pub fn only(mut self, names: &[String]) -> Self {
        self.methods.retain(|method| names.contains(&method.name));
        self.reserved.retain(|one| names.contains(&one.method));
        let by_key: HashMap<&str, &Model> = self
            .models
            .iter()
            .map(|one| (one.key.as_str(), one))
            .collect();
        let bodies = self
            .methods
            .iter()
            .filter_map(|method| method.body.as_ref());
        let mut waiting: Vec<&String> = bodies.flat_map(|body| &body.models).collect();
        let mut kept = HashSet::new();
        while let Some(key) = waiting.pop() {
            if let Some(model) = by_key.get(key.as_str())
                && kept.insert(key.clone())
            {
                waiting.extend(&model.parts);
                waiting.extend(model.fields.iter().flat_map(|field| &field.shape.models));
            }
        }
        self.models.retain(|model| kept.contains(&model.key));
        self
    }
}

#[cfg(test)]
mod tests;

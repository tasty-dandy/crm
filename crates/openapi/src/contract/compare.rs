//! What two versions of a contract say of the same message, and what a message has that a
//! contract does not describe. It works on what the contracts were read as, whatever their
//! files look like.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use indexmap::IndexMap;
use serde::Serialize;
use ts_rs::TS;

use super::{Contract, Field, Kind, Model, Shape, Wrap};
use crate::document::Node;

/// Of the changes that are told. Nobody reads more.
const MAX_CHANGES: usize = 200;
/// Of what is compared: what leads to the same things in many ways has no end.
const MAX_STEPS: usize = 50_000;

/// What becomes of a field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "change", rename_all = "snake_case")]
#[ts(export, rename = "WebhookFieldChange")]
pub enum Change {
    Removed,
    Added {
        required: bool,
    },
    Type {
        before: Box<Shape>,
        after: Box<Shape>,
    },
    /// It may not be there any more.
    Optional,
    Required,
}

/// A field that is not the same in both.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "WebhookChangedField")]
pub struct Changed {
    /// `client.email`, as a script reads it. Empty for the whole message.
    pub field: String,
    #[serde(flatten)]
    pub change: Change,
    /// The methods where it is so.
    pub methods: Vec<String>,
}

/// What a new contract changes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "WebhookComparison")]
pub struct Comparison {
    /// Nothing that the CRM reads is different.
    pub same: bool,
    /// Methods that the former one does not have.
    pub added: Vec<String>,
    /// Methods that the new one does not have.
    pub removed: Vec<String>,
    /// In the methods that both have.
    pub fields: Vec<Changed>,
    /// There are others.
    pub more: bool,
}

pub fn compare(before: &Contract, after: &Contract) -> Comparison {
    let names = |contract: &Contract| -> Vec<String> {
        let methods = contract.methods.iter();
        methods.map(|method| method.name.clone()).collect()
    };
    let (old, new) = (names(before), names(after));
    let mut fields: IndexMap<String, Vec<(Change, Vec<String>)>> = IndexMap::new();
    let (mut more, mut count) = (false, 0);
    for method in old.iter().filter(|name| new.contains(name)) {
        let (found, whole) = changes(before, method, after, method);
        more |= !whole;
        for (field, change) in found {
            let all = fields.entry(field).or_default();
            match all.iter_mut().find(|(known, _)| *known == change) {
                Some((_, methods)) => methods.push(method.clone()),
                None if count >= MAX_CHANGES => more = true,
                None => {
                    count += 1;
                    all.push((change, vec![method.clone()]));
                }
            }
        }
    }
    let fields = fields.into_iter().flat_map(|(field, all)| {
        all.into_iter().map(move |(change, methods)| Changed {
            field: field.clone(),
            change,
            methods,
        })
    });
    let fields: Vec<Changed> = fields.collect();
    let without = |all: &[String], others: &[String]| -> Vec<String> {
        all.iter()
            .filter(|one| !others.contains(one))
            .cloned()
            .collect()
    };
    let (added, removed) = (without(&new, &old), without(&old, &new));
    Comparison {
        same: added.is_empty() && removed.is_empty() && fields.is_empty() && !more,
        added,
        removed,
        fields,
        more,
    }
}

/// What is different between two messages, in the order of the first one, and whether it is
/// all of it.
fn changes(
    before: &Contract,
    old: &str,
    after: &Contract,
    new: &str,
) -> (Vec<(String, Change)>, bool) {
    let (before, after) = (Index::of(before), Index::of(after));
    let mut walk = Walk {
        before: &before,
        after: &after,
        at: Vec::new(),
        inside: Vec::new(),
        found: Vec::new(),
        left: MAX_STEPS,
    };
    walk.compare(&before.body(old), &after.body(new));
    let whole = walk.left > 0;
    (walk.found, whole)
}

/// What becomes of something that a script reads in a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fate {
    /// The same as before, or nobody described it before either.
    Same,
    /// This field, that it reads or that leads to it, is no longer there.
    Removed(String),
    /// The same, with another type.
    Type(String),
    /// It reads the whole of something where this field is not the same: nobody knows
    /// whether that one counts.
    Under(String),
}

/// `path`: names from the top of the message, without the ranks in the lists.
pub fn fate(
    (before, old): (&Contract, &str),
    (after, new): (&Contract, &str),
    path: &[String],
) -> Fate {
    let (before, after) = (Index::of(before), Index::of(after));
    let (mut old, mut new) = (before.body(old), after.body(new));
    for (rank, name) in path.iter().enumerate() {
        let here = || path[..=rank].join(".");
        let Some(next) = before.next(&old, name) else {
            return Fate::Same;
        };
        let Some(other) = after.next(&new, name) else {
            return Fate::Removed(here());
        };
        (old, new) = (next, other);
        if Look::of(&old) != Look::of(&new) {
            return Fate::Type(here());
        }
    }
    let mut walk = Walk {
        before: &before,
        after: &after,
        at: path.to_vec(),
        inside: Vec::new(),
        found: Vec::new(),
        left: MAX_STEPS,
    };
    walk.compare(&old, &new);
    let counts = |change: &Change| matches!(change, Change::Removed | Change::Type { .. });
    let first = walk.found.into_iter().find(|(_, change)| counts(change));
    match first {
        Some((field, _)) => Fate::Under(field),
        None if walk.left == 0 => Fate::Under(path.join(".")),
        None => Fate::Same,
    }
}

/// Whether both say the same of a message: whatever a script reads in it, nothing changed.
pub fn is_same(before: (&Contract, &str), after: (&Contract, &str)) -> bool {
    let (found, whole) = changes(before.0, before.1, after.0, after.1);
    whole && found.is_empty()
}

/// Whether the contract describes all that is in this message. `known`: names at the top
/// that are not for it to describe.
pub fn describes(contract: &Contract, method: &str, message: &Node, known: &[&str]) -> bool {
    let index = Index::of(contract);
    let body = index.body(method);
    let Node::Map(members) = message else {
        return true;
    };
    let members = members
        .iter()
        .filter(|(name, _)| !known.contains(&name.as_str()));
    index.has_all(&body, members)
}

/// What a value can be: several when it is one thing or another.
pub(super) type Places<'a> = Vec<(&'a Shape, &'a [Wrap])>;

/// The properties of a model, with those of its parts.
#[derive(Default)]
pub(super) struct Told<'a> {
    fields: IndexMap<&'a str, Vec<&'a Field>>,
    required: HashSet<&'a str>,
}

impl Told<'_> {
    pub(super) fn has(&self, name: &str) -> bool {
        self.fields.contains_key(name)
    }
}

pub(super) struct Index<'a> {
    contract: &'a Contract,
    models: HashMap<&'a str, &'a Model>,
    told: RefCell<HashMap<&'a str, Rc<Told<'a>>>>,
}

impl<'a> Index<'a> {
    pub(super) fn of(contract: &'a Contract) -> Self {
        let models = contract.models.iter();
        Self {
            contract,
            models: models.map(|model| (model.key.as_str(), model)).collect(),
            told: RefCell::default(),
        }
    }

    pub(super) fn body(&self, method: &str) -> Places<'a> {
        let mut methods = self.contract.methods.iter();
        let method = methods.find(|one| one.name == method);
        let body = method.and_then(|method| method.body.as_ref());
        body.map(|body| (body, body.wraps.as_slice()))
            .into_iter()
            .collect()
    }

    pub(super) fn model(&self, key: &str) -> Option<&'a Model> {
        self.models.get(key).copied()
    }

    pub(super) fn told(&self, model: &'a str) -> Rc<Told<'a>> {
        if let Some(told) = self.told.borrow().get(model) {
            return told.clone();
        }
        let mut told = Told::default();
        let (mut left, mut seen) = (vec![model], HashSet::new());
        while let Some(key) = left.pop() {
            let Some(model) = self.models.get(key).filter(|_| seen.insert(key)) else {
                continue;
            };
            for field in &model.fields {
                told.fields.entry(&field.key).or_default().push(field);
                if field.required {
                    told.required.insert(&field.key);
                }
            }
            told.required
                .extend(model.requires.iter().map(String::as_str));
            left.extend(model.parts.iter().rev().map(String::as_str));
        }
        let told = Rc::new(told);
        self.told.borrow_mut().insert(model, told.clone());
        told
    }

    /// The models of what is there, whatever the lists that it is in.
    fn models_of(&self, places: &Places<'a>) -> Vec<Rc<Told<'a>>> {
        let objects = places
            .iter()
            .filter(|(_, wraps)| without_lists(wraps).is_empty());
        let keys = objects.flat_map(|(shape, _)| &shape.models);
        keys.map(|key| self.told(key)).collect()
    }

    /// What has this name there. `None`: nobody describes it.
    pub(super) fn next(&self, places: &Places<'a>, name: &str) -> Option<Places<'a>> {
        let mut next: Places = Vec::new();
        for (shape, wraps) in places {
            // Its names are free.
            if let Some((Wrap::Map, inside)) = without_lists(wraps).split_first() {
                next.push((shape, inside));
            }
        }
        for told in self.models_of(places) {
            let fields = told.fields.get(name).into_iter().flatten();
            next.extend(fields.map(|field| (&field.shape, field.shape.wraps.as_slice())));
        }
        (!next.is_empty()).then_some(next)
    }

    fn has_all<'m>(
        &self,
        places: &Places<'a>,
        members: impl Iterator<Item = (&'m String, &'m Node)>,
    ) -> bool {
        let free = |(shape, wraps): &(&Shape, &[Wrap])| {
            let says_no_more = shape.models.is_empty() && without_lists(wraps).is_empty();
            says_no_more && (shape.kinds.is_empty() || shape.kinds.contains(&Kind::Object))
        };
        let is_free = places.iter().any(free);
        let mut members = members;
        members.all(|(name, value)| match self.next(places, name) {
            Some(places) => self.has(&places, value),
            None => is_free,
        })
    }

    fn has(&self, places: &Places<'a>, value: &Node) -> bool {
        match value {
            Node::Map(members) => self.has_all(places, members.iter()),
            Node::List(items) => items.iter().all(|item| self.has(places, item)),
            _ => true,
        }
    }
}

/// A rank in a list changes nothing here.
pub(super) fn without_lists(wraps: &[Wrap]) -> &[Wrap] {
    let lists = wraps.iter().take_while(|wrap| **wrap == Wrap::List).count();
    &wraps[lists..]
}

/// What makes the type of a value, whatever the order in which the contract says it.
#[derive(PartialEq, Eq)]
struct Look<'a> {
    wraps: BTreeSet<Vec<u8>>,
    kinds: BTreeSet<u8>,
    formats: BTreeSet<&'a str>,
    nullable: bool,
}

impl<'a> Look<'a> {
    fn of(places: &Places<'a>) -> Self {
        let wraps = |wraps: &[Wrap]| wraps.iter().map(|wrap| *wrap as u8).collect();
        Self {
            wraps: places.iter().map(|(_, all)| wraps(all)).collect(),
            kinds: (places.iter().flat_map(|(shape, _)| &shape.kinds))
                .map(|kind| *kind as u8)
                .collect(),
            formats: (places
                .iter()
                .filter_map(|(shape, _)| shape.format.as_deref()))
            .collect(),
            nullable: places.iter().any(|(shape, _)| shape.nullable),
        }
    }
}

/// Goes through both at once.
struct Walk<'a, 'b> {
    before: &'b Index<'a>,
    after: &'b Index<'a>,
    at: Vec<String>,
    /// The models that it is in: one that contains itself has no end.
    inside: Vec<Vec<&'a str>>,
    found: Vec<(String, Change)>,
    left: usize,
}

impl<'a> Walk<'a, '_> {
    fn note(&mut self, name: Option<&str>, change: Change) {
        let names = self.at.iter().map(String::as_str).chain(name);
        let field = names.collect::<Vec<_>>().join(".");
        if !self
            .found
            .iter()
            .any(|(one, known)| (one, known) == (&field, &change))
        {
            self.found.push((field, change));
        }
    }

    fn compare(&mut self, old: &Places<'a>, new: &Places<'a>) {
        self.left = self.left.saturating_sub(1);
        if self.left == 0 {
            return;
        }
        if Look::of(old) != Look::of(new) {
            let shape = |places: &Places| {
                let first = places.first().map(|(shape, wraps)| Shape {
                    wraps: wraps.to_vec(),
                    example: None,
                    ..(*shape).clone()
                });
                first.unwrap_or_default()
            };
            let (before, after) = (Box::new(shape(old)), Box::new(shape(new)));
            self.note(None, Change::Type { before, after });
            // It is another thing: what is in it goes without saying.
            return;
        }
        let map = |places: &Places<'a>| -> Places<'a> {
            let places = places.iter();
            let inside =
                places.filter_map(|(shape, wraps)| match without_lists(wraps).split_first() {
                    Some((Wrap::Map, inside)) => Some((*shape, inside)),
                    _ => None,
                });
            inside.collect()
        };
        let (free, other) = (map(old), map(new));
        if !free.is_empty() && !other.is_empty() {
            self.at.push("*".to_owned());
            self.compare(&free, &other);
            self.at.pop();
        }
        let keys = |places: &Places<'a>| -> Vec<&'a str> {
            let places = places.iter();
            places
                .flat_map(|(shape, _)| shape.models.iter().map(String::as_str))
                .collect()
        };
        let pair: Vec<&str> = keys(old).into_iter().chain([""]).chain(keys(new)).collect();
        if self.inside.contains(&pair) {
            return;
        }
        self.inside.push(pair);
        self.fields(old, new);
        self.inside.pop();
    }

    fn fields(&mut self, old: &Places<'a>, new: &Places<'a>) {
        let (before, after) = (self.before, self.after);
        let (had, has) = (before.models_of(old), after.models_of(new));
        let names = |all: &[Rc<Told<'a>>]| -> Vec<&'a str> {
            let mut names: Vec<&str> = Vec::new();
            for name in all.iter().flat_map(|told| told.fields.keys()) {
                if !names.contains(name) {
                    names.push(name);
                }
            }
            names
        };
        // Whatever the one that it is.
        let required = |all: &[Rc<Told<'a>>], name: &str| {
            !all.is_empty() && all.iter().all(|told| told.required.contains(name))
        };
        let known = names(&had);
        for name in &known {
            let Some(next) = after.next(new, name).filter(|_| !has.is_empty()) else {
                self.note(Some(name), Change::Removed);
                continue;
            };
            match (required(&had, name), required(&has, name)) {
                (true, false) => self.note(Some(name), Change::Optional),
                (false, true) => self.note(Some(name), Change::Required),
                _ => {}
            }
            let old = before.next(old, name).unwrap_or_default();
            self.at.push((*name).to_owned());
            self.compare(&old, &next);
            self.at.pop();
        }
        let added = names(&has).into_iter().filter(|name| !known.contains(name));
        for name in added {
            let required = required(&has, name);
            self.note(Some(name), Change::Added { required });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::{self, Source};
    use crate::document;

    fn sources(schemas: &str, methods: &[(&str, &str)]) -> Vec<Source> {
        let methods: Vec<String> = (methods.iter())
            .map(|(name, model)| {
                format!(
                    r##""{name}": {{ "post": {{ "requestBody": {{ "content": {{
                    "application/json": {{ "schema": {{
                        "$ref": "#/components/schemas/{model}" }} }} }} }} }} }}"##
                )
            })
            .collect();
        let text = format!(
            r#"{{ "openapi": "3.1.0", "info": {{ "version": "4.0" }},
                "webhooks": {{ {} }}, "components": {{ "schemas": {{ {schemas} }} }} }}"#,
            methods.join(", ")
        );
        vec![Source {
            address: None,
            content: document::read(&text).unwrap(),
        }]
    }

    fn contract(schemas: &str, methods: &[(&str, &str)]) -> Contract {
        contract::read(&sources(schemas, methods)).unwrap()
    }

    const FIRST: &str = r##"
        "Order": { "type": "object", "required": ["number", "day"], "properties": {
            "number": { "type": "string" }, "day": { "type": "string", "format": "date" },
            "client": { "$ref": "#/components/schemas/Client" },
            "lines": { "type": "array", "items": { "type": "object", "properties": {
                "article": { "type": "string" }, "quantity": { "type": "integer" } } } } } },
        "Client": { "type": "object", "required": ["email"], "properties": {
            "email": { "type": "string" }, "name": { "type": "string" },
            "parent": { "$ref": "#/components/schemas/Client" } } }"##;
    const SECOND: &str = r##"
        "Order": { "type": "object", "required": ["number"], "properties": {
            "number": { "type": "string" }, "day": { "type": "string", "format": "date" },
            "client": { "$ref": "#/components/schemas/Client" },
            "lines": { "type": "array", "items": { "type": "object", "properties": {
                "article": { "type": "string" }, "quantity": { "type": "string" } } } } } },
        "Client": { "type": "object", "properties": {
            "courriel": { "type": "string" }, "name": { "type": "string" },
            "parent": { "$ref": "#/components/schemas/Client" } } }"##;
    const BOTH: [(&str, &str); 2] = [("sent", "Order"), ("client", "Client")];

    #[test]
    fn what_a_new_contract_changes_is_told_by_field() {
        let methods = [BOTH[0], BOTH[1], ("gone", "Client")];
        let more = [BOTH[0], BOTH[1], ("new", "Client")];
        let told = compare(&contract(FIRST, &methods), &contract(SECOND, &more));
        assert!(!told.same && !told.more);
        assert_eq!(
            (told.added, told.removed),
            (vec!["new".into()], vec!["gone".into()])
        );
        let name = |change: &Change| match change {
            Change::Removed => "removed",
            Change::Added { .. } => "added",
            Change::Type { .. } => "type",
            Change::Optional => "optional",
            Change::Required => "required",
        };
        let fields: Vec<String> = (told.fields.iter())
            .map(|one| {
                format!(
                    "{} {} {}",
                    name(&one.change),
                    one.field,
                    one.methods.join("+")
                )
            })
            .collect();
        assert_eq!(
            fields,
            [
                "optional day sent",
                "removed client.email sent",
                "added client.courriel sent",
                "type lines.quantity sent",
                "removed email client",
                "added courriel client",
            ]
        );
    }

    #[test]
    fn the_same_contract_changes_nothing() {
        let first = contract(FIRST, &BOTH);
        assert!(compare(&first, &first.clone()).same);
        // Another order is the same thing.
        let [one, two] = BOTH;
        assert!(compare(&first, &contract(FIRST, &[two, one])).same);
    }

    #[test]
    fn what_a_script_reads_has_a_fate() {
        let (before, after) = (contract(FIRST, &BOTH), contract(SECOND, &BOTH));
        let fate = |path: &str| {
            let names: Vec<String> = path.split_terminator('.').map(str::to_owned).collect();
            fate((&before, "sent"), (&after, "sent"), &names)
        };
        let of = str::to_owned;
        for (path, expected) in [
            ("number", Fate::Same),
            // It may be missing now, which is for the script to know.
            ("day", Fate::Same),
            ("client.name", Fate::Same),
            ("client.email", Fate::Removed(of("client.email"))),
            (
                "client.parent.parent.email",
                Fate::Removed(of("client.parent.parent.email")),
            ),
            ("lines.quantity", Fate::Type(of("lines.quantity"))),
            ("lines.article", Fate::Same),
            ("client", Fate::Under(of("client.email"))),
            ("", Fate::Under(of("client.email"))),
            // Nobody described it before either.
            ("unknown.more", Fate::Same),
        ] {
            assert_eq!(fate(path), expected, "{path}");
        }
        assert!(!is_same((&before, "sent"), (&after, "sent")));
        assert!(is_same((&before, "sent"), (&before, "sent")));
    }

    #[test]
    fn a_message_has_fields_that_nobody_describes() {
        let (before, after) = (contract(FIRST, &BOTH), contract(SECOND, &BOTH));
        let said = |contract: &Contract, text: &str| {
            let message = document::message(text).unwrap();
            describes(contract, "sent", &message, &["_type"])
        };
        let first = r#"{ "_type": "sent", "number": "1", "day": "2026-12-30",
            "client": { "email": "a@b.c" }, "lines": [{ "article": "x" }] }"#;
        assert!(said(&before, first) && !said(&after, first));
        let second = first.replace("email", "courriel");
        assert!(!said(&before, &second) && said(&after, &second));
        let deep = first.replace("article", "color");
        assert!(!said(&before, &deep));
        // What the contract leaves free is described.
        let free = contract(
            r#""Order": { "type": "object", "properties": { "any": { "type": "object" },
                "labels": { "type": "object", "additionalProperties": { "type": "string" } } } }"#,
            &[("sent", "Order")],
        );
        assert!(said(
            &free,
            r#"{ "any": { "a": { "b": 1 } }, "labels": { "c": "d" } }"#
        ));
        assert!(!said(&free, r#"{ "other": 1 }"#));
    }
}

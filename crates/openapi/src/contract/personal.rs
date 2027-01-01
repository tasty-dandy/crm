//! What a message has about people: the properties that someone marked in the models of its
//! contract, and what the contract does not describe, that nobody knows anything about.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crm_kernel::events::{Personal, Place, Step};

use super::compare::{Index, Places, without_lists};
use super::{Contract, Kind, Wrap};
use crate::document::Node;

/// The properties that are about people, by the key of their model. Without any, all of the
/// model is.
pub type Marks = BTreeMap<String, BTreeSet<String>>;

/// The marks that count for a method: those of the models that its messages can have.
pub fn marks_of(contract: &Contract, method: &str, marks: &Marks) -> Marks {
    let models: HashMap<&str, _> = (contract.models.iter())
        .map(|model| (model.key.as_str(), model))
        .collect();
    let method = contract.methods.iter().find(|one| one.name == method);
    let body = method.and_then(|method| method.body.as_ref());
    let keys = body.into_iter().flat_map(|body| &body.models);
    let mut left: Vec<&str> = keys.map(String::as_str).collect();
    let mut seen = HashSet::new();
    let mut found = Marks::new();
    while let Some(key) = left.pop() {
        if !seen.insert(key) {
            continue;
        }
        if let Some(properties) = marks.get(key) {
            found.insert(key.to_owned(), properties.clone());
        }
        if let Some(model) = models.get(key) {
            let fields = model.fields.iter().flat_map(|field| &field.shape.models);
            left.extend(model.parts.iter().chain(fields).map(String::as_str));
        }
    }
    found
}

/// What is about people in this message, and where. `None` if its method has nothing
/// marked, and the contract describes all that is there. `known`: names at the top that are
/// not for the contract to describe.
pub fn personal(
    contract: &Contract,
    method: &str,
    marks: &Marks,
    message: &Node,
    known: &[&str],
) -> Option<Personal> {
    let Node::Map(members) = message else {
        return Some(Personal::whole());
    };
    let index = Index::of(contract);
    let mut walk = Walk {
        index: &index,
        marks,
        names: RefCell::default(),
        at: Vec::new(),
        marked: BTreeSet::new(),
        undescribed: BTreeSet::new(),
    };
    let members = members
        .iter()
        .filter(|(name, _)| !known.contains(&name.as_str()));
    walk.members(&index.body(method), members);
    let found = Personal {
        marked: walk.marked.into_iter().collect(),
        undescribed: walk.undescribed.into_iter().collect(),
    };
    let concerned = !found.undescribed.is_empty() || !marks_of(contract, method, marks).is_empty();
    concerned.then_some(found)
}

struct Walk<'a, 'b> {
    index: &'b Index<'a>,
    marks: &'b Marks,
    /// The marked names of each model, with those of its parts.
    names: RefCell<HashMap<&'a str, Rc<HashSet<&'a str>>>>,
    at: Place,
    marked: BTreeSet<Place>,
    undescribed: BTreeSet<Place>,
}

impl<'a> Walk<'a, '_> {
    fn members<'m>(
        &mut self,
        places: &Places<'a>,
        members: impl Iterator<Item = (&'m String, &'m Node)>,
    ) {
        // An object where there should be a list is not what the contract describes.
        let places: Places = (places.iter().copied())
            .filter(|(_, wraps)| wraps.first() != Some(&Wrap::List))
            .collect();
        for (name, value) in members {
            let Some(next) = self.index.next(&places, name) else {
                self.at.push(Step::Name(name.clone()));
                self.undescribed.insert(self.at.clone());
                self.at.pop();
                continue;
            };
            let (is_field, is_marked) = self.field(&places, name);
            // A free name can say who it is about: it is never kept apart from the message.
            self.at.push(match is_field {
                true => Step::Name(name.clone()),
                false => Step::Each,
            });
            match value {
                // There is nothing to take.
                Node::Null => {}
                _ if is_marked => {
                    self.marked.insert(self.at.clone());
                }
                _ => self.value(&next, value),
            }
            self.at.pop();
        }
    }

    fn value(&mut self, places: &Places<'a>, value: &Node) {
        match value {
            Node::Null => {}
            Node::Map(members) => self.members(places, members.iter()),
            Node::List(items) => {
                let inside: Places = (places.iter())
                    .filter_map(|(shape, wraps)| match wraps.split_first() {
                        Some((Wrap::List, inside)) => Some((*shape, inside)),
                        _ => None,
                    })
                    .collect();
                if inside.is_empty() {
                    return self.unknown(value);
                }
                self.at.push(Step::Each);
                for item in items {
                    self.value(&inside, item);
                }
                self.at.pop();
            }
            // A text where the contract has an object could be anything of it.
            _ if !is_simple(places) => self.unknown(value),
            _ => {}
        }
    }

    /// Something else than what the contract describes. A row of a list stays there, with
    /// the others: what it holds is told instead.
    fn unknown(&mut self, value: &Node) {
        match value {
            Node::List(items) if self.at.last() == Some(&Step::Each) => {
                self.at.push(Step::Each);
                for item in items {
                    self.unknown(item);
                }
                self.at.pop();
            }
            Node::Map(members) if self.at.last() == Some(&Step::Each) => {
                for name in members.keys() {
                    self.at.push(Step::Name(name.clone()));
                    self.undescribed.insert(self.at.clone());
                    self.at.pop();
                }
            }
            _ => {
                self.undescribed.insert(self.at.clone());
            }
        }
    }

    /// Whether the contract gives this name there, and whether it is marked.
    fn field(&self, places: &Places<'a>, name: &str) -> (bool, bool) {
        let objects = places
            .iter()
            .filter(|(_, wraps)| without_lists(wraps).is_empty());
        let (mut is_field, mut is_marked) = (false, false);
        for key in objects.flat_map(|(shape, _)| &shape.models) {
            is_field |= self.index.told(key).has(name);
            is_marked |= self.names(key).contains(name);
        }
        (is_field, is_marked)
    }

    fn names(&self, model: &'a str) -> Rc<HashSet<&'a str>> {
        if let Some(names) = self.names.borrow().get(model) {
            return names.clone();
        }
        let mut names = HashSet::new();
        let (mut left, mut seen) = (vec![(model, false)], HashSet::new());
        while let Some((key, whole)) = left.pop() {
            let Some(model) = self.index.model(key) else {
                continue;
            };
            let marks = self.marks.get(key);
            // What has the properties of others is marked with them.
            let whole = whole || marks.is_some_and(BTreeSet::is_empty);
            if !seen.insert((key, whole)) {
                continue;
            }
            let fields = model.fields.iter().map(|field| field.key.as_str());
            let is_marked = |name: &&str| whole || marks.is_some_and(|all| all.contains(*name));
            names.extend(fields.filter(is_marked));
            left.extend(model.parts.iter().map(|part| (part.as_str(), whole)));
        }
        let names = Rc::new(names);
        self.names.borrow_mut().insert(model, names.clone());
        names
    }
}

/// Whether the contract says that a text, a number, yes or no can be there. One that says
/// nothing of a value does not describe it.
fn is_simple(places: &Places<'_>) -> bool {
    places.iter().any(|(shape, wraps)| {
        let mut kinds = shape.kinds.iter();
        wraps.is_empty() && kinds.any(|kind| !matches!(kind, Kind::Object | Kind::List))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document;
    use crate::{Field, Method, Model, Shape};

    fn shape(models: &[&str], kinds: &[Kind], wraps: &[Wrap]) -> Shape {
        Shape {
            wraps: wraps.to_vec(),
            kinds: kinds.to_vec(),
            models: models.iter().map(|key| (*key).to_owned()).collect(),
            ..Shape::default()
        }
    }

    fn model(key: &str, parts: &[&str], fields: &[(&str, Shape)]) -> Model {
        let field = |(key, shape): &(&str, Shape)| Field {
            key: (*key).to_owned(),
            required: false,
            documentation: None,
            shape: shape.clone(),
        };
        Model {
            key: key.to_owned(),
            parts: parts.iter().map(|key| (*key).to_owned()).collect(),
            fields: fields.iter().map(field).collect(),
            ..Model::default()
        }
    }

    /// An order with its client, its lines, and contacts by free names.
    fn contract() -> Contract {
        let text = || shape(&[], &[Kind::Text], &[]);
        let object = |key, wraps: &[Wrap]| shape(&[key], &[Kind::Object], wraps);
        let method = |name: &str, body| Method {
            name: name.to_owned(),
            documentation: None,
            body: Some(body),
        };
        Contract {
            methods: vec![
                method("order", object("Order", &[])),
                method("ping", object("Ping", &[])),
            ],
            models: vec![
                model(
                    "Order",
                    &[],
                    &[
                        ("number", text()),
                        ("client", object("Client", &[])),
                        ("lines", object("Line", &[Wrap::List])),
                        ("contacts", object("Person", &[Wrap::Map])),
                        ("tags", shape(&[], &[Kind::Text], &[Wrap::List])),
                        ("codes", shape(&[], &[Kind::Text], &[Wrap::Map])),
                        ("extra", shape(&[], &[Kind::Object], &[])),
                    ],
                ),
                model("Client", &["Person"], &[("code", text())]),
                model("Person", &[], &[("name", text()), ("email", text())]),
                model("Line", &[], &[("label", text()), ("for", text())]),
                model("Ping", &[], &[("at", text())]),
            ],
            ..Contract::default()
        }
    }

    fn marks(all: &[(&str, &[&str])]) -> Marks {
        let names = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        (all.iter())
            .map(|(key, properties)| ((*key).to_owned(), names(properties)))
            .collect()
    }

    /// The marked places, then those that nobody describes: `lines.*.for`.
    fn found(method: &str, marks: &Marks, text: &str) -> Option<[Vec<String>; 2]> {
        let message = document::message(text).unwrap();
        let found = personal(&contract(), method, marks, &message, &["_type"])?;
        let told = |places: Vec<Place>| {
            let step = |step: &Step| match step {
                Step::Name(name) => name.clone(),
                Step::Each => "*".to_owned(),
            };
            let one = |place: &Place| place.iter().map(step).collect::<Vec<_>>().join(".");
            places.iter().map(one).collect()
        };
        Some([told(found.marked), told(found.undescribed)])
    }

    #[test]
    fn a_message_without_any_mark_nor_unknown_field_is_about_nobody() {
        let none = marks(&[]);
        let order = r#"{ "_type": "order", "number": "1", "client": { "name": "Ada" },
            "extra": {}, "tags": ["a"], "codes": { "summer": "S1" } }"#;
        assert_eq!(found("order", &none, order), None);
        // Marked, and never in this method.
        let person = marks(&[("Person", &["email"])]);
        assert_eq!(found("ping", &person, r#"{ "at": "noon" }"#), None);
        // It may be there, even if it is not today.
        let empty = Some([vec![], vec![]]);
        assert_eq!(found("order", &person, r#"{ "number": "1" }"#), empty);
    }

    #[test]
    fn a_marked_property_is_found_everywhere() {
        let marks = marks(&[("Person", &["email"]), ("Line", &["for"])]);
        let order = r#"{ "client": { "name": "Ada", "email": "ada@x.fr", "code": "A" },
            "lines": [{ "label": "a", "for": "Bob" }, { "label": "b", "for": "Eve" }],
            "contacts": { "ada@x.fr": { "email": "ada@x.fr" }, "bob": { "email": null } } }"#;
        let places = ["client.email", "contacts.*.email", "lines.*.for"];
        let places = places.map(str::to_owned).to_vec();
        assert_eq!(found("order", &marks, order), Some([places, vec![]]));
    }

    #[test]
    fn a_marked_model_has_all_its_properties_with_those_of_its_parts() {
        let order = r#"{ "client": { "name": "Ada", "code": "A" },
            "contacts": { "x": { "name": "Bob" } } }"#;
        let places = |all: &[&str]| all.iter().map(|one| (*one).to_owned()).collect::<Vec<_>>();
        let client = places(&["client.code", "client.name"]);
        let marked = marks(&[("Client", &[])]);
        assert_eq!(found("order", &marked, order), Some([client, vec![]]));
        let person = places(&["client.name", "contacts.*.name"]);
        let marked = marks(&[("Person", &[])]);
        assert_eq!(found("order", &marked, order), Some([person, vec![]]));
    }

    #[test]
    fn what_the_contract_does_not_describe_is_found_too() {
        let none = marks(&[]);
        let order = r#"{ "number": "1", "phone": "01", "client": { "note": "shy" },
            "lines": [{ "label": "a" }, { "gift": { "to": "Bob" } }],
            "tags": ["a", { "b": 1 }] }"#;
        let places = ["client.note", "lines.*.gift", "phone", "tags.*.b"];
        let places = places.map(str::to_owned).to_vec();
        assert_eq!(found("order", &none, order), Some([vec![], places]));
        // A text where there should be an object.
        let order = r#"{ "client": "Ada", "lines": ["Bob", { "label": "a" }], "contacts": "x" }"#;
        let told = ["client", "contacts", "lines.*"]
            .map(str::to_owned)
            .to_vec();
        assert_eq!(found("order", &none, order), Some([vec![], told]));
        // An object that the contract has without saying more, a list for a text, a list in
        // a list, and an object for a list.
        let order = r#"{ "extra": { "to": "Bob" }, "number": ["1"], "tags": [["a", { "b": 1 }]],
            "lines": { "label": "a" } }"#;
        let places = [
            "extra.to",
            "lines.label",
            "number",
            "tags.*.*",
            "tags.*.*.b",
        ];
        let places = places.map(str::to_owned).to_vec();
        assert_eq!(found("order", &none, order), Some([vec![], places]));
        // Nothing describes this method.
        let places = vec!["at".to_owned()];
        let gone = found("gone", &none, r#"{ "at": "noon" }"#);
        assert_eq!(gone, Some([vec![], places]));
    }

    #[test]
    fn only_the_marks_of_its_models_count_for_a_method() {
        let all = marks(&[("Person", &["email"]), ("Ping", &[]), ("Gone", &[])]);
        let contract = contract();
        assert_eq!(
            marks_of(&contract, "order", &all),
            marks(&[("Person", &["email"])])
        );
        assert_eq!(marks_of(&contract, "ping", &all), marks(&[("Ping", &[])]));
        assert!(marks_of(&contract, "gone", &all).is_empty());
    }
}

//! The settings of the identifiers: for each method, a script that tells what a message is
//! about. Here is what is checked before they are saved; the kernel works them out.

use std::collections::{BTreeMap, BTreeSet};

use crm_kernel::events::{FIELDS, Identifying};
use crm_kernel::{Db, Error, Result};
use crm_scripts::{Failure, Origin, Reads};
use serde::Deserialize;
use ts_rs::TS;
use uuid::Uuid;

use crate::store::{Marks, MethodSource};
use crate::{Contract, Reason, Shape, Wrap};

/// By the name of their method.
pub type Identifiers = BTreeMap<String, Identifying>;

/// Of an expression, in characters.
const MAX_EXPRESSION: usize = 4000;
/// Fields of the CRM that are never the same twice: the same order would have another
/// identifier each time.
const OWN: [&str; 2] = ["_event_id", "_integrated_at"];
const FIELD: &str = "identifiers";

#[derive(Clone, Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookIdentifierInput")]
pub struct Typed {
    /// In JSLT: `$.numero`, or `[$.shop, $.numero]` to join them.
    pub expression: String,
    /// Only the start of its SHA-256 is used.
    pub shorten: bool,
}

/// An expression that can be used, and what it reads.
#[derive(Debug)]
pub struct Checked {
    typed: Typed,
    reads: Reads,
}

/// Refuses an expression that cannot work, or that never gives the same thing twice. No
/// transaction is to be open meanwhile.
pub async fn checked(db: &Db, tenant: Uuid, method: &str, typed: Typed) -> Result<Checked> {
    if typed.expression.trim().is_empty() {
        return Err(Error::invalid(crm_kernel::Reason::Required).on(FIELD));
    }
    if typed.expression.chars().nth(MAX_EXPRESSION).is_some() {
        let max = MAX_EXPRESSION;
        return Err(Error::invalid(crm_kernel::Reason::TooLong { max }).on(FIELD));
    }
    let reads = db.scripts().reads(tenant, &typed.expression).await;
    let reads = reads.map_err(|failure| refusal(method, failure))?;
    let own = |path: &Vec<String>| {
        path.first()
            .is_some_and(|name| OWN.contains(&name.as_str()))
    };
    if reads.changes || reads.paths.iter().any(own) {
        let method = method.to_owned();
        return Err(Error::invalid(Reason::IdentifierChanges { method }).on(FIELD));
    }
    Ok(Checked { typed, reads })
}

fn refusal(method: &str, failure: Failure) -> Error {
    if failure.origin() == Origin::Crm {
        return Error::Unavailable;
    }
    let (at, detail) = match failure {
        Failure::Invalid { at, detail } => (Some(at), Some(detail)),
        Failure::Script { at, detail } => (at, Some(detail)),
        _ => (None, None),
    };
    let reason = Reason::IdentifierScript {
        method: method.to_owned(),
        line: at.map(|at| at.line),
        column: at.map(|at| at.column),
        detail,
    };
    Error::invalid(reason).on(FIELD)
}

/// What is kept with a service that has this contract and these marks. `method_field`:
/// the one at the top of its messages that says which method they are.
pub fn kept(
    checked: BTreeMap<String, Checked>,
    contract: &Contract,
    marks: &Marks,
    method_field: Option<&str>,
) -> Result<Identifiers> {
    let mut kept = Identifiers::new();
    for (name, Checked { typed, reads }) in checked {
        let Some(method) = contract.methods.iter().find(|method| method.name == name) else {
            return Err(Error::invalid(Reason::UnknownMethod { name }).on(FIELD));
        };
        let about = About { contract, marks };
        let personal = reads.unknown
            || (reads.paths.iter())
                .any(|path| about.is_personal(method.body.as_ref(), path, method_field));
        let Typed {
            expression,
            shorten,
        } = typed;
        kept.insert(
            name,
            Identifying {
                expression,
                shorten,
                personal,
            },
        );
    }
    Ok(kept)
}

/// The field of the messages that says which method they are, if one does.
pub fn method_field(source: MethodSource, name: &str) -> Option<&str> {
    (source == MethodSource::Field).then_some(name)
}

/// Whether a script reads something about people. What nobody can tell is: an identifier
/// that is wrongly said to be about nobody would outlive them.
struct About<'a> {
    contract: &'a Contract,
    marks: &'a Marks,
}

impl<'a> About<'a> {
    fn is_personal(&self, body: Option<&Shape>, path: &[String], method: Option<&str>) -> bool {
        let Some(first) = path.first() else {
            // The whole message, with all that the contract may not tell.
            return true;
        };
        if FIELDS.contains(&first.as_str()) {
            return false;
        }
        let told = body.and_then(|body| self.reads(body, path));
        // Nobody describes it in the contract: the CRM knows what it is.
        let is_method = path.len() == 1 && method == Some(first.as_str());
        told.unwrap_or(!is_method)
    }

    /// `None` if the contract does not tell what is there.
    fn reads(&self, body: &Shape, path: &[String]) -> Option<bool> {
        // Several when a value can be one thing or another.
        let mut places = vec![(body, body.wraps.as_slice())];
        for name in path {
            let mut next = Vec::new();
            for (shape, wraps) in places {
                let wraps = without_lists(wraps);
                if let Some((Wrap::Map, inside)) = wraps.split_first() {
                    // Its names are free.
                    next.push((shape, inside));
                    continue;
                }
                for (key, is_whole) in self.with_parts(&shape.models) {
                    let model = self.contract.models.iter().find(|model| model.key == key);
                    let fields = model.into_iter().flat_map(|model| &model.fields);
                    for field in fields.filter(|field| field.key == *name) {
                        if is_whole || self.is_marked(key, Some(name)) {
                            return Some(true);
                        }
                        next.push((&field.shape, field.shape.wraps.as_slice()));
                    }
                }
            }
            if next.is_empty() {
                return None;
            }
            next.dedup();
            places = next;
        }
        // What is under it is read too.
        Some(places.into_iter().any(|(shape, wraps)| {
            wraps.contains(&Wrap::Map) || self.leads_to_marked(&shape.models)
        }))
    }

    /// Whether this property is marked, or all of its model, or for a model without any
    /// name, anything of it.
    fn is_marked(&self, model: &str, name: Option<&String>) -> bool {
        self.marks.get(model).is_some_and(|properties| {
            properties.is_empty() || name.is_none_or(|name| properties.contains(name))
        })
    }

    fn leads_to_marked(&self, models: &'a [String]) -> bool {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut left: Vec<&str> = models.iter().map(String::as_str).collect();
        while let Some(key) = left.pop() {
            if !seen.insert(key) {
                continue;
            }
            if self.is_marked(key, None) {
                return true;
            }
            if let Some(model) = self.contract.models.iter().find(|model| model.key == key) {
                let fields = model.fields.iter().flat_map(|field| &field.shape.models);
                left.extend(model.parts.iter().chain(fields).map(String::as_str));
            }
        }
        false
    }

    /// With the models whose properties they have too, and whether these are marked with
    /// all those of the model that has them.
    fn with_parts<'m>(&'m self, models: &'m [String]) -> BTreeSet<(&'m str, bool)> {
        let mut all = BTreeSet::new();
        let mut left: Vec<_> = models.iter().map(|key| (key.as_str(), false)).collect();
        while let Some((key, is_whole)) = left.pop() {
            let is_whole = is_whole || self.marks.get(key).is_some_and(BTreeSet::is_empty);
            if all.insert((key, is_whole)) {
                let model = self.contract.models.iter().find(|model| model.key == key);
                let parts = model.into_iter().flat_map(|model| &model.parts);
                left.extend(parts.map(|part| (part.as_str(), is_whole)));
            }
        }
        all
    }
}

/// A script goes through them by a rank, that changes nothing here.
fn without_lists(wraps: &[Wrap]) -> &[Wrap] {
    let lists = wraps.iter().take_while(|wrap| **wrap == Wrap::List).count();
    &wraps[lists..]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Field, Method, Model};

    fn of(models: &[&str], wraps: &[Wrap]) -> Shape {
        Shape {
            wraps: wraps.to_vec(),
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

    /// An order with its client, its lines, and codes by free names.
    fn contract() -> Contract {
        let method = |name: &str, body| Method {
            name: name.to_owned(),
            documentation: None,
            body,
        };
        let text = Shape::default;
        Contract {
            methods: vec![
                method("commande.creee", Some(of(&["Order"], &[]))),
                method("ping", None),
            ],
            models: vec![
                model(
                    "Order",
                    &["Dated"],
                    &[
                        ("number", text()),
                        ("client", of(&["Client"], &[])),
                        ("lines", of(&["Line"], &[Wrap::List])),
                        ("codes", of(&[], &[Wrap::Map])),
                    ],
                ),
                model("Dated", &[], &[("day", text()), ("by", text())]),
                model(
                    "Client",
                    &[],
                    &[
                        ("email", text()),
                        ("lang", text()),
                        ("of", of(&["Client"], &[])),
                    ],
                ),
                model("Line", &[], &[("article", text())]),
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

    fn personal(method: &str, path: &str, marks: &Marks) -> bool {
        let names = path.split('.').filter(|name| !name.is_empty());
        let reads = Reads {
            records: Vec::new(),
            paths: vec![names.map(str::to_owned).collect()],
            ..Reads::default()
        };
        let typed = Typed {
            expression: String::new(),
            shorten: false,
        };
        let checked = [(method.to_owned(), Checked { typed, reads })];
        let kept = kept(checked.into(), &contract(), marks, Some("_type")).unwrap();
        kept[method].personal
    }

    #[test]
    fn an_identifier_is_about_people_when_it_reads_a_marked_property() {
        let email = marks(&[("Client", &["email"]), ("Dated", &["by"])]);
        for (path, expected) in [
            ("number", false),
            ("day", false),
            ("lines.article", false),
            ("codes.main", false),
            ("client.lang", false),
            ("client.of.lang", false),
            ("client.email", true),
            ("client.of.email", true),
            // By one of its parts.
            ("by", true),
            // All that is under it.
            ("client", true),
            ("lines", false),
            // In doubt.
            ("", true),
            ("codes", true),
            ("client.phone", true),
            ("unknown", true),
            // The CRM knows these.
            ("_sender", false),
            ("_type", false),
            ("_type.more", true),
        ] {
            assert_eq!(personal("commande.creee", path, &email), expected, "{path}");
        }
        // The contract says nothing of its messages.
        assert!(personal("ping", "number", &email));
        assert!(!personal("ping", "_type", &email));

        let whole = marks(&[("Client", &[])]);
        assert!(personal("commande.creee", "client.lang", &whole));
        assert!(!personal("commande.creee", "number", &whole));
        // All of a model is what its parts bring too.
        let order = marks(&[("Order", &[])]);
        assert!(personal("commande.creee", "by", &order));
        assert!(!personal("commande.creee", "client.lang", &email));
    }

    #[test]
    fn what_cannot_be_followed_is_about_people() {
        let checked = Checked {
            typed: Typed {
                expression: "$..email".to_owned(),
                shorten: true,
            },
            reads: Reads {
                records: Vec::new(),
                unknown: true,
                ..Reads::default()
            },
        };
        let all = [("commande.creee".to_owned(), checked)];
        let kept = kept(all.into(), &contract(), &Marks::new(), None).unwrap();
        assert!(kept["commande.creee"].personal);
    }
}

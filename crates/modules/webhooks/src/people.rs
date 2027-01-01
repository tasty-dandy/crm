//! Someone is anonymised: what the messages received say of them goes. What is about people
//! is marked in each version of the contract of a service. What the version that a message
//! follows does not describe goes too: nobody can tell what it is.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use crm_kernel::events::FIELDS;
use crm_kernel::people::{self, Person};
use crm_kernel::{Error, Result, TenantTx};
use crm_openapi::reading;
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::identifiers::{About, method_field};
use crate::store::{self, Marks};
use crate::{Contract, Kind, Shape, Wrap};

/// A service, as it describes today the messages of a version of its contract.
struct Described {
    contract: Contract,
    marks: Marks,
    /// The fields of its messages that say which method and which version they are.
    own: Vec<String>,
}

pub async fn forget(tx: &mut TenantTx, person: &Person) -> Result<()> {
    let mut services: HashMap<(Uuid, Option<String>), Option<Described>> = HashMap::new();
    for message in people::messages(tx, person).await? {
        let version = message.contract_version.clone();
        let service = match services.entry((message.service_id, version)) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(new) => {
                let (service, version) = new.key();
                let found = described(tx, *service, version.as_deref()).await?;
                new.insert(found)
            }
        };
        let Some(content) = message.content.as_object() else {
            continue;
        };
        let places = told(service.as_ref(), message.method.as_deref(), content);
        people::empty_message(tx, person, message.id, &places).await?;
    }
    Ok(())
}

/// `None` if nobody can tell any more what its messages say.
async fn described(
    tx: &mut TenantTx,
    id: Uuid,
    version: Option<&str>,
) -> Result<Option<Described>> {
    let service = match store::service(tx, id).await {
        Err(Error::NotFound) => return Ok(None),
        found => found?,
    };
    // One that is no longer taken still tells what its messages say, as long as it is kept.
    let mut versions = service.versions.iter();
    let Some(version) = versions.find(|one| Some(one.name.as_str()) == version) else {
        return Ok(None);
    };
    let files = store::contract(tx, version.contract_id).await?.files.0;
    let Ok((_, contract)) = reading::again::<Contract>(files).await else {
        return Ok(None);
    };
    let said = service.version_source.zip(service.version_name.as_deref());
    let own = [
        method_field(service.method_source, &service.method_name),
        said.and_then(|(source, name)| method_field(source, name)),
    ];
    Ok(Some(Described {
        contract,
        marks: version.personal.0.clone(),
        own: own.into_iter().flatten().map(str::to_owned).collect(),
    }))
}

/// What to empty in a message, each place with the names and the ranks that lead there.
fn told(
    service: Option<&Described>,
    method: Option<&str>,
    content: &Map<String, Value>,
) -> Vec<Vec<String>> {
    let body = service.and_then(|service| {
        let mut methods = service.contract.methods.iter();
        let method = methods.find(|one| Some(one.name.as_str()) == method)?;
        method.body.as_ref()
    });
    let is_own = |name| service.is_some_and(|service| service.own.contains(name));
    let mut found = Vec::new();
    for (name, value) in content {
        if FIELDS.contains(&name.as_str()) {
            continue;
        }
        let place = vec![name.clone()];
        match service.zip(body) {
            Some((service, body)) => {
                let about = About {
                    contract: &service.contract,
                    marks: &service.marks,
                };
                let at = Place {
                    about: &about,
                    found: &mut found,
                };
                let is_told = about.fields(&[whole(body)], name).is_some();
                // Nobody describes it in the contract: the CRM knows what it is.
                if is_told || !is_own(name) {
                    at.field(&[whole(body)], place, value);
                }
            }
            None if !is_own(name) => found.push(place),
            None => {}
        }
    }
    found
}

/// What a value can be: a shape, and what is still around it here.
type Seen<'a> = (&'a Shape, &'a [Wrap]);

fn whole(shape: &Shape) -> Seen<'_> {
    (shape, shape.wraps.as_slice())
}

impl<'a> About<'a> {
    /// What the field of an object can be. `None` if nobody describes it, or if it is about
    /// people.
    fn fields(&self, object: &[Seen<'a>], name: &String) -> Option<Vec<Seen<'a>>> {
        let mut next = Vec::new();
        for (shape, wraps) in object {
            match wraps.split_first() {
                // Its names are free.
                Some((Wrap::Map, inside)) => next.push((*shape, inside)),
                Some((Wrap::List, _)) => {}
                None => {
                    for key in self.with_parts(&shape.models) {
                        let model = self.contract.models.iter().find(|model| model.key == key);
                        let fields = model.into_iter().flat_map(|model| &model.fields);
                        for field in fields.filter(|field| field.key == *name) {
                            if self.is_marked(key, Some(name)) {
                                return None;
                            }
                            next.push(whole(&field.shape));
                        }
                    }
                }
            }
        }
        (!next.is_empty()).then_some(next)
    }
}

struct Place<'p, 'a> {
    about: &'p About<'a>,
    found: &'p mut Vec<Vec<String>>,
}

impl<'a> Place<'_, 'a> {
    fn field(self, object: &[Seen<'a>], place: Vec<String>, value: &Value) {
        let name = place.last().expect("a field has a name");
        match self.about.fields(object, name) {
            Some(seen) => self.value(&seen, place, value),
            None => self.found.push(place),
        }
    }

    fn value(self, seen: &[Seen<'a>], place: Vec<String>, value: &Value) {
        let Self { about, found } = self;
        let under = |name: String| {
            let mut place = place.clone();
            place.push(name);
            place
        };
        match value {
            Value::Null => {}
            Value::Object(fields) => {
                for (name, value) in fields {
                    Place { about, found }.field(seen, under(name.clone()), value);
                }
            }
            Value::Array(values) => {
                let inside = seen.iter().filter_map(|(shape, wraps)| {
                    let (first, inside) = wraps.split_first()?;
                    (*first == Wrap::List).then_some((*shape, inside))
                });
                let inside: Vec<_> = inside.collect();
                if inside.is_empty() {
                    return found.push(place);
                }
                for (rank, value) in values.iter().enumerate() {
                    Place { about, found }.value(&inside, under(rank.to_string()), value);
                }
            }
            Value::Bool(_) | Value::Number(_) | Value::String(_) => {
                let is_told = seen.iter().any(|(shape, wraps)| {
                    let mut kinds = shape.kinds.iter();
                    wraps.is_empty() && kinds.any(|kind| !matches!(kind, Kind::Object | Kind::List))
                });
                if !is_told {
                    found.push(place);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Field, Method, Model};
    use serde_json::json;

    fn shape(models: &[&str], wraps: &[Wrap], kind: Kind) -> Shape {
        Shape {
            wraps: wraps.to_vec(),
            kinds: vec![kind],
            models: models.iter().map(|key| (*key).to_owned()).collect(),
            ..Shape::default()
        }
    }

    fn model(key: &str, fields: Vec<(&str, Shape)>) -> Model {
        let field = |(key, shape): (&str, Shape)| Field {
            key: key.to_owned(),
            required: false,
            documentation: None,
            shape,
        };
        Model {
            key: key.to_owned(),
            fields: fields.into_iter().map(field).collect(),
            ..Model::default()
        }
    }

    /// An order with its client and its lines. The client is someone.
    fn service() -> Described {
        let text = || shape(&[], &[], Kind::Text);
        let order = model(
            "Order",
            vec![
                ("number", text()),
                ("client", shape(&["Client"], &[], Kind::Object)),
                ("lines", shape(&["Line"], &[Wrap::List], Kind::Object)),
                ("codes", shape(&[], &[Wrap::Map], Kind::Text)),
                ("free", Shape::default()),
            ],
        );
        let client = model("Client", vec![("name", text()), ("city", text())]);
        let line = model("Line", vec![("item", text()), ("engraving", text())]);
        let marks = [("Client", vec!["name"]), ("Line", vec!["engraving"])];
        let marks = marks.map(|(key, names)| {
            let names = names.into_iter().map(str::to_owned).collect();
            (key.to_owned(), names)
        });
        Described {
            contract: Contract {
                methods: vec![Method {
                    name: "order.created".to_owned(),
                    documentation: None,
                    body: Some(shape(&["Order"], &[], Kind::Object)),
                }],
                models: vec![order, client, line],
                ..Contract::default()
            },
            marks: marks.into_iter().collect(),
            own: vec!["type".to_owned()],
        }
    }

    fn places(service: Option<&Described>, method: &str, content: Value) -> Vec<String> {
        let found = told(service, Some(method), content.as_object().unwrap());
        let mut found: Vec<_> = found.iter().map(|place| place.join(".")).collect();
        found.sort();
        found
    }

    #[test]
    fn what_is_marked_goes_and_what_nobody_describes_too() {
        let content = json!({
            "_sender": "shop", "type": "order.created", "number": "C-1",
            "client": {"name": "Julie", "city": "Lyon", "nickname": "Ju"},
            "lines": [{"item": "ring"}, {"item": "ring", "engraving": "Julie"}],
            "codes": {"summer": "S1"}, "free": "anything", "other": 1, "nothing": null,
        });
        assert_eq!(
            places(Some(&service()), "order.created", content),
            [
                "client.name",
                "client.nickname",
                "free",
                "lines.1.engraving",
                "nothing",
                "other"
            ]
        );
    }

    #[test]
    fn a_value_that_is_not_as_described_goes() {
        let content = json!({"number": ["C-1"], "client": "Julie", "lines": {"item": "ring"}});
        assert_eq!(
            places(Some(&service()), "order.created", content),
            ["client", "lines.item", "number"]
        );
    }

    #[test]
    fn all_goes_when_nobody_describes_the_message() {
        let content = json!({"_sender": "shop", "type": "other", "number": "C-1"});
        assert_eq!(
            places(Some(&service()), "other", content.clone()),
            ["number"]
        );
        assert_eq!(places(None, "other", content), ["number", "type"]);
    }
}

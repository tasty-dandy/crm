//! What a file tells about itself, as the JSON of `sdk/GUIDE.md`.

use alloc::string::ToString;
use alloc::vec::Vec;

use serde_json::{Map, Value, json};

use crate::FORMAT;
use crate::inside::{Choice, Field, Service, Texts};

fn texts(texts: Texts) -> Value {
    let all = texts
        .iter()
        .map(|(code, text)| (code.to_string(), Value::from(*text)));
    Value::Object(all.collect::<Map<_, _>>())
}

fn choices(all: &[Choice]) -> Vec<Value> {
    let choice = |(key, label): &Choice| json!({"key": key, "label": texts(label)});
    all.iter().map(choice).collect()
}

fn fields(all: &[Field]) -> Vec<Value> {
    let field = |field: &Field| {
        let mut told = json!({
            "key": field.key,
            "label": texts(field.label),
            "type": field.kind,
            "required": field.required,
        });
        if !field.choices.is_empty() {
            told["choices"] = choices(field.choices).into();
        }
        told
    };
    all.iter().map(field).collect()
}

pub(crate) fn file(services: &[Service]) -> Value {
    let service = |service: &Service| {
        json!({
            "key": service.key,
            "label": texts(service.label),
            "description": texts(service.description),
            "inputs": fields(service.inputs),
            "outputs": fields(service.outputs),
            "refusals": choices(service.refusals),
        })
    };
    let services: Vec<_> = services.iter().map(service).collect();
    // Nothing can be asked from the CRM yet: the place is kept.
    json!({"format": FORMAT, "needs": [], "services": services})
}

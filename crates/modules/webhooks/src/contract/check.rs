//! Whether a message is as its contract says: each field that it must have is there, and
//! each one has the right type. What the contract does not describe is no fault, nor is a
//! format or a list of values that is not respected: nothing is lost with these.

use crm_kernel::events::{Fault, Wrong};

use super::{MAX_LEAPS, Place, Reader, Source, Stop};
use crate::Reason;
use crate::document::Node;

/// Of what it takes to compare a message, in the same unit as `MAX_WORK`.
const MAX_WORK: usize = 64 * 1024 * 1024;
/// The first ones are enough to understand.
const MAX_FAULTS: usize = 20;
/// Of the name of a field, as it is told.
const MAX_NAME: usize = 300;

/// Too complex to be compared.
#[derive(Debug, PartialEq, Eq)]
pub struct Unchecked;

/// Names of the methods that the contract has.
pub fn has(sources: &[Source], method: &str) -> bool {
    let main = sources.first();
    main.is_some_and(|main| {
        let webhooks = main.content.map("webhooks");
        webhooks.is_some_and(|all| all.contains_key(method))
    })
}

/// What is wrong in a message of this method.
pub fn faults(sources: &[Source], method: &str, message: &Node) -> Result<Vec<Fault>, Unchecked> {
    let Some(main) = sources.first() else {
        return Ok(Vec::new());
    };
    let top = Place {
        file: 0,
        path: String::new(),
        node: &main.content,
    };
    let mut check = Check {
        reader: Reader {
            sources,
            left: MAX_WORK,
            found: Default::default(),
            waiting: Default::default(),
            inside: Vec::new(),
        },
        at: Vec::new(),
        faults: Vec::new(),
    };
    let item = top.at("webhooks").and_then(|all| all.at(method));
    let Some(item) = item else {
        return Ok(Vec::new());
    };
    let schema = match check.reader.follow(item) {
        Ok(item) => check.reader.schema_of(&item),
        Err(stop) => Err(stop),
    };
    match schema {
        Ok(Some(schema)) => check.compare(schema, message, 0)?,
        Ok(None) => {}
        Err(stop) => passed(stop)?,
    }
    Ok(check.faults)
}

/// A part that is not there says nothing.
fn passed(stop: Stop) -> Result<(), Unchecked> {
    match stop {
        Stop::Refused(Reason::ContractTooComplex) => Err(Unchecked),
        _ => Ok(()),
    }
}

/// Where a value is in the message.
#[derive(Clone, Copy)]
enum Step<'a> {
    Name(&'a str),
    /// A name that the contract leaves free: it may be about someone.
    Free,
    Rank(usize),
}

struct Check<'a, 'm> {
    reader: Reader<'a>,
    at: Vec<Step<'m>>,
    faults: Vec<Fault>,
}

impl<'a, 'm> Check<'a, 'm> {
    /// Where the value being compared is.
    fn place(&self) -> String {
        let mut field = String::new();
        for step in &self.at {
            if !field.is_empty() && !matches!(step, Step::Rank(_)) {
                field.push('.');
            }
            match step {
                Step::Rank(rank) => field.push_str(&format!("[{rank}]")),
                Step::Name(name) => field.push_str(name),
                Step::Free => field.push('*'),
            }
        }
        field
    }

    fn wrong(&mut self, field: String, wrong: Wrong) {
        let field = match field.char_indices().nth(MAX_NAME) {
            Some((end, _)) => format!("{}…", &field[..end]),
            None => field,
        };
        self.add(Fault { field, wrong });
    }

    fn add(&mut self, fault: Fault) {
        if self.faults.len() < MAX_FAULTS && !self.faults.contains(&fault) {
            self.faults.push(fault);
        }
    }

    fn inside(
        &mut self,
        step: Step<'m>,
        schema: Place<'a>,
        value: &'m Node,
    ) -> Result<(), Unchecked> {
        self.at.push(step);
        let done = self.compare(schema, value, 0);
        self.at.pop();
        done
    }

    /// `leaps`: how many schemas were read for this very value. One that leads to itself
    /// says nothing.
    fn compare(
        &mut self,
        schema: Place<'a>,
        value: &'m Node,
        leaps: usize,
    ) -> Result<(), Unchecked> {
        if let Err(stop) = self.reader.spend(0) {
            return passed(stop);
        }
        if leaps > MAX_LEAPS || self.faults.len() >= MAX_FAULTS {
            return Ok(());
        }
        let node = schema.node;
        if *node == Node::Bool(false) {
            self.wrong(self.place(), Wrong::Type);
            return Ok(());
        }
        // What is next to a reference counts too.
        if let Some(reference) = node.text("$ref") {
            let spent = self.reader.spend(reference.len());
            match spent.and_then(|()| self.reader.target(&schema, reference)) {
                Ok(target) => self.compare(target, value, leaps + 1)?,
                Err(stop) => passed(stop)?,
            }
        }
        if !has_type(node, value) {
            self.wrong(self.place(), Wrong::Type);
            return Ok(());
        }
        for part in schema.items("allOf") {
            self.compare(part, value, leaps + 1)?;
        }
        for way in ["anyOf", "oneOf"] {
            self.one_of(schema.items(way), value, leaps)?;
        }
        match value {
            Node::Map(members) => {
                for name in node.list("required") {
                    if let Node::Text(name) = name
                        && !members.contains_key(name)
                    {
                        let mut field = self.place();
                        if !field.is_empty() {
                            field.push('.');
                        }
                        self.wrong(field + name, Wrong::Missing);
                    }
                }
                let known = schema.at("properties");
                // By names that are free, or that follow a pattern.
                let others = schema.at("additionalProperties");
                let others = others.filter(|_| node.get("patternProperties").is_none());
                for (name, value) in members {
                    let own = known.as_ref().and_then(|known| known.at(name));
                    if let Some(own) = own {
                        self.inside(Step::Name(name), own, value)?;
                    } else if let Some(others) = &others
                        // More than what is described is no fault.
                        && matches!(others.node, Node::Map(_))
                    {
                        self.inside(Step::Free, others.clone(), value)?;
                    }
                }
            }
            Node::List(items) => {
                let first = schema.items("prefixItems");
                let others = schema.at("items");
                for (rank, value) in items.iter().enumerate() {
                    if let Some(item) = first.get(rank).or(others.as_ref()) {
                        self.inside(Step::Rank(rank), item.clone(), value)?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// As one of them says, whichever it is. Otherwise, the nearest one is told.
    fn one_of(
        &mut self,
        ways: Vec<Place<'a>>,
        value: &'m Node,
        leaps: usize,
    ) -> Result<(), Unchecked> {
        let before = std::mem::take(&mut self.faults);
        let mut nearest: Option<Vec<Fault>> = None;
        for way in ways {
            self.compare(way, value, leaps + 1)?;
            let faults = std::mem::take(&mut self.faults);
            let is_nearer = |other: &Vec<Fault>| rank(&faults) < rank(other);
            if nearest.as_ref().is_none_or(is_nearer) {
                nearest = Some(faults);
            }
            if nearest.as_ref().is_some_and(Vec::is_empty) {
                break;
            }
        }
        self.faults = before;
        for fault in nearest.unwrap_or_default() {
            self.add(fault);
        }
        Ok(())
    }
}

/// One that is of another type altogether comes last.
fn rank(faults: &[Fault]) -> (usize, usize) {
    let types = faults.iter().filter(|fault| fault.wrong == Wrong::Type);
    (types.count(), faults.len())
}

/// Whether the value is of one of the types that the schema gives, if it gives any.
fn has_type(schema: &Node, value: &Node) -> bool {
    let is = |name: &str| match (name, value) {
        ("null", Node::Null)
        | ("boolean", Node::Bool(_))
        | ("number", Node::Number(_))
        | ("string", Node::Text(_))
        | ("array", Node::List(_))
        | ("object", Node::Map(_)) => true,
        ("integer", Node::Number(number)) => number.fract() == 0.0,
        _ => false,
    };
    match schema.get("type") {
        Some(Node::Text(name)) => is(name),
        Some(Node::List(names)) => names
            .iter()
            .any(|name| matches!(name, Node::Text(name) if is(name))),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document;

    /// `missing client.email`, for a contract with one method.
    fn told(schema: &str, models: &str, message: &str) -> Vec<String> {
        let text = format!(
            r#"{{ "openapi": "3.1.0", "webhooks": {{ "sent": {{ "post": {{ "requestBody": {{
            "content": {{ "application/json": {{ "schema": {schema} }} }} }} }} }} }},
            "components": {{ "schemas": {{ {models} }} }} }}"#
        );
        let sources = [Source {
            address: None,
            content: document::read(&text).unwrap(),
        }];
        assert!(has(&sources, "sent"));
        let message = document::message(message).unwrap();
        let faults = faults(&sources, "sent", &message).unwrap().into_iter();
        faults
            .map(|fault| format!("{:?} {}", fault.wrong, fault.field).to_lowercase())
            .collect()
    }

    const ORDER: &str = r##"{ "$ref": "#/components/schemas/Order" }"##;
    const MODELS: &str = r##"
        "Order": { "type": "object", "required": ["number", "client"], "properties": {
            "number": { "type": "string" },
            "total": { "type": "number" },
            "client": { "$ref": "#/components/schemas/Client" },
            "lines": { "type": "array", "items": { "type": "object", "required": ["item"],
                "properties": { "item": { "type": "string" }, "quantity": { "type": "integer" } } } },
            "labels": { "type": "object", "additionalProperties": { "type": "string" } } } },
        "Client": { "type": "object", "required": ["email"], "properties": {
            "email": { "type": ["string", "null"] },
            "parent": { "$ref": "#/components/schemas/Client" } } }"##;

    #[test]
    fn a_message_as_the_contract_says() {
        let good = r#"{ "_type": "sent", "number": "C-1", "total": 12, "unknown": [1],
            "client": { "email": null, "parent": { "email": "a@b.c" } },
            "lines": [{ "item": "x", "quantity": 2.0 }], "labels": { "a": "b" } }"#;
        assert!(told(ORDER, MODELS, good).is_empty());
        // Nothing is said of it.
        assert!(told("{}", "", r#"{ "a": 1 }"#).is_empty());
        assert!(told("true", "", r#"{ "a": 1 }"#).is_empty());
    }

    #[test]
    fn each_fault_has_the_name_of_its_field() {
        let bad = r#"{ "total": "12", "client": { "parent": {} }, "lines": [
            { "item": "x" }, { "quantity": 1.5 }, 3], "labels": { "claire@morvan.fr": 1 } }"#;
        assert_eq!(
            told(ORDER, MODELS, bad),
            [
                "missing number",
                "type total",
                "missing client.email",
                "missing client.parent.email",
                "missing lines[1].item",
                "type lines[1].quantity",
                "type lines[2]",
                "type labels.*",
            ]
        );
        assert_eq!(told(ORDER, MODELS, "[]"), ["type "]);
    }

    #[test]
    fn one_of_several() {
        let either = r##"{ "oneOf": [{ "$ref": "#/components/schemas/Client" }, { "type": "string" },
            { "type": "object", "required": ["phone"] }] }"##;
        for good in [r#"{ "email": "a" }"#, "\"a\"", r#"{ "phone": "1" }"#] {
            assert!(told(either, MODELS, good).is_empty(), "{good}");
        }
        assert_eq!(told(either, MODELS, "{}"), ["missing email"]);
        let all = r##"{ "allOf": [{ "$ref": "#/components/schemas/Client" }, { "required": ["phone"] }] }"##;
        assert_eq!(told(all, MODELS, "{}"), ["missing email", "missing phone"]);
    }

    #[test]
    fn what_has_no_end_stops() {
        let itself = r##""Loop": { "allOf": [{ "$ref": "#/components/schemas/Loop" }], "required": ["a"] }"##;
        let found = told(r##"{ "$ref": "#/components/schemas/Loop" }"##, itself, "{}");
        assert_eq!(found, ["missing a"]);
        // Eight times as many at each step.
        let many: Vec<String> = (0..30)
            .map(|level| {
                let next = format!("{{ \"$ref\": \"#/components/schemas/L{}\" }}", level + 1);
                let several = vec![next; 8].join(", ");
                format!("\"L{level}\": {{ \"allOf\": [{several}] }}")
            })
            .collect();
        let text = format!(
            r##"{{ "openapi": "3.1.0", "webhooks": {{ "sent": {{ "post": {{ "requestBody": {{ "content":
            {{ "application/json": {{ "schema": {{ "$ref": "#/components/schemas/L0" }} }} }} }} }} }} }},
            "components": {{ "schemas": {{ {} }} }} }}"##,
            many.join(",")
        );
        let sources = [Source {
            address: None,
            content: document::read(&text).unwrap(),
        }];
        let message = document::message("{}").unwrap();
        assert_eq!(faults(&sources, "sent", &message), Err(Unchecked));
        // Many faults: the first ones only.
        let many = format!("[{}]", vec!["1"; 500].join(","));
        let list = r#"{ "type": "array", "items": { "type": "string" } }"#;
        assert_eq!(told(list, "", &many).len(), MAX_FAULTS);
    }
}

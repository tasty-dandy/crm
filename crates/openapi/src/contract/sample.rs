//! An answer as a contract announces it, for whoever writes what to keep of it before
//! anything was asked, and for what a copy does not really send.

use serde_json::{Map, Value};

use super::{Place, Reader, Source, Stop, calls, json_of};
use crate::document::Node;

const MAX_WORK: usize = 8 * 1024 * 1024;
/// Values that it has, and how deep they go: it is an example.
const MAX_VALUES: usize = 500;
const MAX_DEPTH: usize = 8;

/// What a method answers when all goes well. `null` if the contract does not say.
pub fn answer(sources: &[Source], key: &str) -> Result<Value, Stop> {
    let mut reader = Reader::new(sources, MAX_WORK);
    let Some((_, place)) = calls::placed(&mut reader, sources, key)? else {
        return Ok(Value::Null);
    };
    let Some((_, answer)) = reader.good_answer(&place)? else {
        return Ok(Value::Null);
    };
    let media = answer.at("content").and_then(|content| json_of(&content));
    let Some(media) = media else {
        return Ok(Value::Null);
    };
    let media = reader.follow(media)?;
    let mut left = MAX_VALUES;
    if let Some(example) = media.node.get("example") {
        return Ok(written(example, &mut left));
    }
    let first = media.node.map("examples").and_then(|all| all.keys().next());
    if let Some(example) = first.and_then(|name| media.at("examples")?.at(name)) {
        let example = reader.follow(example)?;
        if let Some(value) = example.node.get("value") {
            return Ok(written(value, &mut left));
        }
    }
    match media.at("schema") {
        Some(schema) => Ok(reader.sample(schema, &mut left, 0)?.unwrap_or_default()),
        None => Ok(Value::Null),
    }
}

/// The same value, as JSON.
fn written(node: &Node, left: &mut usize) -> Value {
    let Some(less) = left.checked_sub(1) else {
        return Value::Null;
    };
    *left = less;
    match node {
        Node::Null => Value::Null,
        Node::Bool(value) => (*value).into(),
        Node::Number(number) if number.fract() == 0.0 && number.abs() < 1e15 => {
            (*number as i64).into()
        }
        Node::Number(number) => (*number).into(),
        Node::Text(text) => text.as_str().into(),
        Node::List(items) => items.iter().map(|one| written(one, left)).collect(),
        Node::Map(members) => {
            let members = members.iter();
            Value::Object(
                members
                    .map(|(name, one)| (name.clone(), written(one, left)))
                    .collect(),
            )
        }
    }
}

impl<'a> Reader<'a> {
    /// A value that suits a schema. `None` if it says nothing of it.
    fn sample(
        &mut self,
        schema: Place<'a>,
        left: &mut usize,
        depth: usize,
    ) -> Result<Option<Value>, Stop> {
        self.spend(0)?;
        if depth > MAX_DEPTH || *left == 0 {
            return Ok(None);
        }
        *left -= 1;
        let node = schema.node;
        let given = (node.get("const").or_else(|| node.get("example")))
            .or_else(|| node.list("examples").first())
            .or_else(|| node.get("default"))
            .or_else(|| node.list("enum").first());
        if let Some(given) = given {
            return Ok(Some(written(given, left)));
        }
        // With what is next to a reference, and all that it is made of.
        let mut parts = schema.items("allOf");
        if node.get("$ref").is_some() {
            parts.push(self.follow(schema.clone())?);
        }
        parts.extend(["oneOf", "anyOf"].iter().filter_map(|way| {
            let ways = schema.items(way);
            ways.into_iter().next()
        }));
        let mut all = Map::new();
        for part in parts {
            match self.sample(part, left, depth + 1)? {
                Some(Value::Object(members)) => all.extend(members),
                Some(other) => return Ok(Some(other)),
                None => {}
            }
        }
        if let (Some(own), Some(places)) = (node.map("properties"), schema.at("properties")) {
            for name in own.keys() {
                let value = match places.at(name) {
                    Some(place) => self.sample(place, left, depth + 1)?,
                    None => None,
                };
                all.insert(name.clone(), value.unwrap_or_default());
            }
        }
        if !all.is_empty() {
            return Ok(Some(Value::Object(all)));
        }
        let first = super::types(node).into_iter().find(|name| *name != "null");
        let is_list = node.get("items").is_some() || first == Some("array");
        Ok(match first {
            _ if is_list => {
                let item = match schema.at("items") {
                    Some(item) => self.sample(item, left, depth + 1)?,
                    None => None,
                };
                Some(Value::Array(item.into_iter().collect()))
            }
            Some("object") => Some(Value::Object(all)),
            Some("integer" | "number") => Some(0.into()),
            Some("boolean") => Some(true.into()),
            Some("string") => Some(text(node.text("format")).into()),
            _ => None,
        })
    }
}

fn text(format: Option<&str>) -> &'static str {
    match format {
        Some("date") => "2027-01-31",
        Some("date-time") => "2027-01-31T09:00:00Z",
        Some("email") => "name@example.com",
        Some("uri" | "url") => "https://example.com",
        Some("uuid") => "00000000-0000-0000-0000-000000000000",
        _ => "text",
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::document;

    fn told(content: &str) -> Value {
        let text = format!(
            r##"{{ "openapi": "3.1.0", "paths": {{ "/a": {{ "get": {{ "responses": {{ "200": {{
            "content": {{ "application/json": {content} }} }} }} }} }} }},
            "components": {{ "schemas": {{ "Node": {{ "type": "object", "properties": {{
                "id": {{ "type": "string", "example": "n-1" }},
                "next": {{ "$ref": "#/components/schemas/Node" }} }} }} }} }} }}"##
        );
        let sources = [Source {
            address: None,
            content: document::read(&text).unwrap(),
        }];
        answer(&sources, "GET /a").unwrap()
    }

    #[test]
    fn an_answer_is_as_the_contract_says() {
        assert_eq!(
            told(r#"{ "example": { "id": 1.5 } }"#),
            json!({ "id": 1.5 })
        );
        assert_eq!(
            told(r#"{ "examples": { "one": { "value": [1] } } }"#),
            json!([1])
        );
        let schema = r#"{ "schema": { "allOf": [{ "properties": { "a": { "type": "string" } } }],
            "properties": { "at": { "type": ["null", "string"], "format": "date" },
                "state": { "enum": ["sent", "failed"] }, "count": { "type": "integer" },
                "lines": { "type": "array", "items": { "type": "boolean" } } } } }"#;
        assert_eq!(
            told(schema),
            json!({ "a": "text", "at": "2027-01-31", "state": "sent", "count": 0, "lines": [true] })
        );
        assert_eq!(told("{}"), Value::Null);
    }

    #[test]
    fn what_contains_itself_stops() {
        let node = told(r##"{ "schema": { "$ref": "#/components/schemas/Node" } }"##);
        assert_eq!(node["next"]["id"], "n-1");
        assert!(node.to_string().len() < 1000);
    }
}

//! Contracts in OpenAPI 3.0, turned into 3.1: nothing else has to know that there are two.
//!
//! Only what is told of a value, or checked in it, is changed: whether it can be `null`.

use indexmap::IndexMap;

use crate::document::Node;
use crate::{Source, contract};

/// What has names of its own instead of words of the contract.
const NAMES: [&str; 11] = [
    "properties",
    "patternProperties",
    "schemas",
    "responses",
    "parameters",
    "requestBodies",
    "headers",
    "paths",
    "content",
    "callbacks",
    "securitySchemes",
];
/// What is given as it is: nothing in there is a word of the contract.
const VALUES: [&str; 4] = ["example", "examples", "default", "enum"];

/// The first one says which version they all are.
pub fn renew(sources: &mut [Source]) {
    let main = sources.first();
    if main.is_some_and(|main| contract::is_old(&main.content)) {
        for source in sources {
            walk(&mut source.content, false);
        }
    }
}

/// `names`: what is right inside has names of its own.
fn walk(node: &mut Node, names: bool) {
    match node {
        Node::List(items) => items.iter_mut().for_each(|item| walk(item, false)),
        Node::Map(members) => {
            for (key, member) in members.iter_mut() {
                if names || !VALUES.contains(&key.as_str()) {
                    walk(member, !names && NAMES.contains(&key.as_str()));
                }
            }
            if !names && members.get("nullable") == Some(&Node::Bool(true)) {
                can_be_null(members);
            }
        }
        _ => {}
    }
}

fn can_be_null(members: &mut IndexMap<String, Node>) {
    members.shift_remove("nullable");
    let null = || Node::Text("null".to_owned());
    let ways = ["allOf", "oneOf", "anyOf"];
    let is_made = ways.iter().any(|way| members.contains_key(*way));
    match members.get_mut("type") {
        Some(kind @ Node::Text(_)) => {
            let known = std::mem::replace(kind, Node::Null);
            *kind = Node::List(vec![known, null()]);
        }
        // `nullable: true, allOf: [$ref]`: the same, or nothing.
        None if is_made => {
            let words = members.get("description").cloned();
            let nothing = Node::Map(IndexMap::from([("type".to_owned(), null())]));
            let same = Node::Map(std::mem::take(members));
            let ways = Node::List(vec![same, nothing]);
            members.insert("anyOf".to_owned(), ways);
            members.extend(words.map(|words| ("description".to_owned(), words)));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document;

    fn renewed(text: &str) -> Node {
        let mut sources = [Source {
            address: None,
            content: document::read(text).unwrap(),
        }];
        renew(&mut sources);
        let [source] = sources;
        source.content
    }

    #[test]
    fn what_can_be_null_is_told_as_in_the_new_version() {
        let old = r##"{ "openapi": "3.0.3", "components": { "schemas": {
            "A": { "type": "object", "nullable": true, "properties": {
                "nullable": { "type": "boolean" },
                "example": { "type": "string", "nullable": true },
                "b": { "nullable": true, "description": "Mine", "allOf": [{ "$ref": "#/b" }] },
                "c": { "type": "string", "nullable": false } },
              "example": { "type": "text", "nullable": true } } } } }"##;
        let new = r##"{ "openapi": "3.0.3", "components": { "schemas": {
            "A": { "type": ["object", "null"], "properties": {
                "nullable": { "type": "boolean" },
                "example": { "type": ["string", "null"] },
                "b": { "anyOf": [{ "description": "Mine", "allOf": [{ "$ref": "#/b" }] },
                                 { "type": "null" }], "description": "Mine" },
                "c": { "type": "string", "nullable": false } },
              "example": { "type": "text", "nullable": true } } } } }"##;
        assert_eq!(renewed(old), document::read(new).unwrap());
    }

    #[test]
    fn a_contract_of_now_stays_as_it_is() {
        let now = r#"{ "openapi": "3.1.0", "a": { "type": "string", "nullable": true } }"#;
        assert_eq!(renewed(now), document::read(now).unwrap());
    }
}

//! A file of a contract, as JSON or YAML: a tree whose size is limited while it is
//! read. Nothing here is trusted.

use std::cell::Cell;
use std::fmt;

use indexmap::IndexMap;
use serde::de::{DeserializeSeed, Deserializer, Error as _, MapAccess, SeqAccess, Visitor};

use crate::Reason;

/// Levels inside one another.
const MAX_DEPTH: usize = 64;
/// Values in a file, once what it repeats is written out.
const MAX_NODES: usize = 200_000;
/// Bytes of their texts. A file that repeats itself has more of them than its own size.
const MAX_TEXTS: usize = 8 * 1024 * 1024;

/// In the order of the file: it is that of the screens too.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Node>),
    Map(IndexMap<String, Node>),
}

impl Node {
    pub fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Self::Map(members) => members.get(key),
            _ => None,
        }
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Self::Text(text)) => Some(text),
            _ => None,
        }
    }

    pub fn map(&self, key: &str) -> Option<&IndexMap<String, Node>> {
        match self.get(key) {
            Some(Self::Map(members)) => Some(members),
            _ => None,
        }
    }

    pub fn list(&self, key: &str) -> &[Node] {
        match self.get(key) {
            Some(Self::List(items)) => items,
            _ => &[],
        }
    }
}

pub fn read(text: &str) -> Result<Node, Reason> {
    let text = text.trim_start_matches('\u{feff}');
    let room = Room::new();
    let mut json = serde_json::Deserializer::from_str(text);
    let found = Seed::new(&room).deserialize(&mut json);
    let error = match found.and_then(|node| json.end().map(|()| node)) {
        Ok(node) => return Ok(node),
        Err(_) if room.over.get() => return Err(Reason::ContractTooComplex),
        Err(error) => error,
    };
    let place = (Some(error.line()), Some(error.column()));
    let room = Room::new();
    let found = serde_saphyr::with_deserializer_from_str_with_options(text, yaml(), |file| {
        Seed::new(&room).deserialize(file)
    });
    let error = match found {
        Ok(node) => return Ok(node),
        Err(_) if room.over.get() => return Err(Reason::ContractTooComplex),
        Err(error) => error,
    };
    if is_limit(&error) {
        return Err(Reason::ContractTooComplex);
    }
    // What starts like JSON is JSON with a mistake in it.
    let (line, column) = if text.trim_start().starts_with(['{', '[']) {
        place
    } else {
        let at = error.location();
        let number = |number: u64| usize::try_from(number).ok();
        (
            at.and_then(|at| number(at.line())),
            at.and_then(|at| number(at.column())),
        )
    };
    Err(Reason::ContractUnreadable { line, column })
}

/// A message, in JSON and nothing else. It says each thing once: two values for the same
/// name could be read in two ways.
pub fn message(text: &str) -> Option<Node> {
    let room = Room::new();
    let mut json = serde_json::Deserializer::from_str(text);
    let node = Seed::new(&room).deserialize(&mut json).ok()?;
    json.end().ok()?;
    Some(node)
}

fn yaml() -> serde_saphyr::Options {
    serde_saphyr::options! {
        budget: serde_saphyr::budget! {
            max_depth: MAX_DEPTH,
            max_nodes: MAX_NODES,
            max_events: 2 * MAX_NODES,
            max_recorded_anchor_events: 2 * MAX_NODES,
            max_recorded_anchor_bytes: MAX_TEXTS,
            max_total_scalar_bytes: MAX_TEXTS,
            max_documents: 1,
            // What the aliases bring is counted for itself, below.
            enforce_alias_anchor_ratio: false,
        },
        alias_limits: serde_saphyr::alias_limits! {
            max_total_replayed_events: 2 * MAX_NODES,
            max_replay_stack_depth: MAX_DEPTH,
        },
    }
}

fn is_limit(error: &serde_saphyr::Error) -> bool {
    use serde_saphyr::Error;
    matches!(
        error.original_error(),
        Error::Budget { .. }
            | Error::AliasReplayLimitExceeded { .. }
            | Error::AliasReplayStackDepthExceeded { .. }
            | Error::AliasExpansionLimitExceeded { .. }
    )
}

/// What can still be read.
struct Room {
    nodes: Cell<usize>,
    texts: Cell<usize>,
    over: Cell<bool>,
}

impl Room {
    fn new() -> Self {
        Self {
            nodes: Cell::new(MAX_NODES),
            texts: Cell::new(MAX_TEXTS),
            over: Cell::new(false),
        }
    }

    fn take<E: serde::de::Error>(&self, from: &Cell<usize>, count: usize) -> Result<(), E> {
        match from.get().checked_sub(count) {
            Some(left) => {
                from.set(left);
                Ok(())
            }
            None => Err(self.full()),
        }
    }

    fn text<E: serde::de::Error>(&self, text: &str) -> Result<(), E> {
        if text.contains('\0') {
            // The database cannot keep it.
            return Err(E::custom("a character that is no text"));
        }
        self.take(&self.texts, text.len())
    }

    fn full<E: serde::de::Error>(&self) -> E {
        self.over.set(true);
        E::custom("too complex")
    }
}

#[derive(Clone, Copy)]
struct Seed<'a> {
    room: &'a Room,
    depth: usize,
}

impl<'a> Seed<'a> {
    fn new(room: &'a Room) -> Self {
        Self { room, depth: 0 }
    }

    fn inside<E: serde::de::Error>(self) -> Result<Self, E> {
        let depth = self.depth + 1;
        if depth > MAX_DEPTH {
            return Err(self.room.full());
        }
        Ok(Self { depth, ..self })
    }
}

impl<'de> DeserializeSeed<'de> for Seed<'_> {
    type Value = Node;

    fn deserialize<D: Deserializer<'de>>(self, from: D) -> Result<Node, D::Error> {
        self.room.take(&self.room.nodes, 1)?;
        from.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Seed<'_> {
    type Value = Node;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a value")
    }

    fn visit_unit<E>(self) -> Result<Node, E> {
        Ok(Node::Null)
    }

    fn visit_none<E>(self) -> Result<Node, E> {
        Ok(Node::Null)
    }

    fn visit_some<D: Deserializer<'de>>(self, from: D) -> Result<Node, D::Error> {
        from.deserialize_any(self)
    }

    fn visit_bool<E>(self, value: bool) -> Result<Node, E> {
        Ok(Node::Bool(value))
    }

    fn visit_i64<E>(self, number: i64) -> Result<Node, E> {
        Ok(Node::Number(number as f64))
    }

    fn visit_u64<E>(self, number: u64) -> Result<Node, E> {
        Ok(Node::Number(number as f64))
    }

    fn visit_f64<E>(self, number: f64) -> Result<Node, E> {
        Ok(Node::Number(number))
    }

    fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Node, E> {
        self.room.text(text)?;
        Ok(Node::Text(text.to_owned()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Node, A::Error> {
        let seed = self.inside()?;
        let mut list = Vec::new();
        while let Some(item) = items.next_element_seed(seed)? {
            list.push(item);
        }
        Ok(Node::List(list))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut members: A) -> Result<Node, A::Error> {
        let seed = self.inside()?;
        let mut map = IndexMap::new();
        while let Some(Key(key)) = members.next_key()? {
            self.room.text(&key)?;
            let value = members.next_value_seed(seed)?;
            if map.insert(key, value).is_some() {
                return Err(A::Error::custom("the same key twice"));
            }
        }
        Ok(Node::Map(map))
    }
}

/// In YAML, a key can be a number: `200:`.
struct Key(String);

impl<'de> serde::Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct AsText;
        impl Visitor<'_> for AsText {
            type Value = Key;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a name")
            }
            fn visit_str<E>(self, text: &str) -> Result<Key, E> {
                Ok(Key(text.to_owned()))
            }
            fn visit_u64<E>(self, number: u64) -> Result<Key, E> {
                Ok(Key(number.to_string()))
            }
            fn visit_i64<E>(self, number: i64) -> Result<Key, E> {
                Ok(Key(number.to_string()))
            }
            fn visit_f64<E>(self, number: f64) -> Result<Key, E> {
                Ok(Key(number.to_string()))
            }
            fn visit_bool<E>(self, value: bool) -> Result<Key, E> {
                Ok(Key(value.to_string()))
            }
        }
        from.deserialize_any(AsText)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_and_yaml_say_the_same() {
        let json = r#"{ "b": [1, true, null, "x"], "a": { "200": 1.5 } }"#;
        let yaml = "b: [1, true, null, x]\na:\n  200: 1.5\n";
        let node = read(json).unwrap();
        assert_eq!(node, read(yaml).unwrap());
        let Node::Map(members) = &node else { panic!() };
        // As written, not sorted.
        assert_eq!(members.keys().collect::<Vec<_>>(), ["b", "a"]);
    }

    #[test]
    fn what_is_repeated_is_written_out() {
        let node = read("a: &it { k: v }\nb: *it\nc:\n  <<: *it\n  d: 1\n").unwrap();
        assert_eq!(node.get("a"), node.get("b"));
        assert_eq!(node.get("c").unwrap().text("k"), Some("v"));
    }

    #[test]
    fn a_mistake_says_where() {
        let Err(Reason::ContractUnreadable { line, .. }) = read("{\n  \"a\": 1,\n  \"b\" 2\n}")
        else {
            panic!()
        };
        assert_eq!(line, Some(3));
        let Err(Reason::ContractUnreadable { line, .. }) = read("a: 1\nb: [1, 2\nc: 3\n") else {
            panic!()
        };
        assert!(line.is_some());
        for text in ["{\"a\": 1, \"a\": 2}", "a: 1\na: 2", "a: 1\n---\nb: 2"] {
            assert!(read(text).is_err(), "{text}");
        }
    }

    #[test]
    fn what_would_explode_is_refused() {
        let refused = |text: &str| {
            let start = std::time::Instant::now();
            let what = text.chars().take(60).collect::<String>();
            assert_eq!(read(text), Err(Reason::ContractTooComplex), "{what}");
            assert!(start.elapsed().as_secs() < 5, "{what}");
        };
        // A billion of them.
        let mut laughs = String::from("a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n");
        for level in 1..10 {
            let before = format!("*a{}", level - 1);
            let line = vec![before; 10].join(", ");
            laughs.push_str(&format!("a{level}: &a{level} [{line}]\n"));
        }
        refused(&laughs);
        // The same long text, many times.
        let long = format!(
            "a: &a {}\nb: [{}]\n",
            "x".repeat(100_000),
            vec!["*a"; 500].join(", ")
        );
        refused(&long);
        refused(&format!("{}{}", "[".repeat(100), "]".repeat(100)));
        refused(&format!("{}{}", "[".repeat(100_000), "]".repeat(100_000)));
        let deep: String = (0..100)
            .map(|level| format!("{}a:\n", " ".repeat(level)))
            .collect();
        refused(&deep);
        refused(&format!("[{}1]", "1,".repeat(MAX_NODES)));
    }

    #[test]
    fn a_message_is_json_only() {
        assert!(message(r#"{ "a": [1, { "b": null }] }"#).is_some());
        for text in [
            "",
            "a: 1",
            "{\"a\": 1, \"a\": 2}",
            "{} {}",
            "{\"a\": \"\\u0000\"}",
            "{\"a\"",
        ] {
            assert!(message(text).is_none(), "{text}");
        }
        let deep = |levels: usize| format!("{}{}", "[".repeat(levels), "]".repeat(levels));
        assert!(message(&deep(MAX_DEPTH)).is_some());
        assert!(message(&deep(MAX_DEPTH + 1)).is_none());
        assert!(message(&deep(100_000)).is_none());
    }

    #[test]
    fn what_contains_itself_is_refused() {
        assert!(read("a: &a\n  b: *a\n").is_err());
    }
}

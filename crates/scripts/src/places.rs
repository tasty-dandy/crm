//! Where a script reads each thing in its data, without running it: to show someone what a
//! change of these data touches. Inside what goes through a list, `$` is one of its
//! elements: it is followed from there.

use serde::{Deserialize, Serialize};
use urban_json::ast::{Node, NodeKind, ObjectNode, PathNode};

use crate::reads::names_of;
use crate::{Place, checks, script};

/// The functions of the engine that give `$` another meaning in their second argument: one
/// of the elements of the first.
const EACH: [&str; 9] = [
    "every",
    "filter",
    "find",
    "findindex",
    "map",
    "maxby",
    "minby",
    "some",
    "sort",
];

/// Something that a script reads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Read {
    /// Names from the top, without the ranks in the lists. Whatever is under the last one
    /// is read too.
    pub path: Vec<String>,
    pub at: Place,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Places {
    /// In the order of the script.
    pub reads: Vec<Read>,
    /// The first place where only the data can tell what is read.
    pub unseen: Option<Place>,
}

/// What a name stands for, from the top of the data. `None`: something that was computed.
type Known = Option<Vec<String>>;

/// What is known at some place of the script.
#[derive(Clone)]
struct Scope {
    /// `$`
    source: Known,
    variables: Vec<(String, Known)>,
}

pub fn of(script: &Node) -> Places {
    let mut places = Places::default();
    let top = Scope {
        source: Some(Vec::new()),
        variables: Vec::new(),
    };
    places.look(script, &top);
    places
        .reads
        .sort_by_key(|read| (read.at.line, read.at.column));
    places
}

impl Scope {
    fn of(&self, variable: Option<&str>) -> Known {
        let Some(name) = variable else {
            return self.source.clone();
        };
        let mut all = self.variables.iter().rev();
        all.find(|(known, _)| known == name)
            .and_then(|(_, known)| known.clone())
    }

    fn within(&self, source: Known) -> Self {
        Self {
            source,
            variables: self.variables.clone(),
        }
    }
}

impl Places {
    fn look(&mut self, node: &Node, scope: &Scope) {
        match &node.kind {
            NodeKind::Path(path) => self.read(node, path, scope),
            NodeKind::Variable(name) => {
                if let Some(path) = scope.of(Some(name)) {
                    self.add(node, path);
                }
            }
            NodeKind::Object(object) => self.object(object, scope),
            NodeKind::Call(call) => {
                let name = call.name.to_lowercase();
                let told = checks::FUNCTIONS.describe(&call.name);
                let moved = |rank: &usize| {
                    told.is_some_and(|told| {
                        told.path_args.contains(rank) || told.lazy_args.contains(rank)
                    }) && !checks::is_check(&name)
                };
                for (rank, argument) in call.arguments.iter().enumerate() {
                    if !moved(&rank) {
                        self.look(argument, scope);
                    } else if EACH.contains(&name.as_str()) {
                        let each = call.arguments.first();
                        let each = each.and_then(|each| self.target(each, scope));
                        self.look(argument, &scope.within(each));
                    } else {
                        self.unsee(argument);
                    }
                }
            }
            _ => node
                .children()
                .into_iter()
                .for_each(|one| self.look(one, scope)),
        }
    }

    fn object(&mut self, object: &ObjectNode, scope: &Scope) {
        let mut scope = scope.clone();
        if let Some(source) = &object.source {
            self.look(source, &scope);
            scope.source = self.target(source, &scope);
        }
        if let Some(condition) = &object.condition {
            self.look(condition, &scope);
        }
        for (name, value) in &object.variables {
            let target = self.target(value, &scope);
            // What only has another name is read where it is used.
            if target.is_none() {
                self.look(value, &scope);
            }
            scope.variables.push((name.to_string(), target));
        }
        for value in object.properties.values() {
            self.look(value, &scope);
        }
    }

    /// What a value is in the data, when it only is a part of them.
    fn target(&self, node: &Node, scope: &Scope) -> Known {
        match &node.kind {
            NodeKind::Variable(name) => scope.of(Some(name)),
            NodeKind::Path(path) => {
                let (names, whole) = names_of(&path.path);
                let mut from = scope.of(path.variable.as_deref()).filter(|_| whole)?;
                from.extend(names);
                Some(from)
            }
            _ => None,
        }
    }

    fn read(&mut self, node: &Node, path: &PathNode, scope: &Scope) {
        let (names, whole) = names_of(&path.path);
        match scope.of(path.variable.as_deref()) {
            Some(mut from) if whole => {
                from.extend(names);
                self.add(node, from);
            }
            // What was computed was read where it was.
            None if path.variable.is_some() => {}
            _ => self.unsee(node),
        }
    }

    fn add(&mut self, node: &Node, path: Vec<String>) {
        let at = script::place_of(node);
        self.reads.push(Read { path, at });
    }

    fn unsee(&mut self, node: &Node) {
        let at = script::place_of(node);
        let first = self
            .unseen
            .is_none_or(|known| (at.line, at.column) < (known.line, known.column));
        if first {
            self.unseen = Some(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(text: &str) -> Places {
        of(crate::script::read(text, &crate::records::KNOWN)
            .unwrap()
            .ast())
    }

    /// `1:1 client.email`
    fn told(text: &str) -> Vec<String> {
        let places = places(text);
        assert_eq!(places.unseen, None, "{text}");
        let told = |read: Read| {
            let Place { line, column } = read.at;
            format!("{line}:{column} {}", read.path.join("."))
        };
        places.reads.into_iter().map(told).collect()
    }

    #[test]
    fn each_thing_is_read_somewhere() {
        let script = "{ \"name\": $.event.name,\n  \"mail\": lower($.event.client.email) }";
        assert_eq!(told(script), ["1:11 event.name", "2:17 event.client.email"]);
    }

    #[test]
    fn the_elements_of_a_list_are_followed() {
        let lines = r#"[ { "$source": $.event.lines, "$where": $.kept, "article": $.article } ]"#;
        assert_eq!(
            told(lines),
            [
                "1:16 event.lines",
                "1:41 event.lines.kept",
                "1:60 event.lines.article"
            ]
        );
        assert_eq!(
            told(
                r#"{ "e:": $.event, "client:": e:$.client, "a": client:$.email, "b": e:$.number }"#
            ),
            ["1:46 event.client.email", "1:67 event.number"]
        );
        let found = told("find($.lines, $.main == true)");
        assert_eq!(found, ["1:6 lines", "1:15 lines.main"]);
    }

    #[test]
    fn what_only_the_data_tell_is_said() {
        for script in [
            "$.event.*",
            "$..email",
            "$.lines[?(@.a == 1)].b",
            r#"[ { "$source": concat($.a, $.b), "x": $.y } ]"#,
            "reduce($.lines, $.acc + $.value.price, 0)",
        ] {
            assert!(places(script).unseen.is_some(), "{script}");
        }
        // What the script computed itself was read where it was.
        let own = told(r#"{ "n:": $.a + 1, "b": n: }"#);
        assert_eq!(own, ["1:9 a"]);
        // The words of a check are about the same data.
        let check = told(r#"{ "a": ensure($.a, $.a > 0, "Trop peu : " + $.b) }"#);
        assert_eq!(check.len(), 3);
    }
}

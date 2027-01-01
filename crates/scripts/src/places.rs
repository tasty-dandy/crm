//! Where a script reads each thing in its data, without running it: to show someone what a
//! change of these data touches. Inside what goes through a list, `$` is one of its
//! elements: it is followed from there.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use urban_json::ast::{Node, NodeKind, ObjectNode, Operator, PathNode};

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

/// An object that a script gives, as it is written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Made {
    /// Of its brace.
    pub at: Place,
    /// `$` is all of the data inside, as it is around.
    pub plain: bool,
    /// What the value of each name reads, from the top of the data. `None`: nobody can tell
    /// all of it.
    pub fields: BTreeMap<String, Option<Vec<Vec<String>>>>,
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

/// Each object that can come out of a script. `None` when something else can.
pub fn made(script: &Node) -> Option<Vec<Made>> {
    let mut all = Vec::new();
    add_made(script, &mut all)?;
    Some(all)
}

fn add_made(node: &Node, all: &mut Vec<Made>) -> Option<()> {
    match &node.kind {
        NodeKind::Object(object) => {
            let mut scope = Scope {
                source: Some(Vec::new()),
                variables: Vec::new(),
            };
            Places::default().enter(object, &mut scope);
            let fields = object.properties.iter().map(|(name, value)| {
                let mut places = Places::default();
                places.look(value, &scope);
                let lost = places.unseen.is_some() || reads_computed(value, &scope);
                let paths = places.reads.into_iter().map(|read| read.path);
                (name.to_string(), (!lost).then(|| paths.collect()))
            });
            all.push(Made {
                at: script::place_of(node),
                plain: object.source.is_none(),
                fields: fields.collect(),
            });
            Some(())
        }
        NodeKind::Array(items) => items.iter().try_for_each(|item| add_made(item, all)),
        NodeKind::Constant(value) if value.is_null() => Some(()),
        NodeKind::Switch(switch) => {
            let mut results = switch.cases.values().chain(&switch.default);
            results.try_for_each(|result| add_made(result, all))
        }
        NodeKind::Binary {
            operator: Operator::Coalesce,
            left,
            right,
        } => add_made(left, all).and_then(|()| add_made(right, all)),
        _ => None,
    }
}

/// Whether a value has something that the script computed before.
fn reads_computed(value: &Node, scope: &Scope) -> bool {
    let mut found = false;
    value.walk(&mut |node| {
        let name = match &node.kind {
            NodeKind::Variable(name) => Some(name),
            NodeKind::Path(path) => path.variable.as_ref(),
            _ => None,
        };
        found |= name.is_some_and(|name| scope.of(Some(name)).is_none());
    });
    found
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
        self.enter(object, &mut scope);
        for value in object.properties.values() {
            self.look(value, &scope);
        }
    }

    /// What comes before the values of an object, and what they know then.
    fn enter(&mut self, object: &ObjectNode, scope: &mut Scope) {
        if let Some(source) = &object.source {
            self.look(source, scope);
            scope.source = self.target(source, scope);
        }
        if let Some(condition) = &object.condition {
            self.look(condition, scope);
        }
        for (name, value) in &object.variables {
            let target = self.target(value, scope);
            // What only has another name is read where it is used.
            if target.is_none() {
                self.look(value, scope);
            }
            scope.variables.push((name.to_string(), target));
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
    fn what_fills_each_name_is_told() {
        let made = |text: &str| {
            let script = crate::script::read(text, &crate::records::KNOWN).unwrap();
            made(script.ast())
        };
        let told = |made: &Made, name: &str| {
            let paths = made.fields[name].as_ref()?.iter();
            Some(paths.map(|path| path.join(".")).collect::<Vec<_>>())
        };
        let script = r#"{ "e:": $.event, "n:": $.a + 1, "sender": e:$._sender, "b": n:,
                          "c": "é" + $.event.x + $.y, "d": "fixed", "f": $..z }"#;
        let all = made(script).unwrap();
        assert_eq!((all.len(), all[0].plain), (1, true));
        assert_eq!(all[0].at, Place { line: 1, column: 1 });
        let one = |name| told(&all[0], name);
        assert_eq!(one("sender").unwrap(), ["event._sender"]);
        assert_eq!(one("c").unwrap(), ["event.x", "y"]);
        assert_eq!(one("d").unwrap(), [""; 0]);
        assert_eq!((one("b"), one("f")), (None, None));

        let two = made(
            "when($.a) { \"é\": { \"x\": $.b },\n \"default\": { \"$source\": $.c, \"x\": $.d } }",
        );
        let two = two.unwrap();
        assert_eq!(
            two[0].at,
            Place {
                line: 1,
                column: 18
            }
        );
        assert_eq!((two[1].at.line, two[1].plain), (2, false));
        assert_eq!(told(&two[1], "x").unwrap(), ["c.d"]);
        assert_eq!(made("$.a"), None);
        assert_eq!(made("null"), Some(Vec::new()));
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

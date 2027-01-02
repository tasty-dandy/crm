//! What a script reads, and whether it gives the same thing twice, without running it.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use urban_json::ast::{Node, NodeKind, Operator, PathNode};
use urban_json::jsonpath::{JsonPath, PathFunction, Segment, Selector};

use crate::places::{self, Made, Places};
use crate::records::{counter_in, object_in};

/// The functions of the engine that give another result each time.
const CHANGING: [&str; 3] = ["now", "today", "uuid"];

/// What a script reads in its data, as far as it can be told.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reads {
    /// Names from the top, such as `client` then `email`, without the ranks in the lists.
    /// Whatever is under the last one is read too. Empty for all of the data.
    pub paths: Vec<Vec<String>>,
    /// It may read anything else.
    pub unknown: bool,
    /// The same data can give another result: it reads a clock, or draws at random.
    pub changes: bool,
    #[serde(default)]
    pub rows: Rows,
    /// The same as `paths`, each time that the script reads something: inside a list too.
    #[serde(default)]
    pub places: Places,
    /// The types of the records that it reads in the CRM: see [`crate::Records`].
    #[serde(default)]
    pub records: Vec<String>,
    /// The counters that it takes a number of, for the rule of one.
    #[serde(default)]
    pub counters: Vec<String>,
    /// The names of what it gives, for an object or a list of objects. `None` when they
    /// cannot be told.
    #[serde(default)]
    pub gives: Option<Vec<String>>,
    /// The same, with what fills each of these names. `None` when it cannot be told.
    #[serde(default)]
    pub made: Option<Vec<Made>>,
}

/// Where the rows that a script gives come from. The engine gives an empty list for one
/// that is not there: only this tells them apart.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rows {
    /// Names from the top of what it goes through with `$source`, or of all that it reads
    /// when it goes through nothing. Up to what only the data can tell.
    pub from: Vec<Vec<String>>,
    /// It goes through something.
    pub loops: bool,
    /// Something else may count.
    pub unknown: bool,
}

impl Rows {
    /// Whether a row that is not in the result is really missing from these data. Not
    /// when a list is absent, or `null`. `empty`: the result has no row at all.
    pub fn are_told(&self, data: &Value, empty: bool) -> bool {
        if !empty && !self.loops {
            return true;
        }
        let told = self.from.iter().all(|names| is_there(data, names));
        told && !(empty && self.unknown)
    }

    fn add(&mut self, path: &PathNode) {
        if path.variable.is_some() {
            self.unknown = true;
            return;
        }
        let (names, whole) = names_of(&path.path);
        self.unknown |= !whole && names.is_empty();
        if !self.from.contains(&names) {
            self.from.push(names);
        }
    }

    /// What is inside a row says nothing of the other ones.
    fn look(&mut self, node: &Node) {
        let NodeKind::Object(object) = &node.kind else {
            return node.children().into_iter().for_each(|one| self.look(one));
        };
        let Some(source) = &object.source else {
            return;
        };
        self.loops = true;
        source.walk(&mut |node| match &node.kind {
            NodeKind::Path(path) => self.add(path),
            NodeKind::Variable(_) => self.unknown = true,
            _ => {}
        });
    }
}

/// In each element, for what is inside a list.
fn is_there(data: &Value, names: &[String]) -> bool {
    match (data, names) {
        (Value::Null, _) => false,
        (_, []) => true,
        (Value::Array(all), names) => all.iter().all(|one| is_there(one, names)),
        (Value::Object(all), [name, names @ ..]) => {
            all.get(name).is_some_and(|one| is_there(one, names))
        }
        _ => false,
    }
}

/// Adds the names that a result has, whichever way it is made. `None`: something else can
/// come out of it.
fn gives(node: &Node, names: &mut Vec<String>) -> Option<()> {
    match &node.kind {
        NodeKind::Object(object) => {
            for name in object.properties.keys() {
                if !names.iter().any(|known| **known == **name) {
                    names.push(name.to_string());
                }
            }
            Some(())
        }
        NodeKind::Array(items) => items.iter().try_for_each(|item| gives(item, names)),
        NodeKind::Constant(value) if value.is_null() => Some(()),
        NodeKind::Switch(switch) => {
            let mut results = switch.cases.values().chain(&switch.default);
            results.try_for_each(|result| gives(result, names))
        }
        NodeKind::Binary {
            operator: Operator::Coalesce,
            left,
            right,
        } => gives(left, names).and_then(|()| gives(right, names)),
        _ => None,
    }
}

pub fn of(script: &Node) -> Reads {
    let mut names = Vec::new();
    let mut reads = Reads {
        places: places::of(script),
        made: places::made(script),
        gives: gives(script, &mut names).map(|()| names),
        ..Reads::default()
    };
    script.walk(&mut |node| match &node.kind {
        // What a variable has is read where it is declared, with all that is under it.
        NodeKind::Path(path) if path.variable.is_some() => {}
        NodeKind::Path(path) => match names_of(&path.path) {
            (names, true) if !reads.paths.contains(&names) => reads.paths.push(names),
            (_, true) => {}
            (_, false) => reads.unknown = true,
        },
        // `$` is something else inside.
        NodeKind::Object(object) if object.source.is_some() => reads.unknown = true,
        NodeKind::Call(call) => {
            let name = call.name.to_lowercase();
            reads.changes |= CHANGING.contains(&name.as_str());
            if let Some(Ok(object)) = object_in(call)
                && !reads.records.iter().any(|known| known == object)
            {
                reads.records.push(object.to_owned());
            }
            if let Some(Ok(counter)) = counter_in(call)
                && !reads.counters.iter().any(|known| known == counter)
            {
                reads.counters.push(counter.to_owned());
            }
        }
        _ => {}
    });
    reads.rows.look(script);
    if !reads.rows.loops {
        script.walk(&mut |node| match &node.kind {
            // What a variable has is read where it is declared.
            NodeKind::Path(path) if path.variable.is_none() => reads.rows.add(path),
            _ => {}
        });
    }
    reads
}

/// The names that it goes through, and whether they are all of it: only the data say
/// where the rest leads.
pub fn names_of(path: &JsonPath) -> (Vec<String>, bool) {
    let mut names = Vec::new();
    for Segment {
        selector,
        recursive,
    } in path.segments()
    {
        match selector {
            _ if *recursive => return (names, false),
            Selector::Name(name) => names.push(name.to_string()),
            Selector::Index(_) | Selector::Slice { .. } => {}
            Selector::Function(PathFunction::Length | PathFunction::Value) => {}
            Selector::Wildcard | Selector::Filter(_) => return (names, false),
        }
    }
    (names, true)
}

#[cfg(test)]
mod tests {
    use urban_json::FunctionRegistry;

    use super::*;

    fn read(script: &str) -> Reads {
        let functions = &crate::records::KNOWN;
        of(crate::script::read(script, functions).unwrap().ast())
    }

    #[test]
    fn what_a_script_reads_is_told() {
        for (script, paths) in [
            ("$.numero", "numero"),
            (r#"[$.client.email, $["numéro"]]"#, "client.email numéro"),
            (r#"$.a + "/" + upper($.b) + $.a"#, "a b"),
            ("$.lignes[0].article", "lignes.article"),
            ("$.nom.length()", "nom"),
            (r#"when($.a) { "x": $.b, "default": $.c }"#, "a b c"),
            ("\"C-1\"", ""),
        ] {
            let reads = read(script);
            let told: Vec<_> = reads.paths.iter().map(|path| path.join(".")).collect();
            assert_eq!(told.join(" "), paths, "{script}");
            assert!(!reads.unknown && !reads.changes, "{script}");
        }
        assert_eq!(read("sha256($)").paths, [Vec::<String>::new()]);
    }

    #[test]
    fn what_cannot_be_told_is_said() {
        for script in [
            "$..email",
            "$.client.*",
            r#"$.lignes[?(@.a == 1)]"#,
            r#"[ { "$source": $.lignes, "a": $.article } ]"#,
        ] {
            assert!(read(script).unknown, "{script}");
        }
    }

    #[test]
    fn a_list_that_is_absent_is_not_an_empty_one() {
        let told = |script: &str, data: &str, empty| {
            let data = serde_json::from_str(data).unwrap();
            read(script).rows.are_told(&data, empty)
        };
        let each = r#"[ { "$source": $.lines, "a": $.article, "b": [ { "$source": $.tags } ] } ]"#;
        for script in [each, "$.lines", "$.lines[?(@.a == 1)]", "sort($.lines)"] {
            assert!(told(script, r#"{ "lines": [] }"#, true), "{script}");
            assert!(!told(script, r#"{ "lines": null }"#, true), "{script}");
            assert!(!told(script, "{}", true), "{script}");
        }
        assert!(told(each, r#"{ "lines": [{ "article": "x" }] }"#, false));
        // One of two is not there: nobody knows what it would have given.
        let two = r#"concat([ { "$source": $.a } ], [ { "$source": $.b } ])"#;
        assert!(!told(two, r#"{ "a": [1] }"#, false));
        assert!(told(two, r#"{ "a": [1], "b": [] }"#, false));
        // In one of the boxes.
        let boxes = r#"[ { "$source": $.boxes.lines } ]"#;
        let some = r#"{ "boxes": [{ "lines": [] }, {}] }"#;
        assert!(!told(boxes, some, true));
        // What is written by hand may lack a field.
        let one = r#"[ { "article": $.article, "note": $.note } ]"#;
        assert!(told(one, r#"{ "article": "x" }"#, false));
        // Nobody can tell.
        for script in ["$..lines", r#"{ "x:": $.a, "$source": x: }"#] {
            assert!(
                !told(script, r#"{ "a": [], "lines": [] }"#, true),
                "{script}"
            );
        }
    }

    #[test]
    fn the_records_that_a_script_reads_are_told() {
        let script = r#"{ "t:": record("m_support:ticket", $.ticket),
            "a": record("account", t:$.account), "b": RECORD("account", t:$.parent) }"#;
        assert_eq!(read(script).records, ["m_support:ticket", "account"]);
    }

    #[test]
    fn the_counters_of_a_rule_are_told() {
        let rule = r#"$.year + autonum("a") + AUTONUM("a") + autonum("b")"#;
        let rule = crate::script::read(rule, &crate::records::NUMBERS).unwrap();
        assert_eq!(of(rule.ast()).counters, ["a", "b"]);
    }

    #[test]
    fn what_a_script_gives_is_named() {
        for (script, names) in [
            (
                r#"{ "x:": $.a, "reference": $.id, "state": x: }"#,
                "reference state",
            ),
            (r#"[ { "$source": $.lines, "a": $.b }, { "c": 1 } ]"#, "a c"),
            (r#"when($.a) { "x": { "b": 1 }, "default": null }"#, "b"),
            ("null", ""),
        ] {
            let gives = read(script).gives.map(|names| names.join(" "));
            assert_eq!(gives.as_deref(), Some(names), "{script}");
        }
        for script in ["$", "$.lines", r#"[ { "a": 1 }, $.b ]"#, "\"a\""] {
            assert_eq!(read(script).gives, None, "{script}");
        }
    }

    #[test]
    fn what_changes_each_time_is_known() {
        for name in CHANGING {
            assert!(FunctionRegistry::builtin().contains(name), "{name}");
            assert!(read(&format!("concat($.a, {name}())")).changes, "{name}");
        }
        assert!(read("$.a + UUID()").changes);
    }
}

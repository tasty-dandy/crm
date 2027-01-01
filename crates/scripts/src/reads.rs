//! What a script reads, and whether it gives the same thing twice, without running it.

use serde::{Deserialize, Serialize};
use urban_json::ast::{Node, NodeKind};
use urban_json::jsonpath::{JsonPath, PathFunction, Segment, Selector};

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
}

pub fn of(script: &Node) -> Reads {
    let mut reads = Reads::default();
    script.walk(&mut |node| match &node.kind {
        // What a variable has is read where it is declared, with all that is under it.
        NodeKind::Path(path) if path.variable.is_some() => {}
        NodeKind::Path(path) => match names(&path.path) {
            Some(names) if !reads.paths.contains(&names) => reads.paths.push(names),
            Some(_) => {}
            None => reads.unknown = true,
        },
        // `$` is something else inside.
        NodeKind::Object(object) if object.source.is_some() => reads.unknown = true,
        NodeKind::Call(call) => {
            let name = call.name.to_lowercase();
            reads.changes |= CHANGING.contains(&name.as_str());
        }
        _ => {}
    });
    reads
}

/// `None` when only the data say where it leads.
fn names(path: &JsonPath) -> Option<Vec<String>> {
    let mut names = Vec::new();
    for Segment {
        selector,
        recursive,
    } in path.segments()
    {
        match selector {
            _ if *recursive => return None,
            Selector::Name(name) => names.push(name.to_string()),
            Selector::Index(_) | Selector::Slice { .. } => {}
            Selector::Function(PathFunction::Length | PathFunction::Value) => {}
            Selector::Wildcard | Selector::Filter(_) => return None,
        }
    }
    Some(names)
}

#[cfg(test)]
mod tests {
    use urban_json::FunctionRegistry;

    use super::*;

    fn read(script: &str) -> Reads {
        of(crate::script::read(script).unwrap().ast())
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
    fn what_changes_each_time_is_known() {
        for name in CHANGING {
            assert!(FunctionRegistry::builtin().contains(name), "{name}");
            assert!(read(&format!("concat($.a, {name}())")).changes, "{name}");
        }
        assert!(read("$.a + UUID()").changes);
    }
}

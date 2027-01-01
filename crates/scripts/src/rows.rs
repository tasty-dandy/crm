//! A script that gives rows to write in records: a member that reads a path that is nowhere
//! in the data is not in its row, when `null` would empty the field. The engine gives `null`
//! for both.
//!
//! The engine has no word for what is not there, and its tree can only come from a text. So
//! the text is written again with each of these members in a function of ours, that gives
//! [`ABSENT`]. Nobody can give it instead: what tells it is where it is in memory, not what
//! it says, and a script that calls this function itself is refused before.

use std::sync::{Arc, LazyLock};

use urban_json::ast::{Node, NodeKind};
use urban_json::{Error, FunctionInfo, FunctionRegistry, Object, Options, Template, Value};

const GIVEN: &str = "crm_given";

static ABSENT: LazyLock<Arc<str>> = LazyLock::new(|| Arc::from("absent"));

static FUNCTIONS: LazyLock<FunctionRegistry> = LazyLock::new(|| {
    let mut functions = FunctionRegistry::builtin().clone();
    let given = FunctionInfo::new(&format!("{GIVEN}(path!, from)"), |context, args| {
        let Some(path) = args.path(0)? else {
            return Ok(Value::Null);
        };
        // A path does not come with its variable.
        let from = match args.len() {
            1 => context.source(),
            _ => args.get(1),
        };
        let value = path.evaluate(from);
        if value.is_null() && path.select(from).is_empty() {
            return Ok(Value::String(ABSENT.clone()));
        }
        Ok(value)
    });
    functions.register(given.path_args(&[0]));
    functions
});

/// `template` was read from `script`, and is the one that tells where an error is.
pub fn transform(script: &str, template: &Template, data: &Value) -> Result<Value, Error> {
    let mut members = Vec::new();
    look(template.ast(), &mut members);
    if members.is_empty() {
        return template.transform(data);
    }
    let options = Options {
        functions: Some(&FUNCTIONS),
        ..Options::default()
    };
    let result = Template::parse(&rewritten(script, members))?.transform_with(data, options)?;
    Ok(match result {
        Value::Array(rows) => Value::array(rows.iter().cloned().map(without_absent)),
        row => without_absent(row),
    })
}

/// The members that only read a path, in what a script gives: an object, or those of a
/// list, whatever decides which one.
fn look<'a>(node: &'a Node, members: &mut Vec<&'a Node>) {
    match &node.kind {
        NodeKind::Object(object) => {
            let paths = object.properties.values();
            members.extend(paths.filter(|one| matches!(one.kind, NodeKind::Path(_))));
        }
        NodeKind::Array(rows) => {
            // A list in a list is not a row.
            let rows = rows.iter();
            rows.filter(|row| !matches!(row.kind, NodeKind::Array(_)))
                .for_each(|row| look(row, members));
        }
        NodeKind::Switch(switch) => {
            let blocks = switch.cases.values().chain(&switch.default);
            blocks.for_each(|block| look(block, members));
        }
        _ => {}
    }
}

fn rewritten(script: &str, mut members: Vec<&Node>) -> String {
    members.sort_by_key(|node| node.location.start);
    let mut text = script.chars();
    let mut at = 0;
    let mut all = String::with_capacity(script.len() + members.len() * 16);
    for node in members {
        let NodeKind::Path(path) = &node.kind else {
            continue;
        };
        // `stop` is its last character.
        let (start, end) = (node.location.start, node.location.stop + 1);
        all.extend(text.by_ref().take(start - at));
        all.push_str(GIVEN);
        all.push('(');
        all.extend(text.by_ref().take(end - start));
        if let Some(variable) = &path.variable {
            all.push_str(&format!(", {variable}:"));
        }
        all.push(')');
        at = end;
    }
    all.extend(text);
    all
}

fn without_absent(row: Value) -> Value {
    let is_absent =
        |value: &Value| matches!(value, Value::String(text) if Arc::ptr_eq(text, &ABSENT));
    match &row {
        Value::Object(members) if members.values().any(is_absent) => {
            let left = members.iter().filter(|(_, value)| !is_absent(value));
            let left = left.map(|(name, value)| (name.clone(), value.clone()));
            Value::from(left.collect::<Object>())
        }
        _ => row,
    }
}

#[cfg(test)]
mod tests {
    use urban_json::FunctionRegistry;

    use crate::{Ask, Failure, Place, script};

    fn rows(text: &str, data: &str) -> String {
        script::run(text, data, Ask::Rows, FunctionRegistry::builtin())
            .unwrap_or_else(|failure| panic!("{text}: {failure}"))
    }

    #[test]
    fn what_the_data_do_not_have_is_not_given() {
        let data = r#"{ "a": { "b": 1, "no": null }, "no": null, "list": [ { "x": "é" }, {}, { "x": null } ] }"#;
        for (text, expected) in [
            (r#"{ "k": $.a.b, "n": $.a.c, "m": $.z.y }"#, r#"{"k":1}"#),
            (
                r#"{ "n": $.no, "m": $.a.no, "o": $.no.x }"#,
                r#"{"n":null,"m":null}"#,
            ),
            (
                r#"[ { "$source": $.list, "x": $.x, "up": upper($.x) } ]"#,
                r#"[{"x":"é","up":"É"},{"up":null},{"x":null,"up":null}]"#,
            ),
            // Written by hand, one that is not there and one that is.
            (
                r#"[ { "é": $.list[0].x, "n": $.list[9].x, "k": ( $ . a . b ) }, { "n": $.c } ]"#,
                r#"[{"é":"é","k":1},{}]"#,
            ),
            // From a variable, or by computing.
            (
                r#"{ "v:": $.a, "b": v:$.b, "c": v:$.c, "no": v:$.no }"#,
                r#"{"b":1,"no":null}"#,
            ),
            (
                r#"{ "n": null, "c": upper($.c), "d": $.c ?? null, "e": [ $.c ], "f": { "g": $.c } }"#,
                r#"{"n":null,"c":null,"d":null,"e":[null],"f":{"g":null}}"#,
            ),
            // Several values at once.
            (
                r#"{ "a": $.list[*].x, "b": $.list[*].y, "c": $..nothing }"#,
                r#"{"a":["é",null]}"#,
            ),
            (
                r#"when($.a.b) { "1": { "b": $.a.b, "c": $.c }, "default": {} }"#,
                r#"{"b":1}"#,
            ),
            ("$.a", r#"{"b":1,"no":null}"#),
        ] {
            assert_eq!(rows(text, data), expected, "{text}");
        }
        // Only for rows: elsewhere, nothing changes.
        let plain = script::run(
            r#"{ "n": $.c }"#,
            data,
            Ask::Value,
            FunctionRegistry::builtin(),
        )
        .unwrap();
        assert_eq!(plain, r#"{"n":null}"#);
    }

    #[test]
    fn data_cannot_say_that_something_is_absent() {
        let data = r#"{ "a": "absent", "b": "crm_given($.z)" }"#;
        let given = rows(r#"{ "a": $.a, "b": $.b, "c": "absent" }"#, data);
        assert_eq!(given, r#"{"a":"absent","b":"crm_given($.z)","c":"absent"}"#);
        // Nor can a script.
        let refused = script::run(
            r#"{ "a": crm_given($.z) }"#,
            data,
            Ask::Rows,
            FunctionRegistry::builtin(),
        );
        assert!(matches!(refused, Err(Failure::Invalid { .. })));
    }

    #[test]
    fn an_error_is_where_it_was_written() {
        let text = "{ \"a\": $.a, \"b\": $.b,\n  \"c\": $.c, \"d\": \"x\" #integer }";
        let Err(failure) = script::run(text, "{}", Ask::Rows, FunctionRegistry::builtin()) else {
            panic!("it cannot work")
        };
        let Failure::Script { at, .. } = &failure else {
            panic!("{failure}")
        };
        let plain = script::run(text, "{}", Ask::Value, FunctionRegistry::builtin()).unwrap_err();
        assert_eq!(failure, plain);
        assert_eq!(at.map(|Place { line, .. }| line), Some(2));
    }
}

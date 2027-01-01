//! A script that gives rows to write in records: a member that reads a path that is nowhere
//! in the data is not in its row, when `null` would empty the field. The engine gives `null`
//! for both.
//!
//! The engine has no word for what is not there, and its tree can only come from a text. So
//! the text is written again with each of these members in a function of ours, that gives
//! [`ABSENT`]. Nobody can give it instead: what tells it is where it is in memory, not what
//! it says, and a script that calls this function itself is refused before.
//!
//! The checks of the script are written again too, for the rows that it gives one by one:
//! they then tell which one they are about, see [`crate::checks`].

use std::sync::{Arc, LazyLock};

use crate::checks::{self, IN_ROW, NEXT_ROW, ON_VALUE};
use urban_json::ast::{Node, NodeKind, ObjectNode};
use urban_json::{Error, FunctionInfo, FunctionRegistry, Object, Options, Template, Value};

const GIVEN: &str = "crm_given";

static ABSENT: LazyLock<Arc<str>> = LazyLock::new(|| Arc::from("absent"));

static FUNCTIONS: LazyLock<FunctionRegistry> = LazyLock::new(|| {
    let mut functions = checks::FUNCTIONS.clone();
    checks::register_in_rows(&mut functions);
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
    let mut edits = Edits::of(script);
    edits.look(template.ast());
    let options = Options {
        functions: Some(&FUNCTIONS),
        ..Options::default()
    };
    let result = match edits.added.is_empty() {
        true => template.transform_with(data, options)?,
        false => Template::parse(&edits.done())?.transform_with(data, options)?,
    };
    Ok(match result {
        Value::Array(rows) => Value::array(rows.iter().cloned().map(without_absent)),
        row => without_absent(row),
    })
}

/// What is added to a script, and where.
struct Edits {
    text: Vec<char>,
    added: Vec<(usize, String)>,
}

impl Edits {
    fn of(script: &str) -> Self {
        Self {
            text: script.chars().collect(),
            added: Vec::new(),
        }
    }

    /// What a script gives: an object, or those of a list, whatever decides which one.
    fn look(&mut self, node: &Node) {
        match &node.kind {
            NodeKind::Object(object) => object.properties.values().for_each(|one| self.member(one)),
            NodeKind::Array(rows) => {
                // Something else can give several rows: then nobody knows their ranks.
                let all_told = (rows.iter()).all(|row| matches!(row.kind, NodeKind::Object(_)));
                // A list in a list is not a row.
                let rows = rows.iter();
                for row in rows.filter(|row| !matches!(row.kind, NodeKind::Array(_))) {
                    self.look(row);
                    if let (true, NodeKind::Object(object)) = (all_told, &row.kind) {
                        self.row(row, object);
                    }
                }
            }
            NodeKind::Switch(switch) => {
                let blocks = switch.cases.values().chain(&switch.default);
                blocks.for_each(|block| self.look(block));
            }
            _ => {}
        }
    }

    /// A member that only reads a path, even through a check.
    fn member(&mut self, node: &Node) {
        match &node.kind {
            NodeKind::Path(path) => {
                // `stop` is its last character.
                let (start, end) = (node.location.start, node.location.stop + 1);
                self.added.push((start, format!("{GIVEN}(")));
                let variable = path.variable.as_ref();
                let from = variable.map(|name| format!(", {name}:"));
                self.added.push((end, from.unwrap_or_default() + ")"));
            }
            NodeKind::Call(call)
                if ON_VALUE
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(&call.name)) =>
            {
                if let Some(value) = call.arguments.first() {
                    self.member(value);
                }
            }
            _ => {}
        }
    }

    /// It is counted, and its checks know it. Its variables come first, whatever is in it.
    fn row(&mut self, node: &Node, object: &ObjectNode) {
        let start = node.location.start;
        let holds_something = !object.properties.is_empty()
            || !object.variables.is_empty()
            || object.source.is_some()
            || object.condition.is_some();
        if self.text.get(start) != Some(&'{') {
            return;
        }
        let comma = if holds_something { "," } else { "" };
        let mark = format!("\"{NEXT_ROW}:\": {NEXT_ROW}(){comma}");
        self.added.push((start + 1, mark));
        let variables = object.variables.iter().map(|(_, node)| node);
        for inside in variables.chain(object.properties.values()) {
            inside.walk(&mut |node| {
                let NodeKind::Call(call) = &node.kind else {
                    return;
                };
                let written = self.text.iter().skip(node.location.start);
                let is_there = written.take(call.name.len()).collect::<String>();
                if checks::is_check(&call.name) && is_there.eq_ignore_ascii_case(&call.name) {
                    self.added.push((node.location.start, IN_ROW.to_owned()));
                }
            });
        }
    }

    fn done(mut self) -> String {
        self.added.sort_by_key(|(at, _)| *at);
        let mut text = self.text.into_iter();
        let mut at = 0;
        let mut all = String::new();
        for (place, added) in self.added {
            all.extend(text.by_ref().take(place - at));
            all.push_str(&added);
            at = place;
        }
        all.extend(text);
        all
    }
}

/// Whether this is what stands for something that the data do not have.
pub fn is_absent(value: &Value) -> bool {
    matches!(value, Value::String(text) if Arc::ptr_eq(text, &ABSENT))
}

fn without_absent(row: Value) -> Value {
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
    use crate::checks;

    use crate::{Ask, Failure, Place, script};

    fn rows(text: &str, data: &str) -> String {
        script::run(text, data, Ask::Rows, &checks::FUNCTIONS)
            .0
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
        let plain = script::run(r#"{ "n": $.c }"#, data, Ask::Value, &checks::FUNCTIONS).0;
        let plain = plain.unwrap();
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
            &checks::FUNCTIONS,
        )
        .0;
        assert!(matches!(refused, Err(Failure::Invalid { .. })));
    }

    #[test]
    fn an_error_is_where_it_was_written() {
        let text = "{ \"a\": $.a, \"b\": $.b,\n  \"c\": $.c, \"d\": \"x\" #integer }";
        let Err(failure) = script::run(text, "{}", Ask::Rows, &checks::FUNCTIONS).0 else {
            panic!("it cannot work")
        };
        let Failure::Script { at, .. } = &failure else {
            panic!("{failure}")
        };
        let plain = script::run(text, "{}", Ask::Value, &checks::FUNCTIONS)
            .0
            .unwrap_err();
        assert_eq!(failure, plain);
        assert_eq!(at.map(|Place { line, .. }| line), Some(2));
    }
}

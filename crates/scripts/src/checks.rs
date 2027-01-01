//! What a script checks by itself, with the words of whoever wrote it. An error stops it; a
//! warning goes with what it gives.
//!
//! The engine already has `require` and `requirethat`. Here they also tell which row they
//! were about, and never speak for whoever wrote the script: what the engine would say
//! instead can quote the data. `warn` and `ensure` are ours.

use std::cell::RefCell;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use urban_json::{Args, Context, Error, FunctionInfo, FunctionRegistry, Value};

use crate::rows::is_absent;

/// Longest text of a check, in characters. The rest is cut.
pub const MAX_TEXT: usize = 300;
/// How many warnings of a script are told. The others are only counted.
pub const MAX_WARNINGS: usize = 100;

/// What a check says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Written {
    /// Rank of the row that it is about, in the list that the script gives. The first one
    /// is 1.
    pub row: Option<usize>,
    /// `None` when whoever wrote the script says nothing.
    pub message: Option<String>,
    /// It was longer.
    pub cut: bool,
}

/// What a script warns about.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warnings {
    pub told: Vec<Written>,
    /// Others, only counted.
    pub more: usize,
}

/// Those that give back the value they are about: one that is absent stays so.
pub const ON_VALUE: [&str; 3] = ["warn", "ensure", "require"];
const ALL: [&str; 4] = ["warn", "ensure", "require", "requirethat"];

/// Whether this name is the one of a check, whatever its case.
pub fn is_check(name: &str) -> bool {
    ALL.iter().any(|check| check.eq_ignore_ascii_case(name))
}

/// Put before the name of a check that is in a row.
pub const IN_ROW: &str = "crm_row_";
/// Called once at the start of each row that is given.
pub const NEXT_ROW: &str = "crm_next_row";

/// The error of a check, for the engine: what it says is kept apart.
const STOPPED: &str = "crm_stopped_by_a_check";

#[derive(Default)]
struct Said {
    row: usize,
    stopped: Option<Written>,
    warnings: Warnings,
}

thread_local! {
    /// Of the script that runs in this thread.
    static SAID: RefCell<Said> = RefCell::default();
}

/// Runs something that calls scripts, and tells what they warned about.
pub fn listen<T>(run: impl FnOnce() -> T) -> (T, Warnings) {
    SAID.take();
    let result = run();
    (result, SAID.take().warnings)
}

/// What the check said that gave this error, if it was one.
pub fn stopped_by(error: &Error) -> Option<Written> {
    if !error.to_string().contains(STOPPED) {
        return None;
    }
    SAID.with_borrow(|said| said.stopped.clone())
}

fn written(text: &Value, in_row: bool, row: usize) -> Written {
    let text = text.to_text();
    // The database refuses some of them, and nobody sees the others.
    let clean = |one: char| if one.is_control() { ' ' } else { one };
    // Much more than is kept: its start can be spaces.
    let mut chars = text.trim().chars().map(clean);
    let message: String = chars.by_ref().take(MAX_TEXT).collect();
    Written {
        row: in_row.then_some(row),
        cut: chars.next().is_some(),
        message: Some(message).filter(|message| !message.trim().is_empty()),
    }
}

fn stop(text: &Value, in_row: bool) -> Error {
    SAID.with_borrow_mut(|said| said.stopped = Some(written(text, in_row, said.row)));
    Error::new(STOPPED)
}

fn warn(text: &Value, in_row: bool) {
    SAID.with_borrow_mut(|said| {
        if said.warnings.told.len() < MAX_WARNINGS {
            let one = written(text, in_row, said.row);
            said.warnings.told.push(one);
        } else {
            said.warnings.more += 1;
        }
    });
}

/// Only worked out when it is to be told: one that fails says nothing, and stops nothing.
fn message(context: &mut Context<'_>, args: &Args<'_>, rank: usize) -> Value {
    let text = args.lazy(rank).map(|text| context.force(text));
    text.and_then(Result::ok).unwrap_or(Value::Null)
}

/// As the engine does: only `true` will do.
fn holds(condition: &Value) -> bool {
    matches!(condition, Value::Bool(true))
}

type Check = fn(&mut Context<'_>, &Args<'_>, bool) -> Result<Value, Error>;

/// Each with the rank of its message among what it is given, then its help.
const CHECKS: [(&str, Check, usize, &str, &str); 4] = [
    (
        "warn(value!, condition!, message!)",
        |context, args, in_row| {
            if !holds(args.get(1)) {
                let text = message(context, args, 2);
                warn(&text, in_row);
            }
            Ok(args.get(0).clone())
        },
        2,
        "Rend la valeur, et avertit avec le message donné si la condition n'est pas vraie",
        "Returns the value, and warns with the given message when the condition is not true",
    ),
    (
        "ensure(value!, condition!, message!)",
        |context, args, in_row| match holds(args.get(1)) {
            true => Ok(args.get(0).clone()),
            false => Err(stop(&message(context, args, 2), in_row)),
        },
        2,
        "Rend la valeur si la condition est vraie, sinon lève avec le message donné",
        "Returns the value when the condition is true, otherwise raises with the given message",
    ),
    (
        "require(value, message)",
        |context, args, in_row| match args.get(0) {
            value if value.is_null() || is_absent(value) => {
                Err(stop(&message(context, args, 1), in_row))
            }
            value => Ok(value.clone()),
        },
        1,
        "Rend la valeur si elle est présente, sinon lève avec le message donné",
        "Returns the value when it is present, otherwise raises with the given message",
    ),
    (
        "requirethat(condition, message)",
        |context, args, in_row| match holds(args.get(0)) {
            true => Ok(Value::Bool(true)),
            false => Err(stop(&message(context, args, 1), in_row)),
        },
        1,
        "Vérifie une condition et lève avec le message donné si elle n'est pas vraie",
        "Checks a condition and raises with the given message when it is not true",
    ),
];

/// What a script can call.
pub static FUNCTIONS: LazyLock<FunctionRegistry> = LazyLock::new(|| {
    let mut functions = FunctionRegistry::builtin().clone();
    for (signature, check, text, french, english) in CHECKS {
        let run = move |context: &mut Context<'_>, args: &Args<'_>| check(context, args, false);
        functions.register(
            FunctionInfo::new(signature, run)
                .describe(french, english)
                .lazy_args(&[text]),
        );
    }
    functions
});

/// The same for what is in a row, and what counts the rows: a script is only given them
/// once it is written again, see [`crate::rows`].
pub fn register_in_rows(functions: &mut FunctionRegistry) {
    for (signature, check, text, ..) in CHECKS {
        let run = move |context: &mut Context<'_>, args: &Args<'_>| check(context, args, true);
        functions
            .register(FunctionInfo::new(&format!("{IN_ROW}{signature}"), run).lazy_args(&[text]));
    }
    functions.register(FunctionInfo::new(&format!("{NEXT_ROW}()"), |_, _| {
        SAID.with_borrow_mut(|said| said.row += 1);
        Ok(Value::Null)
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Ask, Failure, script};

    fn run(text: &str, data: &str) -> (Result<String, Failure>, Warnings) {
        script::run(text, data, Ask::Rows, &FUNCTIONS)
    }

    fn said(row: Option<usize>, message: &str) -> Written {
        Written {
            row,
            message: Some(message.to_owned()),
            cut: false,
        }
    }

    #[test]
    fn a_warning_stops_nothing() {
        let text = r#"{ "a": warn($.a, $.a > 0, "trop petit : " + $.a),
                        "b": warn($.b, $.b != null, "b manque"),
                        "c": WARN($.c, true, "jamais") }"#;
        let (result, warnings) = run(text, r#"{ "a": -1, "c": null }"#);
        // What the message does not have stays absent, and `null` stays so.
        assert_eq!(result.unwrap(), r#"{"a":-1,"c":null}"#);
        let expected = [said(None, "trop petit : -1"), said(None, "b manque")];
        assert_eq!(warnings.told, expected);
        assert_eq!(warnings.more, 0);
    }

    #[test]
    fn an_error_says_what_its_author_wrote_after_the_warnings() {
        for check in [
            r#"ensure($.a, $.a > 0, "non")"#,
            r#"require($.b, "non")"#,
            r#"requirethat($.a > 0, "non")"#,
        ] {
            let text = format!(r#"{{ "w": warn(1, false, "attention"), "a": {check} }}"#);
            let (result, warnings) = run(&text, r#"{ "a": -1 }"#);
            assert_eq!(result, Err(Failure::Refused(said(None, "non"))), "{check}");
            assert_eq!(warnings.told, [said(None, "attention")]);
        }
        let held = r#"{ "a": ensure($.a, $.a < 0, "non"), "b": requirethat(true, "non"),
                        "c": require($.a, "non"), "d": ensure($.z, true, "non") }"#;
        let (result, _) = run(held, r#"{ "a": -1 }"#);
        assert_eq!(result.unwrap(), r#"{"a":-1,"b":true,"c":-1}"#);
        // Nothing of the engine, that would quote the data.
        let (result, _) = run(r#"{ "a": requirethat($.a) }"#, r#"{ "a": "secret" }"#);
        let Err(Failure::Refused(written)) = result else {
            panic!("{result:?}")
        };
        assert_eq!(written.message, None);
        // One that the script expects is not an error.
        let (result, _) = run(r#"{ "a": trydefault(require($.z, "non"), 2) }"#, "{}");
        assert_eq!(result.unwrap(), r#"{"a":2}"#);
    }

    #[test]
    fn the_row_is_told() {
        let data = r#"{ "l": [ { "q": 1 }, { "q": -1, "no": true }, { "q": -2 }, { "q": 4 } ] }"#;
        // Its rank is the one of what is given: a row left out does not count.
        let text = r#"[ { "q": 0 }, { "$source": require($.l, "sans lignes"), "$where": ($.no) != true,
                        "v:": warn($.q, $.q > -2, "v"),
                        "q": ensure(warn($.q, $.q > 0, "q " + $.q), $.q != 4, "quatre") } ]"#;
        let (result, warnings) = run(text, data);
        assert_eq!(result, Err(Failure::Refused(said(Some(4), "quatre"))));
        assert_eq!(warnings.told, [said(Some(3), "v"), said(Some(3), "q -2")]);
        // What is not in a row is about none.
        let (result, _) = run(text, "{}");
        assert_eq!(result, Err(Failure::Refused(said(None, "sans lignes"))));
        let (result, warnings) = run(
            r#"[ { "$source": $.l, "$where": warn(true, $.q != 4, "where"), "q": $.q } ]"#,
            data,
        );
        assert!(result.is_ok());
        assert_eq!(warnings.told, [said(None, "where")]);
        // Inside a row, and inside a block.
        let text = r#"when(1) { "1": [ { "a": { "b": [ { "$source": $.l, "q": warn($.q, $.q < 4, "ici") } ] } } ] }"#;
        let (_, warnings) = run(text, data);
        assert_eq!(warnings.told, [said(Some(1), "ici")]);
        // With something else than objects, nobody counts.
        let (_, warnings) = run(r#"[ $.l[0], { "q": warn(1, false, "x") } ]"#, data);
        assert_eq!(warnings.told, [said(None, "x")]);
        // Nothing to write, and yet a row.
        let (result, _) = run(
            r#"[ {}, { "$source": $.l }, { "q": warn(1, false, "x") } ]"#,
            data,
        );
        assert_eq!(result.unwrap(), r#"[{},{},{},{},{},{"q":1}]"#);
    }

    #[test]
    fn what_is_too_long_is_cut() {
        let long = format!(
            r#"{{ "a": warn(1, false, "{}"), "b": warn(1, false, $.t) }}"#,
            "é".repeat(400)
        );
        let (_, warnings) = run(&long, r#"{ "t": "a\u0000b\nc" }"#);
        let first = &warnings.told[0];
        assert!(first.cut);
        assert_eq!(first.message.as_ref().unwrap().chars().count(), MAX_TEXT);
        assert_eq!(warnings.told[1], said(None, "a b c"));
        let all = vec!["{}"; 2_000].join(",");
        let text = r#"[ { "$source": $, "a": warn(1, false, "non") } ]"#;
        let (result, warnings) = run(text, &format!("[{all}]"));
        assert!(result.is_ok());
        assert_eq!((warnings.told.len(), warnings.more), (MAX_WARNINGS, 1_900));
    }

    #[test]
    fn a_message_that_fails_stops_nothing() {
        let text = r#"{ "a": warn($.a, $.a < 0, $.a + " non"), "b": warn(1, true, 1 + "non") }"#;
        let (result, warnings) = run(text, r#"{ "a": 1 }"#);
        assert_eq!(result.unwrap(), r#"{"a":1,"b":1}"#);
        assert_eq!(warnings.told[0].message, None);
        assert_eq!(warnings.told.len(), 1);
    }

    #[test]
    fn notes_of_who_looks_for_a_mistake_are_not_warnings() {
        let (result, warnings) = run(r#"{ "a": trace($.a, "a") }"#, r#"{ "a": 1 }"#);
        assert_eq!(result.unwrap(), r#"{"a":1}"#);
        assert_eq!(warnings, Warnings::default());
    }

    #[test]
    fn nobody_calls_what_counts_the_rows() {
        for text in [
            "{ \"a\": crm_next_row() }",
            "{ \"a\": crm_row_warn(1, true, 2) }",
            "{ \"a\": warn(1) }",
        ] {
            assert!(
                matches!(run(text, "{}").0, Err(Failure::Invalid { .. })),
                "{text}"
            );
        }
    }
}

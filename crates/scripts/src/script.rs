//! What the process apart does with a script: nothing here is called by the CRM
//! itself.

use serde::de::IgnoredAny;
use urban_json::ast::{Node, NodeKind, ObjectNode, Operator};
use urban_json::{Error, FunctionKind, FunctionRegistry, Options, Template, Value};

use crate::{Ask, Big, Failure, MAX_JSON, Place, Warnings, blame, checks, records, rows};

/// Reads a script, and refuses what can be seen without running it: the engine
/// only looks for a function when it calls it. `functions`: those that it can call.
pub fn read(text: &str, functions: &FunctionRegistry) -> Result<Template, Failure> {
    let template = Template::parse(text).map_err(|error| invalid(&error))?;
    check(template.ast(), functions)?;
    Ok(template)
}

/// Runs a script on data, both as they were given. What it warned about is told even if it
/// gave nothing.
pub fn run(
    script: &str,
    data: &str,
    ask: Ask,
    functions: &FunctionRegistry,
) -> (Result<String, Failure>, Warnings) {
    checks::listen(|| transform(script, data, ask, functions))
}

fn transform(
    script: &str,
    data: &str,
    ask: Ask,
    functions: &FunctionRegistry,
) -> Result<String, Failure> {
    let template = read(script, functions)?;
    let data = Value::parse(data).map_err(|error| Failure::Data {
        detail: error.to_string(),
    })?;
    let result = match ask {
        Ask::Rows => rows::transform(script, &template, &data),
        Ask::Reads | Ask::Value => {
            let functions = Some(functions);
            let options = Options {
                functions,
                ..Options::default()
            };
            template.transform_with(&data, options)
        }
    };
    let result = result
        .map_err(|error| blame::failure(script, &template, &error))?
        .to_json();
    if result.len() > MAX_JSON {
        return Err(Failure::TooBig(Big::Result));
    }
    // The engine also computes what JSON cannot tell, such as an infinite number.
    serde_json::from_str::<IgnoredAny>(&result).map_err(|error| Failure::Data {
        detail: error.to_string(),
    })?;
    Ok(result)
}

fn invalid(error: &Error) -> Failure {
    let (at, detail) = match error {
        Error::Syntax {
            message,
            line,
            column,
            ..
        } => (place(*line, *column), message.clone()),
        Error::Semantic {
            message,
            location: Some(location),
        } => (place(location.line, location.column), message.clone()),
        other => (Place { line: 1, column: 1 }, other.to_string()),
    };
    Failure::Invalid { at, detail }
}

/// The engine counts columns from 0.
pub fn place(line: usize, column: usize) -> Place {
    Place {
        line: line.max(1),
        column: column + 1,
    }
}

pub fn place_of(node: &Node) -> Place {
    place(node.location.line, node.location.column)
}

/// Every function exists, and is given as many arguments as it can take. Nothing
/// is divided by a zero that is written there.
fn check(node: &Node, functions: &FunctionRegistry) -> Result<(), Failure> {
    let refuse = |detail: String| Failure::Invalid {
        at: place_of(node),
        detail,
    };
    if let NodeKind::Binary {
        operator: Operator::Divide | Operator::Modulo,
        right,
        ..
    } = &node.kind
        && matches!(&right.kind, NodeKind::Constant(zero) if zero.as_f64() == Some(0.0))
    {
        return Err(refuse("division par zéro".to_owned()));
    }
    if let NodeKind::Call(call) = &node.kind {
        let Some(function) = functions.describe(&call.name) else {
            return Err(refuse(format!("fonction inconnue : {}", call.name)));
        };
        let given = call.arguments.len();
        let missing = (function.parameters.iter().skip(given)).any(|parameter| parameter.required);
        let extra = given > function.parameters.len() && !function.accepts_varargs();
        if function.kind == FunctionKind::Output || missing || extra {
            return Err(refuse(format!("utilisation : {}", function.signature())));
        }
        if let Some(Err(usage)) = records::object_in(call) {
            return Err(refuse(usage));
        }
        if let Some(Err(usage)) = records::counter_in(call) {
            return Err(refuse(usage));
        }
    }
    // What `$directives` asks is not part of the result, and the engine has checked it.
    let directives = match &node.kind {
        NodeKind::Object(object) => {
            let ObjectNode { directives, .. } = object.as_ref();
            directives.as_ref()
        }
        _ => None,
    };
    (node.children().into_iter())
        .filter(|child| !directives.is_some_and(|directives| std::ptr::eq(*child, directives)))
        .try_for_each(|child| check(child, functions))
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::Origin;

    fn run(script: &str, data: &str) -> Result<String, Failure> {
        super::run(script, data, Ask::Value, &checks::FUNCTIONS).0
    }

    fn refusal(script: &str) -> Place {
        match read(script, &records::KNOWN) {
            Err(Failure::Invalid { at, detail }) if !detail.is_empty() => at,
            other => panic!("{script}: {other:?}"),
        }
    }

    #[test]
    fn a_script_gives_its_result() {
        let script = r#"{ "number": $.numero, "lines": [ { "$source": $.lignes, "article": upper($.article) } ] }"#;
        let data =
            r#"{ "numero": "C-12", "lignes": [ { "article": "vis" }, { "article": "clou" } ] }"#;
        assert_eq!(
            run(script, data).unwrap(),
            r#"{"number":"C-12","lines":[{"article":"VIS"},{"article":"CLOU"}]}"#
        );
    }

    #[test]
    fn a_big_number_stays_exact() {
        let data = r#"{ "n": 123456789012345678901234567890 }"#;
        assert_eq!(run("$.n", data).unwrap(), "123456789012345678901234567890");
    }

    #[test]
    fn a_badly_written_script_says_where() {
        assert_eq!(
            refusal("{\n  \"a\": $.b,\n  \"c\": \n}"),
            Place { line: 4, column: 1 }
        );
        assert_eq!(refusal("{ \"a\": 1, \"a\": 2 }").line, 1);
        refusal("");
    }

    #[test]
    fn what_cannot_run_is_refused_before() {
        for script in [
            "{\n  \"a\": nothing($.b)\n}",
            "{\n  \"a\": $.a / 0\n}",
            "{\n  \"a\": upper($.a, 1, 2, 3)\n}",
        ] {
            assert_eq!(refusal(script), Place { line: 2, column: 8 }, "{script}");
        }
    }

    #[test]
    fn a_record_is_only_read_where_it_can_be() {
        let script = r#"record("account", $.account)"#;
        assert!(read(script, &records::KNOWN).is_ok());
        // What is in it is read by its name.
        let named = r#"{ "a:": record("account", $.account), "b": a:$.folder }"#;
        assert!(read(named, &records::KNOWN).is_ok());
        assert!(read(script, &checks::FUNCTIONS).is_err());
        for script in [
            "record($.type, $.account)",
            r#"record("account")"#,
            "record()",
        ] {
            refusal(script);
        }
    }

    #[test]
    fn a_number_is_only_taken_by_the_rule_of_one() {
        let rule = r#""T-" + autonum("ticket_number")"#;
        assert!(read(rule, &records::NUMBERS).is_ok());
        for functions in [&checks::FUNCTIONS, &records::KNOWN] {
            assert!(read(rule, functions).is_err());
        }
        for rule in [
            "autonum($.counter)",
            "autonum()",
            r#"record("account", $.a)"#,
        ] {
            assert!(read(rule, &records::NUMBERS).is_err(), "{rule}");
        }
    }

    #[test]
    fn no_function_reads_anything_outside() {
        let mut names = checks::FUNCTIONS.names();
        names.retain(|name| {
            let name = name.to_lowercase();
            [
                "file", "http", "sql", "env", "load", "fetch", "query", "read",
            ]
            .iter()
            .any(|outside| name.contains(outside))
        });
        assert_eq!(names, Vec::<&str>::new());
        for name in ["readfile", "loadcsv", "httpget", "sqlquery", "getenv"] {
            refusal(&format!("{name}(\"/etc/passwd\")"));
        }
    }

    #[test]
    fn an_error_says_where_it_comes_from() {
        let origin = |script: &str, data: &str| {
            let failure = run(script, data).unwrap_err();
            (failure.origin(), failure)
        };
        for (script, data) in [
            // Not JSON, then not what is expected.
            ("$.a", "{"),
            ("$.a #integer", r#"{ "a": "douze" }"#),
            ("10 / $.a", r#"{ "a": 0 }"#),
        ] {
            let (origin, failure) = origin(script, data);
            assert_eq!(origin, Origin::Data, "{script}: {failure:?}");
        }
        for script in [
            r#"{ "a": "douze" #integer }"#,
            r#"{ "a": upper($.a) + datepart($.a, "nothing") }"#,
            r#"{ "a": [ 1, dateadd($.a, "nothing", 1) ] }"#,
        ] {
            let (origin, failure) = origin(script, r#"{ "a": 12 }"#);
            assert_eq!(origin, Origin::Script, "{script}: {failure:?}");
            let Failure::Script { at, .. } = failure else {
                panic!("{failure:?}")
            };
            assert_eq!(at.unwrap().line, 1);
        }
    }

    #[test]
    fn what_json_cannot_tell_is_refused() {
        for script in ["1e308 * 10", "[1e308 * 10]"] {
            assert!(run(script, "null").is_err(), "{script}");
        }
    }
}

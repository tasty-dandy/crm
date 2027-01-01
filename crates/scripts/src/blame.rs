//! Says whether a script failed by itself or because of the data. The engine
//! does not tell, so what failed is tried again with other data.

use std::time::{Duration, Instant};

use urban_json::ast::{Node, NodeKind};
use urban_json::{Error, Template, Value};

use crate::script::place_of;
use crate::{Failure, checks};

/// Stands for the data, of each kind that a function can expect. Not `null`: most
/// functions give it back without looking at the rest.
const SAMPLES: [&str; 6] = [
    "1",
    "\"1\"",
    "\"2026-12-31\"",
    "true",
    "[ 1 ]",
    "{ \"a\": 1 }",
];

/// More than enough for a script that someone wrote.
const PATIENCE: Duration = Duration::from_millis(100);

pub fn failure(script: &str, template: &Template, error: &Error) -> Failure {
    if let Some(written) = checks::stopped_by(error) {
        return Failure::Refused(written);
    }
    let detail = error.to_string();
    let text: Vec<char> = script.chars().collect();
    let until = Instant::now() + PATIENCE;
    let mut nodes = Vec::new();
    template.ast().walk(&mut |node| nodes.push(node));
    // The deepest first: it says better where to look.
    let guilty = (nodes.into_iter().rev())
        .take_while(|_| Instant::now() < until)
        .find(|node| always_fails(&text, node, &detail));
    match guilty {
        Some(node) => Failure::Script {
            at: Some(place_of(node)),
            detail,
        },
        None => Failure::Data { detail },
    }
}

/// What the engine says before it cites the data.
fn kind(detail: &str) -> &str {
    detail.split(" : ").next().unwrap_or(detail)
}

/// Whether this call fails with all the samples, and with this very error for
/// one of them.
fn always_fails(script: &[char], node: &Node, detail: &str) -> bool {
    let NodeKind::Call(call) = &node.kind else {
        return false;
    };
    let parts = &call.arguments;
    let unknown = parts.iter().filter(|part| !is_constant(part)).count();
    // With more, the samples would be too many, or too few to prove anything.
    if unknown > 2 {
        return false;
    }
    let mut same = false;
    for try_number in 0..SAMPLES.len().pow(unknown as u32) {
        let mut left = try_number;
        let parts: Option<Vec<String>> = (parts.iter())
            .map(|part| {
                if is_constant(part) {
                    return written(script, part).map(|text| format!("({text})"));
                }
                let sample = SAMPLES[left % SAMPLES.len()];
                left /= SAMPLES.len();
                Some(sample.to_owned())
            })
            .collect();
        let Some(Ok(alone)) =
            parts.map(|parts| Template::parse(&format!("{}({})", call.name, parts.join(", "))))
        else {
            return false;
        };
        match alone.transform(&Value::Null) {
            Ok(_) => return false,
            Err(error) => same |= kind(&error.to_string()) == kind(detail),
        }
    }
    same
}

/// Whether it is the same whatever the data.
fn is_constant(node: &Node) -> bool {
    matches!(node.kind, NodeKind::Constant(_))
        || (!matches!(node.kind, NodeKind::Path(_) | NodeKind::Variable(_))
            && !matches!(&node.kind, NodeKind::Call(call) if call.arguments.is_empty())
            && node.children().into_iter().all(is_constant))
}

fn written(script: &[char], node: &Node) -> Option<String> {
    // The type of a conversion, `#integer`, is a text that has no quotes there.
    if let NodeKind::Constant(Value::String(text)) = &node.kind {
        let text = text.replace('\\', r"\\").replace('"', "\\\"");
        return Some(format!("\"{text}\""));
    }
    let location = node.location;
    Some(script.get(location.start..=location.stop)?.iter().collect())
}

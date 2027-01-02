//! The steps of a transaction, and what its scripts read and give.

use crm_kernel::events::{StepFailure, StepWarning, StepWarnings};
use crm_scripts::{Big, Failure, MAX_WARNINGS, Reads, Warnings};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::Reason;
use crate::base::Base;

pub const MAX_STEPS: usize = 20;
/// Records that a step can write.
pub const MAX_ROWS: usize = 1000;

/// What a script finds: the message…
pub const EVENT: &str = "event";
/// … and what each step before gave, with its rank: the first one is `step_1`.
const STEP: &str = "step_";
/// Of the record that a step made or found, in what it gave.
pub const ID: &str = "id";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "TransactionStep")]
pub struct Step {
    /// Full name of a table of the module, `m_sales.order`, or `accounts`, `contacts` and
    /// what goes with them.
    pub table: String,
    pub action: Action,
    /// Keys of the fields that tell a record from the others. None when it only adds some, nor
    /// for an account or a contact that the duplicate rules are to find.
    pub key: Vec<String>,
    /// In JSLT. It gives a record, or a list of them: the values by the key of the field.
    pub script: String,
    /// What becomes of the rows of a linked table that the record has and that the script
    /// does not give. Not written while it is the usual one: a step set before says the
    /// same as one set now.
    #[serde(default, skip_serializing_if = "Missing::is_kept")]
    #[ts(as = "Option<Missing>", optional)]
    pub missing: Missing,
    /// It came with a new version of the contract, and nobody looked at it since. The
    /// program says it, whatever is sent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub copied: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "TransactionMissing")]
pub enum Missing {
    #[default]
    Keep,
    Delete,
}

impl Missing {
    fn is_kept(&self) -> bool {
        *self == Self::Keep
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "TransactionAction")]
pub enum Action {
    /// Changes the record that the key finds, or adds one.
    Upsert,
    /// Always a new one.
    Add,
    /// Only one that is there.
    Modify,
    /// Archives the record that the key finds, or removes the row of a linked table.
    /// Nothing if there is none.
    Delete,
}

impl Step {
    /// Whether its script names this field in what it gives: an object has its names
    /// between quotes, before a colon.
    pub fn names(&self, field: &str) -> bool {
        let name = format!("\"{field}\"");
        let mut after = self.script.split(&name).skip(1);
        after.any(|text| text.trim_start().starts_with(':'))
    }

    pub fn has_field(&self, field: &str) -> bool {
        self.key.iter().any(|key| key == field) || self.names(field)
    }
}

/// Name of what the step with this rank gave, from 0.
pub fn name_of(step: usize) -> String {
    format!("{STEP}{}", step + 1)
}

/// Name of the type of record that is in this table of a module, or of the program.
pub fn object_of(table: &str) -> String {
    match Base::of(table) {
        Some(base) => base.object().name.to_owned(),
        None => table.replacen('.', ":", 1),
    }
}

/// The first thing that the script of the step with this rank reads and that it is not
/// given. Nothing is said of a script that nobody can follow.
pub fn unknown_in(reads: &Reads, step: usize) -> Option<String> {
    if reads.unknown {
        return None;
    }
    let given = |name: &str| name == EVENT || (0..step).any(|before| name_of(before) == name);
    let mut names = reads.paths.iter().filter_map(|path| path.first());
    names.find(|name| !given(name)).cloned()
}

/// What a script gave.
#[derive(Debug, PartialEq)]
pub struct Given {
    /// It gave a list, even with a single record.
    pub listed: bool,
    pub rows: Vec<Map<String, Value>>,
}

impl Given {
    pub fn read(result: &str) -> Result<Self, StepFailure> {
        let result = serde_json::from_str(result).map_err(|_| StepFailure::NotRecord)?;
        let (listed, rows) = match result {
            Value::Null => (false, Vec::new()),
            Value::Object(row) => (false, vec![row]),
            Value::Array(rows) => {
                let row = |row| match row {
                    Value::Object(row) => Ok(row),
                    _ => Err(StepFailure::NotRecord),
                };
                (true, rows.into_iter().map(row).collect::<Result<_, _>>()?)
            }
            _ => return Err(StepFailure::NotRecord),
        };
        if rows.len() > MAX_ROWS {
            return Err(StepFailure::TooManyRows { max: MAX_ROWS });
        }
        Ok(Self { listed, rows })
    }

    /// Nothing at all, which is not an empty list: it says nothing of what is missing.
    pub fn is_nothing(&self) -> bool {
        !self.listed && self.rows.is_empty()
    }
}

/// Never with the words of the engine: they may quote the message. `None` when the CRM is
/// the one that fails.
pub fn told(failure: &Failure) -> Option<StepFailure> {
    Some(match failure {
        Failure::Invalid { at, .. } => StepFailure::Script {
            line: Some(at.line),
            column: Some(at.column),
        },
        Failure::Script { at, .. } => StepFailure::Script {
            line: at.map(|at| at.line),
            column: at.map(|at| at.column),
        },
        Failure::TooBig(Big::Script) => StepFailure::Script {
            line: None,
            column: None,
        },
        Failure::Data { .. } => StepFailure::Data,
        Failure::Refused(written) => StepFailure::Check {
            message: written.message.clone(),
            cut: written.cut,
        },
        Failure::TooBig(Big::Data | Big::Result)
        | Failure::TooLong
        | Failure::TooMuchMemory
        | Failure::TooManyRecords { .. } => StepFailure::TooHeavy,
        Failure::Busy | Failure::Stopped => return None,
    })
}

/// Adds what the script of the step with this rank, from 0, warned about.
pub fn warn(all: &mut StepWarnings, rank: usize, table: &str, warnings: Warnings) {
    let left = MAX_WARNINGS.saturating_sub(all.told.len());
    all.more += warnings.more + warnings.told.len().saturating_sub(left);
    let told = warnings.told.into_iter().take(left);
    all.told.extend(told.map(|one| StepWarning {
        step: rank + 1,
        table: table.to_owned(),
        row: one.row,
        message: one.message,
        cut: one.cut,
    }));
}

/// Why the script of a step is not saved. `None` when the CRM is the one that fails.
pub fn refusal(failure: Failure) -> Option<Reason> {
    let (at, detail) = match failure {
        Failure::Invalid { at, detail } => (Some(at), Some(detail)),
        Failure::Script { at, detail } => (at, Some(detail)),
        Failure::Busy | Failure::Stopped => return None,
        _ => (None, None),
    };
    Some(Reason::TransactionScript {
        line: at.map(|at| at.line),
        column: at.map(|at| at.column),
        detail,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn step(script: &str) -> Step {
        Step {
            table: "m_sales.order".to_owned(),
            action: Action::Upsert,
            key: vec!["number".to_owned()],
            script: script.to_owned(),
            missing: Missing::Keep,
            copied: false,
        }
    }

    #[test]
    fn a_step_set_before_is_still_read() {
        let before = json!({ "table": "m_sales.order", "action": "upsert",
                             "key": ["number"], "script": "{}" });
        let read: Step = serde_json::from_value(before.clone()).unwrap();
        assert_eq!(read, step("{}"));
        // Written again, it is the same: nobody is told of a change.
        assert_eq!(json!(read), before);
        let deletes = Step {
            missing: Missing::Delete,
            ..read
        };
        assert_eq!(json!(deletes)["missing"], "delete");
    }

    #[test]
    fn a_script_gives_records_or_nothing() {
        let read = |result: &str| Given::read(result).map(|given| (given.listed, given.rows.len()));
        assert_eq!(read("null"), Ok((false, 0)));
        assert_eq!(read("{}"), Ok((false, 1)));
        // An empty list is not the same as nothing.
        assert_eq!(read("[]"), Ok((true, 0)));
        let is_nothing = |result: &str| Given::read(result).unwrap().is_nothing();
        assert!(is_nothing("null") && !is_nothing("[]") && !is_nothing("{}"));
        assert_eq!(read(r#"[{"a": 1}, {}]"#), Ok((true, 2)));
        for odd in ["3", r#""C-1""#, "[1]", "[null]", "[[{}]]"] {
            assert_eq!(read(odd), Err(StepFailure::NotRecord), "{odd}");
        }
        let many = format!("[{}]", vec!["{}"; MAX_ROWS + 1].join(","));
        assert_eq!(read(&many), Err(StepFailure::TooManyRows { max: MAX_ROWS }));
    }

    #[test]
    fn the_fields_of_a_step_are_known() {
        let step = step(r#"{ "name": $.event.number, "day" : "total" }"#);
        for (field, expected) in [
            ("number", true),
            ("name", true),
            ("day", true),
            ("total", false),
            ("nam", false),
        ] {
            assert_eq!(step.has_field(field), expected, "{field}");
        }
    }

    #[test]
    fn a_step_reads_the_message_and_those_before() {
        let reads = |paths: &[&[&str]]| Reads {
            records: Vec::new(),
            paths: paths
                .iter()
                .map(|path| path.iter().map(|name| (*name).to_owned()).collect())
                .collect(),
            ..Reads::default()
        };
        let fine = reads(&[&["event", "number"], &["step_1", "id"], &[]]);
        assert_eq!(unknown_in(&fine, 1), None);
        assert_eq!(unknown_in(&fine, 0), Some("step_1".to_owned()));
        let lost = reads(&[&["number"]]);
        assert_eq!(unknown_in(&lost, 3), Some("number".to_owned()));
        let free = Reads {
            records: Vec::new(),
            unknown: true,
            ..lost
        };
        assert_eq!(unknown_in(&free, 3), None);
    }

    #[test]
    fn only_the_crm_is_asked_again() {
        for failure in [Failure::Busy, Failure::Stopped] {
            assert_eq!(told(&failure), None);
            assert_eq!(refusal(failure), None);
        }
        let detail = "« claire@norelia.test » n'est pas un nombre".to_owned();
        let told = told(&Failure::Data { detail }).unwrap();
        assert_eq!(json!(told), json!({ "why": "data" }));
    }
}

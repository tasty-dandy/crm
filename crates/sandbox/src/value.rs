use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Field;

/// What a value is. They travel as JSON; decimals as texts, so that none goes through floating
/// point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Text,
    Number,
    Amount,
    Percentage,
    Date,
    YesNo,
    /// One of the values that the field lists.
    Choice,
}

impl Kind {
    pub fn is_decimal(self) -> bool {
        matches!(self, Self::Number | Self::Amount | Self::Percentage)
    }
}

/// What does not suit a service in the values of a call, or in its answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mistake {
    /// The key of the field.
    pub field: String,
    pub wrong: Wrong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wrong {
    /// Required, and not there.
    Missing,
    /// Not of the type that the service tells.
    Type,
    /// Not one of the listed values.
    Choice,
    /// The service does not know this field.
    Unknown,
}

/// A decimal as it travels: `-12.50`, never `1e3` nor `.5`.
fn is_decimal(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, decimals) = digits.split_once('.').unwrap_or((digits, "0"));
    let all_digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    text.len() <= 64 && all_digits(whole) && all_digits(decimals)
}

fn is_date(text: &str) -> bool {
    text.len() == 10 && NaiveDate::parse_from_str(text, "%Y-%m-%d").is_ok()
}

fn wrong(field: &Field, value: &Value) -> Option<Wrong> {
    let right = match (field.kind, value) {
        (Kind::Text, Value::String(_)) | (Kind::YesNo, Value::Bool(_)) => true,
        (Kind::Date, Value::String(text)) => is_date(text),
        (Kind::Choice, Value::String(key)) => {
            let listed = field.choices.iter().any(|choice| choice.key == *key);
            return (!listed).then_some(Wrong::Choice);
        }
        (kind, Value::String(text)) if kind.is_decimal() => is_decimal(text),
        _ => false,
    };
    (!right).then_some(Wrong::Type)
}

/// What is wrong in `values`, read with `fields`. A `null` is the same as nothing.
pub(crate) fn mistakes(fields: &[Field], values: &Map<String, Value>) -> Vec<Mistake> {
    let mistake = |key: &str, wrong| Mistake {
        field: key.to_owned(),
        wrong,
    };
    let known = fields.iter().filter_map(|field| {
        let wrong = match values.get(&field.key) {
            None | Some(Value::Null) => field.required.then_some(Wrong::Missing),
            Some(value) => wrong(field, value),
        };
        wrong.map(|wrong| mistake(&field.key, wrong))
    });
    let unknown = (values.keys())
        .filter(|key| fields.iter().all(|field| field.key != **key))
        .map(|key| mistake(key, Wrong::Unknown));
    known.chain(unknown).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimals_are_plain_digits() {
        for right in [
            "0",
            "-1",
            "12.50",
            "0.0000001",
            "123456789012345678901234567890",
        ] {
            assert!(is_decimal(right), "{right}");
        }
        for wrong in [
            "", "-", ".5", "5.", "1e3", "+1", "1,5", " 1", "1.2.3", "NaN", "١",
        ] {
            assert!(!is_decimal(wrong), "{wrong}");
        }
    }

    #[test]
    fn dates_exist() {
        assert!(is_date("2028-02-29"));
        for wrong in ["2027-02-29", "27-02-01", "2027-2-1", "2027-02-01T00:00"] {
            assert!(!is_date(wrong), "{wrong}");
        }
    }
}

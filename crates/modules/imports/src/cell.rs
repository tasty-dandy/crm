//! What a cell of a file has, as it was read: no formula ever runs, only the value that the
//! spreadsheet left there is known.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// In the database and in the answers: `null`, a text, a number, a boolean, or an object
/// that says what it is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(untagged)]
#[ts(export, rename = "ImportCell")]
pub enum Cell {
    #[default]
    Empty,
    Boolean(bool),
    Number(f64),
    Text(String),
    Day {
        day: NaiveDate,
    },
    Moment {
        moment: NaiveDateTime,
    },
    /// What the spreadsheet shows when a formula failed, such as `#N/A`.
    Fault {
        fault: String,
    },
}

impl Cell {
    pub fn text(text: impl Into<String>) -> Self {
        let mut text = text.into();
        // The database keeps none.
        text.retain(|letter| letter != '\0');
        match text.trim().is_empty() {
            true => Self::Empty,
            false => Self::Text(text),
        }
    }

    pub fn at(moment: NaiveDateTime) -> Self {
        match moment.time() == NaiveTime::MIN {
            true => Self::Day { day: moment.date() },
            false => Self::Moment { moment },
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::Empty
    }

    /// In words, without what is around a text.
    pub fn told(&self) -> String {
        match self {
            Self::Empty => String::new(),
            Self::Boolean(value) => value.to_string(),
            Self::Number(value) => value.to_string(),
            Self::Text(text) => text.trim().to_owned(),
            Self::Day { day } => day.to_string(),
            Self::Moment { moment } => moment.format("%Y-%m-%d %H:%M:%S").to_string(),
            Self::Fault { fault } => fault.clone(),
        }
    }

    /// Bytes that it takes, more or less.
    pub fn weight(&self) -> usize {
        match self {
            Self::Text(text) | Self::Fault { fault: text } => text.len() + 4,
            _ => 12,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_cell_is_the_same_once_it_was_saved() {
        let day = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        for (cell, saved) in [
            (Cell::Empty, json!(null)),
            (Cell::Boolean(true), json!(true)),
            (Cell::Number(12.5), json!(12.5)),
            (Cell::Text("2026-01-31".to_owned()), json!("2026-01-31")),
            (Cell::at(day.into()), json!({ "day": "2026-01-31" })),
            (
                Cell::at(day.and_hms_opt(8, 30, 0).unwrap()),
                json!({ "moment": "2026-01-31T08:30:00" }),
            ),
            (
                Cell::Fault {
                    fault: "#N/A".to_owned(),
                },
                json!({ "fault": "#N/A" }),
            ),
        ] {
            assert_eq!(serde_json::to_value(&cell).unwrap(), saved);
            assert_eq!(serde_json::from_value::<Cell>(saved).unwrap(), cell);
        }
    }

    #[test]
    fn a_whole_number_has_no_decimals() {
        assert_eq!(Cell::Number(12.0).told(), "12");
        assert_eq!(Cell::Number(12.5).told(), "12.5");
        assert_eq!(Cell::text("  \u{a0} "), Cell::Empty);
    }
}

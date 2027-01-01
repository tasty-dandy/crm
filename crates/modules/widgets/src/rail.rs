//! Where a record is among steps.

use crm_kernel::culture::{Labels, Names};
use crm_kernel::structure::Choice;
use serde::Serialize;
use ts_rs::TS;

/// The names of a [`StepState`].
pub const STATES: &[Choice] = &[
    Choice {
        key: "done",
        names: Names::new("Faite", "Done", "Hecha", "Erledigt", "Fatta"),
    },
    Choice {
        key: "now",
        names: Names::new(
            "À faire",
            "To do",
            "Por hacer",
            "Jetzt zu erledigen",
            "Da fare",
        ),
    },
    Choice {
        key: "later",
        names: Names::new(
            "Pas encore",
            "Not yet",
            "Todavía no",
            "Noch nicht",
            "Non ancora",
        ),
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum StepState {
    Done,
    /// The first one that is not done.
    Now,
    Later,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct StepView {
    pub key: String,
    pub labels: Labels,
    pub state: StepState,
}

/// From whether the condition of each step is met. `in_order`: one that comes after
/// a step not done is not done either.
pub fn of_conditions(met: &[bool], in_order: bool) -> Vec<StepState> {
    let first = met.iter().position(|met| !met).unwrap_or(met.len());
    let state = |(i, &met): (usize, &bool)| match met && (!in_order || i < first) {
        true => StepState::Done,
        false if i == first => StepState::Now,
        false => StepState::Later,
    };
    met.iter().enumerate().map(state).collect()
}

/// From the place of the value that the record has among `count`.
pub fn of_value(current: Option<usize>, count: usize) -> Vec<StepState> {
    let current = current.unwrap_or(0);
    let state = |i: usize| match i.cmp(&current) {
        std::cmp::Ordering::Less => StepState::Done,
        std::cmp::Ordering::Equal => StepState::Now,
        std::cmp::Ordering::Greater => StepState::Later,
    };
    (0..count).map(state).collect()
}

#[cfg(test)]
mod tests {
    use super::StepState::{Done, Later, Now};
    use super::*;

    #[test]
    fn a_step_is_done_after_those_before() {
        let met = [true, true, false, false, false];
        assert_eq!(of_conditions(&met, true), [Done, Done, Now, Later, Later]);
        let met = [true, true, false, true, false];
        assert_eq!(of_conditions(&met, true), [Done, Done, Now, Later, Later]);
        assert_eq!(of_conditions(&met, false), [Done, Done, Now, Done, Later]);
    }

    #[test]
    fn all_of_them_or_none() {
        for in_order in [true, false] {
            assert_eq!(of_conditions(&[true, true], in_order), [Done, Done]);
            assert_eq!(of_conditions(&[false, false], in_order), [Now, Later]);
        }
    }

    #[test]
    fn a_value_has_those_before_it_behind() {
        assert_eq!(of_value(Some(1), 3), [Done, Now, Later]);
        assert_eq!(of_value(None, 3), [Now, Later, Later]);
        assert_eq!(of_value(Some(2), 3), [Done, Done, Now]);
    }
}

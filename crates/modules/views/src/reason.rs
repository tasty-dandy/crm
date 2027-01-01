//! Why a program does not get what it asked for. The screens never do: these texts are
//! only for whoever writes the program, in the language of the contract.

use crm_kernel::Error;
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
enum Reason<'a> {
    UnknownView {
        message: String,
    },
    UnknownFilter {
        message: String,
        known: &'a [String],
    },
    UnknownFilterValue {
        message: String,
        known: &'a [String],
    },
    UnknownSort {
        message: String,
        known: &'a [String],
    },
    UnknownSection {
        message: String,
        known: &'a [String],
    },
    GivenTwice {
        message: String,
    },
}

pub fn unknown_view(name: &str) -> Error {
    let message = format!(
        "There is no view called « {name} » for this key. The list of the views tells those that it can read."
    );
    Error::missing(Reason::UnknownView { message }).on("view")
}

pub fn unknown_filter(name: &str, known: &[String]) -> Error {
    let message = format!("This view has no filter called « {name} ».");
    Error::invalid(Reason::UnknownFilter { message, known }).on(name)
}

/// `known` is empty when they are not among a few ones.
pub fn unknown_value(filter: &str, value: &str, known: &[String]) -> Error {
    let message = format!("« {value} » is not a value of the filter « {filter} ».");
    Error::invalid(Reason::UnknownFilterValue { message, known }).on(filter)
}

pub fn unknown_sort(name: &str, known: &[String]) -> Error {
    let message = format!("This view cannot be sorted by « {name} ».");
    Error::invalid(Reason::UnknownSort { message, known }).on("sort")
}

pub fn unknown_section(name: &str, known: &[String]) -> Error {
    let message = format!("This record has no section called « {name} ».");
    Error::missing(Reason::UnknownSection { message, known }).on("section")
}

pub fn given_twice(name: &str) -> Error {
    let message = format!("« {name} » is given more than once.");
    Error::invalid(Reason::GivenTwice { message }).on(name)
}

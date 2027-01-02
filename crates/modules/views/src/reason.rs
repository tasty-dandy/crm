//! Why a program does not get what it asked for. Those of a file are for the
//! screens, that have their own texts. The others are only for whoever writes the program, in the language of the contract.

use crm_kernel::Error;
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::contract::Action;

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
    OnlyInCopy {
        message: String,
    },
    SettingsLocked {
        message: String,
    },
    UnknownAction {
        message: String,
        known: &'a [String],
    },
    NotValues {
        message: String,
    },
    UnknownParameter {
        known: &'a [String],
    },
    WrongValues {
        message: String,
        errors: Vec<Value>,
        action: Action,
    },
    ChangedSince {
        message: String,
        action: Action,
    },
    DescribeFirst {
        message: String,
    },
    UnknownRequest {
        message: String,
    },
    RequestUsed {
        message: String,
    },
}

/// Why the screens do not get a file.
#[derive(Debug, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "ExportReason")]
enum Refused {
    NothingToExport,
    TooManyLines {
        #[ts(type = "number")]
        count: i64,
        #[ts(type = "number")]
        most: i64,
    },
    /// The same person has another one being made.
    ExportRunning,
}

/// Why two records are not merged.
#[derive(Debug, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "MergeReason")]
enum NotMerged {
    /// Twice the same one.
    #[serde(rename = "merge_same_record")]
    SameRecord,
    #[serde(rename = "merge_archived")]
    Archived,
    /// They differ where whoever asks may not see, or may not change anything.
    #[serde(rename = "merge_unseen")]
    Unseen,
}

pub fn same_record() -> Error {
    Error::invalid(NotMerged::SameRecord)
}

pub fn merge_archived() -> Error {
    Error::conflict(NotMerged::Archived)
}

pub fn merge_unseen() -> Error {
    Error::conflict(NotMerged::Unseen)
}

pub fn nothing_to_export() -> Error {
    Error::conflict(Refused::NothingToExport)
}

pub fn too_many_lines(count: i64, most: i64) -> Error {
    Error::conflict(Refused::TooManyLines { count, most })
}

pub fn export_running() -> Error {
    Error::conflict(Refused::ExportRunning)
}

pub fn unknown_action(name: &str, known: &[String]) -> Error {
    let message = format!("There is no action called « {name} » here for this key.");
    Error::missing(Reason::UnknownAction { message, known }).on("action")
}

/// For what the CRM is built from, in a production.
pub fn only_in_copy() -> Error {
    let message = "This connection is to the production, where this is never changed. It takes \
                   a connection to a test copy. If there is none, a person has to make it on the \
                   screen: no program can."
        .to_owned();
    Error::conflict(Reason::OnlyInCopy { message })
}

/// For the same, in a copy where nobody started.
pub fn settings_locked() -> Error {
    let message = "Nothing was done: the settings are locked. Call the action `change_settings` \
                   of the view `modules` first. If a person ended the changes meanwhile, ask \
                   them before you start again."
        .to_owned();
    Error::conflict(Reason::SettingsLocked { message })
}

pub fn not_values() -> Error {
    let message = "Give values by the name of each parameter, in JSON.".to_owned();
    Error::invalid(Reason::NotValues { message }).on("given")
}

/// Told with the other values that are refused.
pub fn unknown_parameter(known: &[String]) -> Error {
    Error::invalid(Reason::UnknownParameter { known })
}

/// `errors`: each with its `field` and its `reason`.
pub fn wrong_values(errors: Vec<Value>, action: Action) -> Error {
    let message = "Nothing was done: some values are refused.".to_owned();
    Error::invalid(Reason::WrongValues {
        message,
        errors,
        action,
    })
}

pub fn changed_since(action: Action) -> Error {
    let message = "Nothing was done: someone changed this record since it was described. \
                   Its values of now are in `action`."
        .to_owned();
    Error::conflict(Reason::ChangedSince { message, action })
}

pub fn describe_first() -> Error {
    let message = "Describe this action first, and give back its `request`: it tells that \
                   nobody changed the record since."
        .to_owned();
    Error::invalid(Reason::DescribeFirst { message }).on("request")
}

pub fn unknown_request(text: &str) -> Error {
    let message = format!("« {text} » is not the `request` of a description.");
    Error::invalid(Reason::UnknownRequest { message }).on("request")
}

pub fn request_used() -> Error {
    let message = "This `request` was already used for something else. Describe the action \
                   again to have a new one."
        .to_owned();
    Error::conflict(Reason::RequestUsed { message }).on("request")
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

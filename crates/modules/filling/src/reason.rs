use serde::Serialize;
use ts_rs::TS;

/// Why the settings of a button, or a press on it, are refused, whatever has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "FillingReason")]
pub enum Reason {
    /// A hole reads something that is not there.
    UnknownSource,
    /// The information cannot be written this way: a name has no long date.
    UnsuitedLook,
    /// The button is for other roles.
    RoleNotAllowed,
}

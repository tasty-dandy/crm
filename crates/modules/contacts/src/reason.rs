use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`].
#[derive(Clone, Debug, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "ContactsReason")]
pub enum Reason {
    AlreadyLinked,
    /// The contact has this e-mail or this phone already.
    AlreadyThere,
}

use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "FeedReason")]
pub enum Reason {
    /// Nothing that can be exposed has this name.
    UnknownExposedObject,
    UnknownExposedColumn {
        name: String,
    },
}

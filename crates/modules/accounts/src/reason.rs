use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`].
#[derive(Clone, Debug, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "AccountsReason")]
pub enum Reason {
    /// Also when a contact is linked to an account.
    UnknownAccount,
    GroupInItself,
    /// One of the two accounts to merge is under the other.
    MergedWithItsGroup,
}

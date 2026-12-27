use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`].
#[derive(Clone, Debug, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "AccountsReason")]
pub enum Reason {
    UnknownMember,
    /// Also when a contact is linked to an account.
    UnknownAccount,
    GroupInItself,
    CountryFormat,
    LastAddressType,
    AddressTypeExists {
        name: String,
        archived: bool,
    },
    AddressTypeUsed,
    AddressTypeArchived,
    UnknownAddressType,
}

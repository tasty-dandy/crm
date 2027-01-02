use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`] and
/// [`crm_schemas::Reason`].
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "PublicFormReason")]
pub enum Reason {
    /// Someone saved the form since it was read.
    PublicFormChanged { by: Option<String> },
    /// Another form of the application has this key.
    PublicFormKeyTaken { key: String },
    /// The module of the form does not say that it needs that of the record.
    RecordsOutOfReach { module: String },
    /// The record does not have this field, or nobody can be asked for it.
    FieldNotAsked,
    /// It is there twice, or it is both asked and given.
    FieldRepeated,
    /// A form asks something.
    NothingAsked,
    /// Not an exact duplicate rule of these records.
    UnknownDuplicateRule,
    /// Only the address of a site: `https://www.example.com`.
    SiteFormat,
    /// Not the address of a page: `https://www.example.com/thanks`.
    PageFormat,
}

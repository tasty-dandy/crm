use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`],
/// [`crm_schemas::Reason`] and [`crm_guards::Reason`].
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "AgendaReason")]
pub enum Reason {
    /// Someone saved the rule since it was read.
    DateRuleChanged { by: Option<String> },
    /// The records do not have this date, or have several.
    UnknownDate,
    /// Not an hour of the day: `08:00`.
    InvalidTime,
    /// Nothing leads from the record to something with an address, or not this way.
    NoAddressThere,
    /// The module of the event does not say that it needs that of the record.
    DateOutOfReach { module: String },
    /// Not a field of the event.
    UnknownEventField,
    /// The record has nothing like this to give, or not for this field.
    DateValueUnsuited,
}

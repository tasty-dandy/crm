use crm_kernel::culture::Labels;
use serde::Serialize;
use ts_rs::TS;

/// A rule that refuses what someone does.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RefusedBy {
    /// Key of the rule.
    pub key: String,
    pub labels: Labels,
    /// What the company says.
    pub message: Labels,
    /// Its guard can no longer be read: the rule needs fixing.
    pub broken: bool,
}

/// Why this module refuses something, besides [`crm_kernel::Reason`],
/// [`crm_schemas::Reason`] and [`crm_guards::Reason`].
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "RefusalsReason")]
pub enum Reason {
    /// By the rules of the company. Nothing tells what it is about: whoever asks may not see it.
    RefusedByRules {
        /// `create`, `edit`, `archive`, `restore`, or a button.
        action: String,
        rules: Vec<RefusedBy>,
        /// The person can go on by saying why.
        may_override: bool,
    },
    /// Another rule on this type of record has this name.
    RefusalRuleExists { name: String },
    /// This type of record has no such action.
    UnknownRefusedAction,
    /// It has no such field nor linked table.
    UnknownRefusedField,
    /// A rule uses a guard that is not there.
    RefusalGuardMissing { name: Labels },
}

use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "GuardsReason")]
pub enum Reason {
    GuardKeyFormat,
    GuardKeyTaken {
        key: String,
    },
    /// Another guard on the same type of record has this name.
    GuardExists {
        name: String,
    },
    UnknownGuard,
    UnknownRecordType,
    /// A group with nothing inside.
    NoCondition,
    /// None that the person sees has this id.
    UnknownRecord,
    /// No group of conditions has this key.
    UnknownConditionGroup {
        key: String,
    },
    TooManyConditions {
        max: usize,
    },
    /// Groups inside groups.
    TooManyGroupLevels {
        max: usize,
    },
    /// The conditions on a related record are in a single group.
    GroupInRelation,
    /// Only one relation at a time.
    ChainedRelations,
    /// The type of record has no such information.
    UnknownInformation {
        key: String,
    },
    UnknownRelation {
        key: String,
    },
    /// This comparison does not go with this information.
    UnsuitedComparison,
    /// Nothing was chosen to compare with.
    ValueNeeded,
    /// This comparison has no value, or needs one of another kind.
    UnsuitedValue,
    /// Not among those of the list.
    UnknownListValue {
        key: String,
    },
    /// The guard is not compared with another record.
    NoOtherRecord,
    /// The guard needs another record, that its user does not have.
    OtherRecordNeeded,
}

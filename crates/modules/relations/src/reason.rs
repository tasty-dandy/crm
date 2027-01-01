use crm_kernel::culture::Labels;
use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`],
/// [`crm_schemas::Reason`] and [`crm_guards::Reason`].
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "RelationsReason")]
pub enum Reason {
    /// Another type of the module between the same objects has this name.
    RelationTypeExists {
        name: String,
    },
    /// Records are related with it, or were: their past still shows them.
    RelationTypeUsed,
    /// Its objects, and what is in the middle, only change as long as it was never used.
    RelationObjectsFixed,
    /// Nobody adds any relation of this type any more.
    RelationTypeArchived,
    /// Some records have several of them already.
    SeveralRelations {
        #[ts(type = "number")]
        count: i64,
    },
    /// Uses an object of a module that its own does not say it needs.
    RelationOutOfReach {
        module: String,
    },
    /// Uses a guard that is not there.
    RelationGuardMissing {
        name: Labels,
    },
    /// Only an object of a module can be in the middle.
    MiddleNotOwn,
    /// The type has no object in the middle.
    NothingInTheMiddle,
    /// The record does not meet what the type asks.
    RelationOffGuard {
        guard: Labels,
    },
    /// This record already has the only one that it can have.
    AlreadyRelated,
    /// The other one already has the only one that it can have.
    OtherAlreadyRelated,
    /// These two are related with this type already.
    SameRelation,
    RelatedToItself,
    /// One of the two records is archived.
    RelatedRecordArchived,
}

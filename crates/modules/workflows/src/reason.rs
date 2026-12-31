use crm_kernel::culture::Labels;
use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`],
/// [`crm_schemas::Reason`] and [`crm_guards::Reason`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "WorkflowsReason")]
pub enum Reason {
    /// Another one of the module has this key.
    WorkflowKeyTaken {
        key: String,
        name: Labels,
    },
    /// Another one of the module has this name.
    WorkflowExists {
        name: String,
    },
    /// Someone saved it since it was read.
    WorkflowChanged {
        by: Option<String>,
    },
    /// Nothing starts it.
    StartMissing,
    /// It has no step.
    StepMissing,
    StepKeyTaken {
        key: String,
    },
    /// Neither an event nor a button, or both.
    TriggerMissing,
    /// Goes to a step that is not there, or to the one it leaves.
    NoSuchStep,
    /// Nothing leads to this one.
    StepOutOfReach {
        name: Labels,
    },
    /// Not an event about this type of record.
    UnknownEvent,
    /// Only the change of a record tells what changed in it.
    ChangeOfNothing,
    /// From a value to the same one.
    SameValue,
    /// Not a field of this type of record.
    UnknownField,
    /// Uses a module that its own does not say it needs.
    WorkflowOutOfReach {
        module: String,
    },
    /// The record is no longer at this step.
    StepChanged,
    /// The condition of the button is not met.
    ConditionUnmet {
        otherwise: Option<Labels>,
    },
    /// An archived record stays at its step.
    FollowedArchived,
}

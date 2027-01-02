use crm_kernel::culture::Labels;
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::model::Moment;

/// Why this module refuses something, besides [`crm_kernel::Reason`],
/// [`crm_schemas::Reason`] and [`crm_guards::Reason`].
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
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
    /// The workflow starts there: this step is never deleted.
    FirstStep,
    /// Nothing here has this key.
    UnknownLine {
        key: String,
    },
    /// Neither an event nor a button, or both.
    TriggerMissing,
    /// A case that is always taken, before others that would never be.
    ConditionMissing,
    /// A button is set on a page, and sends an event that the step waits for.
    ButtonOfPage,
    /// Goes to a step that is not there, or by itself to the one it leaves.
    NoSuchStep,
    /// Nothing leads to this one.
    StepOutOfReach {
        name: Labels,
    },
    /// Not an event about this type of record.
    UnknownEvent,
    /// Two records can have the same value there: an event could not tell which one advances.
    NotSingle {
        name: Labels,
    },
    /// The two fields do not hold the same kind of value.
    UnlikeFields,
    /// Only the change of a record tells what changed in it.
    ChangeOfNothing,
    /// From a value to the same one.
    SameValue,
    /// Not a field of this type of record.
    UnknownField,
    /// The button already asks for this field.
    AskedTwice,
    /// Uses a module that its own does not say it needs.
    WorkflowOutOfReach {
        module: String,
    },
    /// The record is no longer at this step. Where it is now, if it is still in progress.
    StepChanged {
        step: Option<Labels>,
    },
    /// The condition of the button is not met.
    ConditionUnmet {
        otherwise: Option<Labels>,
    },
    /// The condition is met: there is nothing to force.
    NothingToForce,
    /// Nothing is done yet: the person looks at what becomes of the records first, and chooses
    /// where the CRM cannot tell.
    RecordsToSettle {
        records: Vec<crate::finding::ToSettle>,
    },
    /// Someone saved the workflow since its version was shown.
    NewerVersion {
        version: i32,
    },
    /// The record follows the version of today already.
    LatestVersion,
    /// The workflow waits for no record of this type.
    RecordNotCounted,
    /// An archived record stays at its step.
    FollowedArchived,
    ActionKeyTaken {
        key: String,
    },
    /// It does not suit the services written in Rust that it calls any more: one of them asks
    /// for something more, or does not give what it reads.
    ServiceChangedSince {
        name: Labels,
    },
    /// Uses a record that an action makes, but this one is done after it.
    MadeAfter {
        /// The step of the action that makes it, and its rank there, from 1.
        step: Labels,
        moment: Moment,
        #[ts(type = "number")]
        rank: usize,
    },
    /// The step expires before this action would be done.
    AfterExpiration,
    /// The step expires before a record could be late there.
    NormalAfterExpiration,
    /// The workflow is over at this step: no record is late there.
    NeverLate,
    /// The workflow is over at this step: nothing is done there later.
    NothingLater,
    /// The value comes from something that is not there, at this step at least.
    UnknownSource,
    /// The value does not go in this field.
    UnsuitedSource,
    /// The information cannot be written this way: a name has no long date.
    UnsuitedLook,
    /// The link can lead to several records: none of them could be chosen.
    FollowsSeveral {
        link: Labels,
        /// Those that lead to a single one of the right type.
        instead: Vec<Labels>,
    },
    /// The link leads to another type of record than the one that follows the workflow.
    FollowsAnother,
    /// Settings never name one record, nor one person: another environment may not have
    /// it.
    NoFixedRecord,
    TooManyDays {
        max: u16,
    },
    /// An action could not be done: nothing was, and the record is where it was.
    ActionFailed(Box<Failed>),
    /// The field goes to the person who makes the passage. Nobody does, and the record needs
    /// someone there.
    NobodyThere,
    /// Nobody of the team is free, and the record needs someone.
    NobodyFree,
    /// The workflow has itself start again without end.
    WorkflowLoop {
        /// The step that it goes to each time.
        to: Labels,
        /// The other workflows that have it start again, in order. None if it does so
        /// alone.
        with: Vec<Labels>,
    },
    /// The automation to start is not there.
    UnknownAutomation,
    /// Only an automation can wait: a step has its own delays.
    OnlyInAutomations,
    /// The automation has itself start again without end.
    AutomationLoop {
        /// Its name: a box that starts it tells this too.
        automation: Labels,
        /// What else has it start again, workflows and automations, in order. None if it
        /// does so alone.
        with: Vec<Labels>,
    },
    /// A box failed, and the automation says nothing of what comes next.
    BoxFailed {
        service: Labels,
        /// The field that is refused.
        on: Option<Labels>,
        /// Why, as the service tells it. None if nothing can be told of it.
        cause: Option<Value>,
    },
    /// The program stopped while the service was called: nobody knows whether it went
    /// through.
    ServiceResultUnknown,
    /// The automation is no longer in progress.
    RunEnded,
    /// The duplicate rules find several records: none of them could be chosen.
    SeveralRecords,
    /// The record was archived meanwhile.
    RunArchived,
    /// Another automation of the module has this key.
    AutomationKeyTaken {
        key: String,
        name: Labels,
    },
    /// Another automation of the module has this name.
    AutomationExists {
        name: String,
    },
    /// Someone saved the automation since it was read.
    AutomationChanged {
        by: Option<String>,
    },
    /// The automation does nothing.
    BoxMissing,
    BoxKeyTaken {
        key: String,
    },
    /// A box already leads somewhere at this moment.
    ArrowTwice,
    /// Leads to a box that is not there.
    NoSuchBox,
    /// Nothing leads to this box.
    BoxOutOfReach {
        key: String,
    },
    /// Goes back to a box already done, without a number of times and what comes next.
    ReturnWithoutLimit,
    /// What comes after the last return goes back too, without end.
    ExitReturns,
    /// Uses the record that a box makes, but this one is never done after it.
    BoxDoneAfter {
        /// Rank of the box that makes it, from 1.
        #[ts(type = "number")]
        rank: usize,
    },
}

/// The action that failed, in the words of that day.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, rename = "FailedAction")]
pub struct Failed {
    /// The step that the record was going to.
    pub to: Labels,
    /// The step that has the action, its list there, and its rank, from 1.
    pub step: Labels,
    pub moment: Moment,
    #[ts(type = "number")]
    pub rank: usize,
    pub service: Labels,
    /// Adds a record.
    pub creates: bool,
    /// Type of the record.
    pub object: Option<Labels>,
    /// Name of the record to add, if the settings tell it.
    pub name: Option<String>,
    /// The field that is refused. An error already has a `field`, of the request.
    pub on: Option<Labels>,
    /// Why, as the service tells it. None if it only says that something is not there.
    pub cause: Option<Value>,
}

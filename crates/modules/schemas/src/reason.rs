use crm_kernel::culture::{Labels, Names};
use crm_kernel::duplicates::{DuplicateRecord, Duplicates};
use crm_kernel::uses::Usage;
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

use crate::alike::Similar;
use crate::duplicates::Twin;
use crate::formats;
use crate::formula;
use crate::rules::PatternProblem;

/// What a module has that leads to another one.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ModuleUse {
    Field(Labels),
    Table(Labels),
    /// With one of its widgets.
    Page(Labels),
    /// With one of its forms.
    Widget(Labels),
    /// With one of its services.
    Form(Labels),
    /// Filled in with one of its services.
    Fill(Labels),
    /// Calls one of its contracts, or reads one of its records.
    Service(Labels),
    Guard(Labels),
    /// On one of its objects.
    Workflow(Labels),
    Automation(Labels),
    DateRule(Labels),
    /// On one of its objects.
    PublicForm(Labels),
    /// Writes in one of its tables.
    Transaction(Labels),
    Screen(Labels),
    DuplicateRule(Labels),
}

/// Why this module refuses something, besides [`crm_kernel::Reason`].
#[derive(Clone, Debug, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "SchemasReason")]
pub enum Reason {
    /// A program has to say that the person agrees with what this does besides.
    ConfirmationNeeded,
    KeyFormat,
    KeyTaken {
        key: String,
    },
    /// The table has this column of its own. `name` is as typed there.
    ColumnExists {
        name: String,
        table: &'static str,
    },
    PropertyExists {
        name: String,
        archived: bool,
    },
    PropertyUsed,
    /// Someone is using the records: to try again a little later.
    TableBusy,
    TooManyProperties,
    /// This type of property needs a list of values, and no other has any.
    ListMismatch,
    /// Another list of values has this name.
    ListExists {
        name: String,
    },
    /// A property has it, maybe archived or in a group.
    ListUsed,
    /// The same, told before anyone tries.
    ListHasFields {
        count: usize,
    },
    /// What the program supplies stays.
    SuppliedByCrm,
    /// The module that supplies the field says that it tells who someone is.
    PersonalByModule,
    /// It belongs to an object of another module, and is changed there.
    OfAnotherModule,
    /// Some records have a value: the field is archived instead.
    FieldHasValues,
    /// Programs cannot do it yet.
    OnlyOnScreen,
    NestedOnlyInGroups,
    /// This type of property needs an object, and no other has any.
    LinkMismatch,
    /// Nothing leads to an object from inside a group.
    LinkNotHere,
    /// No file is inside a group, nor in the event of a tenant.
    FileNotHere,
    /// Something has a value for this field, that another type would lose.
    TypeInUse,
    /// A group of fields stays one, and nothing else becomes one.
    GroupStays,
    /// The event of a tenant has no group of fields.
    GroupNotHere,
    UnknownSchema,
    SchemaInItself,
    /// The schema of a table: its properties are archived instead.
    TableSchema,

    NoCustomProperties,
    UnknownProperty,
    ListExpected,
    TooManyItems {
        max: usize,
    },
    TextExpected,
    NumberExpected,
    BooleanExpected,
    DateExpected,
    GroupExpected,
    FileExpected,
    /// None that the person sees among those of the object.
    UnknownRecord,
    /// It can no longer be chosen.
    LinkedRecordArchived,
    /// It does not meet the guard of the field.
    LinkedRecordOffGuard {
        guard: Labels,
    },
    /// Only the people of the team of the field can be chosen.
    NotInTeam,
    /// The people that so many records name will see them: whoever asks says that they know.
    OpensRecords {
        #[ts(type = "number")]
        count: i64,
    },
    /// So many records have several rows with what a single one is to have: whoever asks says
    /// that they know that only the most recent one keeps it.
    SeveralTicked {
        #[ts(type = "number")]
        count: i64,
    },
    /// One of the rows always has it: another one is ticked instead.
    AlwaysOne,
    /// The row that goes away has what one of them always has: another one takes over.
    ReplacementNeeded,
    /// Not one of the other rows of the record.
    UnknownReplacement,
    /// What comes with a module only leads to what comes with one.
    NotReference,
    /// Another one that comes with a module leads to it.
    ReferenceLinked {
        name: String,
    },
    /// The same value of a list twice.
    DuplicateValue,

    /// Of a value of a list, as those below.
    ValueKeyFormat,
    /// Another one of the same parent has this name.
    ValueExists {
        name: String,
        /// Its id if it was withdrawn: it is put back rather than made again.
        withdrawn: Option<Uuid>,
    },
    /// It was withdrawn, or is inside one that was.
    ValueArchived,
    UnknownValue,
    ValueInItself,
    TooManyLevels {
        max: usize,
    },
    /// There must always be one to choose in this list.
    LastValue,

    /// Another module of the tenant has this key.
    ModuleKeyTaken {
        key: String,
        name: Labels,
        archived: bool,
    },
    /// Nothing changes in it until it is restored.
    ModuleArchived,
    /// Another module needs it. It goes first, or no longer needs it.
    ModuleNeeded {
        by: Labels,
        archived: bool,
        uses: Vec<ModuleUse>,
    },
    /// Something else uses a guard that would go with it. Without a module, that
    /// is on an object of the program.
    GuardNeeded {
        guard: Labels,
        by: Option<Labels>,
        used: ModuleUse,
    },
    /// The same for the object itself, or for a linked table.
    ObjectNeeded {
        by: Option<Labels>,
        used: ModuleUse,
    },
    /// The program keeps it for itself.
    ModuleKeyReserved {
        key: String,
    },
    /// Another module has this name.
    ModuleExists {
        name: String,
    },
    UnknownModule {
        key: String,
    },
    /// Modules cannot need one another, even through others. Their names, from
    /// the one that was asked for to the one that was to need it.
    ModuleCircle {
        path: Vec<Labels>,
    },
    /// It has fields or tables that lead to a module that it would no longer
    /// need.
    ModuleInUse {
        by: Labels,
        uses: Vec<ModuleUse>,
    },
    /// Another object of the module has this key.
    ObjectKeyTaken {
        key: String,
        name: Labels,
        archived: bool,
    },
    /// Something else has a name made this way, or could.
    ObjectKeyReserved {
        key: String,
    },
    /// Another object of the module has this name.
    ObjectExists {
        name: String,
    },
    UnknownObject,
    /// A table can only be linked to an object of its module, or of one of the
    /// program that this module needs. A field only leads to an object of its
    /// module, or of one that this module needs.
    ObjectOutOfReach {
        /// Key of the module of the object.
        module: String,
    },
    /// The object has something else with this key. `name` is how people know it.
    TableKeyTaken {
        key: String,
        name: Option<Names>,
    },
    /// The object has another table with this name.
    TableExists {
        name: String,
    },
    /// Nothing changes in it until it is restored.
    ArchivedRecord,
    /// The record does not meet its guard: nothing changes there until it does.
    SpecializationInactive {
        specialization: Labels,
        guard: Option<Labels>,
    },
    /// A table with lines has no guard, nor rights of its own.
    OnlyForSpecialization,
    /// Some roles get back, or lose, what they could do there: to be confirmed.
    FollowsAgain {
        consequences: Labels,
    },

    /// Another record that is not archived has the same values.
    Duplicate {
        rule: Labels,
        /// Names of the fields of the rule.
        fields: Vec<Labels>,
        /// None if the person does not see it.
        record: Option<DuplicateRecord>,
    },
    /// Some that are archived do, the last one first. Nothing was saved: the person chooses.
    ArchivedTwins {
        twins: Vec<Twin>,
    },
    /// Some look like it. Nothing was saved: the person says whether it is another one.
    SimilarRecords(Box<Similar>),
    /// Records are the same one twice already.
    DuplicatesExist {
        duplicates: Duplicates,
    },
    /// A rule only compares the fields of its table that have a single value.
    NotComparable,
    /// Another rule of the table has this name.
    DuplicateRuleExists {
        name: String,
    },
    /// The settings have a rule without one of its fields.
    RuleFieldMissing {
        rule: Labels,
    },
    /// The records of an object are kept for a time counted from a date that it does not have.
    RetentionDateMissing {
        object: Labels,
    },
    /// The settings have a rule without the list of the words that it ignores.
    RuleListMissing {
        rule: Labels,
    },
    /// A field has a list of a module that its own does not need.
    ListOutOfReach {
        name: Labels,
        /// Key of the module of the list.
        module: String,
    },
    /// The settings have a module without another that it needs.
    NeededModuleMissing {
        name: Labels,
        needed: String,
    },

    /// Another event of the application has this key, maybe in another module.
    EventKeyTaken {
        key: String,
        name: Labels,
        module: Labels,
        archived: bool,
    },
    /// The module of an event has no such workflow.
    UnknownWorkflow {
        key: String,
    },
    /// No event has this key.
    UnknownBusinessEvent,
    /// What sends an event is in a module that does not need the one that brings it.
    EventOutOfReach {
        by: String,
        module: String,
    },
    /// All this sends the event without this field: whoever has it required says that
    /// they know.
    EventNotFilled {
        used_by: Vec<Usage>,
    },

    /// Only a text has a norm, only a number or a date has limits.
    RuleMismatch,
    /// The minimum is after the maximum.
    LimitsReversed,
    /// Only a single text, right in an object or in one of its linked tables, can be masked.
    NotMaskable,
    /// What comes with a module is read by whoever arranges it: a masked field is not in it.
    MaskedInReference,
    /// Everyone will see the whole values from now on: whoever asks says that they know.
    Unmasking,
    /// Only a field right in an object or in one of its linked tables can wait for approval.
    NotApprovable,
    /// Changes of this field wait: whoever no longer has them accepted says what becomes of
    /// them.
    ChangesWait {
        count: i64,
    },
    /// Only who asked for a change withdraws it.
    NotAuthor,
    /// Nobody accepts their own change.
    OwnChange,
    /// Only some roles can accept or refuse this change.
    NotApprover,
    /// Someone else just answered, or it was withdrawn or replaced.
    ChangeDecided,
    /// The only user of the company accepts their own change: they say that they know.
    OwnChangeAlone,
    /// Nobody types it: it is worked out from other fields.
    Calculated,
    /// Nobody types a value that is worked out: this cannot be asked of it.
    NotWithFormula,
    /// Only a field right in an object or in one of its linked tables can be worked out.
    FormulaNotHere,
    /// Not a sequence of pieces.
    FormulaPieces,
    /// Two values follow each other without a sign.
    FormulaSignMissing,
    /// Something is missing before, after, or inside.
    FormulaValueMissing,
    FormulaParenthesis,
    FormulaTooDeep,
    /// Only numbers are added, subtracted, multiplied and divided.
    FormulaNotNumbers {
        left: formula::Kind,
        right: formula::Kind,
    },
    FormulaKind {
        expected: formula::Kind,
        found: formula::Kind,
    },
    /// The same for what it gives: the field is of another type.
    FormulaResult {
        expected: formula::Kind,
        found: formula::Kind,
    },
    UnknownGuard,
    /// The guard depends on whoever looks, and the result is the same for everyone.
    FormulaGuardPersonal,
    /// It would need its own result. The names of the fields, from one of them to itself.
    FormulaLoop {
        path: Vec<Labels>,
    },
    /// Too many calculations, each one reading the one before.
    FormulaChain {
        max: usize,
    },
    /// What tells who someone is stays in their own record.
    FormulaPersonal {
        field: Labels,
    },
    /// The formula of a field would no longer hold, for this other reason.
    FormulaBroken {
        field: Labels,
        #[ts(type = "{ reason: string }")]
        why: serde_json::Value,
    },
    /// So many values typed by hand would be replaced: whoever asks says that they know.
    ValuesReplaced {
        #[ts(type = "number")]
        count: i64,
    },
    /// Only a field right in an object or in one of its linked tables can be numbered.
    NumberNotHere,
    /// Nobody types a number that the CRM gives: this cannot be asked of it.
    NotWithNumber,
    /// The rules name the counter: its key does not change.
    CounterFixed,
    /// No field has this counter.
    CounterUnknown {
        counter: String,
    },
    /// The rule of this other field counts with it.
    CounterUsed {
        of: Labels,
    },
    /// The rule is badly written.
    NumberRuleWrong {
        line: Option<usize>,
        column: Option<usize>,
        detail: Option<String>,
    },
    /// It gives nothing for this record: whoever makes the modules corrects it.
    NumberRuleFailed {
        of: Labels,
        detail: Option<String>,
    },
    /// The CRM gave it: nobody changes it.
    NumberGiven,
    /// Another record has it, maybe an archived one. None if whoever asks does not see it.
    NumberTaken {
        number: String,
        record: Option<DuplicateRecord>,
    },
    /// So many in a row are taken: the counter has to go further.
    NumbersTaken {
        count: usize,
        last: String,
    },
    /// So many records get a number: whoever asks says that they know.
    RecordsNumbered {
        #[ts(type = "number")]
        count: i64,
    },
    /// It looks like what is told of a masked value, and not like a value.
    MaskTyped,
    UnknownNorm,
    /// Another norm has this name.
    NormExists {
        name: String,
    },
    /// A property has it, maybe archived or in a group.
    NormUsed,
    PatternSyntax {
        problem: PatternProblem,
    },
    /// It would take too much memory.
    PatternTooBig,
    /// The example does not respect its own norm.
    ExampleRefused,

    /// What the tenant wants people to be told, in its languages.
    OffNorm {
        messages: Labels,
        example: String,
    },
    /// Not as the country writes it.
    OffFormat {
        country: formats::Country,
        kind: formats::Kind,
        fault: formats::Fault,
        /// The value was there already: its country is what changed.
        kept: bool,
        example: &'static str,
    },
    /// Too much time was needed to check all the values.
    NormTooSlow,
    NumberOutOfRange {
        min: Option<f64>,
        max: Option<f64>,
    },
    /// As in the property: `today` for the day when it is typed.
    DateOutOfRange {
        min: Option<String>,
        max: Option<String>,
    },
}

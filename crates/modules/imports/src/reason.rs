use crm_kernel::culture::Labels;
use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`]. What is wrong with a
/// row is in [`crate::problem`].
#[derive(Clone, Debug, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "ImportsReason")]
pub enum Reason {
    FileTooBig {
        megabytes: usize,
    },
    /// Once it is open, or with all its texts.
    FileTooHeavy,
    FileEmpty,
    FileProtected,
    FileUnreadable,
    TooManyRows {
        max: usize,
    },
    TooManyColumns {
        max: usize,
    },
    CellTooLong {
        row: u32,
        max: usize,
    },
    SheetMissing {
        name: String,
        sheets: Vec<String>,
    },
    /// The tenant has too little left for what the file has.
    NoSpaceForFile,

    /// Another import has this name, maybe archived.
    ImportExists {
        name: String,
    },
    /// Only the accounts, the contacts and the objects that the tenant made.
    ObjectNotFilled,
    /// It was archived since, or its module was.
    ObjectGone,
    /// These required fields have no column.
    RequiredWithoutColumn {
        fields: Vec<Labels>,
    },
    /// Two columns go to this field.
    FieldTwice {
        name: Labels,
    },
    /// The same column is told twice.
    ColumnTwice {
        name: String,
    },
    /// What the import says of all its new records is not there any more: someone who left, a
    /// value taken out of its list.
    FixedGone {
        name: Labels,
    },
    /// The preset that completes the new records was deleted.
    PresetGone,
    /// The profile of the person does not give this preset.
    PresetNotOffered,
    /// The preset has a value that this field does not take any more.
    PresetValueGone {
        preset: Labels,
        name: Labels,
    },
    NoColumnUsed,
    /// The person can write in no object of the tenant.
    NothingToFill,
    /// A link needs the field that its record is found by.
    FoundByNothing,
    /// A required field is never emptied.
    NeverEmptied,
    /// A word goes to a value that the list does not have.
    WordWithoutValue {
        word: String,
    },
    /// These columns go to a field that is not there any more.
    FieldsGone {
        columns: Vec<String>,
    },
    /// The file does not have these columns, that the import expects.
    ColumnsMissing {
        columns: Vec<String>,
    },

    /// Whoever sent it no longer has access, or their connection no longer works.
    SenderGone,
    ImportArchived,
    /// It is still going on with a file.
    ImportRunning,
    TrialRunning,
    /// Someone changed it since the trial.
    ImportChanged,
    NothingToImport,
    /// This file was already imported.
    AlreadyImported,
    /// What the rows held is no longer kept.
    RowsGone,
    NothingRefused,
    /// Of a trial: nothing was imported yet.
    NotImportedYet,
    /// Someone corrected this row, tried it again or gave it up meanwhile.
    RowSettled,
    /// What someone chose for a row that looks like a record cannot be done.
    ChoiceRefused {
        /// In the language of whoever chose.
        why: String,
    },
    /// No row waits for someone to say what it is.
    NothingToChoose,
    /// Each row that waits looks like several records, or like none that can be updated.
    NoneLooksLikeOnlyOne,
    /// Nothing else would be imported than rows that wait for someone to say what they are.
    ChooseFirst,
    /// It no longer has what it had: only to give up.
    RowEmptied,
    /// The record of a row changed since its file: whoever settles it says so again.
    ConfirmChanged {
        /// `None` if the person does not see it.
        record: Option<String>,
    },
    /// The import has no such column any more.
    ColumnNotUsed {
        name: String,
    },
    /// These columns have masked values, and go elsewhere now: their values would show to
    /// someone who did not send them.
    MaskedColumnMoved {
        columns: Vec<String>,
    },

    /// Only the last one can be undone.
    NotLastRun,
    AlreadyUndone,
    NothingToUndo,
}

use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`].
#[derive(Clone, Debug, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "SchemasReason")]
pub enum Reason {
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
    /// A choice needs options, and nothing else has any.
    OptionsMismatch,
    DuplicateOption {
        name: String,
    },
    NestedOnlyInGroups,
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
    ChoiceExpected,
    GroupExpected,

    /// Of a [`crate::TypeList`], as those below.
    LastType,
    TypeExists {
        name: String,
        archived: bool,
    },
    TypeUsed,
    TypeArchived,
    UnknownType,
}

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
    /// This type of property needs a list of values, and no other has any.
    ListMismatch,
    /// Another list of values has this name.
    ListExists {
        name: String,
    },
    /// A property has it, maybe archived or in a group.
    ListUsed,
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
    GroupExpected,
    /// The same value of a list twice.
    DuplicateValue,

    /// Of a value of a list, as those below.
    ValueKeyFormat,
    /// Another one of the same parent has this name.
    ValueExists {
        name: String,
        archived: bool,
    },
    ValueUsed,
    /// There are others below it.
    ValueNotEmpty,
    /// Or inside one that is.
    ValueArchived,
    UnknownValue,
    ValueInItself,
    TooManyLevels {
        max: usize,
    },
    /// There must always be one to choose in this list.
    LastValue,
}

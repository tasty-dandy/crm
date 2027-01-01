//! Records that are the same one twice, for a rule of the tenant: see
//! [`Module::duplicates`](crate::Module::duplicates).

use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

/// Those that a rule finds among the records that are not archived.
#[derive(Clone, Debug, Serialize, TS, PartialEq)]
#[ts(export)]
pub struct Duplicates {
    /// How many records are the same as another one.
    #[ts(type = "number")]
    pub count: i64,
    /// The first ones only, when there are many.
    pub groups: Vec<DuplicateGroup>,
}

/// Records that are all the same one.
#[derive(Clone, Debug, Serialize, TS, PartialEq)]
#[ts(export)]
pub struct DuplicateGroup {
    /// What they share, in the order of the fields of the rule, as one of them has it. Empty
    /// for whoever sees none of them.
    #[ts(type = "Array<unknown>")]
    pub values: Vec<Value>,
    pub records: Vec<DuplicateRecord>,
    /// How many others there are, that whoever asks does not see.
    #[ts(type = "number")]
    pub hidden: i64,
}

/// A record that whoever asks sees.
#[derive(Clone, Debug, Serialize, TS, PartialEq, Eq)]
#[ts(export)]
pub struct DuplicateRecord {
    /// Name in the schemas of its object.
    pub target: String,
    pub id: Uuid,
    pub name: String,
}

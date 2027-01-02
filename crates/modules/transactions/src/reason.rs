use crm_kernel::culture::Labels;
use crm_kernel::uses::Usage;
use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`].
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "TransactionReason")]
pub enum Reason {
    /// This method already has one, in this module or in another one.
    TransactionExists {
        /// Names of the module. None if it is no longer there.
        module: Option<Labels>,
    },
    /// Someone saved it since it was read.
    TransactionChanged {
        by: Option<String>,
    },
    /// No service exposes this method.
    TransactionMethod,
    TransactionWithoutStep,
    TransactionTooLong {
        max: usize,
    },
    /// A step only writes in the tables of its module, in the accounts and in the contacts.
    TransactionTable,
    /// The rows of this table need a record: a step before has to make or find it.
    TransactionParent {
        object: Labels,
    },
    /// What someone tries is not a message: neither JSON, nor an object.
    TransactionMessage,
    TransactionMessageTooLarge {
        /// In bytes.
        max: usize,
    },
    /// The message that someone tries is for another method.
    TransactionMessageOther {
        method: String,
    },
    /// Only the rows of a linked table can be missing from a message.
    TransactionMissing,
    /// A key is made of fields of the table that have a single value.
    TransactionKey,
    /// The script of a step is badly written. `detail`: in the words of the engine, in
    /// French.
    TransactionScript {
        line: Option<usize>,
        column: Option<usize>,
        detail: Option<String>,
    },
    /// The script reads something that it is not given, such as a step that comes later.
    TransactionReads {
        name: String,
    },
    /// The changes of the settings do not end: these were copied to a new version of a
    /// contract, and read a field that is no longer there or is something else.
    TransactionsToReview {
        transactions: Vec<Usage>,
    },
}

use crm_kernel::uses::Usage;
use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`] and
/// [`crm_kernel::services::ServiceFailure`].
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "WebhookReason")]
pub enum Reason {
    WebhookNameTaken,
    /// Not `https`, or with a password inside.
    ContractAddress,
    /// The name leads to an internal network.
    ContractNotPublic,
    /// Nothing came, or not in time.
    ContractSilent,
    /// The site does not give it: the code of its answer.
    ContractRefused {
        status: u16,
    },
    /// With the files that it leads to.
    ContractTooLarge {
        /// In bytes.
        max: usize,
    },
    /// Neither JSON nor YAML. The place is unknown for some files.
    ContractUnreadable {
        line: Option<usize>,
        column: Option<usize>,
    },
    /// Too deep, or too much in it once what it repeats is written out.
    ContractTooComplex,
    /// Not OpenAPI 3.1. `found`: the version it says it has, if any.
    ContractVersion {
        found: Option<String>,
    },
    ContractWithoutWebhook,
    /// It leads to a part that is not there.
    ContractPartMissing {
        part: String,
    },
    /// It leads to too many files.
    ContractTooScattered {
        max: usize,
    },
    /// Someone deleted it since.
    UnknownContract,
    /// The contract has none of this name.
    UnknownMethod {
        name: String,
    },
    /// The contract does not have this model, or this property of it.
    UnknownModel,
    /// The address changed: the contract is to be read first.
    ContractNotRead,
    /// Of a file already put in « Contrats entrants ».
    ContractNameTaken,
    /// It is not deleted: those services have it.
    ContractUsed {
        used_by: Vec<Usage>,
    },
    /// It is not deleted: those rely on it.
    WebhookServiceUsed {
        used_by: Vec<Usage>,
    },
    /// Someone else saved it since it was read.
    WebhookServiceChanged,
}

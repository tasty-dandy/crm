use serde::Serialize;
use ts_rs::TS;

/// Why a contract is not read, besides
/// [`crm_kernel::services::ServiceFailure::ServiceTooManyCalls`].
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "ContractReason")]
pub enum Reason {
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
    /// The same for one that tells what can be called: 3.0 is read too.
    CallsVersion {
        found: Option<String>,
    },
    ContractWithoutWebhook,
    /// It tells nothing that can be called.
    ContractWithoutMethod,
    /// It does not tell which site to call, or only some that may not be called.
    ContractWithoutSite,
    /// It leads to a part that is not there.
    ContractPartMissing {
        part: String,
    },
    /// It leads to too many files.
    ContractTooScattered {
        max: usize,
    },
}

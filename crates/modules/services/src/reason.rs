use crm_kernel::uses::Usage;
use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`], those of the
/// schemas, and [`crm_kernel::services::ServiceFailure`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "ServicesReason")]
pub enum Reason {
    /// This is no address of the web.
    AddressUnreadable,
    /// It does not start with `https`.
    AddressNotSecure,
    /// It leads to an internal network, or is a number.
    AddressNotPublic,
    /// It has parameters, a user or a password in it: a key would go to git.
    AddressTooFull,
    /// Nothing says what goes there in the address.
    PlaceholderEmpty {
        name: String,
    },
    /// The address has no such place.
    PlaceholderUnknown {
        name: String,
    },
    /// The CRM writes this header itself, or it is no header.
    HeaderRefused {
        name: String,
    },
    /// A request that only reads has no body.
    BodyRefused,
    SentTwice {
        name: String,
    },
    ServiceKeyTaken {
        key: String,
    },
    /// Two of what it is given, or of what is kept, have the same key.
    PartKeyTwice {
        key: String,
    },
    TooManyParts {
        max: usize,
    },
    UnknownInput {
        key: String,
    },
    UnknownOutput {
        key: String,
    },
    UnknownService,
    /// The service works on something that nobody told: `context.object`.
    ContextMissing,
    /// What the service works on is not there, or not any more.
    ContextUnknown,
    /// Someone saved it since it was read.
    ServiceChanged,
    /// All this uses the service: whoever changes it says that they know.
    ServiceInUse {
        used_by: Vec<Usage>,
    },
    /// These tables could not be filled any more.
    ServiceNeeded {
        used_by: Vec<Usage>,
    },
    /// To fill a table, it takes one text, and only reads.
    ServiceUnsuited,
    /// A module does not need the one that has the service.
    ServiceOutOfReach {
        /// Key of the module that has to need the other one.
        by: String,
        /// Key of the one that it lacks.
        module: String,
    },
    /// A script reads records of a type that is not there.
    ScriptObjectUnknown {
        object: String,
    },
    /// A script reads records of a module that its own does not say it needs.
    ScriptObjectOutOfReach {
        object: String,
        /// Key of the one that it lacks.
        module: String,
    },
    /// Another category has this name.
    CategoryExists {
        name: String,
    },
    UnknownCategory,
    /// Another contract of the module has this name.
    ExternalContractNameTaken,
    /// Someone saved it since it was read.
    ExternalContractChanged,
    /// The contract does not name this site.
    SiteUnknown,
    /// Presets and services fill nothing there.
    UnknownFillTarget,
    FieldFilledTwice,
}

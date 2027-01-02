use crm_kernel::culture::Labels;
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
    /// It leads to an internal network, or is a number.
    AddressNotPublic,
    /// What this method expects is written in a way that the CRM does not know.
    BodyNotWritten {
        media: String,
    },
    /// It lets someone in by a way that the CRM does not know.
    AccessNotKnown {
        name: String,
    },
    /// No such contract, or not any more.
    ExternalContractUnknown,
    /// The contract does not have this method.
    ExternalMethodUnknown,
    /// The module does not need the one that has the contract, or the object.
    PartOutOfReach {
        /// Key of the one that it lacks.
        module: String,
    },
    UnknownObject,
    /// The record has a field with this key.
    InputTaken {
        key: String,
    },
    /// A script is badly written, or can never work.
    ServiceScriptWrong {
        line: Option<usize>,
        column: Option<usize>,
        /// The words of the engine, in French.
        detail: Option<String>,
    },
    ServiceKeyTaken {
        key: String,
    },
    /// Two of what it is given have the same key.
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
    /// One of these has to be chosen.
    SiteToChoose {
        sites: Vec<String>,
    },
    /// Presets and services fill nothing there.
    UnknownFillTarget,
    FieldFilledTwice,
    /// A service written in Rust answers this instead of a result, as it told it could.
    RustRefused {
        message: Labels,
    },
    /// It stopped in the middle.
    RustCrashed,
    RustTooLong {
        seconds: u64,
    },
    RustTooMuchMemory {
        mebibytes: usize,
    },
    /// It gave back something else than what it tells, for `field` if it is known.
    RustAnswerWrong {
        field: Option<Labels>,
    },
    /// All the values together are too long for it.
    RustValuesTooBig,
    /// The CRM does not have its file: its settings came from elsewhere. Choosing its version
    /// again brings it.
    RustFileMissing,
    /// The file asks for something out of itself: network, files, clock…
    RustFileAsks {
        what: Vec<String>,
    },
    /// The file holds several services: one has to be chosen among these.
    RustServiceToChoose {
        services: Vec<String>,
    },
    /// This version does not have the service any more.
    RustServiceGone {
        service: String,
    },
    /// This version takes away what these use.
    RustChangeUsed {
        used_by: Vec<Usage>,
    },
}

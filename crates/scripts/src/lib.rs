//! Runs the JSLT scripts that tenants write, without trusting them.
//!
//! The engine bounds the depth and the texts, not the time. Each script therefore
//! runs in a process of its own, that can really be stopped: the program starts
//! itself again with [`COMMAND`], gives it the script and the data, and nothing
//! else. That process has no environment, hence no secret, and can open neither
//! file nor connection. Only the core of the engine is there, without any plugin. A record
//! that a script may read is asked to the CRM, which reads it: see [`Records`].

mod apart;
mod blame;
mod checks;
mod places;
mod reads;
mod records;
mod rows;
mod runner;
mod script;

pub use apart::run_apart;
pub use checks::{MAX_WARNINGS, Warnings, Written};
pub use places::{Made, Places, Read};
pub use reads::{Reads, Rows};
pub use records::{AUTONUM, MAX_RECORDS, Records, Unread, Wanted};
pub use runner::Runner;

/// What is asked of a script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// What it reads, without running it.
    Reads,
    /// What it gives.
    Value,
    /// The same, for rows to write in records: a member that only reads a path, when the
    /// data have nothing there, is left out instead of being `null`.
    Rows,
}

/// The command that makes the program run one script, and nothing else.
pub const COMMAND: &str = "run-script";

/// How long a script computes at most, in seconds of processor: a busy machine
/// does not stop those of others.
pub const MAX_SECONDS: u64 = 2;
/// How much memory it can take, in bytes.
pub const MAX_MEMORY: u64 = 256 * 1024 * 1024;
/// How long a script is, in bytes.
pub const MAX_SCRIPT: usize = 64 * 1024;
/// How big is what it gives back, in bytes.
pub const MAX_JSON: usize = 1024 * 1024;
/// The same for the data it reads: a message of 1 MiB, with what the CRM adds to it.
pub const MAX_DATA: usize = MAX_JSON + 64 * 1024;

/// How many scripts run at the same time, and how many of a single tenant.
pub const AT_ONCE: usize = 6;
pub const AT_ONCE_BY_TENANT: usize = 2;

/// Where to look in a script, as people count: the first line and the first
/// column are 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Place {
    pub line: usize,
    pub column: usize,
}

/// Who can do something about a script that gave nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Whoever wrote the script.
    Script,
    /// Whoever sent the data.
    Data,
    /// Nobody of the tenant: it can be tried again later.
    Crm,
}

/// What is too big.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Big {
    Script,
    Data,
    Result,
}

/// Why a script gave nothing. `detail` comes from the engine, in French: it
/// helps whoever writes the script, and is never the only thing told.
#[derive(Clone, Debug, PartialEq, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum Failure {
    /// Badly written: it never ran.
    #[error("badly written script, line {}, column {}: {detail}", at.line, at.column)]
    Invalid { at: Place, detail: String },
    /// It fails whatever the data.
    #[error("the script cannot work: {detail}")]
    Script { at: Option<Place>, detail: String },
    /// The data are not what the script expects, or not JSON.
    #[error("the data do not suit the script: {detail}")]
    Data { detail: String },
    /// A check of the script itself: see [`Written`].
    #[error("a check of the script stopped it")]
    Refused(Written),
    #[error("too big: {0:?}")]
    TooBig(Big),
    /// It wants more records than a script can read.
    #[error("the script reads more than {max} records")]
    TooManyRecords { max: usize },
    #[error("the script computed for too long")]
    TooLong,
    #[error("the script took too much memory")]
    TooMuchMemory,
    /// Too many scripts are running, or the machine has too much to do.
    #[error("too many scripts are running")]
    Busy,
    /// The process did not start, or stopped for no known reason.
    #[error("the script could not be run")]
    Stopped,
}

impl Failure {
    pub fn origin(&self) -> Origin {
        match self {
            Self::Invalid { .. }
            | Self::Script { .. }
            | Self::TooBig(Big::Script | Big::Result)
            | Self::TooManyRecords { .. }
            | Self::TooLong
            | Self::TooMuchMemory => Origin::Script,
            Self::Data { .. } | Self::Refused(_) | Self::TooBig(Big::Data) => Origin::Data,
            Self::Busy | Self::Stopped => Origin::Crm,
        }
    }
}

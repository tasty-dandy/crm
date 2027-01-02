//! Runs the services that people write in Rust, without trusting them.
//!
//! A file is a WebAssembly module that tells by itself which services it holds: see
//! [`Description`] and `sdk/GUIDE.md`. It is interpreted in a closed box: it can ask nothing
//! outside of its own memory, so it has neither network, nor file, nor clock, nor chance. The
//! same values always give the same answer. Time and memory are counted while it runs, so
//! nothing needs a process of its own.

mod describe;
mod run;
mod value;

pub use describe::{Choice, Description, Field, Refusal, Service, Texts, Unreadable};
pub use run::{Failure, RustFile, Unusable};
pub use value::{Kind, Mistake, Wrong};

use std::time::Duration;

/// The version of the format that this program reads. A file of an older one still works.
pub const FORMAT: u32 = 1;
/// How big a file can be, in bytes.
pub const MAX_FILE: usize = 20 * 1024 * 1024;
/// How much memory a call can take, in bytes.
pub const MAX_MEMORY: usize = 64 * 1024 * 1024;
/// How long a call can last.
pub const MAX_TIME: Duration = Duration::from_secs(5);
/// How big the values given to a service can be, and those it gives back, in bytes.
pub const MAX_JSON: usize = 1024 * 1024;

//! Contracts in OpenAPI, that other programs write: how they come to the CRM, and what
//! they say. Not a module: nothing is kept here.
//!
//! - [`Contract`] is what a program sends, from its section `webhooks`.
//! - [`Calls`] is what a program does when it is called, from its section `paths`. Those
//!   also come in OpenAPI 3.0: they are turned into 3.1 as soon as they are read.
//!
//! A contract is not trusted: its size, its depth, what it repeats and where it leads
//! are limited. `compare` tells what a new one changes in the messages. See `document` for how it is read, `contract` for what it says, and
//! [`reading`] for the files that it leads to.

mod contract;
pub mod document;
mod old;
pub mod reading;
mod reason;

pub use contract::calls::{
    self, Access, Answer, Body, Calls, Change, ChangeKind, KeyPlace, Operation, Parameter,
    ParameterPlace, Writing,
};
pub use contract::{
    Contract, Field, Kind, MAX_VERSION, Method, Model, Reserved, Shape, Source, Stop, Told, Wrap,
    check, compare, personal, sample,
};
pub use reason::Reason;

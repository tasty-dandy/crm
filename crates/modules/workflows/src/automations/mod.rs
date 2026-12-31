//! Automations: workflows that advance by themselves, box after box, set by each tenant in
//! its modules.
//!
//! - Each box calls a service. Three ways lead out of it: as soon as it is called, once it
//!   succeeded, and once it failed. Without a way, it ends there.
//! - A way can go back to a box already done, so many times, and then goes elsewhere: an
//!   automation always ends. See [`model`].
//! - The engine of the workflows moves it, with its own script: see [`engine`]. All that is
//!   checked of the actions of a workflow is checked of the boxes, by the same code: see
//!   [`Automation::as_steps`].
//! - The places of the boxes are drawing, not behaviour: moving one makes no new version.
//! - Nothing runs one yet: they are only set.
//!
//! [`Automation::as_steps`]: model::Automation::as_steps

mod engine;
mod model;
mod routes;
mod store;

pub(crate) use routes::routes;
pub(crate) use store::{as_workflows, kept};

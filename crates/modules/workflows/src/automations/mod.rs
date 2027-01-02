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
//! - An event or a service has one start on a record: it then goes on by itself, one box at
//!   a time, whatever the rights of whoever did it. See [`running`].
//! - An outside service is called with no transaction open, and never again by itself: see
//!   [`calls`]. What waits is in the agenda of the kernel.
//! - A run ends on the version that it started with. See [`shown`] for what people read.
//!
//! [`Automation::as_steps`]: model::Automation::as_steps

mod building;
mod calls;
mod coming;
mod drafting;
mod engine;
mod model;
mod routes;
mod running;
mod shown;
mod store;
mod words;

pub(crate) use building::{build, confirmation, deeds, detail, element, form};
pub(crate) use calls::call_next;
pub(crate) use coming::told as coming;
pub(crate) use routes::routes;
pub(crate) use running::{Launched, begin, forget, go_on, held, launch, merge, stop, wake};
pub(crate) use store::{Automation, as_workflows, kept, name_of, named, process, started_by};

//! The forms that a tenant writes in its modules, in TypeScript. A form is a
//! component like those of the program: it tells its places, and draws what it is
//! given. Everything that works with components works with it.
//!
//! - The code never runs here: it is read, checked and turned into JavaScript.
//! - A browser runs it in a frame of its own, that reaches neither the session, nor
//!   the page around, nor any network. It only gets the rows of its widget.
//! - What it asks for besides goes through [`rights`]: ticked by who wrote it, then
//!   checked with the rights of whoever looks at it.
//! - Among them, the outside services that it ticked: the server calls them, and the
//!   code sees neither their address nor their key.
//! - In a production, only the code that an administrator accepted leaves the
//!   server: see [`crm_kernel::check_code`].

mod apart;
pub mod building;
mod code;
mod model;
mod rights;
mod routes;
mod store;
mod words;

pub use model::{FORMS, component_of, in_modules};
pub use routes::routes;
pub use store::{check_settings, code, relying_on, with_standard};

/// Kind of a form among the settings that others use.
pub const FORM: &str = "form";

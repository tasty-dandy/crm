//! The e-mails of the CRM: invitations, forgotten passwords. They leave through a
//! [Listmonk](mailer), linked once for all the tenants, and each tenant may put them
//! [in its own words](company).
//!
//! - An e-mail often has a link that opens something: what it says is encrypted while it
//!   [waits](queue), forgotten once it has left, and never logged.
//! - Its link starts with the general address of the CRM, never with that of a request.
//! - A copy of a tenant sends nothing.

mod company;
mod letter;
mod mailer;
mod queue;
mod standard;

use axum::Router;
use axum::routing::{get, post};

use crate::auth::Services;

pub(crate) use company::{Company, routes as company_routes};
pub(crate) use letter::{Letter, Look, Message, Values, day};
pub(crate) use mailer::is_ready;
pub(crate) use queue::{Outgoing, SENDING, Sending, forget};
pub use queue::{keep_sending_emails, send_emails};

/// For whoever administers the CRM, and the pictures for everyone.
pub(crate) fn routes() -> Router<Services> {
    Router::new()
        .route(
            "/mailer",
            get(mailer::settings)
                .put(mailer::link)
                .delete(mailer::unlink),
        )
        .route("/mailer/trial", post(mailer::try_it))
        .route("/mailer/unsent/retry", post(mailer::send_again))
        .route("/email-logo/{id}", get(company::logo))
}

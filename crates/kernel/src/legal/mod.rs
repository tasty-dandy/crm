//! The terms of use and the legal notice: one set for the whole CRM. Whoever administers it
//! [writes](drafts) them, in plain text and never HTML, and publishes them.
//!
//! - Nothing is shown nor asked before a first version is published.
//! - A [version](published) never changes, nor does what someone accepted: the database
//!   refuses it too.
//! - The terms are accepted with an account, or at the next opening. Only the requests of a
//!   session wait for it: not the programs, nor what comes in or works by itself.

mod drafts;
mod published;

use axum::Router;
use axum::routing::{get, post, put};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::actions::Action;
use crate::auth::Services;
use crate::culture::{Language, Names};

pub(crate) use published::{AcceptedTerms, Terms, TermsToAccept, terms_due, write_acceptance};

pub(crate) fn routes() -> Router<Services> {
    Router::new()
        .route("/legal", get(published::current))
        .route("/legal/{document}", get(published::read))
        .route("/legal/terms/acceptance", post(published::accept))
        .route("/legal/{document}/publication", post(drafts::publish))
        .route("/legal/settings", get(drafts::settings))
        .route("/legal/settings/publisher", put(drafts::change_publisher))
        .route(
            "/legal/settings/{document}/{language}",
            put(drafts::write).delete(drafts::back),
        )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export)]
pub(crate) enum LegalDocument {
    /// Accepted by everyone who has an account.
    Terms,
    /// Only read.
    Notice,
}

impl LegalDocument {
    /// That of the CRM, in French only: it does not translate a legal text by itself.
    fn standard(self, language: Language) -> Option<&'static str> {
        let text = match self {
            Self::Terms => include_str!("terms.fr.txt"),
            Self::Notice => include_str!("notice.fr.txt"),
        };
        (language == Language::Fr).then(|| text.trim_end())
    }
}

/// What a text names about whoever runs the CRM, written between braces such as `{company}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum LegalVariable {
    Company,
    Address,
    Registration,
    Director,
    Contact,
    Host,
    HostAddress,
    DataCountry,
    Jurisdiction,
}

impl LegalVariable {
    const ALL: [Self; 9] = [
        Self::Company,
        Self::Address,
        Self::Registration,
        Self::Director,
        Self::Contact,
        Self::Host,
        Self::HostAddress,
        Self::DataCountry,
        Self::Jurisdiction,
    ];

    /// Also that of its column, and of its field in the API.
    const fn name(self) -> &'static str {
        match self {
            Self::Company => "company",
            Self::Address => "address",
            Self::Registration => "registration",
            Self::Director => "director",
            Self::Contact => "contact",
            Self::Host => "host",
            Self::HostAddress => "host_address",
            Self::DataCountry => "data_country",
            Self::Jurisdiction => "jurisdiction",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub(crate) enum LegalAction {
    SavePublisher,
    SaveDraft,
    /// Takes the text of the CRM again, in French.
    Restore,
    /// Leaves a language without text: it shows the French one.
    RemoveLanguage,
    Publish,
    Accept,
}

impl LegalAction {
    const fn names(self) -> Names {
        match self {
            Self::SavePublisher => {
                Names::new("Enregistrer", "Save", "Guardar", "Speichern", "Salva")
            }
            Self::SaveDraft => Names::new(
                "Enregistrer le brouillon",
                "Save the draft",
                "Guardar el borrador",
                "Entwurf speichern",
                "Salva la bozza",
            ),
            Self::Restore => Names::new(
                "Revenir au texte du CRM",
                "Back to the text of the CRM",
                "Volver al texto del CRM",
                "Zurück zum Text des CRM",
                "Tornare al testo del CRM",
            ),
            Self::RemoveLanguage => Names::new(
                "Retirer ce texte",
                "Remove this text",
                "Quitar este texto",
                "Diesen Text entfernen",
                "Rimuovi questo testo",
            ),
            Self::Publish => Names::new(
                "Publier",
                "Publish",
                "Publicar",
                "Veröffentlichen",
                "Pubblica",
            ),
            Self::Accept => Names::new(
                "Accepter et continuer",
                "Accept and continue",
                "Aceptar y continuar",
                "Akzeptieren und fortfahren",
                "Accetta e continua",
            ),
        }
    }

    fn told(self, off: Option<&crate::Error>) -> Action<Self> {
        Action::new(self, self.names(), off)
    }
}

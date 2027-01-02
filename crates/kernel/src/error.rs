use std::fmt;
use std::time::Duration;

use axum::Json;
use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::http::header::RETRY_AFTER;
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::Reason;

pub type Result<T> = std::result::Result<T, Error>;

/// These texts are for whoever runs the server. Screens have their own, found
/// with the code and the reason.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("authentification requise")]
    Unauthorized,
    /// The caller is known but not allowed to do this.
    #[error("refusé : {0}")]
    Forbidden(Refusal),
    #[error("trop de tentatives, réessayez dans quelques minutes")]
    TooManyAttempts,
    /// Of a program, that has to wait for this long.
    #[error("trop d'appels en une minute")]
    TooManyCalls(Duration),
    #[error("le service de connexion externe n'a pas répondu correctement")]
    IdentityProvider(String),
    #[error("élément introuvable")]
    NotFound,
    /// The same, with what to look for instead.
    #[error("élément introuvable : {0}")]
    Missing(Refusal),
    /// The request is understood but its content is not acceptable.
    #[error("valeur refusée : {0}")]
    Invalid(Refusal),
    /// The request is valid but clashes with the current state.
    #[error("impossible en l'état : {0}")]
    Conflict(Refusal),
    #[error("requête illisible : {detail}")]
    BadRequest { status: StatusCode, detail: String },
    /// The database of the tenant does not answer, or is not ready.
    #[error("indisponible pour le moment")]
    Unavailable,
    /// Nothing was saved: it is done again at once, with what it lacked. Nobody is told: see
    /// [`crate::numbers`].
    #[error("à refaire")]
    Again,
    /// It was stopped: see [`crate::TenantTx::limit_time`].
    #[error("réponse trop longue à préparer")]
    TooSlow,
    #[error("erreur interne")]
    Database(#[source] sqlx::Error),
    #[error("erreur interne")]
    Serialization(#[from] serde_json::Error),
    #[error("erreur interne")]
    Internal(String),
}

/// Raised by the triggers of `kernel.guard_settings`.
const SETTINGS_LOCKED: &str = "CRM01";
/// By those of `kernel.guard_records`, for a moment: a version of the settings is being
/// applied.
const RECORDS_PAUSED: &str = "CRM03";
/// By those of `kernel.refuse_anonymised`.
const ANONYMISED: &str = "CRM04";
/// Of PostgreSQL: a statement took too long, or someone stopped it.
const STOPPED: &str = "57014";

/// The constraint that keeps records from being the same one twice, for a rule of the tenant.
const TWICE: &str = "compared_once";

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        let refused = error.as_database_error();
        // Told better before, unless two people save at the very same time.
        if refused.and_then(|error| error.constraint()) == Some(TWICE) {
            return Self::conflict(Reason::ValueTaken);
        }
        let code = refused.and_then(|error| error.code());
        match code.as_deref() {
            Some(SETTINGS_LOCKED) => Self::conflict(Reason::SettingsLocked),
            Some(RECORDS_PAUSED) => Self::conflict(Reason::RecordsPaused),
            Some(ANONYMISED) => Self::conflict(Reason::Anonymised),
            Some(STOPPED) => Self::TooSlow,
            _ => Self::Database(error),
        }
    }
}

/// What was refused, and the reason of the kernel or of a module.
#[derive(Debug, Default)]
pub struct Refusal {
    field: Option<String>,
    /// `reason`, and what is needed to explain it.
    reason: Map<String, Value>,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(field) = &self.field {
            write!(f, "{field}, ")?;
        }
        if let Some(reason) = self.reason.get("reason").and_then(Value::as_str) {
            f.write_str(reason)?;
        }
        for (name, value) in &self.reason {
            if name != "reason" && !value.is_null() {
                write!(f, ", {name} = {value}")?;
            }
        }
        Ok(())
    }
}

/// Kind of failure, in every answer that is not a success.
#[derive(Clone, Copy, Debug, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ErrorCode {
    Unauthorized,
    Forbidden,
    TooManyAttempts,
    TooManyCalls,
    IdentityProvider,
    NotFound,
    Invalid,
    Conflict,
    BadRequest,
    Unavailable,
    TooSlow,
    Internal,
}

impl Error {
    pub fn invalid(reason: impl Serialize) -> Self {
        Self::refusal(Self::Invalid, reason)
    }

    pub fn forbidden(reason: impl Serialize) -> Self {
        Self::refusal(Self::Forbidden, reason)
    }

    pub fn conflict(reason: impl Serialize) -> Self {
        Self::refusal(Self::Conflict, reason)
    }

    pub fn missing(reason: impl Serialize) -> Self {
        Self::refusal(Self::Missing, reason)
    }

    fn refusal(kind: fn(Refusal) -> Self, reason: impl Serialize) -> Self {
        match serde_json::to_value(reason) {
            Ok(Value::Object(reason)) => kind(Refusal {
                field: None,
                reason,
            }),
            other => Self::Internal(format!("not a reason: {other:?}")),
        }
    }

    /// Tells which part of the request is refused, e.g. `extended.city`.
    pub fn on(mut self, name: impl Into<String>) -> Self {
        if let Self::Invalid(refusal)
        | Self::Forbidden(refusal)
        | Self::Conflict(refusal)
        | Self::Missing(refusal) = &mut self
        {
            refusal.field = Some(name.into());
        }
        self
    }

    /// The part of the request that is refused, if it is only one.
    pub fn field(&self) -> Option<&str> {
        match self {
            Self::Invalid(refusal)
            | Self::Forbidden(refusal)
            | Self::Conflict(refusal)
            | Self::Missing(refusal) => refusal.field.as_deref(),
            _ => None,
        }
    }

    /// The same, to tell before anyone tries what would be refused.
    pub fn told(&self) -> Map<String, Value> {
        self.reason().cloned().unwrap_or_default()
    }

    /// Why it is refused, with what explains it, to tell it again elsewhere. `None` for
    /// a failure, that says nothing to people.
    pub fn reason(&self) -> Option<&Map<String, Value>> {
        match self {
            Self::Invalid(refusal)
            | Self::Forbidden(refusal)
            | Self::Conflict(refusal)
            | Self::Missing(refusal) => Some(&refusal.reason),
            _ => None,
        }
    }

    /// Says where in the request the refused part is, e.g. `emails[0]`.
    pub fn within(mut self, parent: &str) -> Self {
        if let Self::Invalid(refusal)
        | Self::Forbidden(refusal)
        | Self::Conflict(refusal)
        | Self::Missing(refusal) = &mut self
            && let Some(field) = &mut refusal.field
        {
            // The rank in a list goes right after its name.
            let between = if field.starts_with('[') { "" } else { "." };
            *field = format!("{parent}{between}{field}");
        }
        self
    }

    fn status_and_code(&self) -> (StatusCode, ErrorCode) {
        match self {
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, ErrorCode::Unauthorized),
            Self::Forbidden(_) => (StatusCode::FORBIDDEN, ErrorCode::Forbidden),
            Self::TooManyAttempts => (StatusCode::TOO_MANY_REQUESTS, ErrorCode::TooManyAttempts),
            Self::TooManyCalls(_) => (StatusCode::TOO_MANY_REQUESTS, ErrorCode::TooManyCalls),
            Self::IdentityProvider(_) => (StatusCode::BAD_GATEWAY, ErrorCode::IdentityProvider),
            Self::NotFound | Self::Missing(_) => (StatusCode::NOT_FOUND, ErrorCode::NotFound),
            Self::Invalid(_) => (StatusCode::UNPROCESSABLE_ENTITY, ErrorCode::Invalid),
            Self::Conflict(_) => (StatusCode::CONFLICT, ErrorCode::Conflict),
            Self::BadRequest { status, .. } => (*status, ErrorCode::BadRequest),
            Self::Unavailable | Self::Again => {
                (StatusCode::SERVICE_UNAVAILABLE, ErrorCode::Unavailable)
            }
            Self::TooSlow => (StatusCode::SERVICE_UNAVAILABLE, ErrorCode::TooSlow),
            Self::Database(_) | Self::Serialization(_) | Self::Internal(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, ErrorCode::Internal)
            }
        }
    }
}

/// `field`, `reason` and what explains it only exist for a refusal, `detail`
/// for an unreadable request.
#[derive(Serialize)]
pub(crate) struct Body {
    code: ErrorCode,
    #[serde(skip_serializing_if = "Option::is_none")]
    field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
    /// In seconds, as in `Retry-After`.
    #[serde(skip_serializing_if = "Option::is_none")]
    retry_after: Option<u64>,
    #[serde(flatten)]
    reason: Map<String, Value>,
}

impl Error {
    /// Whole seconds to wait: never too few.
    fn retry_after(&self) -> Option<u64> {
        match self {
            Self::TooManyCalls(left) => {
                Some((left.as_secs() + u64::from(left.subsec_nanos() > 0)).max(1))
            }
            _ => None,
        }
    }

    /// What a client may know of it.
    pub(crate) fn describe(self) -> (StatusCode, Body) {
        let (status, code) = self.status_and_code();
        let retry_after = self.retry_after();
        let (refusal, detail) = match self {
            Self::Invalid(refusal)
            | Self::Forbidden(refusal)
            | Self::Conflict(refusal)
            | Self::Missing(refusal) => (refusal, None),
            Self::BadRequest { detail, .. } => (Refusal::default(), Some(detail)),
            _ => (Refusal::default(), None),
        };
        let body = Body {
            code,
            field: refusal.field,
            detail,
            retry_after,
            reason: refusal.reason,
        };
        (status, body)
    }
}

impl Error {
    /// What the answer says, for a protocol that has its own way to fail. What a client may
    /// not know goes to the logs.
    pub fn answer(self) -> (StatusCode, Value) {
        // The reason of an unavailable database is logged where it is known.
        let logged = matches!(self, Self::Unavailable | Self::Again);
        if !logged && self.status_and_code().0.is_server_error() {
            tracing::error!(error = ?self, "request failed");
        }
        let (status, error) = self.describe();
        (status, serde_json::json!({ "error": error }))
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let wait = self.retry_after();
        let (status, body) = self.answer();
        let mut response = (status, Json(body)).into_response();
        if let Some(wait) = wait {
            let headers = response.headers_mut();
            headers.insert(RETRY_AFTER, HeaderValue::from(wait));
        }
        response
    }
}

macro_rules! from_rejection {
    ($($rejection:ty),*) => {$(
        impl From<$rejection> for Error {
            fn from(rejection: $rejection) -> Self {
                Self::BadRequest {
                    status: rejection.status(),
                    detail: rejection.body_text(),
                }
            }
        }
    )*};
}
from_rejection!(JsonRejection, PathRejection, QueryRejection);

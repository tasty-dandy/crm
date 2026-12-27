use axum::Json;
use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("authentification requise")]
    Unauthorized,
    /// The caller is known but not allowed to do this.
    #[error("{0}")]
    Forbidden(String),
    #[error("trop de tentatives, réessayez dans quelques minutes")]
    TooManyAttempts,
    #[error("le service de connexion externe n'a pas répondu correctement")]
    IdentityProvider(String),
    #[error("élément introuvable")]
    NotFound,
    /// The request is understood but its content is not acceptable.
    #[error("{0}")]
    Invalid(String),
    /// The request is valid but clashes with the current state.
    #[error("{0}")]
    Conflict(String),
    #[error("requête illisible : {message}")]
    BadRequest { status: StatusCode, message: String },
    #[error("erreur interne")]
    Database(#[from] sqlx::Error),
    #[error("erreur interne")]
    Serialization(#[from] serde_json::Error),
    #[error("erreur interne")]
    Internal(String),
}

impl Error {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::Forbidden(message.into())
    }

    fn status_and_code(&self) -> (StatusCode, &'static str) {
        match self {
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            Self::Forbidden(_) => (StatusCode::FORBIDDEN, "forbidden"),
            Self::TooManyAttempts => (StatusCode::TOO_MANY_REQUESTS, "too_many_attempts"),
            Self::IdentityProvider(_) => (StatusCode::BAD_GATEWAY, "identity_provider"),
            Self::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
            Self::NotFound => (StatusCode::NOT_FOUND, "not_found"),
            Self::Invalid(_) => (StatusCode::UNPROCESSABLE_ENTITY, "invalid"),
            Self::Conflict(_) => (StatusCode::CONFLICT, "conflict"),
            Self::BadRequest { status, .. } => (*status, "bad_request"),
            Self::Database(_) | Self::Serialization(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "internal")
            }
        }
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let (status, code) = self.status_and_code();
        if status.is_server_error() {
            // Details go to the logs only, never to the client.
            tracing::error!(error = ?self, "request failed");
        }
        let body = json!({ "error": { "code": code, "message": self.to_string() } });
        (status, Json(body)).into_response()
    }
}

macro_rules! from_rejection {
    ($($rejection:ty),*) => {$(
        impl From<$rejection> for Error {
            fn from(rejection: $rejection) -> Self {
                Self::BadRequest {
                    status: rejection.status(),
                    message: rejection.body_text(),
                }
            }
        }
    )*};
}
from_rejection!(JsonRejection, PathRejection, QueryRejection);

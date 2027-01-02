//! What the programs are told when something is refused, as the standard has it. In English:
//! whoever writes a report reads it in the program, not in the CRM.

use axum::http::header::{CONTENT_TYPE, RETRY_AFTER};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use crm_kernel::Error;
use serde_json::json;

#[derive(Debug)]
pub enum Refused {
    Told {
        status: StatusCode,
        code: &'static str,
        message: String,
    },
    /// Of the CRM itself.
    By(Error),
}

pub type Result<T> = std::result::Result<T, Refused>;

pub fn invalid(message: impl Into<String>) -> Refused {
    Refused::Told {
        status: StatusCode::BAD_REQUEST,
        code: "BadRequest",
        message: message.into(),
    }
}

/// What the standard has, and this does not.
pub fn unsupported(what: &str) -> Refused {
    Refused::Told {
        status: StatusCode::NOT_IMPLEMENTED,
        code: "NotImplemented",
        message: format!("{what} is not supported here."),
    }
}

/// The same whether it does not exist, is not exposed or is not for this key.
pub fn no_table(name: &str) -> Refused {
    Refused::Told {
        status: StatusCode::NOT_FOUND,
        code: "NotFound",
        message: format!("There is no table '{name}' for this key."),
    }
}

/// The same whether it does not exist, or leads to a table that this key does not read.
pub fn no_way(table: &str, name: &str) -> Refused {
    Refused::Told {
        status: StatusCode::NOT_FOUND,
        code: "NotFound",
        message: format!("There is no link '{name}' from '{table}' for this key."),
    }
}

/// The same whether it does not exist or is not exposed.
pub fn no_column(table: &str, name: &str) -> Refused {
    invalid(format!("There is no column '{name}' in '{table}'."))
}

pub fn read_only() -> Refused {
    Refused::Told {
        status: StatusCode::METHOD_NOT_ALLOWED,
        code: "ReadOnly",
        message: "These data can only be read.".to_owned(),
    }
}

impl From<Error> for Refused {
    fn from(error: Error) -> Self {
        Self::By(error)
    }
}

impl From<sqlx::Error> for Refused {
    fn from(error: sqlx::Error) -> Self {
        let code = error.as_database_error().and_then(|error| error.code());
        match code.as_deref() {
            // A value that the database cannot read, or count with.
            Some(code) if code.starts_with("22") => {
                invalid("A value of the request is not one that can be compared there.")
            }
            Some(crate::reading::TOO_MANY) => invalid(format!(
                "A row has more than {} linked rows: read their table instead of $expand.",
                crate::reading::MOST_LINKED
            )),
            _ => Self::By(error.into()),
        }
    }
}

impl IntoResponse for Refused {
    fn into_response(self) -> Response {
        let (status, code, message, wait) = match self {
            Self::Told {
                status,
                code,
                message,
            } => (status, code, message, None),
            Self::By(error) => told(error),
        };
        let body = json!({ "error": { "code": code, "message": message } });
        let mut response = (status, body.to_string()).into_response();
        let headers = response.headers_mut();
        let json = HeaderValue::from_static("application/json");
        headers.insert(CONTENT_TYPE, json);
        headers.insert("odata-version", HeaderValue::from_static("4.0"));
        if let Some(wait) = wait {
            headers.insert(RETRY_AFTER, wait);
        }
        response
    }
}

fn told(error: Error) -> (StatusCode, &'static str, String, Option<HeaderValue>) {
    let reason = error.reason().cloned().unwrap_or_default();
    let of = |name: &str| reason.get(name).and_then(|value| value.as_str());
    let (code, message) = match (&error, of("reason")) {
        (_, Some("reports_for_a_year")) => (
            "KeyLastsTooLong",
            "A key that reads the data for reports lasts a year at most: make another one."
                .to_owned(),
        ),
        (_, Some("reports_need_key")) => (
            "KeyNeeded",
            "These data are read with an API key.".to_owned(),
        ),
        (_, Some("missing_permission")) => (
            "Forbidden",
            "The access profile of this key, or its owner, may not read the data for reports."
                .to_owned(),
        ),
        (Error::TooSlow, _) => (
            "TooSlow",
            "This took too long: ask for less at once, with a filter or fewer columns.".to_owned(),
        ),
        (Error::TooManyCalls(_), _) => (
            "TooManyCalls",
            "Too many readings at the same time: try again in a moment.".to_owned(),
        ),
        (Error::Unavailable, _) => ("Unavailable", "Not available for now.".to_owned()),
        _ => ("Refused", "The CRM could not answer.".to_owned()),
    };
    // Its status, and what it keeps in the logs of the server.
    let answer = error.into_response();
    let wait = answer.headers().get(RETRY_AFTER).cloned();
    (answer.status(), code, message, wait)
}

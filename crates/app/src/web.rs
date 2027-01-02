//! The screens, built from `web/` and kept inside the program.

use axum::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS,
    X_DNS_PREFETCH_CONTROL,
};
use axum::http::{Method, StatusCode, Uri};
use axum::response::{AppendHeaders, IntoResponse, Response};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use rust_embed::Embed;
use serde_json::json;
use sha2::{Digest, Sha256};

/// Read from the disk in development builds. A release build fails without
/// them (see `build.rs`).
#[derive(Embed)]
#[folder = "../../web/dist"]
#[allow_missing = true]
struct Files;

/// The session is kept in the browser: only our own scripts may run, and only
/// our own server may be called. `blob:` is for the files of the records, read with the
/// session and then shown.
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; \
     img-src 'self' data: blob:; connect-src 'self'; frame-src 'self' blob:; base-uri 'none'; \
     form-action 'self'; frame-ancestors 'none'";

/// Where the code of the forms that tenants write runs: see `web/public/form.html`.
const FORM: &str = "form.html";

/// That code is not ours. Whatever opens this page, `sandbox` gives it an origin of its
/// own: neither the session nor the page around. Nothing goes out: no address can be
/// called, loaded or gone to. Scripts are only those that the first one makes.
fn form_policies(page: &[u8]) -> Option<[String; 2]> {
    let page = std::str::from_utf8(page).ok()?;
    let (_, script) = page.split_once("<script>")?;
    let (script, _) = script.split_once("</script>")?;
    let hash = BASE64_STANDARD.encode(Sha256::digest(script));
    Some([
        // Both apply. This one refuses the scripts that a page would add as text, even
        // from a `blob:`, unless a script that already runs adds them.
        format!("script-src 'sha256-{hash}' 'strict-dynamic'"),
        format!(
            "default-src 'none'; script-src 'sha256-{hash}' blob:; worker-src 'none'; \
             style-src 'unsafe-inline'; img-src data: blob:; base-uri 'none'; \
             form-action 'none'; frame-src 'none'; frame-ancestors 'self'; \
             sandbox allow-scripts"
        ),
    ])
}

pub async fn serve(method: Method, uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path == "api" || path.starts_with("api/") {
        let body = json!({ "error": { "code": "not_found" } });
        return (StatusCode::NOT_FOUND, axum::Json(body)).into_response();
    }
    if method != Method::GET && method != Method::HEAD {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    if let Some(file) = Files::get(path) {
        // The name of a built asset changes with its content.
        let cache = if path.starts_with("assets/") {
            "public, max-age=31536000, immutable"
        } else {
            "no-cache"
        };
        return if path == FORM {
            respond_form(file)
        } else {
            respond(file, cache)
        };
    }
    if path.starts_with("assets/") {
        return StatusCode::NOT_FOUND.into_response();
    }
    // Any other address belongs to a screen, which the page itself opens.
    match Files::get("index.html") {
        Some(page) => respond(page, "no-cache"),
        None => (
            StatusCode::NOT_FOUND,
            "Les écrans ne sont pas construits : voir « Démarrer » dans README.md.",
        )
            .into_response(),
    }
}

fn respond(file: rust_embed::EmbeddedFile, cache: &'static str) -> Response {
    let mime = file.metadata.mimetype().to_owned();
    let headers = [
        (CONTENT_TYPE, mime.as_str()),
        (CACHE_CONTROL, cache),
        (CONTENT_SECURITY_POLICY, POLICY),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (REFERRER_POLICY, "same-origin"),
    ];
    (headers, file.data).into_response()
}

fn respond_form(file: rust_embed::EmbeddedFile) -> Response {
    let Some(policies) = form_policies(&file.data) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let headers = [
        (CONTENT_TYPE, "text/html"),
        (CACHE_CONTROL, "no-cache"),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (REFERRER_POLICY, "no-referrer"),
        // The names of servers are not looked for either.
        (X_DNS_PREFETCH_CONTROL, "off"),
    ];
    let policies = AppendHeaders(policies.map(|policy| (CONTENT_SECURITY_POLICY, policy)));
    (headers, policies, file.data).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_of_forms_is_closed() {
        let page = include_bytes!("../../../web/public/form.html");
        let [added, all] = form_policies(page).unwrap();
        assert!(added.contains("'strict-dynamic'"));
        for rule in [
            "default-src 'none'",
            "sandbox allow-scripts",
            "frame-src 'none'",
        ] {
            assert!(all.contains(rule), "{all}");
        }
        for open in [
            "connect-src",
            "font-src",
            "allow-same-origin",
            "http",
            "unsafe-eval",
        ] {
            assert!(!all.contains(open), "{all}");
        }
        // A single script: the one that the policies name.
        let page = std::str::from_utf8(page).unwrap();
        assert_eq!(page.matches("<script").count(), 1);
    }
}

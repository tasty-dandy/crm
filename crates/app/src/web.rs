//! The screens, built from `web/` and kept inside the program.

use axum::Extension;
use axum::extract::State;
use axum::http::header::{
    ACCEPT_RANGES, CACHE_CONTROL, CONTENT_RANGE, CONTENT_SECURITY_POLICY, CONTENT_TYPE, RANGE,
    REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS, X_DNS_PREFETCH_CONTROL,
};
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::{AppendHeaders, IntoResponse, Response};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use crm_kernel::Db;
use crm_kernel::auth::ClientAddress;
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

/// What someone without an account fills in: see `web/src/publicForm`. It has nothing of the
/// CRM but its own scripts.
const PUBLIC_FORM: &str = "public-form.html";
/// Its address, before the token.
const PUBLIC_FORMS: &str = "f/";

/// Only the sites that a person chose for this form can show it. Nothing else of the CRM is
/// ever shown by another site.
fn public_form_policy(sites: &[String]) -> String {
    let sites = match sites.is_empty() {
        true => "'none'".to_owned(),
        false => sites.join(" "),
    };
    format!(
        "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; \
         img-src 'self' data:; connect-src 'self'; base-uri 'none'; form-action 'none'; \
         frame-ancestors {sites}"
    )
}

/// The same page and the same answer for an address that leads nowhere: the page tells it.
async fn public_form(db: &Db, client: ClientAddress, token: &str) -> Response {
    let sites = crm_public_forms::sites(db, client, token).await;
    let headers = [
        (CONTENT_TYPE, "text/html; charset=utf-8".to_owned()),
        // The sites change at any time.
        (CACHE_CONTROL, "no-store".to_owned()),
        (CONTENT_SECURITY_POLICY, public_form_policy(&sites)),
        (X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
        // The address opens the form: no other site is told it.
        (REFERRER_POLICY, "no-referrer".to_owned()),
    ];
    match Files::get(PUBLIC_FORM) {
        Some(page) => (headers, page.data).into_response(),
        None => (StatusCode::NOT_FOUND, headers, NOT_BUILT).into_response(),
    }
}

const NOT_BUILT: &str = "Les écrans ne sont pas construits : voir « Démarrer » dans README.md.";

pub async fn serve(
    State(db): State<Db>,
    client: Option<Extension<ClientAddress>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path == "api" || path.starts_with("api/") {
        let body = json!({ "error": { "code": "not_found" } });
        return (StatusCode::NOT_FOUND, axum::Json(body)).into_response();
    }
    if method != Method::GET && method != Method::HEAD {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    if let Some(token) = path.strip_prefix(PUBLIC_FORMS) {
        let client = client.map_or(ClientAddress::UNKNOWN, |Extension(client)| client);
        return public_form(&db, client, token).await;
    }
    if let Some(file) = Files::get(path) {
        if path.ends_with(MAP) {
            let asked = headers.get(RANGE).and_then(|range| range.to_str().ok());
            return respond_part(&file, asked);
        }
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
        None => (StatusCode::NOT_FOUND, NOT_BUILT).into_response(),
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

/// The base map: a large file, that the screens read by parts.
const MAP: &str = ".pmtiles";

/// The first and the last byte of « bytes=0-99 », that are in the file. `None` for anything
/// else: the whole file is then a good answer.
fn part(asked: &str, length: usize) -> Option<(usize, usize)> {
    let (first, last) = asked.strip_prefix("bytes=")?.split_once('-')?;
    let first: usize = first.parse().ok()?;
    let last = match last {
        "" => length.checked_sub(1)?,
        last => last.parse::<usize>().ok()?.min(length.checked_sub(1)?),
    };
    (first <= last).then_some((first, last))
}

fn respond_part(file: &rust_embed::EmbeddedFile, asked: Option<&str>) -> Response {
    let headers = [
        (CONTENT_TYPE, "application/octet-stream"),
        (CACHE_CONTROL, "public, max-age=31536000, immutable"),
        (ACCEPT_RANGES, "bytes"),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (REFERRER_POLICY, "same-origin"),
    ];
    let length = file.data.len();
    let asked = asked.and_then(|asked| part(asked, length));
    let Some((first, last)) = asked else {
        return (headers, file.data.to_vec()).into_response();
    };
    let range = [(CONTENT_RANGE, format!("bytes {first}-{last}/{length}"))];
    let bytes = file.data[first..=last].to_vec();
    (StatusCode::PARTIAL_CONTENT, headers, range, bytes).into_response()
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
    fn a_public_form_is_only_shown_by_its_sites() {
        let alone = public_form_policy(&[]);
        assert!(alone.ends_with("frame-ancestors 'none'"), "{alone}");
        let sites = ["https://a.example", "https://b.example"].map(str::to_owned);
        let shown = public_form_policy(&sites);
        let ends = "frame-ancestors https://a.example https://b.example";
        assert!(shown.ends_with(ends), "{shown}");
        for open in ["unsafe", "blob:", "*"] {
            assert!(!shown.contains(open), "{shown}");
        }
        assert!(POLICY.ends_with("frame-ancestors 'none'"));
    }

    #[test]
    fn the_map_is_read_by_parts() {
        assert_eq!(part("bytes=0-99", 500), Some((0, 99)));
        assert_eq!(part("bytes=450-999", 500), Some((450, 499)));
        assert_eq!(part("bytes=450-", 500), Some((450, 499)));
        for asked in ["bytes=500-600", "bytes=9-3", "bytes=-5", "0-9", "bytes=a-b"] {
            assert_eq!(part(asked, 500), None, "{asked}");
        }
        assert_eq!(part("bytes=0-", 0), None);
    }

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

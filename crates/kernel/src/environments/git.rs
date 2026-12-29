//! What the CRM asks of a git repository, straight over HTTP: no program to
//! install, and the same precautions as for any address that a tenant gives.
//!
//! The protocol is described in `gitprotocol-http` and `gitprotocol-pack`.

use std::collections::BTreeMap;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use openidconnect::http::header::{AUTHORIZATION, CONTENT_TYPE};
use openidconnect::http::{HeaderValue, Request, StatusCode};
use openidconnect::url::Url;
use openidconnect::{HttpClientError, HttpResponse, reqwest};

use crate::Reason;
use crate::outside::Http;

/// Only the CRM writes on this branch, and nowhere else but in its tags.
const BRANCH: &str = "refs/heads/crm";
/// Followed by the number of a version.
const TAG: &str = "refs/tags/v";
const ADVERTISEMENT: &str = "application/x-git-receive-pack-advertisement";
/// What most services accept beside a key.
const USERNAME: &str = "git";

/// A repository, and what opens it.
pub struct Remote {
    pub url: Url,
    pub username: Option<String>,
    pub key: String,
}

/// Name and commit of the branches and tags.
pub type Refs = BTreeMap<String, String>;

/// `None` if the address cannot be that of a repository, or hides a password.
pub fn address(http: &Http, typed: &str) -> Option<Url> {
    let mut url = Url::parse(typed.trim()).ok()?;
    let bare = url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none();
    let path = url.path().trim_end_matches('/').to_owned();
    url.set_path(&path);
    (bare && path.len() > 1 && http.allows(&url)).then_some(url)
}

impl Remote {
    /// Asks as if to write: a key that only reads is refused. The address is
    /// then the one that answers, with or without `.git`.
    pub async fn check(&mut self, http: &Http) -> Result<Refs, Reason> {
        let first = self.refs(http, &self.url).await;
        let known = matches!(
            first,
            Ok(_) | Err(Reason::RepositoryReadOnly | Reason::RepositoryUnreachable)
        );
        if known || self.url.path().ends_with(".git") {
            return first;
        }
        let mut full = self.url.clone();
        full.set_path(&format!("{}.git", self.url.path()));
        match self.refs(http, &full).await {
            Ok(refs) => {
                self.url = full;
                Ok(refs)
            }
            // Some only tell what is wrong under the full address.
            Err(second) if matches!(first, Err(Reason::RepositoryNotFound)) => Err(second),
            Err(_) => first,
        }
    }

    async fn refs(&self, http: &Http, url: &Url) -> Result<Refs, Reason> {
        let request = Request::get(format!("{url}/info/refs?service=git-receive-pack"))
            .header(AUTHORIZATION, self.authorization()?)
            .body(Vec::new())
            .map_err(|_| Reason::RepositoryAddress)?;
        let response = http.send(request).await.map_err(|error| {
            // Its own text may hold the address.
            let kind = match error {
                HttpClientError::Reqwest(error) => reqwest_kind(&error),
                _ => "refused answer",
            };
            tracing::info!(kind, "a git repository does not answer");
            Reason::RepositoryUnreachable
        })?;
        match response.status() {
            StatusCode::OK => advertised(&response).ok_or(Reason::RepositoryNotFound),
            StatusCode::UNAUTHORIZED => Err(Reason::RepositoryKeyRefused),
            StatusCode::FORBIDDEN => Err(Reason::RepositoryReadOnly),
            status if status.is_server_error() => Err(Reason::RepositoryUnreachable),
            _ => Err(Reason::RepositoryNotFound),
        }
    }

    fn authorization(&self) -> Result<HeaderValue, Reason> {
        let username = self.username.as_deref().unwrap_or(USERNAME);
        let mut value = HeaderValue::from_str(&format!(
            "Basic {}",
            BASE64_STANDARD.encode(format!("{username}:{}", self.key))
        ))
        .map_err(|_| Reason::RepositoryKeyRefused)?;
        value.set_sensitive(true);
        Ok(value)
    }
}

fn reqwest_kind(error: &reqwest::Error) -> &'static str {
    if error.is_timeout() {
        "timeout"
    } else if error.is_connect() {
        "no connection"
    } else {
        "interrupted"
    }
}

/// Whether versions of settings are there already.
pub fn is_used(refs: &Refs) -> bool {
    refs.keys().any(|name| {
        name == BRANCH
            || name.strip_prefix(TAG).is_some_and(|number| {
                !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
            })
    })
}

fn advertised(response: &HttpResponse) -> Option<Refs> {
    if response.headers().get(CONTENT_TYPE)? != ADVERTISEMENT {
        return None;
    }
    read_refs(response.body())
}

/// Reads `<id> <name>`, line by line. The first one also tells, after a zero,
/// what the server can do.
fn read_refs(body: &[u8]) -> Option<Refs> {
    let mut refs = Refs::new();
    for line in lines(body)? {
        if line.starts_with(b"# service=") {
            continue;
        }
        let line = line.split(|byte| *byte == 0).next()?;
        let (id, name) = std::str::from_utf8(line).ok()?.trim_end().split_once(' ')?;
        // An empty repository only has this name.
        if name != "capabilities^{}" {
            refs.insert(name.to_owned(), id.to_owned());
        }
    }
    Some(refs)
}

/// Each line starts with its length, in four hexadecimal digits that count.
/// Below that length, they only separate.
fn lines(mut body: &[u8]) -> Option<Vec<&[u8]>> {
    let mut lines = Vec::new();
    while !body.is_empty() {
        let (length, rest) = body.split_at_checked(4)?;
        let length = usize::from_str_radix(std::str::from_utf8(length).ok()?, 16).ok()?;
        let (line, rest) = rest.split_at_checked(length.saturating_sub(4))?;
        if length > 4 {
            lines.push(line);
        }
        body = rest;
    }
    Some(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "441b40d833fdfa93eb2908e52742248faf0ee993";

    fn line(text: &str) -> String {
        format!("{:04x}{text}", text.len() + 4)
    }

    #[test]
    fn reads_what_a_server_has() {
        let start = format!("{}0000", line("# service=git-receive-pack\n"));
        let empty = line(&format!("{ID} capabilities^{{}}\0report-status atomic\n"));
        let refs = read_refs(format!("{start}{empty}0000").as_bytes()).unwrap();
        assert!(refs.is_empty());

        let main = line(&format!("{ID} refs/heads/main\0report-status\n"));
        let tag = line(&format!("{ID} refs/tags/v1.2\n"));
        let refs = read_refs(format!("{start}{main}{tag}0000").as_bytes()).unwrap();
        assert_eq!(refs["refs/heads/main"], ID);
        assert!(!is_used(&refs));
        for used in ["refs/heads/crm", "refs/tags/v12"] {
            let used = line(&format!("{ID} {used}\n"));
            let refs = read_refs(format!("{start}{main}{used}0000").as_bytes()).unwrap();
            assert!(is_used(&refs));
        }

        for broken in ["zzzz", "00", "0040short", "0008nope"] {
            assert!(read_refs(broken.as_bytes()).is_none(), "{broken}");
        }
    }

    #[test]
    fn only_plain_addresses_are_accepted() {
        let http = Http::new(false).unwrap();
        let read = |typed| address(&http, typed).map(String::from);
        let expected = Some("https://git.example.com/norelia/crm".to_owned());
        assert_eq!(read(" https://git.example.com/norelia/crm/ "), expected);
        for typed in [
            "",
            "git@example.com:norelia/crm.git",
            "ssh://git@example.com/norelia/crm",
            "http://example.com/norelia/crm",
            "https://example.com/",
            "https://claire:secret@example.com/norelia/crm",
            "https://example.com/norelia/crm?token=1",
            "https://10.0.0.1/norelia/crm",
        ] {
            assert_eq!(read(typed), None, "{typed}");
        }
    }
}

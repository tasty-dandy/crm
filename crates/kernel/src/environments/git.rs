//! What the CRM asks of a git repository, straight over HTTP: no program to
//! install, and the same precautions as for any address that a tenant gives.
//!
//! The protocol is described in `gitprotocol-http` and `gitprotocol-pack`.

use std::collections::BTreeMap;
use std::fmt::Write;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use openidconnect::http::header::{AUTHORIZATION, CONTENT_TYPE};
use openidconnect::http::{HeaderValue, Request, StatusCode};
use openidconnect::url::Url;
use openidconnect::{HttpClientError, HttpResponse, reqwest};

use crate::Reason;
use crate::outside::Http;

/// The CRM only writes on the branches of the environments, and in its tags.
const BRANCH: &str = "refs/heads/";
/// Followed by the number of a version.
const TAG: &str = "refs/tags/v";
/// Stands for a branch or a tag that does not exist, before or after a change.
const NOTHING: &str = "0000000000000000000000000000000000000000";
const ADVERTISEMENT: &str = "application/x-git-receive-pack-advertisement";
const REQUEST: &str = "application/x-git-receive-pack-request";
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

/// Whether git, and what people type it in, take this name for a branch.
pub fn is_branch(name: &str) -> bool {
    name.len() <= 100
        && !name.contains("..")
        && name.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with(['.', '-'])
                && !part.ends_with('.')
                && !part.to_lowercase().ends_with(".lock")
                && (part.chars()).all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        })
}

pub fn branches(refs: &Refs) -> impl Iterator<Item = &str> {
    refs.keys().filter_map(|name| name.strip_prefix(BRANCH))
}

/// Whether a branch holds something that is none of these versions.
pub fn is_foreign(refs: &Refs, versions: &BTreeMap<i32, &str>, branch: &str) -> bool {
    refs.get(&format!("{BRANCH}{branch}"))
        .is_some_and(|id| !versions.values().any(|commit| commit == id))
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
            .body(Vec::new())
            .map_err(|_| Reason::RepositoryAddress)?;
        let response = self.ask(http, request).await?;
        advertised(&response).ok_or(Reason::RepositoryNotFound)
    }

    /// Creates, moves or deletes branches and tags. The objects they need come
    /// with them.
    pub async fn push(&self, http: &Http, update: &Update, pack: Vec<u8>) -> Result<(), Reason> {
        let mut body = Vec::new();
        for (i, (name, before, after)) in update.commands.iter().enumerate() {
            let options = if i == 0 { "\0report-status" } else { "" };
            let command = format!("{before} {after} {name}{options}");
            let mut line = String::new();
            let _ = write!(line, "{:04x}{command}", command.len() + 4);
            body.extend(line.into_bytes());
        }
        body.extend(b"0000");
        body.extend(pack);
        let request = Request::post(format!("{}/git-receive-pack", self.url))
            .header(CONTENT_TYPE, REQUEST)
            .body(body)
            .map_err(|_| Reason::RepositoryAddress)?;
        let response = self.ask(http, request).await?;
        if accepted(response.body(), update.commands.len()) {
            Ok(())
        } else {
            let answer = String::from_utf8_lossy(response.body());
            let answer: String = answer.chars().take(500).collect();
            tracing::info!(answer, "a git repository refuses a version");
            Err(Reason::RepositoryRejects)
        }
    }

    async fn ask(
        &self,
        http: &Http,
        mut request: Request<Vec<u8>>,
    ) -> Result<HttpResponse, Reason> {
        let authorization = self.authorization()?;
        request.headers_mut().insert(AUTHORIZATION, authorization);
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
            StatusCode::OK => Ok(response),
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

/// What is missing in a repository for it to have all the versions.
pub struct Update {
    /// The last version it has, 0 without any. It has those before too.
    pub known: i32,
    /// Name of the branch or tag, its commit, and the one it must have.
    commands: Vec<(String, String, String)>,
}

impl Update {
    /// `None` if nothing is missing. Refuses to touch what the CRM did not
    /// write. `versions` has the commit of each one, and `branches` the
    /// version where each branch must be.
    pub fn new(
        refs: &Refs,
        versions: &BTreeMap<i32, &str>,
        branches: &[(&str, i32)],
    ) -> Result<Option<Self>, Reason> {
        for (name, id) in refs {
            let Some(number) = name.strip_prefix(TAG) else {
                continue;
            };
            if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let ours = number.parse().ok().and_then(|number| versions.get(&number));
            if ours != Some(&id.as_str()) {
                return Err(Reason::RepositoryChanged);
            }
        }
        let known = versions
            .iter()
            .filter(|(_, commit)| refs.values().any(|id| id == *commit))
            .map(|(number, _)| *number)
            .max()
            .unwrap_or(0);
        let nothing = || NOTHING.to_owned();
        let mut commands = Vec::new();
        for (branch, number) in branches {
            if is_foreign(refs, versions, branch) {
                return Err(Reason::RepositoryChanged);
            }
            let Some(commit) = versions.get(number) else {
                continue;
            };
            let name = format!("{BRANCH}{branch}");
            let before = refs.get(&name).cloned().unwrap_or_else(nothing);
            if before != *commit {
                commands.push((name, before, (*commit).to_owned()));
            }
        }
        for (number, commit) in versions {
            let name = format!("{TAG}{number}");
            if !refs.contains_key(&name) {
                commands.push((name, nothing(), (*commit).to_owned()));
            }
        }
        Ok((!commands.is_empty()).then_some(Self { known, commands }))
    }

    /// Takes branches out of the repository. Those that someone else wrote on
    /// stay, and those that are not there need nothing.
    pub fn removal(
        refs: &Refs,
        versions: &BTreeMap<i32, &str>,
        branches: &[String],
    ) -> Option<Self> {
        let commands: Vec<_> = branches
            .iter()
            .filter(|branch| !is_foreign(refs, versions, branch))
            .filter_map(|branch| {
                let name = format!("{BRANCH}{branch}");
                let before = refs.get(&name)?.clone();
                Some((name, before, NOTHING.to_owned()))
            })
            .collect();
        // No object goes with it.
        (!commands.is_empty()).then_some(Self { known: 0, commands })
    }
}

/// Whether the objects and each change were taken.
fn accepted(body: &[u8], changes: usize) -> bool {
    let Some(lines) = lines(body) else {
        return false;
    };
    let taken = lines.iter().filter(|line| line.starts_with(b"ok ")).count();
    lines
        .first()
        .is_some_and(|line| line.trim_ascii_end() == b"unpack ok")
        && taken == changes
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
    fn knows_the_name_of_a_branch() {
        for good in ["crm", "main", "norelia/production", "v2.1_x-y"] {
            assert!(is_branch(good), "{good}");
        }
        for bad in [
            "", "/a", "a/", "a//b", "a b", "a..b", ".a", "-a", "a.lock", "a.", "é",
        ] {
            assert!(!is_branch(bad), "{bad}");
        }
    }

    #[test]
    fn puts_each_branch_at_its_version() {
        let (first, second) = (ID, "541b40d833fdfa93eb2908e52742248faf0ee993");
        let versions = BTreeMap::from([(1, first), (2, second)]);
        let refs = Refs::from([
            ("refs/heads/crm".to_owned(), second.to_owned()),
            ("refs/tags/v1".to_owned(), first.to_owned()),
            ("refs/tags/v2".to_owned(), second.to_owned()),
        ]);
        let update = Update::new(&refs, &versions, &[("crm", 1), ("copy", 2)]);
        let update = update.unwrap().unwrap();
        assert_eq!(update.known, 2);
        let command = |name: &str, before: &str, after: &str| {
            (name.to_owned(), before.to_owned(), after.to_owned())
        };
        assert_eq!(
            update.commands,
            [
                command("refs/heads/crm", second, first),
                command("refs/heads/copy", NOTHING, second),
            ]
        );
    }

    #[test]
    fn only_removes_what_the_crm_wrote() {
        let versions = BTreeMap::from([(1, ID)]);
        let refs = Refs::from([
            ("refs/heads/copy".to_owned(), ID.to_owned()),
            ("refs/heads/theirs".to_owned(), ID.replace('4', "5")),
        ]);
        let names = |names: &[&str]| {
            names
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>()
        };
        let update = Update::removal(&refs, &versions, &names(&["copy", "theirs", "absent"]));
        let expected = (
            "refs/heads/copy".to_owned(),
            ID.to_owned(),
            NOTHING.to_owned(),
        );
        assert_eq!(update.unwrap().commands, [expected]);
        assert!(Update::removal(&refs, &versions, &names(&["theirs", "absent"])).is_none());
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
        let versions = BTreeMap::from([(1, ID)]);
        let update = Update::new(&refs, &versions, &[("crm", 1)]);
        let update = update.unwrap().unwrap();
        assert_eq!((update.known, update.commands.len()), (1, 2));
        for used in ["refs/heads/crm", "refs/tags/v12"] {
            let used = line(&format!("{ID} {used}\n"));
            let refs = read_refs(format!("{start}{main}{used}0000").as_bytes()).unwrap();
            assert!(Update::new(&refs, &BTreeMap::new(), &[("crm", 1)]).is_err());
        }

        let report = format!("{}{}0000", line("unpack ok\n"), line("ok refs/heads/crm\n"));
        assert!(accepted(report.as_bytes(), 1));
        assert!(!accepted(report.as_bytes(), 2));
        assert!(!accepted(b"", 0));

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

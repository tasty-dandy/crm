//! What a registry answers, by the distribution protocol that all of them follow (OCI).
//! Only reads. Nothing here trusts what comes: it is limited, and checked.

use std::collections::HashMap;

use axum::http::{Request, Response, header};
use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use openidconnect::url::{Host, Url};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::{Access, address::Address};
use crate::Reason;
use crate::outside::{Http, Unanswered};

/// The size of a file, in bytes.
pub const MAX_FILE: usize = 20 * 1024 * 1024;
/// That of anything else that a registry answers.
const MAX_ANSWER: usize = 4 * 1024 * 1024;
/// Files are often kept elsewhere: the registry leads there.
const MAX_MOVES: usize = 3;
/// Versions come by pages.
const MAX_PAGES: usize = 20;
const MANIFESTS: &str = "application/vnd.oci.image.manifest.v1+json, application/vnd.docker.distribution.manifest.v2+json";

type Result<T> = std::result::Result<T, Reason>;

pub(super) struct Client<'a> {
    pub http: &'a Http,
    pub address: &'a Address,
    pub access: Option<&'a Access>,
}

/// What a registry asks for before it answers.
#[derive(Debug, PartialEq)]
enum Challenge {
    Basic,
    Token(HashMap<String, String>),
}

#[derive(Deserialize)]
struct Token {
    #[serde(alias = "access_token")]
    token: String,
}

#[derive(Deserialize)]
struct Manifest {
    #[serde(default)]
    layers: Vec<Layer>,
}

#[derive(Deserialize)]
struct Layer {
    #[serde(rename = "mediaType")]
    kind: String,
    digest: String,
    size: u64,
}

#[derive(Deserialize)]
struct Tags {
    /// `null` for a package without any version, from some registries.
    tags: Option<Vec<String>>,
}

impl Client<'_> {
    fn url(&self, path: &str) -> Result<Url> {
        let site = self.site();
        Url::parse(&format!("{site}/v2/{path}")).map_err(|_| Reason::RegistryAddressFormat)
    }

    /// Plain `http` is only for this very machine, when internal networks are allowed.
    fn site(&self) -> String {
        let host = match self.address.host() {
            // The name that people use leads to a site, not to the registry.
            "docker.io" => "registry-1.docker.io",
            host => host,
        };
        let local = Url::parse(&format!("http://{host}"))
            .is_ok_and(|url| crate::outside::is_local_http(&url));
        let scheme = if local { "http" } else { "https" };
        format!("{scheme}://{host}")
    }

    /// Whether it answers, and recognises the key.
    pub async fn check(&self) -> Result<()> {
        let url = self.url("")?;
        let first = self.ask(&url, None, "*/*", MAX_ANSWER).await?;
        let challenge = match first.status().as_u16() {
            // It lets anyone look: a key that it does not know is refused all the same.
            200 => Challenge::Basic,
            401 => challenge(&first).ok_or(Reason::RegistryNotThere)?,
            404 => return Err(Reason::RegistryNotThere),
            status => return Err(Reason::RegistryRefuses { status }),
        };
        if self.access.is_none() {
            // What anyone can read there is told package by package.
            return Ok(());
        }
        let pass = self.pass(&challenge, None).await?;
        match self
            .ask(&url, Some(&pass), "*/*", MAX_ANSWER)
            .await?
            .status()
            .as_u16()
        {
            // 403: the key is known, and opens something else than this page.
            200..=299 | 403 => Ok(()),
            401 => Err(Reason::RegistryKeyRefused),
            status => Err(Reason::RegistryRefuses { status }),
        }
    }

    /// The versions of a package, as the registry gives them.
    pub async fn versions(&self, package: &str) -> Result<Vec<String>> {
        let mut url = self.url(&format!("{package}/tags/list?n=1000"))?;
        let mut all = Vec::new();
        for _ in 0..MAX_PAGES {
            let answer = self
                .get(&url, package, "application/json", MAX_ANSWER)
                .await?;
            let next = next_page(&answer, &url);
            let tags: Tags = read(answer.body())?;
            all.extend(tags.tags.unwrap_or_default());
            match next {
                Some(next) => url = next,
                None => break,
            }
        }
        Ok(all)
    }

    /// The file of a version, with its SHA-256.
    pub async fn file(&self, package: &str, version: &str) -> Result<(String, Vec<u8>)> {
        let url = self.url(&format!("{package}/manifests/{version}"))?;
        let answer = self.get(&url, package, MANIFESTS, MAX_ANSWER).await?;
        let Manifest { layers } = read(answer.body())?;
        let wasm = |layer: &&Layer| layer.kind == "application/wasm";
        let layer = match &layers[..] {
            [only] => only,
            several => {
                let mut wasm = several.iter().filter(wasm);
                let first = wasm.next().ok_or(Reason::PackageNotService)?;
                if wasm.next().is_some() {
                    return Err(Reason::PackageNotService);
                }
                first
            }
        };
        let max = Reason::PackageTooBig {
            max: MAX_FILE / 1024 / 1024,
        };
        if layer.size > MAX_FILE as u64 {
            return Err(max);
        }
        let digest = (layer.digest.strip_prefix("sha256:"))
            .filter(|hex| hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .ok_or(Reason::RegistryUnreadable)?;
        let url = self.url(&format!("{package}/blobs/sha256:{digest}"))?;
        let file = self.get(&url, package, "*/*", MAX_FILE).await;
        let file = file.map_err(|reason| match reason {
            Reason::RegistryUnreadable => max,
            other => other,
        })?;
        let file = file.into_body();
        let found = hex::encode(Sha256::digest(&file));
        // Cut on the way, or changed: it is not what the version says.
        if found != digest.to_lowercase() {
            return Err(Reason::RegistryUnreadable);
        }
        Ok((found, file))
    }

    /// Reads something of a package, entering first if need be, and following it where the
    /// registry keeps it.
    async fn get(
        &self,
        url: &Url,
        package: &str,
        accept: &str,
        max: usize,
    ) -> Result<Response<Vec<u8>>> {
        let mut answer = self.ask(url, None, accept, max).await?;
        if answer.status() == 401 {
            let challenge = challenge(&answer).ok_or(Reason::RegistryUnreadable)?;
            let pass = self.pass(&challenge, Some(package)).await?;
            answer = self.ask(url, Some(&pass), accept, max).await?;
        }
        let mut from = url.clone();
        for _ in 0..MAX_MOVES {
            if !matches!(answer.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
                break;
            }
            let place = answer.headers().get(header::LOCATION);
            let place = place.and_then(|place| from.join(place.to_str().ok()?).ok());
            from = place.ok_or(Reason::RegistryUnreadable)?;
            // Without the key: it is for the registry, not for where it leads.
            answer = self.ask(&from, None, accept, max).await?;
        }
        match answer.status().as_u16() {
            200..=299 => Ok(answer),
            401 | 403 if self.access.is_some() => Err(Reason::RegistryKeyRefused),
            // Without a key, a registry does not tell what is private from what is not there.
            401 | 403 => Err(Reason::PackagePrivate),
            404 => Err(Reason::PackageMissing),
            status => Err(Reason::RegistryRefuses { status }),
        }
    }

    /// What opens: the key itself, or what the registry gives for it.
    async fn pass(&self, challenge: &Challenge, package: Option<&str>) -> Result<String> {
        let basic = self.access.map(|Access { username, key }| {
            let both = BASE64_STANDARD.encode(format!("{username}:{}", key.reveal()));
            format!("Basic {both}")
        });
        let told = match challenge {
            Challenge::Basic => return basic.ok_or(Reason::PackagePrivate),
            Challenge::Token(told) => told,
        };
        let mut url = (told.get("realm"))
            .and_then(|realm| Url::parse(realm).ok())
            .ok_or(Reason::RegistryUnreadable)?;
        let scope = package.map(|package| format!("repository:{package}:pull"));
        for (name, value) in [
            ("service", told.get("service")),
            ("scope", scope.as_ref().or_else(|| told.get("scope"))),
        ] {
            if let Some(value) = value {
                url.query_pairs_mut().append_pair(name, value);
            }
        }
        let answer = self
            .ask(&url, basic.as_deref(), "application/json", MAX_ANSWER)
            .await?;
        match answer.status().as_u16() {
            200..=299 => Ok(format!("Bearer {}", read::<Token>(answer.body())?.token)),
            400..=403 if basic.is_some() => Err(Reason::RegistryKeyRefused),
            400..=404 => Err(Reason::PackagePrivate),
            status => Err(Reason::RegistryRefuses { status }),
        }
    }

    async fn ask(
        &self,
        url: &Url,
        pass: Option<&str>,
        accept: &str,
        max: usize,
    ) -> Result<Response<Vec<u8>>> {
        // Told apart from a registry that is silent: nobody is asked.
        if !self.http.allows(url) {
            return Err(Reason::RegistryNotPublic);
        }
        let mut request = Request::get(url.as_str()).header(header::ACCEPT, accept);
        if let Some(pass) = pass {
            request = request.header(header::AUTHORIZATION, pass);
        }
        // Only signs that no key has can prevent it.
        let request = request
            .body(Vec::new())
            .map_err(|_| Reason::RegistryKeyRefused)?;
        self.http
            .ask_up_to(request, max)
            .await
            .map_err(|error| match error {
                Unanswered::NotPublic => Reason::RegistryNotPublic,
                Unanswered::TooLarge => Reason::RegistryUnreadable,
                Unanswered::Other(error) => {
                    // Neither the key nor where it goes: a file can have a signed address.
                    let host = url.host().as_ref().map(Host::to_string);
                    tracing::info!(host, kind = ?std::mem::discriminant(&error), "registry silent");
                    Reason::RegistrySilent
                }
            })
    }
}

fn read<T: serde::de::DeserializeOwned>(body: &[u8]) -> Result<T> {
    serde_json::from_slice(body).map_err(|_| Reason::RegistryUnreadable)
}

fn challenge(answer: &Response<Vec<u8>>) -> Option<Challenge> {
    let asked = answer
        .headers()
        .get(header::WWW_AUTHENTICATE)?
        .to_str()
        .ok()?;
    let (way, rest) = asked.split_once(' ').unwrap_or((asked, ""));
    if way.eq_ignore_ascii_case("basic") {
        return Some(Challenge::Basic);
    }
    if !way.eq_ignore_ascii_case("bearer") {
        return None;
    }
    // `realm="https://…",service="…",scope="repository:a:pull,push"`
    let mut told = HashMap::new();
    let mut rest = rest.trim();
    while let Some((name, after)) = rest.split_once("=\"") {
        let (value, after) = after.split_once('"')?;
        told.insert(
            name.trim_matches([',', ' ']).to_lowercase(),
            value.to_owned(),
        );
        rest = after;
    }
    Some(Challenge::Token(told))
}

/// `</v2/a/tags/list?last=1.0.0&n=1000>; rel="next"`. Never on another site: it is given the
/// key.
fn next_page(answer: &Response<Vec<u8>>, from: &Url) -> Option<Url> {
    let link = answer.headers().get(header::LINK)?.to_str().ok()?;
    let (place, kind) = link.strip_prefix('<')?.split_once('>')?;
    let next = from.join(place).ok()?;
    (kind.contains("next") && next.origin() == from.origin()).then_some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asking(header: &str) -> Option<Challenge> {
        let answer = Response::builder().header(header::WWW_AUTHENTICATE, header);
        challenge(&answer.body(vec![]).unwrap())
    }

    #[test]
    fn what_a_registry_asks_for_is_read() {
        assert_eq!(asking("Basic realm=\"x\""), Some(Challenge::Basic));
        let asked = asking(
            r#"Bearer realm="https://ghcr.io/token",service="ghcr.io",scope="repository:a/b:pull,push""#,
        );
        let Some(Challenge::Token(told)) = asked else {
            panic!("{asked:?}");
        };
        assert_eq!(told["realm"], "https://ghcr.io/token");
        assert_eq!(told["service"], "ghcr.io");
        assert_eq!(told["scope"], "repository:a/b:pull,push");
        assert_eq!(asking("Negotiate"), None);
    }

    #[test]
    fn the_next_page_is_on_the_same_site() {
        let from = Url::parse("https://ghcr.io/v2/a/tags/list?n=2").unwrap();
        let next = |link: &str| {
            let answer = Response::builder().header(header::LINK, link);
            next_page(&answer.body(vec![]).unwrap(), &from).map(String::from)
        };
        assert_eq!(
            next("</v2/a/tags/list?last=b&n=2>; rel=\"next\"").unwrap(),
            "https://ghcr.io/v2/a/tags/list?last=b&n=2"
        );
        assert_eq!(next("<https://elsewhere.example/v2>; rel=\"next\""), None);
        assert_eq!(next("</v2/a>; rel=\"prev\""), None);
    }
}

//! Talks to Snowflake, by its SQL API:
//! <https://docs.snowflake.com/en/developer-guide/sql-api/intro>. The CRM proves who it is with
//! a signed text, never with a password.

use std::time::Duration;

use axum::http::{Request, Response, header};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use chrono::Utc;
use crm_kernel::services::{Caller, Secret, Url};
use crm_kernel::snowflake::{Keys, Place, call};
use crm_kernel::{Error, Result};
use rsa::pkcs1v15::SigningKey;
use rsa::pkcs8::{DecodePrivateKey, EncodePrivateKey, EncodePublicKey};
use rsa::rand_core::OsRng;
use rsa::sha2::{Digest, Sha256};
use rsa::signature::{RandomizedSigner, SignatureEncoding};
use rsa::{RsaPrivateKey, RsaPublicKey};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;
use uuid::Uuid;

/// The smallest that Snowflake accepts.
const KEY_BITS: usize = 2048;
/// How long a signed text is worth something: Snowflake takes an hour at most.
const SIGNED: i64 = 300;
/// A statement that takes longer is given up by Snowflake.
const LONGEST: Duration = Duration::from_secs(900);
/// Between two looks at one that goes on.
const LOOKS: Duration = Duration::from_secs(1);
/// When nothing comes, or when it has too much to do: how many times in all, and how long
/// before the second one. Twice as long before each of the next ones.
const TRIES: u32 = 5;
const WAIT: Duration = Duration::from_secs(1);
/// Of what it says, for people.
const MOST_WORDS: usize = 300;
const DOMAIN: &str = ".snowflakecomputing.com";

/// Why something was not done there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "reason")]
#[ts(export)]
pub enum SnowflakeFailure {
    /// Nothing came, or nothing that is from it.
    #[serde(rename = "snowflake_silent")]
    Silent,
    /// It does not let the CRM in. What it says, if it says something.
    #[serde(rename = "snowflake_closed")]
    Closed { message: String },
    /// It does not do what it is asked. Its code, and what it says.
    #[serde(rename = "snowflake_refuses")]
    Refuses { code: String, message: String },
    /// The trouble is here: the logs tell it.
    #[serde(rename = "snowflake_unread")]
    Unread,
}

impl From<SnowflakeFailure> for Error {
    fn from(failure: SnowflakeFailure) -> Self {
        Self::conflict(failure)
    }
}

pub type Answer<T> = std::result::Result<T, SnowflakeFailure>;

fn broken(error: impl std::fmt::Display) -> Error {
    Error::Internal(format!("keys for Snowflake: {error}"))
}

/// Takes a moment: not among what others wait for.
pub async fn new_keys() -> Result<Keys> {
    let made = tokio::task::spawn_blocking(|| {
        let private = RsaPrivateKey::new(&mut OsRng, KEY_BITS).map_err(broken)?;
        let public = (private.to_public_key().to_public_key_der()).map_err(broken)?;
        let der = private.to_pkcs8_der().map_err(broken)?;
        Ok(Keys {
            private: Secret::new("key", &STANDARD.encode(der.as_bytes()))?,
            public: STANDARD.encode(public.as_bytes()),
        })
    });
    made.await.map_err(broken)?
}

/// Whether it is the former kind of account, with a region: "xy12345.eu-west-1".
fn is_locator(account: &str) -> bool {
    let (name, region) = account.split_once('.').unwrap_or((account, ""));
    let letters = name.chars().take_while(char::is_ascii_alphabetic).count();
    !region.is_empty()
        && (2..=3).contains(&letters)
        && name.len() > letters
        && name[letters..].bytes().all(|one| one.is_ascii_digit())
}

/// The account that someone typed: its name, or its address. `None` if it is neither.
/// `near`: whether an address may be called although it is not one of Snowflake, for tests.
pub fn account(typed: &str, near: impl Fn(&Url) -> bool) -> Option<String> {
    let typed = typed.trim().trim_end_matches('/');
    let name = match typed.split_once("://") {
        None => typed,
        Some((_, rest)) => {
            let host = rest.split(['/', '?', '#']).next()?;
            match host.to_ascii_lowercase().ends_with(DOMAIN) {
                true => host,
                false => {
                    let url = Url::parse(typed).ok().filter(|url| url.path() == "/")?;
                    return (url.scheme() == "http" && near(&url)).then(|| typed.to_owned());
                }
            }
        }
    };
    let name = name.to_ascii_lowercase();
    let name = name.strip_suffix(DOMAIN).unwrap_or(&name);
    if name.contains("..") {
        return None;
    }
    // "ORG.ACCOUNT" is how its screens show it.
    let name = match is_locator(name) {
        true => name.to_owned(),
        false => name.replace('.', "-"),
    };
    let plain = |one: char| one.is_ascii_alphanumeric() || "-_.".contains(one);
    let ends = |one: Option<char>| one.is_some_and(|one| one.is_ascii_alphanumeric());
    let fine = name.len() <= 200
        && name.chars().all(plain)
        && ends(name.chars().next())
        && ends(name.chars().last());
    fine.then_some(name)
}

/// Where it answers. A "_" is not for the name of a site.
fn site(account: &str) -> String {
    match account.contains("://") {
        true => account.to_owned(),
        false => format!("https://{}{DOMAIN}", account.replace('_', "-")),
    }
}

/// The account, as a signed text has it.
fn signed_name(account: &str) -> String {
    let name = match account.contains("://") {
        true => "near",
        false => account.split('.').next().unwrap_or_default(),
    };
    name.to_ascii_uppercase()
}

pub struct Session<'a> {
    caller: &'a Caller,
    place: &'a Place,
    site: String,
    key: SigningKey<Sha256>,
    /// `ACCOUNT.USER`, and the same with the print of the key.
    subject: String,
    issuer: String,
}

impl<'a> Session<'a> {
    pub fn new(caller: &'a Caller, place: &'a Place, private_key: &Secret) -> Result<Self> {
        let der = STANDARD.decode(private_key.reveal()).map_err(broken)?;
        let private = RsaPrivateKey::from_pkcs8_der(&der).map_err(broken)?;
        let public = RsaPublicKey::from(&private);
        let public = public.to_public_key_der().map_err(broken)?;
        let print = STANDARD.encode(Sha256::digest(public.as_bytes()));
        let subject = format!("{}.{}", signed_name(&place.account), place.username);
        Ok(Self {
            caller,
            place,
            site: site(&place.account),
            key: SigningKey::new(private),
            issuer: format!("{subject}.SHA256:{print}"),
            subject,
        })
    }

    fn token(&self) -> String {
        let now = Utc::now().timestamp();
        let part = |value: Value| URL_SAFE_NO_PAD.encode(value.to_string());
        let header = part(json!({ "alg": "RS256", "typ": "JWT" }));
        let claims = part(json!({ "iss": self.issuer, "sub": self.subject,
                                  "iat": now, "exp": now + SIGNED }));
        let text = format!("{header}.{claims}");
        let signature = self.key.sign_with_rng(&mut OsRng, text.as_bytes());
        format!("{text}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()))
    }

    async fn ask(&self, method: &str, path: &str, body: &[u8]) -> Answer<Response<Vec<u8>>> {
        let request = Request::builder()
            .method(method)
            .uri(format!("{}/api/v2/statements{path}", self.site))
            .header(header::AUTHORIZATION, format!("Bearer {}", self.token()))
            .header("x-snowflake-authorization-token-type", "KEYPAIR_JWT")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json")
            .header(header::USER_AGENT, "crm/1.0")
            .body(body.to_vec())
            .map_err(|_| SnowflakeFailure::Silent)?;
        // Why nothing came may have the whole address: it is not kept.
        let answer = call(self.caller, request).await;
        answer.map_err(|_| SnowflakeFailure::Silent)
    }

    /// The same, as many times as it takes for an answer that is one. The same number goes
    /// with each try: Snowflake never does twice what went well.
    async fn insist(
        &self,
        method: &str,
        path: impl Fn(bool) -> String,
        body: &[u8],
    ) -> Answer<Response<Vec<u8>>> {
        let mut wait = WAIT;
        for again in 1..TRIES {
            match self.ask(method, &path(again > 1), body).await {
                Ok(answer) if !matches!(answer.status().as_u16(), 429 | 500..=599) => {
                    return Ok(answer);
                }
                _ => tokio::time::sleep(wait).await,
            }
            wait *= 2;
        }
        self.ask(method, &path(true), body).await
    }

    /// Has a statement done, and waits for its end. `data` goes where it has a `?`.
    pub async fn run(&self, statement: &str, data: Option<&str>) -> Answer<()> {
        let Place {
            role,
            warehouse,
            database,
            schema,
            ..
        } = self.place;
        let mut body = json!({
            "statement": statement, "timeout": LONGEST.as_secs(), "role": role,
            "warehouse": warehouse, "database": database, "schema": schema,
        });
        if let Some(data) = data {
            body["bindings"] = json!({ "1": { "type": "TEXT", "value": data } });
        }
        let id = Uuid::now_v7();
        let path = |again| match again {
            true => format!("?requestId={id}&retry=true"),
            false => format!("?requestId={id}"),
        };
        let body = body.to_string();
        let mut answer = self.insist("POST", path, body.as_bytes()).await?;
        let end = tokio::time::Instant::now() + LONGEST + Duration::from_secs(60);
        while answer.status() == 202 {
            let said = Said::of(&answer);
            let handle = said.handle.parse::<Uuid>();
            let handle = handle.map_err(|_| SnowflakeFailure::Silent)?;
            if tokio::time::Instant::now() > end {
                return Err(SnowflakeFailure::Silent);
            }
            tokio::time::sleep(LOOKS).await;
            answer = self.insist("GET", |_| format!("/{handle}"), &[]).await?;
        }
        match answer.status().as_u16() {
            200 => Ok(()),
            status => Err(Said::of(&answer).failure(status)),
        }
    }
}

/// What it says with an answer.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Said {
    code: String,
    message: String,
    #[serde(rename = "statementHandle")]
    handle: String,
}

impl Said {
    fn of(answer: &Response<Vec<u8>>) -> Self {
        serde_json::from_slice(answer.body()).unwrap_or_default()
    }

    fn failure(self, status: u16) -> SnowflakeFailure {
        let words = self.message.split_whitespace().collect::<Vec<_>>();
        let message: String = words.join(" ").chars().take(MOST_WORDS).collect();
        match status {
            401 | 403 => SnowflakeFailure::Closed { message },
            // No such account, or a site that is not Snowflake.
            _ if message.is_empty() => SnowflakeFailure::Silent,
            _ => SnowflakeFailure::Refuses {
                code: self.code.chars().take(20).collect(),
                message,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(typed: &str) -> Option<String> {
        account(typed, |_| false)
    }

    #[test]
    fn an_account_is_read_however_it_is_written() {
        let usual = Some("myorg-my_account".to_owned());
        for typed in [
            " myorg-my_account ",
            "MYORG.MY_ACCOUNT",
            "https://myorg-my_account.snowflakecomputing.com/",
            "https://MYORG-MY_ACCOUNT.snowflakecomputing.com/console#/x",
            "myorg-my_account.snowflakecomputing.com",
        ] {
            assert_eq!(read(typed), usual, "{typed}");
        }
        assert_eq!(
            site("myorg-my_account"),
            "https://myorg-my-account.snowflakecomputing.com"
        );
        assert_eq!(signed_name("myorg-my_account"), "MYORG-MY_ACCOUNT");
        // The former kind: its region is only for the address.
        let former = read("xy12345.eu-west-1").unwrap();
        assert_eq!(former, "xy12345.eu-west-1");
        assert_eq!(signed_name(&former), "XY12345");
    }

    #[test]
    fn the_data_never_go_anywhere_else_than_to_snowflake() {
        for typed in [
            "",
            "a b",
            "evil.com/x",
            "evil.com#",
            "user@evil",
            "a:1",
            "https://evil.com",
            "http://127.0.0.1:1",
            "https://evil.com/.snowflakecomputing.com",
            "https://evil.com#.snowflakecomputing.com",
            "https://a@b.snowflakecomputing.com",
            "-a",
            "a..b",
        ] {
            assert_eq!(read(typed), None, "{typed}");
        }
        let near = "http://127.0.0.1:1";
        assert_eq!(account(near, |_| true).as_deref(), Some(near));
        assert_eq!(account("https://evil.com", |_| true), None);
    }

    #[test]
    fn what_it_says_is_told() {
        let said = |body: &str| serde_json::from_str::<Said>(body).unwrap_or_default();
        let told = r#"{ "code": "002003", "message": "SQL compilation error:\nno schema" }"#;
        assert_eq!(
            said(told).failure(422),
            SnowflakeFailure::Refuses {
                code: "002003".to_owned(),
                message: "SQL compilation error: no schema".to_owned()
            }
        );
        let message = "JWT token is invalid.".to_owned();
        assert_eq!(
            said(&json!({ "message": message }).to_string()).failure(401),
            SnowflakeFailure::Closed { message }
        );
        assert_eq!(said("<html>").failure(404), SnowflakeFailure::Silent);
    }
}

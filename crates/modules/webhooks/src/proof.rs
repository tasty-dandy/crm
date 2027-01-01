//! How a message proves where it comes from. Nothing of it is read before, and neither the
//! secret nor what was given for it goes anywhere else.

use axum::http::{HeaderMap, HeaderName};
use base64::Engine;
use base64::alphabet::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use chrono::{DateTime, TimeDelta, Utc};
use crm_kernel::services::Secret;
use crm_kernel::{Error, Result, text};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Sha256, Sha512};
use ts_rs::TS;

use crate::{Reason, Refusal};

/// How far the time of a signature can be, before or after.
const MARGIN: TimeDelta = TimeDelta::minutes(5);
/// From then on, a number of seconds would be in the year 5138: it counts milliseconds.
const MILLISECONDS: i64 = 100_000_000_000;
const MAX_HEADER: usize = 100;
const MAX_PREFIX: usize = 50;
const MAX_SEPARATOR: usize = 5;

/// What an administrator chose for a service. The secret is not here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, rename = "WebhookProof")]
pub enum Proof {
    /// The sender signs each message with the secret.
    Hmac(Signature),
    /// The sender shows the secret itself.
    ApiKey(ApiKey),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookSignature")]
pub struct Signature {
    pub algorithm: Algorithm,
    pub signed: Signed,
    /// Between the time and the message, if both are signed.
    pub separator: String,
    pub encoding: Encoding,
    /// The one with the signature, and what comes before it there.
    pub header: String,
    pub prefix: String,
    /// The one with the time, if it is signed.
    pub timestamp_header: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookApiKey")]
pub struct ApiKey {
    pub header: String,
    pub prefix: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "WebhookAlgorithm")]
pub enum Algorithm {
    Sha256,
    Sha512,
    /// Weak: for the programs that have nothing else.
    Sha1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "WebhookSigned")]
pub enum Signed {
    Body,
    TimestampBody,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "WebhookEncoding")]
pub enum Encoding {
    Hex,
    Base64,
}

impl Default for Proof {
    fn default() -> Self {
        Self::Hmac(Signature {
            algorithm: Algorithm::Sha256,
            signed: Signed::Body,
            separator: ".".to_owned(),
            encoding: Encoding::Hex,
            header: "X-Signature".to_owned(),
            prefix: String::new(),
            timestamp_header: "X-Timestamp".to_owned(),
        })
    }
}

/// Some leave out the end of it.
const BASE64: GeneralPurpose = GeneralPurpose::new(
    &STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// The name of a header, as someone typed it.
pub fn header_name(field: &str, typed: &str) -> Result<String> {
    let typed = text::required(field, typed.to_owned())?;
    if typed.len() <= MAX_HEADER && HeaderName::from_bytes(typed.as_bytes()).is_ok() {
        Ok(typed)
    } else {
        Err(Error::invalid(Reason::HeaderFormat).on(field))
    }
}

/// Spaces count inside, not around: nobody sees them.
fn short(field: &str, typed: &str, max: usize) -> Result<String> {
    let typed = typed.trim();
    let refused = if typed.chars().count() > max {
        crm_kernel::Reason::TooLong { max }
    } else if !typed.bytes().all(|byte| (b' '..=b'~').contains(&byte)) {
        crm_kernel::Reason::ForbiddenCharacter
    } else {
        return Ok(typed.to_owned());
    };
    Err(Error::invalid(refused).on(field))
}

impl Proof {
    /// What its secret is kept for: one for a signature never goes into a header.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Hmac(_) => "hmac",
            Self::ApiKey(_) => "api_key",
        }
    }

    pub fn checked(self) -> Result<Self> {
        Ok(match self {
            Self::ApiKey(key) => Self::ApiKey(ApiKey {
                header: header_name("proof.header", &key.header)?,
                prefix: short("proof.prefix", &key.prefix, MAX_PREFIX)?,
            }),
            Self::Hmac(sign) => Self::Hmac(Signature {
                header: header_name("proof.header", &sign.header)?,
                prefix: short("proof.prefix", &sign.prefix, MAX_PREFIX)?,
                separator: short("proof.separator", &sign.separator, MAX_SEPARATOR)?,
                timestamp_header: match sign.signed {
                    Signed::Body if sign.timestamp_header.trim().is_empty() => String::new(),
                    _ => header_name("proof.timestamp_header", &sign.timestamp_header)?,
                },
                ..sign
            }),
        })
    }

    /// Refuses a message that does not prove that it comes from whoever has the secret.
    /// `body`: its bytes, as they came.
    pub fn check(
        &self,
        secret: &Secret,
        headers: &HeaderMap,
        body: &[u8],
        now: DateTime<Utc>,
    ) -> std::result::Result<(), Refusal> {
        match self {
            Self::ApiKey(key) => {
                let given = given(headers, &key.header, &key.prefix).ok_or(Refusal::Proof)?;
                // Two codes of the same key take the same time to compare, whatever they
                // are, and tell nothing of it.
                let blind: [u8; 32] = rand::random();
                let expected = code::<Hmac<Sha256>>(&blind, &[secret.reveal().as_bytes()]);
                let expected = expected.ok_or(Refusal::Proof)?.finalize().into_bytes();
                let given = code::<Hmac<Sha256>>(&blind, &[given.as_bytes()]);
                let same = given.ok_or(Refusal::Proof)?.verify(&expected);
                same.map_err(|_| Refusal::Proof)
            }
            Self::Hmac(sign) => sign.check(secret, headers, body, now),
        }
    }
}

impl Signature {
    fn check(
        &self,
        secret: &Secret,
        headers: &HeaderMap,
        body: &[u8],
        now: DateTime<Utc>,
    ) -> std::result::Result<(), Refusal> {
        let given = given(headers, &self.header, &self.prefix).ok_or(Refusal::Proof)?;
        let given = match self.encoding {
            Encoding::Hex => hex::decode(given).ok(),
            Encoding::Base64 => BASE64.decode(given).ok(),
        };
        let given = given.ok_or(Refusal::Proof)?;
        let time = match self.signed {
            Signed::Body => None,
            Signed::TimestampBody => {
                Some(only(headers, &self.timestamp_header).ok_or(Refusal::Proof)?)
            }
        };
        let signed = match time {
            Some(time) => vec![time.as_bytes(), self.separator.as_bytes(), body],
            None => vec![body],
        };
        let secret = secret.reveal().as_bytes();
        let good = match self.algorithm {
            Algorithm::Sha256 => verify::<Hmac<Sha256>>(secret, &signed, &given),
            Algorithm::Sha512 => verify::<Hmac<Sha512>>(secret, &signed, &given),
            Algorithm::Sha1 => verify::<Hmac<Sha1>>(secret, &signed, &given),
        };
        if !good {
            return Err(Refusal::Proof);
        }
        // Afterwards: whoever does not have the secret is told nothing of it.
        match time.map(moment) {
            None => Ok(()),
            Some(Some(at)) if (now - at).abs() <= MARGIN => Ok(()),
            Some(_) => Err(Refusal::Time),
        }
    }
}

fn code<M: Mac + KeyInit>(secret: &[u8], parts: &[&[u8]]) -> Option<M> {
    let mut code = <M as KeyInit>::new_from_slice(secret).ok()?;
    parts.iter().for_each(|part| code.update(part));
    Some(code)
}

/// In the same time, whatever differs.
fn verify<M: Mac + KeyInit>(secret: &[u8], parts: &[&[u8]], given: &[u8]) -> bool {
    code::<M>(secret, parts).is_some_and(|code| code.verify_slice(given).is_ok())
}

/// The value of a header that is there once: two of them could be read in two ways.
pub fn only<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut all = headers.get_all(name).iter();
    let value = all.next()?.to_str().ok()?.trim();
    (all.next().is_none() && !value.is_empty()).then_some(value)
}

/// What follows the prefix.
fn given<'a>(headers: &'a HeaderMap, name: &str, prefix: &str) -> Option<&'a str> {
    let value = only(headers, name)?.strip_prefix(prefix)?.trim_start();
    (!value.is_empty()).then_some(value)
}

/// Seconds or milliseconds since 1970, or a date.
fn moment(written: &str) -> Option<DateTime<Utc>> {
    match written.parse::<i64>() {
        Ok(number) if number.abs() >= MILLISECONDS => DateTime::from_timestamp_millis(number),
        Ok(number) => DateTime::from_timestamp(number, 0),
        Err(_) => Some(DateTime::parse_from_rfc3339(written).ok()?.to_utc()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "a secret that is long enough";
    const BODY: &[u8] = br#"{ "_type": "commande.creee", "total": 12.50 }"#;

    fn secret(text: &str) -> Secret {
        Secret::new("secret", text).unwrap()
    }

    fn now() -> DateTime<Utc> {
        DateTime::from_timestamp(1_798_800_000, 0).unwrap()
    }

    fn sign(how: &Signature, parts: &[&[u8]]) -> String {
        fn bytes<M: Mac + KeyInit>(parts: &[&[u8]]) -> Vec<u8> {
            let code = code::<M>(SECRET.as_bytes(), parts).unwrap();
            code.finalize().into_bytes().to_vec()
        }
        let code = match how.algorithm {
            Algorithm::Sha256 => bytes::<Hmac<Sha256>>(parts),
            Algorithm::Sha512 => bytes::<Hmac<Sha512>>(parts),
            Algorithm::Sha1 => bytes::<Hmac<Sha1>>(parts),
        };
        let written = match how.encoding {
            Encoding::Hex => hex::encode(code),
            Encoding::Base64 => BASE64.encode(code),
        };
        format!("{}{written}", how.prefix)
    }

    fn headers(all: &[(&str, &str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in all {
            let name = HeaderName::from_bytes(name.as_bytes()).unwrap();
            headers.append(name, value.parse().unwrap());
        }
        headers
    }

    #[test]
    fn a_known_signature_is_recognised() {
        // RFC 4231, second case: not made by this code.
        let how = Proof::default();
        let headers = headers(&[(
            "x-signature",
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843",
        )]);
        let body = b"what do ya want for nothing?";
        assert_eq!(how.check(&secret("Jefe"), &headers, body, now()), Ok(()));
    }

    #[test]
    fn each_way_to_sign_refuses_a_single_change() {
        for algorithm in [Algorithm::Sha256, Algorithm::Sha512, Algorithm::Sha1] {
            for signed in [Signed::Body, Signed::TimestampBody] {
                for encoding in [Encoding::Hex, Encoding::Base64] {
                    for prefix in ["", "sha256="] {
                        let how = Signature {
                            algorithm,
                            signed,
                            separator: ".".to_owned(),
                            encoding,
                            header: "X-Signature".to_owned(),
                            prefix: prefix.to_owned(),
                            timestamp_header: "X-Timestamp".to_owned(),
                        };
                        let time = now().timestamp().to_string();
                        let signature = match signed {
                            Signed::Body => sign(&how, &[BODY]),
                            Signed::TimestampBody => sign(&how, &[time.as_bytes(), b".", BODY]),
                        };
                        let headers =
                            headers(&[("X-Signature", &signature), ("X-Timestamp", &time)]);
                        let check = |secret: &Secret, body: &[u8]| {
                            Proof::Hmac(how.clone()).check(secret, &headers, body, now())
                        };
                        let good = secret(SECRET);
                        assert_eq!(check(&good, BODY), Ok(()), "{how:?}");
                        // Even a space that changes nothing to what it says.
                        let changed = [BODY, b" "].concat();
                        assert_eq!(check(&good, &changed), Err(Refusal::Proof), "{how:?}");
                        let changed = String::from_utf8_lossy(BODY).replace("12.50", "92.50");
                        let changed = check(&good, changed.as_bytes());
                        assert_eq!(changed, Err(Refusal::Proof), "{how:?}");
                        let other = secret("another secret, as long");
                        assert_eq!(check(&other, BODY), Err(Refusal::Proof), "{how:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_signed_time_is_near() {
        let how = Signature {
            signed: Signed::TimestampBody,
            ..match Proof::default() {
                Proof::Hmac(how) => how,
                Proof::ApiKey(_) => unreachable!(),
            }
        };
        let check = |time: &str| {
            let signature = sign(&how, &[time.as_bytes(), b".", BODY]);
            let headers = headers(&[("X-Signature", &signature), ("X-Timestamp", time)]);
            Proof::Hmac(how.clone()).check(&secret(SECRET), &headers, BODY, now())
        };
        let at = |minutes: i64| now() + TimeDelta::minutes(minutes);
        for near in [-5, 0, 5] {
            assert_eq!(check(&at(near).timestamp().to_string()), Ok(()));
            assert_eq!(check(&at(near).timestamp_millis().to_string()), Ok(()));
            assert_eq!(check(&at(near).to_rfc3339()), Ok(()));
        }
        for far in [-6, 6, -500_000] {
            assert_eq!(check(&at(far).timestamp().to_string()), Err(Refusal::Time));
            assert_eq!(check(&at(far).to_rfc3339()), Err(Refusal::Time));
        }
        for odd in ["yesterday", "9223372036854775807", "-1"] {
            assert_eq!(check(odd), Err(Refusal::Time), "{odd}");
        }
        // Not signed with the message: nobody is told that it is too old.
        let signature = sign(&how, &[b"1", b".", BODY]);
        let moved = headers(&[("X-Signature", &signature), ("X-Timestamp", "2")]);
        let moved = Proof::Hmac(how.clone()).check(&secret(SECRET), &moved, BODY, now());
        assert_eq!(moved, Err(Refusal::Proof));
    }

    #[test]
    fn a_key_is_the_same_or_not() {
        let how = Proof::ApiKey(ApiKey {
            header: "Authorization".to_owned(),
            prefix: "Bearer".to_owned(),
        });
        let check = |all: &[(&str, &str)]| how.check(&secret(SECRET), &headers(all), BODY, now());
        let good = format!("Bearer {SECRET}");
        assert_eq!(check(&[("authorization", &good)]), Ok(()));
        for bad in [SECRET, "Bearer", "Bearer a", &good[..good.len() - 1]] {
            assert_eq!(
                check(&[("authorization", bad)]),
                Err(Refusal::Proof),
                "{bad}"
            );
        }
        assert_eq!(check(&[]), Err(Refusal::Proof));
        let twice = [("authorization", good.as_str()), ("authorization", "x")];
        assert_eq!(check(&twice), Err(Refusal::Proof));
    }

    #[test]
    fn what_someone_types_is_checked() {
        let key = |header: &str, prefix: &str| {
            let (header, prefix) = (header.to_owned(), prefix.to_owned());
            Proof::ApiKey(ApiKey { header, prefix }).checked()
        };
        assert_eq!(
            key(" X-Key ", " Bearer ").unwrap(),
            key("X-Key", "Bearer").unwrap()
        );
        for (header, prefix) in [("", ""), ("X Key", ""), ("X-Clé", ""), ("X-Key", "é")] {
            assert!(key(header, prefix).is_err(), "{header} {prefix}");
        }
        assert!(Proof::default().checked().is_ok());
    }
}

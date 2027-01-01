//! The codes of six digits that an application on a phone gives (RFC 6238), and the key that
//! it shares with the CRM.

use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;

/// How long each code is shown.
const PERIOD: i64 = 30;
const LETTERS: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// A new one, as applications want it typed: 160 bits in base 32.
pub fn new_key() -> String {
    encode(&rand::random::<[u8; 20]>())
}

fn encode(bytes: &[u8]) -> String {
    let bit = |at: usize| (bytes[at / 8] >> (7 - at % 8)) & 1;
    (0..bytes.len() * 8 / 5)
        .map(|at| {
            let value = (0..5).fold(0, |value, next| value << 1 | bit(at * 5 + next));
            char::from(LETTERS[usize::from(value)])
        })
        .collect()
}

fn decode(key: &str) -> Option<Vec<u8>> {
    let (mut bytes, mut kept, mut bits) = (Vec::new(), 0_u32, 0);
    for letter in key.bytes() {
        let value = LETTERS.iter().position(|known| *known == letter)?;
        kept = kept << 5 | u32::try_from(value).ok()?;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            bytes.push(u8::try_from(kept >> bits & 0xff).ok()?);
        }
    }
    Some(bytes)
}

/// What a picture to scan says.
pub fn address(key: &str, email: &str) -> String {
    let email: String = email
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect();
    format!("otpauth://totp/CRM:{email}?secret={key}&issuer=CRM")
}

fn code_at(key: &[u8], step: i64) -> Option<String> {
    let mut mac = Hmac::<Sha1>::new_from_slice(key).ok()?;
    mac.update(&step.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let start = usize::from(digest[19] & 0xf);
    let part: [u8; 4] = digest[start..start + 4].try_into().ok()?;
    let number = u32::from_be_bytes(part) & 0x7fff_ffff;
    Some(format!("{:06}", number % 1_000_000))
}

/// The moment of this code, told by its number. The one before and the one after are good
/// too: clocks differ, and people take time to type.
pub fn step_of(key: &str, code: &str, now: i64) -> Option<i64> {
    let key = decode(key)?;
    let current = now / PERIOD;
    (current - 1..=current + 1).find(|step| code_at(&key, *step).as_deref() == Some(code))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// That of the examples of the standard.
    const KEY: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

    #[test]
    fn codes_are_those_of_the_standard() {
        assert_eq!(encode(b"12345678901234567890"), KEY);
        assert_eq!(decode(KEY).unwrap(), b"12345678901234567890");
        for (now, code) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_234_567_890, "005924"),
            (20_000_000_000, "353130"),
        ] {
            assert_eq!(step_of(KEY, code, now), Some(now / PERIOD));
        }
    }

    #[test]
    fn a_code_is_good_for_a_little_while() {
        for (later, good) in [(-60, false), (-30, true), (30, true), (60, false)] {
            assert_eq!(
                step_of(KEY, "081804", 1_111_111_109 + later).is_some(),
                good
            );
        }
        assert!(step_of(KEY, "", 59).is_none());
    }

    #[test]
    fn keys_are_read_back() {
        let key = new_key();
        assert_eq!(key.len(), 32);
        assert_eq!(encode(&decode(&key).unwrap()), key);
        assert!(decode("no!").is_none());
    }

    #[test]
    fn an_email_cannot_change_the_address() {
        let address = address("ABC", "a+b&secret=x@example.com");
        assert_eq!(
            address,
            "otpauth://totp/CRM:a%2Bb%26secret%3Dx%40example.com?secret=ABC&issuer=CRM"
        );
    }
}

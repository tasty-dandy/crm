//! Secrets kept in the system database, such as passwords of servers. They are
//! encrypted with a key that is not there.

use chacha20poly1305::aead::{Aead, Generate, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use uuid::Uuid;

use crate::{Error, Result};

/// A secret that only whoever has this key can make, for one use: HMAC-SHA256 in hexadecimal.
pub(crate) fn sign(key: &str, what: &str) -> String {
    let mut mac = <Hmac<Sha256> as hmac::KeyInit>::new_from_slice(key.as_bytes())
        .expect("a key can have any length");
    mac.update(what.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

#[derive(Clone)]
pub struct SecretKey(XChaCha20Poly1305);

#[derive(Debug, thiserror::Error)]
#[error("invalid secret key: 64 hexadecimal characters are required")]
pub struct InvalidSecretKey;

impl SecretKey {
    /// `key` is 32 bytes in hexadecimal.
    pub fn new(key: &str) -> std::result::Result<Self, InvalidSecretKey> {
        let key = hex::decode(key).map_err(|_| InvalidSecretKey)?;
        let cipher = XChaCha20Poly1305::new_from_slice(&key).map_err(|_| InvalidSecretKey)?;
        Ok(Self(cipher))
    }

    /// The id of what the secret opens is bound to the result: copied to
    /// another one, it cannot be decrypted.
    pub fn encrypt(&self, id: Uuid, secret: &str) -> Result<Vec<u8>> {
        let nonce = XNonce::generate();
        let payload = Payload {
            msg: secret.as_bytes(),
            aad: id.as_bytes(),
        };
        let encrypted = self
            .0
            .encrypt(&nonce, payload)
            .map_err(|_| Error::Internal("encryption failed".to_owned()))?;
        Ok([nonce.as_slice(), &encrypted].concat())
    }

    pub fn decrypt(&self, id: Uuid, stored: &[u8]) -> Result<String> {
        let failed = || Error::Internal(format!("secret of {id} unreadable: wrong key?"));
        let (nonce, encrypted) = stored.split_at_checked(24).ok_or_else(failed)?;
        let nonce = XNonce::try_from(nonce).map_err(|_| failed())?;
        let payload = Payload {
            msg: encrypted,
            aad: id.as_bytes(),
        };
        let secret = self.0.decrypt(&nonce, payload).map_err(|_| failed())?;
        String::from_utf8(secret).map_err(|_| failed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_it_was_made_for_reads_a_secret() {
        let key = SecretKey::new(&"ab".repeat(32)).unwrap();
        let id = Uuid::now_v7();
        let stored = key.encrypt(id, "secret").unwrap();
        assert_eq!(key.decrypt(id, &stored).unwrap(), "secret");
        assert!(key.decrypt(Uuid::now_v7(), &stored).is_err());
        assert!(key.decrypt(id, &stored[..10]).is_err());
        let other = SecretKey::new(&"cd".repeat(32)).unwrap();
        assert!(other.decrypt(id, &stored).is_err());
        assert!(SecretKey::new("abcd").is_err());
        assert!(SecretKey::new(&"zz".repeat(32)).is_err());
    }
}

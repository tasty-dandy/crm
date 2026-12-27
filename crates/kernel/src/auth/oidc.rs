//! Exchanges with external OpenID Connect providers.
//!
//! Tenants declare any provider they like, so nothing here trusts one: only
//! public addresses are contacted, and answers are limited in time and size.

use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use chacha20poly1305::aead::{Aead, Generate, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use openidconnect::core::{CoreAuthenticationFlow, CoreClient, CoreProviderMetadata};
use openidconnect::reqwest::dns::{Addrs, Name, Resolve, Resolving};
use openidconnect::url::{Host, Url};
use openidconnect::{
    AsyncHttpClient, AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointMaybeSet,
    EndpointNotSet, EndpointSet, HttpClientError, HttpRequest, HttpResponse, IssuerUrl, Nonce,
    PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope, TokenResponse, http, reqwest,
};
use uuid::Uuid;

use super::site::GeneralAddress;
use crate::{Error, Result};

const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

/// Settings of the server. Providers themselves are declared by tenants.
pub struct OidcConfig {
    /// Address of the application, where providers send people back.
    pub public_url: String,
    /// 32 bytes in hexadecimal, encrypting the secrets of the providers.
    pub secret_key: String,
    /// Allows providers on the internal network, or on this machine. Any
    /// tenant administrator can then make the server contact them.
    pub allow_private_network: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum OidcConfigError {
    #[error("invalid public URL: https is required, except on this machine")]
    PublicUrl,
    #[error("invalid secret key: 64 hexadecimal characters are required")]
    SecretKey,
    #[error(transparent)]
    Http(#[from] reqwest::Error),
}

pub struct Oidc(Option<Service>);

pub(super) struct Service {
    public_url: Url,
    cipher: XChaCha20Poly1305,
    http: Http,
}

pub(super) struct Provider {
    pub id: Uuid,
    pub issuer: String,
    pub client_id: String,
    pub client_secret: String,
}

/// What must be remembered until the person comes back.
pub(super) struct Started {
    pub authorization_url: String,
    pub state: String,
    pub nonce: String,
    pub pkce_verifier: String,
}

pub(super) struct Identity {
    pub subject: String,
    pub name: Option<String>,
    /// Absent if the provider says that it did not check it.
    pub email: Option<String>,
}

type Client = CoreClient<
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointMaybeSet,
    EndpointMaybeSet,
>;

impl Oidc {
    /// Without external sign-in.
    pub fn disabled() -> Self {
        Self(None)
    }

    pub fn new(config: OidcConfig) -> std::result::Result<Self, OidcConfigError> {
        let public_url = Url::parse(&config.public_url)
            .ok()
            .filter(|url| url.scheme() == "https" || is_local_http(url))
            .filter(|url| url.query().is_none() && url.fragment().is_none())
            .ok_or(OidcConfigError::PublicUrl)?;
        let key = hex::decode(&config.secret_key).map_err(|_| OidcConfigError::SecretKey)?;
        let cipher =
            XChaCha20Poly1305::new_from_slice(&key).map_err(|_| OidcConfigError::SecretKey)?;
        let mut client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10));
        if !config.allow_private_network {
            // A proxy would resolve names itself, without our check.
            client = client.no_proxy().dns_resolver(Arc::new(PublicOnly));
        }
        Ok(Self(Some(Service {
            public_url,
            cipher,
            http: Http {
                client: client.build()?,
                allow_private_network: config.allow_private_network,
            },
        })))
    }

    pub(super) fn general_address(&self) -> Option<GeneralAddress<'_>> {
        self.0.as_ref().map(|service| GeneralAddress {
            url: &service.public_url,
            allow_private_network: service.http.allow_private_network,
        })
    }

    pub(super) fn service(&self) -> Result<&Service> {
        self.0.as_ref().ok_or_else(|| {
            Error::invalid("la connexion externe n'est pas configurée sur ce serveur")
        })
    }
}

impl Service {
    /// Each provider has its own return address. Otherwise a dishonest one
    /// could pass off an answer from another provider as its own.
    pub fn redirect_url(&self, provider_id: Uuid) -> String {
        let base = self.public_url.as_str().trim_end_matches('/');
        format!("{base}/connexion/{provider_id}")
    }

    /// The provider id is bound to the result: a secret copied to another
    /// provider cannot be decrypted.
    pub fn encrypt(&self, provider_id: Uuid, secret: &str) -> Result<Vec<u8>> {
        let nonce = XNonce::generate();
        let payload = Payload {
            msg: secret.as_bytes(),
            aad: provider_id.as_bytes(),
        };
        let encrypted = self
            .cipher
            .encrypt(&nonce, payload)
            .map_err(|_| Error::Internal("encryption failed".to_owned()))?;
        Ok([nonce.as_slice(), &encrypted].concat())
    }

    pub fn decrypt(&self, provider_id: Uuid, stored: &[u8]) -> Result<String> {
        let failed = || Error::Internal("provider secret unreadable: wrong key?".to_owned());
        let (nonce, encrypted) = stored.split_at_checked(24).ok_or_else(failed)?;
        let nonce = XNonce::try_from(nonce).map_err(|_| failed())?;
        let payload = Payload {
            msg: encrypted,
            aad: provider_id.as_bytes(),
        };
        let secret = self.cipher.decrypt(&nonce, payload).map_err(|_| failed())?;
        String::from_utf8(secret).map_err(|_| failed())
    }

    /// Checks that a provider answers at this address.
    pub async fn check_issuer(&self, issuer: &str) -> Result<()> {
        self.discover(issuer).await.map(drop).map_err(|error| {
            tracing::info!(?error, "OpenID Connect provider refused");
            Error::invalid("issuer : aucun service OpenID Connect ne répond à cette adresse")
        })
    }

    async fn discover(&self, issuer: &str) -> Result<CoreProviderMetadata> {
        let issuer = IssuerUrl::new(issuer.to_owned()).map_err(failed)?;
        CoreProviderMetadata::discover_async(issuer, &self.http)
            .await
            .map_err(failed)
    }

    async fn client(&self, provider: &Provider) -> Result<Client> {
        let metadata = self.discover(&provider.issuer).await?;
        // People are sent there: no `javascript:` address, for example.
        if !self.http.allows(metadata.authorization_endpoint().url()) {
            return Err(Error::IdentityProvider("unsafe address".to_owned()));
        }
        let redirect_url = RedirectUrl::new(self.redirect_url(provider.id)).map_err(failed)?;
        Ok(CoreClient::from_provider_metadata(
            metadata,
            ClientId::new(provider.client_id.clone()),
            Some(ClientSecret::new(provider.client_secret.clone())),
        )
        .set_redirect_uri(redirect_url))
    }

    pub async fn start(&self, provider: &Provider) -> Result<Started> {
        let (challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();
        let (url, state, nonce) = self
            .client(provider)
            .await?
            .authorize_url(
                CoreAuthenticationFlow::AuthorizationCode,
                CsrfToken::new_random,
                Nonce::new_random,
            )
            .add_scope(Scope::new("profile".to_owned()))
            .add_scope(Scope::new("email".to_owned()))
            .set_pkce_challenge(challenge)
            .url();
        Ok(Started {
            authorization_url: url.to_string(),
            state: state.into_secret(),
            nonce: nonce.secret().clone(),
            pkce_verifier: pkce_verifier.into_secret(),
        })
    }

    /// Exchanges the code received from the provider for a verified identity.
    pub async fn finish(
        &self,
        provider: &Provider,
        code: String,
        nonce: String,
        pkce_verifier: String,
    ) -> Result<Identity> {
        let client = self.client(provider).await?;
        let response = client
            .exchange_code(AuthorizationCode::new(code))
            .map_err(failed)?
            .set_pkce_verifier(PkceCodeVerifier::new(pkce_verifier))
            .request_async(&self.http)
            .await
            .map_err(failed)?;
        let id_token = response
            .id_token()
            .ok_or_else(|| Error::IdentityProvider("no ID token".to_owned()))?;
        // Checks the signature, issuer, audience, expiry and nonce.
        let claims = id_token
            .claims(&client.id_token_verifier(), &Nonce::new(nonce))
            .map_err(failed)?;
        Ok(Identity {
            subject: claims.subject().to_string(),
            name: claims
                .name()
                .and_then(|name| name.get(None))
                .map(|name| name.to_string()),
            email: claims
                .email()
                .filter(|_| claims.email_verified() != Some(false))
                .map(|email| email.to_string()),
        })
    }
}

fn failed(error: impl std::fmt::Debug) -> Error {
    Error::IdentityProvider(format!("{error:?}"))
}

fn is_local_http(url: &Url) -> bool {
    url.scheme() == "http"
        && match url.host() {
            Some(Host::Domain(name)) => name == "localhost",
            Some(Host::Ipv4(ip)) => ip.is_loopback(),
            Some(Host::Ipv6(ip)) => ip.is_loopback(),
            None => false,
        }
}

/// Checks every address before contacting it, including those that providers
/// give in their answers.
struct Http {
    client: reqwest::Client,
    allow_private_network: bool,
}

impl Http {
    fn allows(&self, url: &Url) -> bool {
        if self.allow_private_network {
            url.scheme() == "https" || is_local_http(url)
        } else {
            // Names are checked once resolved, but plain addresses never are.
            url.scheme() == "https" && matches!(url.host(), Some(Host::Domain(_)))
        }
    }

    async fn send(
        &self,
        request: HttpRequest,
    ) -> std::result::Result<HttpResponse, HttpClientError<reqwest::Error>> {
        let request: reqwest::Request = request.try_into().map_err(Box::new)?;
        if !self.allows(request.url()) {
            return Err(HttpClientError::Other("address not allowed".to_owned()));
        }
        let mut response = self.client.execute(request).await.map_err(Box::new)?;
        let mut builder = http::Response::builder().status(response.status());
        for (name, value) in response.headers() {
            builder = builder.header(name, value);
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(Box::new)? {
            if body.len() + chunk.len() > MAX_RESPONSE_BYTES {
                return Err(HttpClientError::Other("response too large".to_owned()));
            }
            body.extend_from_slice(&chunk);
        }
        builder.body(body).map_err(HttpClientError::Http)
    }
}

impl<'c> AsyncHttpClient<'c> for Http {
    type Error = HttpClientError<reqwest::Error>;
    type Future =
        Pin<Box<dyn Future<Output = std::result::Result<HttpResponse, Self::Error>> + Send + 'c>>;

    fn call(&'c self, request: HttpRequest) -> Self::Future {
        Box::pin(self.send(request))
    }
}

/// Resolves names to public addresses only. Checking here, on the addresses
/// that are really used, leaves no time to change them after the check.
pub(super) struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|address| is_public(address.ip()))
                .collect();
            if found.is_empty() {
                return Err("no public address".into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_documentation()
                || ip.is_multicast()
                || a == 0
                || a >= 240
                || (a == 100 && (64..128).contains(&b))
                || (a == 192 && b == 0 && c == 0)
                || (a == 198 && (b == 18 || b == 19)))
        }
        // Only 2000::/3 is public, minus documentation and the ranges that
        // wrap IPv4 addresses (Teredo, 6to4).
        IpAddr::V6(ip) => {
            let [a, b, ..] = ip.segments();
            (a & 0xe000) == 0x2000
                && !(a == 0x2001 && (b == 0x0db8 || b < 0x0200))
                && a != 0x2002
                && a != 0x3fff
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(allow_private_network: bool) -> Service {
        let config = OidcConfig {
            public_url: "https://crm.example.com/".to_owned(),
            secret_key: "ab".repeat(32),
            allow_private_network,
        };
        Oidc::new(config).unwrap().0.unwrap()
    }

    #[test]
    fn settings_are_checked() {
        for (public_url, secret_key) in [
            ("http://crm.example.com", "ab".repeat(32)),
            ("https://crm.example.com", "ab".repeat(16)),
            ("https://crm.example.com", "zz".repeat(32)),
        ] {
            let config = OidcConfig {
                public_url: public_url.to_owned(),
                secret_key,
                allow_private_network: false,
            };
            assert!(Oidc::new(config).is_err(), "{public_url}");
        }
    }

    #[test]
    fn secrets_belong_to_one_provider() {
        let service = service(false);
        let id = Uuid::now_v7();
        let stored = service.encrypt(id, "secret").unwrap();
        assert_eq!(service.decrypt(id, &stored).unwrap(), "secret");
        assert!(service.decrypt(Uuid::now_v7(), &stored).is_err());
        assert!(service.decrypt(id, &stored[..10]).is_err());
    }

    #[tokio::test]
    async fn internal_addresses_are_never_contacted() {
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "::ffff:10.0.0.1",
            "64:ff9b::a00:1",
            "2002:a00:1::",
            "fd00::1",
            "fe80::1",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "2606:4700::1111", "2001:4860:4860::8888"] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }

        let http = service(false).http;
        for url in [
            "https://127.0.0.1/",
            "https://0x7f.1/",
            "https://[::1]/",
            "http://example.com/",
            "http://localhost/",
            "file:///etc/passwd",
        ] {
            assert!(!http.allows(&Url::parse(url).unwrap()), "{url}");
        }
        // A name leading to this machine is only refused once resolved.
        let request = http::Request::get("https://localhost:1/").body(vec![]);
        let error = http.send(request.unwrap()).await.unwrap_err();
        assert!(
            format!("{error:?}").contains("no public address"),
            "{error:?}"
        );
    }
}

//! Exchanges with external OpenID Connect providers.
//!
//! Tenants declare any provider they like, so nothing here trusts one: see
//! [`crate::outside`].

use std::sync::OnceLock;
use std::time::Duration;

use openidconnect::core::{
    CoreAuthenticationFlow, CoreClient, CoreErrorResponseType, CoreProviderMetadata,
};
use openidconnect::url::Url;
use openidconnect::{
    AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointMaybeSet, EndpointNotSet,
    EndpointSet, IssuerUrl, Nonce, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl,
    RequestTokenError, Scope, TokenResponse, reqwest,
};
use uuid::Uuid;

use super::site::GeneralAddress;
use crate::outside::{Http, Limits, is_local_http};
use crate::secrets::SecretKey;
use crate::services::Caller;
use crate::{Error, Reason, Result};

/// Settings of the server. Providers themselves are declared by tenants.
pub struct OidcConfig {
    /// Address of the application, where providers send people back.
    pub public_url: String,
    /// Encrypts the secrets of the providers.
    pub secret_key: SecretKey,
    /// Allows providers on the internal network, or on this machine. Any
    /// tenant administrator can then make the server contact them.
    pub allow_private_network: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum OidcConfigError {
    #[error("invalid public URL: https is required, except on this machine")]
    PublicUrl,
    #[error(transparent)]
    Http(#[from] reqwest::Error),
}

pub struct Oidc {
    service: Option<Service>,
    caller: OnceLock<Caller>,
    /// Where names are translated, if it is not at the usual place.
    translator: Option<Url>,
    /// The same for the addresses.
    address_finder: Option<Url>,
    private_registries: bool,
}

pub(super) struct Service {
    public_url: Url,
    pub secret_key: SecretKey,
    http: Http,
}

pub(super) struct Provider {
    pub id: Uuid,
    pub name: String,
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

/// Why an answer of a provider gives no identity.
pub(super) enum Failure {
    /// It does not recognise the secret given to the CRM.
    Secret,
    Other(Error),
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self::Other(error)
    }
}

impl From<Failure> for Error {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Secret => Self::IdentityProvider("client secret refused".to_owned()),
            Failure::Other(error) => error,
        }
    }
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
        Self::with(None)
    }

    pub fn new(config: OidcConfig) -> std::result::Result<Self, OidcConfigError> {
        let public_url = Url::parse(&config.public_url)
            .ok()
            .filter(|url| url.scheme() == "https" || is_local_http(url))
            .filter(|url| url.query().is_none() && url.fragment().is_none())
            .ok_or(OidcConfigError::PublicUrl)?;
        let service = Service {
            public_url,
            secret_key: config.secret_key,
            http: Http::new(config.allow_private_network)?,
        };
        Ok(Self::with(Some(service)))
    }

    fn with(service: Option<Service>) -> Self {
        Self {
            service,
            caller: OnceLock::new(),
            translator: None,
            address_finder: None,
            private_registries: false,
        }
    }

    /// Reads registries of services that are on the internal network too.
    pub fn reading_private_registries(mut self, allowed: bool) -> Self {
        self.private_registries = allowed;
        self
    }

    /// Asks another site than DeepL for translations, such as one that stands in for it.
    pub fn translating_at(mut self, url: Url) -> Self {
        self.translator = Some(url);
        self
    }

    /// Asks this site for addresses. Without it, none is found: the tests ask nobody.
    pub fn finding_addresses_at(mut self, url: Url) -> Self {
        self.address_finder = Some(url);
        self
    }

    pub(crate) fn address_finder(&self) -> Option<&Url> {
        self.address_finder.as_ref()
    }

    pub(crate) fn translator(&self) -> Option<&Url> {
        self.translator.as_ref()
    }

    /// For whatever else tenants make the CRM contact, under the same rules.
    pub(crate) fn outside(&self) -> Result<Http> {
        match &self.service {
            Some(service) => Ok(service.http.clone()),
            None => Http::new(false).map_err(|error| Error::Internal(error.to_string())),
        }
    }

    /// What the modules call other sites with. Always the same one: whoever calls, the
    /// limits are those of the tenant.
    pub fn caller(&self) -> Caller {
        self.caller.get_or_init(|| Caller::new(self)).clone()
    }

    /// The same for the services that people wait for while they type.
    pub(crate) fn outside_services(&self) -> Result<Http> {
        let limits = Limits {
            time: Duration::from_secs(5),
            size: 512 * 1024,
        };
        let private =
            (self.service.as_ref()).is_some_and(|service| service.http.allow_private_network);
        Http::within(private, limits).map_err(|error| Error::Internal(error.to_string()))
    }

    /// The same for what works for a while before it answers.
    pub(crate) fn patient(&self) -> Result<Http> {
        let limits = Limits {
            time: Duration::from_secs(90),
            size: 1024 * 1024,
        };
        let private =
            (self.service.as_ref()).is_some_and(|service| service.http.allow_private_network);
        Http::within(private, limits).map_err(|error| Error::Internal(error.to_string()))
    }

    /// The same for what keeps the backups: large files, and slow lines.
    pub(crate) fn storage(&self) -> Result<Http> {
        let private =
            (self.service.as_ref()).is_some_and(|service| service.http.allow_private_network);
        Http::within(private, crate::backups::LIMITS)
            .map_err(|error| Error::Internal(error.to_string()))
    }

    /// The same for the registries of services: whoever administers the CRM names them, and
    /// only the setting of the server opens the internal network to them.
    pub(crate) fn registries(&self) -> Result<Http> {
        let limits = Limits {
            time: Duration::from_secs(30),
            size: 1024 * 1024,
        };
        Http::within(self.private_registries, limits)
            .map_err(|error| Error::Internal(error.to_string()))
    }

    pub(super) fn general_address(&self) -> Option<GeneralAddress<'_>> {
        self.service.as_ref().map(|service| GeneralAddress {
            url: &service.public_url,
            allow_private_network: service.http.allow_private_network,
        })
    }

    /// Where the links of e-mails lead. `None` if nobody told the server.
    pub(crate) fn general_origin(&self) -> Option<String> {
        let service = self.service.as_ref()?;
        Some(service.public_url.origin().ascii_serialization())
    }

    pub(super) fn service(&self) -> Result<&Service> {
        self.service
            .as_ref()
            .ok_or_else(|| Error::invalid(Reason::ProvidersDisabled))
    }
}

impl Service {
    /// Each provider has its own return address. Otherwise a dishonest one
    /// could pass off an answer from another provider as its own.
    pub fn redirect_url(&self, provider_id: Uuid) -> String {
        let base = self.public_url.as_str().trim_end_matches('/');
        format!("{base}/connexion/{provider_id}")
    }

    /// Checks that a provider answers at this address.
    pub async fn check_issuer(&self, issuer: &str) -> Result<()> {
        self.discover(issuer).await.map(drop).map_err(|error| {
            tracing::info!(?error, "OpenID Connect provider refused");
            Error::invalid(Reason::NoProviderThere).on("issuer")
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

    /// The address of the person, if known, saves them from typing it again.
    pub async fn start(&self, provider: &Provider, email: Option<String>) -> Result<Started> {
        let (challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();
        let client = self.client(provider).await?;
        let mut request = client
            .authorize_url(
                CoreAuthenticationFlow::AuthorizationCode,
                CsrfToken::new_random,
                Nonce::new_random,
            )
            .add_scope(Scope::new("profile".to_owned()))
            .add_scope(Scope::new("email".to_owned()))
            .set_pkce_challenge(challenge);
        if let Some(email) = email {
            request = request.add_extra_param("login_hint", email);
        }
        let (url, state, nonce) = request.url();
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
    ) -> std::result::Result<Identity, Failure> {
        let client = self.client(provider).await?;
        let response = client
            .exchange_code(AuthorizationCode::new(code))
            .map_err(failed)?
            .set_pkce_verifier(PkceCodeVerifier::new(pkce_verifier))
            .request_async(&self.http)
            .await
            .map_err(|error| match &error {
                RequestTokenError::ServerResponse(answer)
                    if *answer.error() == CoreErrorResponseType::InvalidClient =>
                {
                    Failure::Secret
                }
                _ => failed(error).into(),
            })?;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> SecretKey {
        SecretKey::new(&"ab".repeat(32)).unwrap()
    }

    #[test]
    fn settings_are_checked() {
        for public_url in ["http://crm.example.com", "https://crm.example.com/?a=b"] {
            let config = OidcConfig {
                public_url: public_url.to_owned(),
                secret_key: key(),
                allow_private_network: false,
            };
            assert!(Oidc::new(config).is_err(), "{public_url}");
        }
    }
}

//! Exchanges with external OpenID Connect providers.

use std::time::Duration;

use openidconnect::core::{CoreAuthenticationFlow, CoreClient, CoreProviderMetadata};
use openidconnect::{
    AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointMaybeSet, EndpointNotSet,
    EndpointSet, IssuerUrl, Nonce, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope,
    TokenResponse, reqwest,
};
use serde::Deserialize;

use crate::{Error, Result};

/// Providers trusted by whoever runs the server, for all tenants.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OidcConfig {
    /// Page of the application where providers send people back.
    pub redirect_url: String,
    pub providers: Vec<ProviderConfig>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderConfig {
    /// Short name used in the API.
    pub id: String,
    /// Name shown to people.
    pub name: String,
    pub issuer: String,
    pub client_id: String,
    pub client_secret: String,
}

#[derive(Debug, thiserror::Error)]
pub enum OidcConfigError {
    #[error("invalid URL {0:?}: https is required, except on this machine")]
    Url(String),
    #[error("provider {0:?} is declared twice")]
    Duplicate(String),
    #[error(transparent)]
    Http(#[from] reqwest::Error),
}

pub struct Oidc {
    redirect_url: Option<RedirectUrl>,
    providers: Vec<Provider>,
    http: reqwest::Client,
}

pub(super) struct Provider {
    pub id: String,
    pub name: String,
    pub issuer: IssuerUrl,
    client_id: ClientId,
    client_secret: ClientSecret,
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
    pub fn new(config: OidcConfig) -> std::result::Result<Self, OidcConfigError> {
        let mut providers: Vec<Provider> = Vec::with_capacity(config.providers.len());
        for provider in config.providers {
            if providers.iter().any(|other| other.id == provider.id) {
                return Err(OidcConfigError::Duplicate(provider.id));
            }
            let issuer = IssuerUrl::new(provider.issuer.clone())
                .ok()
                .filter(|issuer| is_safe(issuer.url()))
                .ok_or(OidcConfigError::Url(provider.issuer))?;
            providers.push(Provider {
                id: provider.id,
                name: provider.name,
                issuer,
                client_id: ClientId::new(provider.client_id),
                client_secret: ClientSecret::new(provider.client_secret),
            });
        }
        let redirect_url = if providers.is_empty() {
            None
        } else {
            let url = RedirectUrl::new(config.redirect_url.clone())
                .ok()
                .filter(|url| is_safe(url.url()))
                .ok_or(OidcConfigError::Url(config.redirect_url))?;
            Some(url)
        };
        Ok(Self {
            redirect_url,
            providers,
            http: reqwest::Client::builder()
                // Following redirects would let a provider reach internal
                // services through us.
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(10))
                .build()?,
        })
    }

    pub(super) fn providers(&self) -> &[Provider] {
        &self.providers
    }

    pub(super) fn provider(&self, id: &str) -> Result<&Provider> {
        self.providers
            .iter()
            .find(|provider| provider.id == id)
            .ok_or_else(|| Error::invalid("provider : service de connexion inconnu"))
    }

    async fn client(&self, provider: &Provider) -> Result<Client> {
        let metadata = CoreProviderMetadata::discover_async(provider.issuer.clone(), &self.http)
            .await
            .map_err(failed)?;
        let redirect_url = self
            .redirect_url
            .clone()
            .ok_or_else(|| Error::Internal("no redirect URL".to_owned()))?;
        Ok(CoreClient::from_provider_metadata(
            metadata,
            provider.client_id.clone(),
            Some(provider.client_secret.clone()),
        )
        .set_redirect_uri(redirect_url))
    }

    pub(super) async fn start(&self, provider: &Provider) -> Result<Started> {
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
    pub(super) async fn finish(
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
        })
    }
}

fn failed(error: impl std::fmt::Debug) -> Error {
    Error::IdentityProvider(format!("{error:?}"))
}

fn is_safe(url: &openidconnect::url::Url) -> bool {
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    url.scheme() == "https" || (url.scheme() == "http" && local)
}

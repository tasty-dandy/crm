//! Signing in with an external provider, played here by a local server.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use chrono::{TimeDelta, Utc};
use crm_kernel::auth::{self, OidcConfig, ProviderConfig};
use openidconnect::core::{
    CoreEdDsaPrivateSigningKey, CoreIdToken, CoreIdTokenClaims, CoreJsonWebKey, CoreJsonWebKeySet,
    CoreJwsSigningAlgorithm,
};
use openidconnect::url::Url;
use openidconnect::{
    Audience, EmptyAdditionalClaims, EndUserName, IssuerUrl, Nonce, PkceCodeChallenge,
    PkceCodeVerifier, PrivateSigningKey, StandardClaims, SubjectIdentifier,
};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, app_with};

/// What the provider remembers about a code it gave.
#[derive(Clone)]
struct Grant {
    subject: String,
    nonce: String,
    challenge: String,
    audience: String,
}

struct Provider {
    issuer: String,
    key: CoreEdDsaPrivateSigningKey,
    /// Published key: differs from `key` to simulate forged tokens.
    published: CoreJsonWebKey,
    grants: Mutex<HashMap<String, Grant>>,
}

fn random_key() -> CoreEdDsaPrivateSigningKey {
    // Fixed header of an Ed25519 key in PKCS#8, followed by the key itself.
    let mut der = vec![
        0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04,
        0x20,
    ];
    der.extend(rand::random::<[u8; 32]>());
    let label = "PRIVATE KEY";
    let pem = format!(
        "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
        BASE64_STANDARD.encode(der)
    );
    CoreEdDsaPrivateSigningKey::from_ed25519_pem(&pem, None).unwrap()
}

impl Provider {
    async fn start(forged: bool) -> Arc<Self> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let key = random_key();
        let provider = Arc::new(Self {
            issuer: format!("http://{}", listener.local_addr().unwrap()),
            published: if forged {
                random_key().as_verification_key()
            } else {
                key.as_verification_key()
            },
            key,
            grants: Mutex::default(),
        });
        let router = Router::new()
            .route("/.well-known/openid-configuration", get(discovery))
            .route("/jwks", get(jwks))
            .route("/token", post(token))
            .with_state(provider.clone());
        tokio::spawn(async move { axum::serve(listener, router).await });
        provider
    }

    fn config(&self) -> OidcConfig {
        OidcConfig {
            redirect_url: "https://crm.example.com/connexion".to_owned(),
            providers: vec![ProviderConfig {
                id: "test".to_owned(),
                name: "Test".to_owned(),
                issuer: self.issuer.clone(),
                client_id: "crm".to_owned(),
                client_secret: "secret".to_owned(),
            }],
        }
    }

    /// The person signs in at the provider and comes back with these values.
    fn authorize(&self, started: &Value, subject: &str) -> Value {
        let url = Url::parse(started["authorization_url"].as_str().unwrap()).unwrap();
        let query: HashMap<String, String> = url.query_pairs().into_owned().collect();
        assert_eq!(query["redirect_uri"], "https://crm.example.com/connexion");
        assert_eq!(query["code_challenge_method"], "S256");
        let code = format!("code-{}", rand::random::<u64>());
        let grant = Grant {
            subject: subject.to_owned(),
            nonce: query["nonce"].clone(),
            challenge: query["code_challenge"].clone(),
            audience: query["client_id"].clone(),
        };
        self.grants.lock().unwrap().insert(code.clone(), grant);
        json!({ "state": query["state"], "code": code, "flow_token": started["flow_token"] })
    }

    fn alter(&self, finish: &Value, change: impl FnOnce(&mut Grant)) {
        let mut grants = self.grants.lock().unwrap();
        change(grants.get_mut(finish["code"].as_str().unwrap()).unwrap());
    }
}

async fn discovery(State(provider): State<Arc<Provider>>) -> Json<Value> {
    let issuer = &provider.issuer;
    Json(json!({
        "issuer": issuer,
        "authorization_endpoint": format!("{issuer}/authorize"),
        "token_endpoint": format!("{issuer}/token"),
        "jwks_uri": format!("{issuer}/jwks"),
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["EdDSA"],
    }))
}

async fn jwks(State(provider): State<Arc<Provider>>) -> Json<CoreJsonWebKeySet> {
    Json(CoreJsonWebKeySet::new(vec![provider.published.clone()]))
}

async fn token(
    State(provider): State<Arc<Provider>>,
    Form(form): Form<HashMap<String, String>>,
) -> Json<Value> {
    let grant = provider
        .grants
        .lock()
        .unwrap()
        .remove(&form["code"])
        .unwrap();
    let verifier = PkceCodeVerifier::new(form["code_verifier"].clone());
    let challenge = PkceCodeChallenge::from_code_verifier_sha256(&verifier);
    assert_eq!(challenge.as_str(), grant.challenge);
    let name = EndUserName::new("Ada".to_owned());
    let claims = CoreIdTokenClaims::new(
        IssuerUrl::new(provider.issuer.clone()).unwrap(),
        vec![Audience::new(grant.audience)],
        Utc::now() + TimeDelta::minutes(5),
        Utc::now(),
        StandardClaims::new(SubjectIdentifier::new(grant.subject)).set_name(Some(name.into())),
        EmptyAdditionalClaims {},
    )
    .set_nonce(Some(Nonce::new(grant.nonce)));
    let algorithm = CoreJwsSigningAlgorithm::EdDsa;
    let id_token = CoreIdToken::new(claims, &provider.key, algorithm, None, None).unwrap();
    Json(json!({ "access_token": "a", "token_type": "Bearer", "id_token": id_token }))
}

fn guest(app: &Router) -> Client {
    Client {
        app: app.clone(),
        token: String::new(),
        tenant: None,
    }
}

const PROVIDER: &str = "test";

#[sqlx::test(migrations = false)]
async fn an_invitation_can_be_accepted_with_a_provider(pool: PgPool) {
    let provider = Provider::start(false).await;
    let app = app_with(&pool, provider.config()).await;
    let guest = guest(&app);
    assert_eq!(
        guest.get("/auth/providers").await.1,
        json!([{ "id": "test", "name": "Test" }])
    );

    // Unknown identity, without invitation.
    let start = json!({ "provider": PROVIDER });
    let started = guest.ok("POST", "/auth/oidc/start", start.clone()).await;
    let finish = provider.authorize(&started, "ada-1");
    assert_eq!(guest.status("POST", "/auth/oidc/finish", finish).await, 403);

    let tenant_id = auth::create_tenant(&pool, "Tenant").await.unwrap();
    let invitation = auth::invite_administrator(&pool, tenant_id, "ada@example.com")
        .await
        .unwrap();
    let with_invitation = json!({ "provider": PROVIDER, "invitation": invitation });
    let started = guest.ok("POST", "/auth/oidc/start", with_invitation).await;
    let finish = provider.authorize(&started, "ada-1");
    let session = guest.ok("POST", "/auth/oidc/finish", finish.clone()).await;
    assert_eq!(session["user"]["email"], "ada@example.com");
    assert_eq!(session["user"]["name"], "Ada");
    assert_eq!(session["tenants"][0]["id"], tenant_id.to_string());
    // The same answer cannot be used twice.
    assert_eq!(guest.status("POST", "/auth/oidc/finish", finish).await, 422);

    let started = guest.ok("POST", "/auth/oidc/start", start).await;
    let finish = provider.authorize(&started, "ada-1");
    let again = guest.ok("POST", "/auth/oidc/finish", finish).await;
    assert_eq!(again["user"], session["user"]);
}

#[sqlx::test(migrations = false)]
async fn an_existing_account_must_be_linked_by_its_owner(pool: PgPool) {
    let provider = Provider::start(false).await;
    let app = app_with(&pool, provider.config()).await;
    let guest = guest(&app);
    let password = "a long enough password";
    let mut invitations = Vec::new();
    for tenant in ["First", "Second"] {
        let id = auth::create_tenant(&pool, tenant).await.unwrap();
        let invitation = auth::invite_administrator(&pool, id, "ada@example.com").await;
        invitations.push(invitation.unwrap());
    }
    let accept = json!({ "token": invitations[0], "password": password, "name": "Ada" });
    let session = guest.ok("POST", "/auth/invitation", accept).await;

    // Holding an invitation for the address does not give its account.
    let start = json!({ "provider": PROVIDER, "invitation": invitations[1] });
    let started = guest.ok("POST", "/auth/oidc/start", start).await;
    let finish = provider.authorize(&started, "mallory");
    assert_eq!(guest.status("POST", "/auth/oidc/finish", finish).await, 409);

    let link = json!({ "provider": PROVIDER });
    let path = "/auth/oidc/link";
    assert_eq!(guest.status("POST", path, link.clone()).await, 401);
    let ada = Client {
        app: app.clone(),
        token: session["token"].as_str().unwrap().to_owned(),
        tenant: None,
    };
    let started = ada.ok("POST", path, link).await;
    let finish = provider.authorize(&started, "ada-1");
    guest.ok("POST", "/auth/oidc/finish", finish).await;

    let start = json!({ "provider": PROVIDER });
    let started = guest.ok("POST", "/auth/oidc/start", start).await;
    let finish = provider.authorize(&started, "ada-1");
    let linked = guest.ok("POST", "/auth/oidc/finish", finish).await;
    assert_eq!(linked["user"], session["user"]);
}

#[sqlx::test(migrations = false)]
async fn doubtful_answers_are_refused(pool: PgPool) {
    let provider = Provider::start(false).await;
    let app = app_with(&pool, provider.config()).await;
    let client = guest(&app);
    let start = json!({ "provider": PROVIDER });
    let begin = async || client.ok("POST", "/auth/oidc/start", start.clone()).await;
    let finish = async |body: Value| client.status("POST", "/auth/oidc/finish", body).await;

    // Someone else's browser cannot finish.
    let mut stolen = provider.authorize(&begin().await, "ada-1");
    stolen["flow_token"] = json!("flw_other");
    assert_eq!(finish(stolen).await, 422);

    let replayed = provider.authorize(&begin().await, "ada-1");
    provider.alter(&replayed, |grant| grant.nonce = "old".to_owned());
    assert_eq!(finish(replayed).await, 502);

    let misdirected = provider.authorize(&begin().await, "ada-1");
    provider.alter(&misdirected, |grant| grant.audience = "other".to_owned());
    assert_eq!(finish(misdirected).await, 502);

    let unknown = json!({ "provider": "nope" });
    let path = "/auth/oidc/start";
    assert_eq!(client.status("POST", path, unknown).await, 422);

    let forger = Provider::start(true).await;
    let client = guest(&app_with(&pool, forger.config()).await);
    let started = client.ok("POST", path, start.clone()).await;
    let forged = forger.authorize(&started, "ada-1");
    let status = client.status("POST", "/auth/oidc/finish", forged).await;
    assert_eq!(status, 502);
}

#[test]
fn providers_must_use_https() {
    let config = |issuer: &str| OidcConfig {
        redirect_url: "https://crm.example.com/connexion".to_owned(),
        providers: vec![ProviderConfig {
            id: "a".to_owned(),
            name: "A".to_owned(),
            issuer: issuer.to_owned(),
            client_id: "crm".to_owned(),
            client_secret: "secret".to_owned(),
        }],
    };
    assert!(auth::Oidc::new(config("http://accounts.example.com")).is_err());
    assert!(auth::Oidc::new(config("https://accounts.example.com")).is_ok());
}

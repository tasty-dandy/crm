//! Signing in with an external provider, played here by a local server.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use chrono::{TimeDelta, Utc};
use crm_kernel::Db;
use crm_kernel::auth::{self, Oidc, OidcConfig};
use crm_kernel::culture::Culture;
use openidconnect::core::{
    CoreEdDsaPrivateSigningKey, CoreIdToken, CoreIdTokenClaims, CoreJsonWebKey, CoreJsonWebKeySet,
    CoreJwsSigningAlgorithm,
};
use openidconnect::url::Url;
use openidconnect::{
    Audience, EmptyAdditionalClaims, EndUserEmail, EndUserName, IssuerUrl, Nonce,
    PkceCodeChallenge, PkceCodeVerifier, PrivateSigningKey, StandardClaims, SubjectIdentifier,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{Client, app_with, db, secret_key};

/// What the provider remembers about a code it gave.
#[derive(Clone)]
struct Grant {
    subject: String,
    email: Option<String>,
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

    /// The person signs in at the provider and comes back with these values.
    fn authorize(&self, started: &Value, subject: &str) -> Value {
        let url = Url::parse(started["authorization_url"].as_str().unwrap()).unwrap();
        let query: HashMap<String, String> = url.query_pairs().into_owned().collect();
        let provider_id = query["redirect_uri"]
            .strip_prefix("https://crm.example.com/connexion/")
            .unwrap();
        assert_eq!(query["code_challenge_method"], "S256");
        let code = format!("code-{}", rand::random::<u64>());
        let grant = Grant {
            subject: subject.to_owned(),
            email: None,
            nonce: query["nonce"].clone(),
            challenge: query["code_challenge"].clone(),
            audience: query["client_id"].clone(),
        };
        self.grants.lock().unwrap().insert(code.clone(), grant);
        json!({
            "provider_id": provider_id, "state": query["state"], "code": code,
            "flow_token": started["flow_token"],
        })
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
        StandardClaims::new(SubjectIdentifier::new(grant.subject))
            .set_name(Some(name.into()))
            .set_email(grant.email.map(EndUserEmail::new)),
        EmptyAdditionalClaims {},
    )
    .set_nonce(Some(Nonce::new(grant.nonce)));
    let algorithm = CoreJwsSigningAlgorithm::EdDsa;
    let id_token = CoreIdToken::new(claims, &provider.key, algorithm, None, None).unwrap();
    Json(json!({ "access_token": "a", "token_type": "Bearer", "id_token": id_token }))
}

const PASSWORD: &str = "a long enough password";
const FINISH: &str = "/auth/oidc/finish";

fn app(db: &Db) -> Router {
    let config = OidcConfig {
        public_url: "https://crm.example.com".to_owned(),
        secret_key: secret_key(),
        allow_private_network: true,
    };
    app_with(db, Oidc::new(config).unwrap())
}

fn guest(app: &Router) -> Client {
    Client {
        app: app.clone(),
        token: String::new(),
        tenant: None,
    }
}

fn signed_in(app: &Router, session: &Value, tenant: Uuid) -> Client {
    Client {
        app: app.clone(),
        token: session["token"].as_str().unwrap().to_owned(),
        tenant: Some(tenant.to_string()),
    }
}

/// A tenant with its provider.
struct Tenant {
    id: Uuid,
    provider_id: Value,
    /// Software with full access, declaring the provider.
    admin: Client,
}

async fn tenant(db: &Db, app: &Router, name: &str, provider: &Provider) -> Tenant {
    let id = auth::create_tenant(db, name, None, Culture::DEFAULT)
        .await
        .unwrap()
        .id;
    let mut admin = guest(app);
    admin.token = auth::create_token(db, id, "test").await.unwrap().secret;
    let created = admin
        .ok("POST", "/oidc-providers", declaration(&provider.issuer))
        .await;
    assert!(created.get("client_secret").is_none());
    let provider_id = created["id"].clone();
    assert_eq!(
        created["redirect_url"],
        format!(
            "https://crm.example.com/connexion/{}",
            provider_id.as_str().unwrap()
        )
    );
    Tenant {
        id,
        provider_id,
        admin,
    }
}

fn declaration(issuer: &str) -> Value {
    json!({ "name": "Test", "issuer": issuer, "client_id": "crm", "client_secret": "s3cret" })
}

impl Tenant {
    fn choice(&self) -> Value {
        json!({ "tenant_id": self.id, "provider_id": self.provider_id })
    }

    async fn invite(&self, db: &Db, email: &str) -> String {
        auth::invite_administrator(db, self.id, email)
            .await
            .unwrap()
    }

    /// Starts signing in, as a new visitor.
    async fn start(&self, invitation: Option<&str>) -> Value {
        let mut body = self.choice();
        body["invitation"] = json!(invitation);
        guest(&self.admin.app)
            .ok("POST", "/auth/oidc/start", body)
            .await
    }
}

#[sqlx::test(migrations = false)]
async fn an_invitation_can_be_accepted_with_a_provider(pool: PgPool) {
    let provider = Provider::start(false).await;
    let db = db(&pool).await;
    let app = app(&db);
    let guest = guest(&app);
    let tenant = tenant(&db, &app, "Tenant", &provider).await;
    assert_eq!(
        guest.get("/auth/tenants/tenant").await.1,
        json!({
            "id": tenant.id, "name": "Tenant", "slug": "tenant",
            "providers": [{ "id": tenant.provider_id, "name": "Test" }],
        })
    );

    // Unknown identity, without invitation.
    let finish = provider.authorize(&tenant.start(None).await, "ada-1");
    assert_eq!(guest.status("POST", FINISH, finish).await, 403);

    let invitation = tenant.invite(&db, "ada@example.com").await;
    let finish = provider.authorize(&tenant.start(Some(&invitation)).await, "ada-1");
    let session = guest.ok("POST", FINISH, finish.clone()).await;
    assert_eq!(session["user"]["email"], "ada@example.com");
    assert_eq!(session["user"]["name"], "Ada");
    assert_eq!(session["tenants"][0]["id"], tenant.id.to_string());
    // The same answer cannot be used twice.
    assert_eq!(guest.status("POST", FINISH, finish).await, 422);

    // The return page learns at which address the person started.
    let finish = provider.authorize(&tenant.start(None).await, "ada-1");
    let asked = json!({ "state": finish["state"] });
    let there = "/auth/oidc/return";
    let answer = guest.ok("POST", there, asked.clone()).await;
    assert_eq!(answer, json!({ "origin": null }));
    auth::set_host(&db, "example.com").await.unwrap();
    let answer = guest.ok("POST", there, asked).await;
    assert_eq!(answer, json!({ "origin": "https://tenant.example.com" }));
    let unknown = json!({ "state": "unknown" });
    assert_eq!(guest.status("POST", there, unknown).await, 422);
    let again = guest.ok("POST", FINISH, finish).await;
    assert_eq!(again["user"], session["user"]);

    // Once removed from the tenant, the identity no longer opens anything.
    let boss = tenant.invite(&db, "boss@example.com").await;
    let accept = json!({ "token": boss, "password": PASSWORD, "name": "Boss" });
    guest.ok("POST", "/auth/invitation", accept).await;
    let role = tenant.admin.get("/roles").await.1[0]["id"].clone();
    let path = format!("/users/{}", session["user"]["id"].as_str().unwrap());
    let removed = json!({ "role_id": role, "active": false });
    tenant.admin.ok("PUT", &path, removed).await;
    let finish = provider.authorize(&tenant.start(None).await, "ada-1");
    assert_eq!(guest.status("POST", FINISH, finish).await, 403);
}

#[sqlx::test(migrations = false)]
async fn a_provider_only_opens_its_tenant(pool: PgPool) {
    let provider = Provider::start(false).await;
    let db = db(&pool).await;
    let app = app(&db);
    let guest = guest(&app);
    let first = tenant(&db, &app, "First", &provider).await;
    let second = tenant(&db, &app, "Second", &provider).await;

    // Ada works with both, and signs in with a password.
    let mut session = Value::Null;
    for tenant in [&first, &second] {
        let token = tenant.invite(&db, "ada@example.com").await;
        let accept = json!({ "token": token, "password": PASSWORD, "name": "Ada" });
        session = guest.ok("POST", "/auth/invitation", accept).await;
    }
    assert_eq!(session["tenants"].as_array().unwrap().len(), 2);
    let ada = signed_in(&app, &session, first.id);

    let path = "/auth/oidc/link";
    assert_eq!(guest.status("POST", path, first.choice()).await, 401);
    let started = ada.ok("POST", path, first.choice()).await;
    let finish = provider.authorize(&started, "ada-1");
    let linked = guest.ok("POST", FINISH, finish).await;
    assert_eq!(linked, json!({ "linked": true }));

    let finish = provider.authorize(&first.start(None).await, "ada-1");
    let limited = guest.ok("POST", FINISH, finish).await;
    assert_eq!(limited["user"], session["user"]);
    assert_eq!(limited["tenants"].as_array().unwrap().len(), 1);
    let in_first = signed_in(&app, &limited, first.id);
    assert_eq!(in_first.status("GET", "/accounts", Value::Null).await, 200);
    let me = in_first.get("/auth/me").await.1;
    assert_eq!(me["tenants"].as_array().unwrap().len(), 1);
    // Nor does it lend a right on the whole CRM: its tenant chose the provider.
    auth::set_crm_administrator(&db, "ada@example.com", true)
        .await
        .unwrap();
    let customer = ada.customer().await;
    for (client, allowed, status) in [(&in_first, false, 403), (&ada, true, 200)] {
        let me = client.get("/auth/me").await.1;
        assert_eq!(me["administers_crm"], allowed);
        assert_eq!(me["customers"].is_array(), allowed);
        let third = json!({ "name": "Third", "customer_id": customer });
        assert_eq!(client.status("POST", "/auth/tenants", third).await, status);
    }
    // The first tenant's provider gives nothing at the second one.
    let in_second = signed_in(&app, &limited, second.id);
    assert_eq!(in_second.status("GET", "/accounts", Value::Null).await, 403);
    assert_eq!(in_second.status("POST", path, second.choice()).await, 403);
    let finish = provider.authorize(&second.start(None).await, "ada-1");
    assert_eq!(guest.status("POST", FINISH, finish).await, 403);
    let mut mixed = first.choice();
    mixed["provider_id"] = second.provider_id.clone();
    let start = "/auth/oidc/start";
    assert_eq!(guest.status("POST", start, mixed).await, 422);
    let mut foreign = first.choice();
    foreign["invitation"] = json!(second.invite(&db, "bob@example.com").await);
    assert_eq!(guest.status("POST", start, foreign).await, 422);

    // Turning the provider off closes the sessions it opened, not the others.
    let list = first.admin.get("/oidc-providers").await.1;
    assert!(!list.to_string().contains("s3cret"));
    let provider_path = format!("/oidc-providers/{}", list[0]["id"].as_str().unwrap());
    let off = json!({ "name": "Test", "client_id": "crm", "active": false });
    let refused = second.admin.status("PUT", &provider_path, off.clone());
    assert_eq!(refused.await, 404);
    first.admin.ok("PUT", &provider_path, off).await;
    assert_eq!(in_first.status("GET", "/accounts", Value::Null).await, 401);
    assert_eq!(ada.status("GET", "/accounts", Value::Null).await, 200);
    let choice = first.choice();
    assert_eq!(guest.status("POST", start, choice).await, 422);
}

#[sqlx::test(migrations = false)]
async fn an_invitation_does_not_give_the_account_of_someone_else(pool: PgPool) {
    let provider = Provider::start(false).await;
    let db = db(&pool).await;
    let app = app(&db);
    let guest = guest(&app);
    let first = tenant(&db, &app, "First", &provider).await;
    let second = tenant(&db, &app, "Second", &provider).await;

    // An account with a password: its owner must use it.
    let token = first.invite(&db, "ada@example.com").await;
    let accept = json!({ "token": token, "password": PASSWORD, "name": "Ada" });
    guest.ok("POST", "/auth/invitation", accept).await;
    let token = second.invite(&db, "ada@example.com").await;
    let finish = provider.authorize(&second.start(Some(&token)).await, "ada-1");
    provider.alter(&finish, |g| g.email = Some("ada@example.com".to_owned()));
    assert_eq!(guest.status("POST", FINISH, finish).await, 409);

    // An account without one: the address must be confirmed by the provider.
    let token = first.invite(&db, "bob@example.com").await;
    let finish = provider.authorize(&first.start(Some(&token)).await, "bob-1");
    let bob = guest.ok("POST", FINISH, finish).await;
    let token = second.invite(&db, "bob@example.com").await;
    let finish = provider.authorize(&second.start(Some(&token)).await, "mallory");
    provider.alter(&finish, |g| {
        g.email = Some("mallory@example.com".to_owned())
    });
    assert_eq!(guest.status("POST", FINISH, finish).await, 403);
    let finish = provider.authorize(&second.start(Some(&token)).await, "bob-2");
    provider.alter(&finish, |g| g.email = Some("Bob@example.com".to_owned()));
    let joined = guest.ok("POST", FINISH, finish).await;
    assert_eq!(joined["user"], bob["user"]);
    assert_eq!(joined["tenants"].as_array().unwrap().len(), 1);
    assert_eq!(joined["tenants"][0]["id"], second.id.to_string());
}

#[sqlx::test(migrations = false)]
async fn doubtful_answers_are_refused(pool: PgPool) {
    let provider = Provider::start(false).await;
    let db = db(&pool).await;
    let app = app(&db);
    let tenant_a = tenant(&db, &app, "Tenant", &provider).await;
    let client = guest(&app);
    let finish = async |body: Value| client.status("POST", FINISH, body).await;

    // Someone else's browser cannot finish.
    let mut stolen = provider.authorize(&tenant_a.start(None).await, "ada-1");
    stolen["flow_token"] = json!("flw_other");
    assert_eq!(finish(stolen).await, 422);

    // Nor can the return page of another provider.
    let other = tenant(&db, &app, "Other", &provider).await;
    let mut mixed_up = provider.authorize(&tenant_a.start(None).await, "ada-1");
    mixed_up["provider_id"] = other.provider_id.clone();
    assert_eq!(finish(mixed_up).await, 422);

    let replayed = provider.authorize(&tenant_a.start(None).await, "ada-1");
    provider.alter(&replayed, |grant| grant.nonce = "old".to_owned());
    assert_eq!(finish(replayed).await, 502);

    let misdirected = provider.authorize(&tenant_a.start(None).await, "ada-1");
    provider.alter(&misdirected, |grant| grant.audience = "other".to_owned());
    assert_eq!(finish(misdirected).await, 502);

    let forger = Provider::start(true).await;
    let forged_tenant = tenant(&db, &app, "Forged", &forger).await;
    let forged = forger.authorize(&forged_tenant.start(None).await, "ada-1");
    assert_eq!(finish(forged).await, 502);
}

#[sqlx::test(migrations = false)]
async fn only_administrators_declare_working_providers(pool: PgPool) {
    let provider = Provider::start(false).await;
    let db = db(&pool).await;
    let app = app(&db);
    let tenant = tenant(&db, &app, "Tenant", &provider).await;
    let admin = &tenant.admin;
    let path = "/oidc-providers";
    let same_name = declaration(&provider.issuer);
    assert_eq!(admin.status("POST", path, same_name).await, 409);
    for issuer in ["http://127.0.0.1:1", "http://example.com", "nope"] {
        assert_eq!(admin.status("POST", path, declaration(issuer)).await, 422);
    }

    let role = json!({ "name": "None", "permissions": [] });
    let role = admin.ok("POST", "/roles", role).await;
    let invite = json!({ "email": "bob@example.com", "role_id": role["id"] });
    let token = admin.ok("POST", "/users/invitations", invite).await["token"].clone();
    let accept = json!({ "token": token, "password": PASSWORD, "name": "Bob" });
    let session = guest(&app).ok("POST", "/auth/invitation", accept).await;
    let bob = signed_in(&app, &session, tenant.id);
    assert_eq!(bob.status("GET", path, Value::Null).await, 403);
    let body = declaration(&provider.issuer);
    assert_eq!(bob.status("POST", path, body).await, 403);

    // The secret is encrypted, and can be replaced.
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("SELECT set_config('app.tenant_id', $1, true)")
        .bind(tenant.id.to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
    let stored: Vec<u8> =
        sqlx::query_scalar("SELECT client_secret FROM system.oidc_provider_secrets")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    assert!(!stored.windows(6).any(|part| part == b"s3cret"));
    let one = format!("{path}/{}", tenant.provider_id.as_str().unwrap());
    let update =
        json!({ "name": "New", "client_id": "crm", "client_secret": "new", "active": true });
    assert_eq!(admin.ok("PUT", &one, update).await["name"], "New");
    provider.authorize(&tenant.start(None).await, "ada-1");
}

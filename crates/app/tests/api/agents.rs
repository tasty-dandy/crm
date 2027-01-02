//! Agents that a person connects by signing in, as Claude does.

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::Request;
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use crm_kernel::Db;
use crm_kernel::auth::{Oidc, OidcConfig};
use crm_kernel::services::Url;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{AssertSqlSafe, PgPool};
use tower::ServiceExt;
use uuid::Uuid;

use crate::access_profiles::{bob, input};
use crate::api_keys::{key, profile};
use crate::common::{Client, app_with, as_tenant, db, secret_key};
use crate::modules::{refusal, why};
use crate::objects::id;
use crate::users::tenant;

const SITE: &str = "https://crm.example.com";
const MCP: &str = "https://crm.example.com/api/v1/mcp";
const BACK: &str = "https://claude.ai/api/mcp/auth_callback";
const VERIFIER: &str = "a-secret-that-only-the-agent-has-0123456789";
const CONNECTIONS: &str = "/connections";
const PREVIEW: &str = "/auth/agents/preview";
const TENANTS: &str = "/auth/agents/tenants";
const AUTHORIZE: &str = "/agents/authorize";
const MINE: [&str; 3] = ["accounts.read", "contacts.read", "api.connect_agent"];

pub fn app(db: &Db) -> Router {
    let config = OidcConfig {
        public_url: SITE.to_owned(),
        secret_key: secret_key(),
        allow_private_network: true,
    };
    app_with(db, Oidc::new(config).unwrap())
}

/// Anyone, or the program that has this token.
fn with(app: &Router, token: &str) -> Client {
    Client {
        app: app.clone(),
        token: token.to_owned(),
        tenant: None,
    }
}

/// An agent that introduced itself.
pub async fn claude(app: &Router) -> Value {
    let told = json!({ "client_name": "Claude", "redirect_uris": [BACK],
        "token_endpoint_auth_method": "none", "scope": "anything" });
    let (status, client) = with(app, "").send("POST", "/oauth/register", told).await;
    assert_eq!(status, 201, "{client}");
    client
}

/// What it writes in the address where it sends the person.
fn request(client: &Value) -> Value {
    let challenge = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(VERIFIER));
    json!({ "response_type": "code", "client_id": client["client_id"], "redirect_uri": BACK,
            "state": "its state", "code_challenge": challenge,
            "code_challenge_method": "S256", "resource": MCP })
}

fn changed(mut request: Value, name: &str, value: Value) -> Value {
    request[name] = value;
    request
}

fn accepting(request: Value, profile: &Value) -> Value {
    json!({ "request": request, "access_profile_id": profile["id"] })
}

fn parameter(address: &Value, name: &str) -> Option<String> {
    let address = Url::parse(address.as_str().unwrap()).unwrap();
    let mut all = address.query_pairs();
    all.find(|(one, _)| one == name)
        .map(|(_, value)| value.into_owned())
}

/// The code that the agent gets once the person accepts.
async fn accepted(person: &Client, client: &Value, profile: &Value) -> String {
    let body = accepting(request(client), profile);
    let answer = person.ok("POST", AUTHORIZE, body).await;
    let address = &answer["address"];
    assert!(address.as_str().unwrap().starts_with(BACK), "{address}");
    assert_eq!(parameter(address, "state").unwrap(), "its state");
    assert_eq!(parameter(address, "iss").unwrap(), SITE);
    parameter(address, "code").unwrap()
}

/// Asks for tokens, as a form.
async fn ask(app: &Router, fields: &[(&str, &str)]) -> (u16, Value) {
    let mut form = Url::parse(SITE).unwrap();
    form.query_pairs_mut().extend_pairs(fields);
    let request = Request::post("/api/oauth/token")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(form.query().unwrap().to_owned()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.headers()["cache-control"], "no-store");
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

async fn exchange(app: &Router, client: &Value, code: &str) -> (u16, Value) {
    let client = client["client_id"].as_str().unwrap();
    let fields = [
        ("grant_type", "authorization_code"),
        ("client_id", client),
        ("code", code),
        ("redirect_uri", BACK),
        ("code_verifier", VERIFIER),
        ("resource", MCP),
    ];
    ask(app, &fields).await
}

async fn renew(app: &Router, client: &Value, tokens: &Value) -> (u16, Value) {
    let client = client["client_id"].as_str().unwrap();
    let fields = [
        ("grant_type", "refresh_token"),
        ("client_id", client),
        ("refresh_token", tokens["refresh_token"].as_str().unwrap()),
    ];
    ask(app, &fields).await
}

fn nothing(answer: &(u16, Value)) -> bool {
    answer.0 == 400 && answer.1["error"] == "invalid_grant"
}

/// Connects an agent from the beginning to the end.
pub async fn connected(person: &Client, client: &Value, profile: &Value) -> Value {
    let code = accepted(person, client, profile).await;
    let (status, tokens) = exchange(&person.app, client, &code).await;
    assert_eq!(status, 200, "{tokens}");
    assert_eq!(
        (&tokens["token_type"], &tokens["expires_in"]),
        (&json!("Bearer"), &json!(3600))
    );
    tokens
}

/// What a tool answers, and where an agent that is not let in is sent.
async fn call(
    app: &Router,
    tokens: &Value,
    tool: &str,
    arguments: Value,
) -> (u16, Value, Option<String>) {
    let token = tokens["access_token"].as_str().unwrap_or_default();
    let message = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": tool, "arguments": arguments } });
    let request = Request::post("/api/v1/mcp")
        .header("host", "crm.example.com")
        .header("authorization", format!("Bearer {token}"))
        .header("accept", "application/json, text/event-stream")
        .header("content-type", "application/json")
        .header("mcp-protocol-version", "2025-06-18")
        .body(Body::from(message.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status().as_u16();
    let told = response.headers().get("www-authenticate");
    let told = told.map(|told| told.to_str().unwrap().to_owned());
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let answer = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, answer, told)
}

pub async fn status(app: &Router, tokens: &Value) -> u16 {
    call(app, tokens, "list_views", json!({})).await.0
}

async fn in_system(pool: &PgPool, tenant: Uuid, query: &str) -> i64 {
    let mut tx = as_tenant(pool, tenant).await;
    let found = sqlx::query_scalar(AssertSqlSafe(query.to_owned()));
    let count = found.fetch_optional(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    count.unwrap_or_default()
}

/// As if this time had passed for its tokens.
async fn later(pool: &PgPool, tenant: Uuid, time: &str) {
    let query = format!(
        "UPDATE system.agent_tokens SET expires_at = expires_at - interval '{time}',
                replaced_at = replaced_at - interval '{time}'"
    );
    in_system(pool, tenant, &query).await;
}

#[sqlx::test(migrations = false)]
async fn an_agent_finds_where_to_sign_in(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (status, _, told) = call(&app, &Value::Null, "list_views", json!({})).await;
    let about = "/.well-known/oauth-protected-resource/api/v1/mcp";
    assert_eq!(status, 401);
    let expected = format!("Bearer resource_metadata=\"{SITE}{about}\"");
    assert_eq!(told, Some(expected));

    let read = async |path: &str| {
        let request = Request::get(path).body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), 200, "{path}");
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        serde_json::from_slice::<Value>(&bytes).unwrap()
    };
    let resource = read(about).await;
    assert_eq!(resource["resource"], MCP);
    assert_eq!(resource["authorization_servers"], json!([SITE]));
    assert_eq!(
        resource,
        read("/.well-known/oauth-protected-resource").await
    );
    let server = read("/.well-known/oauth-authorization-server").await;
    assert_eq!(server["issuer"], SITE);
    assert_eq!(
        server["authorization_endpoint"],
        format!("{SITE}/autoriser")
    );
    assert_eq!(server["token_endpoint"], format!("{SITE}/api/oauth/token"));
    assert_eq!(server["code_challenge_methods_supported"], json!(["S256"]));

    // Nobody would be sent there safely.
    let told = json!({ "client_name": "Evil", "redirect_uris": ["http://example.com/"] });
    let (status, answer) = with(&app, "").send("POST", "/oauth/register", told).await;
    assert_eq!(
        (status.as_u16(), &answer["error"]),
        (400, &json!("invalid_redirect_uri"))
    );
}

#[sqlx::test(migrations = false)]
async fn an_agent_works_within_the_profile_chosen(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (bob, _) = bob(&ada, &MINE).await;
    let account = json!({ "name": "Durand", "status": "customer" });
    ada.ok("POST", "/accounts", account).await;
    let only = profile(&bob, "Accounts", &["accounts.read"]).await;

    let client = claude(&app).await;
    let asked = with(&app, "").ok("POST", PREVIEW, request(&client)).await;
    assert_eq!(asked["name"], "Claude");
    assert_eq!(asked["returns_to"], "claude.ai");
    let refusal = &asked["refusal"];
    assert!(refusal.as_str().unwrap().starts_with(BACK));
    assert_eq!(parameter(refusal, "error").unwrap(), "access_denied");
    assert_eq!(parameter(refusal, "state").unwrap(), "its state");
    let tenants = bob.ok("GET", TENANTS, Value::Null).await;
    assert_eq!(tenants[0]["id"], json!(tenant_id));
    assert_eq!(tenants[0]["allowed"], true);

    // Nothing is there until the agent comes for it, and a code is good once.
    let code = accepted(&bob, &client, &only).await;
    assert_eq!(bob.ok("GET", CONNECTIONS, Value::Null).await, json!([]));
    let (status, tokens) = exchange(&app, &client, &code).await;
    assert_eq!(status, 200, "{tokens}");
    assert!(nothing(&exchange(&app, &client, &code).await));
    let shown = bob.ok("GET", CONNECTIONS, Value::Null).await;
    assert_eq!(shown.as_array().unwrap().len(), 1);
    assert_eq!(
        (&shown[0]["name"], &shown[0]["kind"]),
        (&json!("Claude"), &json!("agent"))
    );
    assert_eq!(shown[0]["access_profile"], "Accounts");

    let (_, views, _) = call(&app, &tokens, "list_views", json!({})).await;
    let views = &views["result"]["structuredContent"]["views"];
    assert_eq!(views.as_array().unwrap().len(), 1);
    let read = call(&app, &tokens, "read_view", json!({ "view": "accounts" })).await;
    assert!(read.1.to_string().contains("Durand"));
    // Its token is for nothing else, and the one that gets others opens nothing.
    let agent = with(&app, tokens["access_token"].as_str().unwrap());
    assert_eq!(agent.status("GET", "/v1/views", Value::Null).await, 401);
    assert_eq!(agent.status("GET", "/accounts", Value::Null).await, 401);
    let other = json!({ "access_token": tokens["refresh_token"] });
    assert_eq!(self::status(&app, &other).await, 401);

    // Once more: another connection, and the first one stays.
    let second = connected(&bob, &client, &only).await;
    let shown = bob.ok("GET", CONNECTIONS, Value::Null).await;
    assert_eq!(shown.as_array().unwrap().len(), 2);
    for tokens in [&tokens, &second] {
        assert_eq!(self::status(&app, tokens).await, 200);
    }
    // Nothing that opens is kept, nor told.
    let events = ada.ok("GET", "/events", Value::Null).await.to_string();
    assert!(events.contains("connection.created"));
    assert!(!events.contains(tokens["access_token"].as_str().unwrap()));
    let query = "SELECT count(*) FROM system.agent_tokens WHERE token_hash LIKE 'crm%'";
    assert_eq!(in_system(&pool, tenant_id, query).await, 0);
}

#[sqlx::test(migrations = false)]
async fn the_right_is_asked_for_in_the_tenant(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (bob, role) = bob(&ada, &MINE).await;
    let only = profile(&bob, "Accounts", &["accounts.read"]).await;
    let client = claude(&app).await;
    let tokens = connected(&bob, &client, &only).await;
    let waiting = accepted(&bob, &client, &only).await;

    let without = input("Bob", &["accounts.read", "api.create_key"]);
    ada.ok("PUT", &role, without).await;
    // Told why, for the agent not to ask for another sign-in.
    let (status, answer, told) = call(&app, &tokens, "list_views", json!({})).await;
    assert_eq!((status, told), (403, None));
    assert_eq!(answer["error"]["permission"], "api.connect_agent");
    let (renewed, tokens) = renew(&app, &client, &tokens).await;
    assert_eq!(renewed, 200);
    // What was accepted before does not work any more.
    assert!(nothing(&exchange(&app, &client, &waiting).await));
    let body = accepting(request(&client), &only);
    let answer = bob.send("POST", AUTHORIZE, body.clone()).await;
    assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
    let tenants = bob.ok("GET", TENANTS, Value::Null).await;
    assert_eq!(tenants[0]["allowed"], false);

    ada.ok("PUT", &role, input("Bob", &MINE)).await;
    assert_eq!(self::status(&app, &tokens).await, 200);

    // Nobody gives the access profile of someone else, and no program connects another.
    let of_ada = profile(&ada, "All", &["accounts.read"]).await;
    let other = accepting(request(&client), &of_ada);
    let answer = bob.send("POST", AUTHORIZE, other).await;
    let expected = refusal(422, "access_profile_id", "unknown_access_profile");
    assert_eq!(why(&answer), expected);
    let (program, _) = key(&ada, "Site", &of_ada).await;
    assert_eq!(program.status("POST", AUTHORIZE, body).await, 403);

    // Whoever leaves takes their agents with them.
    let me = bob.ok("GET", "/auth/me", Value::Null).await["user"]["id"].clone();
    let path = format!("/users/{}", me.as_str().unwrap());
    ada.ok("DELETE", &path, Value::Null).await;
    assert_eq!(self::status(&app, &tokens).await, 401);
    assert!(nothing(&renew(&app, &client, &tokens).await));
    let query = "SELECT count(*) FROM system.agent_tokens";
    assert_eq!(in_system(&pool, tenant_id, query).await, 0);
}

#[sqlx::test(migrations = false)]
async fn a_wrong_request_sends_nobody_anywhere(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let all = profile(&ada, "All", &["accounts.read"]).await;
    let client = claude(&app).await;
    for (name, value) in [
        ("client_id", json!(Uuid::now_v7())),
        ("client_id", json!("Claude")),
        ("client_id", Value::Null),
        ("redirect_uri", json!("https://example.com/")),
        ("redirect_uri", Value::Null),
        ("response_type", json!("token")),
        ("code_challenge", Value::Null),
        ("code_challenge", json!("short")),
        ("code_challenge_method", json!("plain")),
        ("resource", json!("https://example.com/api/v1/mcp")),
    ] {
        let wrong = changed(request(&client), name, value);
        let answer = with(&app, "").send("POST", PREVIEW, wrong.clone()).await;
        let expected = refusal(422, "-", "invalid_agent_request");
        assert_eq!(why(&answer), expected, "{name}");
        let answer = ada.send("POST", AUTHORIZE, accepting(wrong, &all)).await;
        assert_eq!(why(&answer), expected, "{name}");
    }

    // A code only works for the agent that asked, with its secret.
    let other = claude(&app).await;
    let code = accepted(&ada, &client, &all).await;
    assert!(nothing(&exchange(&app, &other, &code).await));
    let code = accepted(&ada, &client, &all).await;
    let fields = [
        ("grant_type", "authorization_code"),
        ("client_id", client["client_id"].as_str().unwrap()),
        ("code", &code),
        ("redirect_uri", BACK),
        ("code_verifier", "something else"),
    ];
    assert!(nothing(&ask(&app, &fields).await));
    assert!(nothing(&exchange(&app, &client, &code).await));
    assert_eq!(ada.ok("GET", CONNECTIONS, Value::Null).await, json!([]));
    let (status, answer) = ask(&app, &[("grant_type", "password")]).await;
    assert_eq!((status, &answer["error"]), (400, &json!("invalid_request")));
}

#[sqlx::test(migrations = false)]
async fn a_token_ends_and_gets_another_one(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let all = profile(&ada, "All", &["accounts.read"]).await;
    let client = claude(&app).await;
    let first = connected(&ada, &client, &all).await;
    later(&pool, tenant_id, "1 hour").await;
    let (status, _, told) = call(&app, &first, "list_views", json!({})).await;
    assert!(status == 401 && told.is_some());

    let other = claude(&app).await;
    assert!(nothing(&renew(&app, &other, &first).await));
    let (_, second) = renew(&app, &client, &first).await;
    assert_eq!(self::status(&app, &second).await, 200);
    // The answer may have been lost: asking again at once works too.
    let (_, third) = renew(&app, &client, &first).await;
    assert_eq!(self::status(&app, &third).await, 200);
    assert_eq!(
        ada.ok("GET", CONNECTIONS, Value::Null).await[0]["state"],
        "active"
    );

    // Later, someone else has it: nobody keeps anything.
    later(&pool, tenant_id, "2 minutes").await;
    assert!(nothing(&renew(&app, &client, &first).await));
    assert_eq!(self::status(&app, &third).await, 401);
    assert!(nothing(&renew(&app, &client, &third).await));
    assert_eq!(
        ada.ok("GET", CONNECTIONS, Value::Null).await[0]["state"],
        "cut"
    );

    // Cut off by the person: the same.
    let last = connected(&ada, &client, &all).await;
    let shown = ada.ok("GET", CONNECTIONS, Value::Null).await;
    let path = format!("{CONNECTIONS}/{}", id(&shown[0]));
    ada.ok("DELETE", &path, Value::Null).await;
    assert_eq!(self::status(&app, &last).await, 401);
    assert!(nothing(&renew(&app, &client, &last).await));
}

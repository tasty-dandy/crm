//! Names proposed in English: who gives the key of DeepL, and what goes there.

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use crm_kernel::Db;
use crm_kernel::auth::{self, Oidc, OidcConfig};
use crm_kernel::services::Url;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::common::{Client, app_with, db, secret_key};

const PASSWORD: &str = "a long enough password";
const SETTINGS: &str = "/auth/translation";
const TRANSLATION: &str = "/schemas/translation";
const KEY: &str = "the-key-of-the-crm:fx";

/// Stands in for DeepL, on this machine.
#[derive(Clone, Default)]
struct DeepL {
    /// The path and the body of each call with the right key.
    received: Arc<Mutex<Vec<(String, String)>>>,
    /// Answers this instead of a translation.
    refuses: Arc<Mutex<Option<StatusCode>>>,
    /// What it finds.
    finds: Arc<Mutex<String>>,
}

async fn answer(State(deepl): State<DeepL>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    if parts.headers["authorization"] != format!("DeepL-Auth-Key {KEY}") {
        return StatusCode::FORBIDDEN.into_response();
    }
    let body = axum::body::to_bytes(body, usize::MAX).await.unwrap();
    let call = format!("{} {}", parts.method, parts.uri.path());
    let body = String::from_utf8(body.to_vec()).unwrap();
    deepl.received.lock().unwrap().push((call.clone(), body));
    if let Some(status) = *deepl.refuses.lock().unwrap() {
        return status.into_response();
    }
    let text = deepl.finds.lock().unwrap().clone();
    axum::Json(match call.as_str() {
        "GET /v2/usage" => json!({ "character_count": 1200, "character_limit": 500_000 }),
        "POST /v2/translate" => {
            json!({ "translations": [{ "detected_source_language": "FR", "text": text }] })
        }
        _ => return StatusCode::NOT_FOUND.into_response(),
    })
    .into_response()
}

/// The CRM, its administrator in a tenant of their own, and what they ask DeepL.
async fn start(db: &Db) -> (DeepL, Client) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let deepl = DeepL::default();
    let site = Router::new().fallback(answer).with_state(deepl.clone());
    tokio::spawn(async move { axum::serve(listener, site).await });
    let config = OidcConfig {
        public_url: "https://crm.example.com".to_owned(),
        secret_key: secret_key(),
        allow_private_network: true,
    };
    let oidc = Oidc::new(config).unwrap();
    let app = app_with(db, oidc.translating_at(Url::parse(&url).unwrap()));
    let mut ada = Client {
        app,
        token: String::new(),
        tenant: None,
    };
    let account = json!({ "name": "Ada", "email": "ada@example.com", "password": PASSWORD });
    let session = ada.ok("POST", "/auth/setup", account).await;
    ada.token = session["token"].as_str().unwrap().to_owned();
    let profile = ada.create_tenant(json!({ "name": "Norélia" })).await;
    ada.tenant = Some(profile["tenants"][0]["id"].as_str().unwrap().to_owned());
    (deepl, ada)
}

fn name(name: &str) -> Value {
    json!({ "name": name, "from": "fr", "to": "en" })
}

#[sqlx::test(migrations = false)]
async fn the_key_is_kept_once_it_works_and_never_shown(pool: PgPool) {
    let db = db(&pool).await;
    let (deepl, ada) = start(&db).await;
    let nothing = json!({ "key_at": null, "usage": null, "failure": null });
    assert_eq!(ada.get(SETTINGS).await.1, nothing);

    for (key, status, reason) in [
        (" ", 422, "required"),
        ("another", 409, "service_key_refused"),
    ] {
        let (found, body) = ada.send("PUT", SETTINGS, json!({ "key": key })).await;
        assert_eq!(found, status, "{body}");
        assert_eq!(body["error"]["field"], "key");
        assert_eq!(body["error"]["reason"], reason);
    }
    assert_eq!(ada.get(SETTINGS).await.1, nothing);

    let given = ada.ok("PUT", SETTINGS, json!({ "key": KEY })).await;
    assert_eq!(given["usage"], json!({ "used": 1200, "limit": 500_000 }));
    assert_eq!(ada.get(SETTINGS).await.1, given);
    assert!(!given.to_string().contains(KEY));
    let kept: Vec<u8> = sqlx::query_scalar("SELECT access_key FROM system.translation")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!String::from_utf8_lossy(&kept).contains("the-key"));

    // What goes wrong later is told here.
    *deepl.refuses.lock().unwrap() = Some(StatusCode::SERVICE_UNAVAILABLE);
    let (_, failing) = ada.get(SETTINGS).await;
    let refused = json!({ "reason": "service_refuses", "status": 503 });
    assert_eq!(failing["failure"], refused);
    assert_eq!(failing["key_at"], given["key_at"]);

    // Only for whoever administers the CRM, not a tenant.
    let tenant = ada.tenant.as_ref().unwrap().parse().unwrap();
    let token = auth::invite_administrator(&db, tenant, "bob@example.com");
    let invited = json!({ "token": token.await.unwrap(), "name": "Bob", "password": PASSWORD });
    let session = ada.ok("POST", "/auth/invitation", invited).await;
    let bob = Client {
        app: ada.app.clone(),
        token: session["token"].as_str().unwrap().to_owned(),
        tenant: None,
    };
    assert_eq!(bob.get(SETTINGS).await.0, StatusCode::FORBIDDEN);
    for (method, body) in [("PUT", json!({ "key": KEY })), ("DELETE", Value::Null)] {
        let (status, _) = bob.send(method, SETTINGS, body).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }

    ada.send("DELETE", SETTINGS, Value::Null).await;
    assert_eq!(ada.get(SETTINGS).await.1, nothing);
}

#[sqlx::test(migrations = false)]
async fn a_name_is_proposed_in_another_language(pool: PgPool) {
    let db = db(&pool).await;
    let (deepl, ada) = start(&db).await;
    // Without a key, nothing is proposed, and nothing fails.
    let found = ada.ok("POST", TRANSLATION, name("Opportunité")).await;
    assert_eq!(found, json!({ "name": null }));
    assert!(deepl.received.lock().unwrap().is_empty());

    ada.ok("PUT", SETTINGS, json!({ "key": KEY })).await;
    *deepl.finds.lock().unwrap() = " Opportunity ".to_owned();
    let found = ada.ok("POST", TRANSLATION, name(" Opportunité ")).await;
    assert_eq!(found, json!({ "name": "Opportunity" }));
    let (call, body) = deepl.received.lock().unwrap().last().unwrap().clone();
    assert_eq!(call, "POST /v2/translate");
    let mut body: Value = serde_json::from_str(&body).unwrap();
    // The same for all: nothing of the tenant is there.
    assert!(body["context"].take().as_str().unwrap().contains("CRM"));
    let sent = json!({
        "text": ["Opportunité"], "source_lang": "FR", "target_lang": "EN-US", "context": null,
    });
    assert_eq!(body, sent);

    // The other way round too.
    let french = json!({ "name": "Opportunity", "from": "en", "to": "fr" });
    ada.ok("POST", TRANSLATION, french).await;
    let (_, body) = deepl.received.lock().unwrap().last().unwrap().clone();
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        (&body["source_lang"], &body["target_lang"]),
        (&json!("EN"), &json!("FR"))
    );

    // Those already in this language stay as they are, here.
    let calls = deepl.received.lock().unwrap().len();
    let english = json!({ "name": "Deal", "from": "en", "to": "en" });
    let found = ada.ok("POST", TRANSLATION, english).await;
    assert_eq!(found["name"], "Deal");
    for wrong in [name(" "), name(&"a".repeat(256))] {
        let (status, _) = ada.send("POST", TRANSLATION, wrong).await;
        assert_eq!(status, 422);
    }
    assert_eq!(deepl.received.lock().unwrap().len(), calls);

    // The screens then leave the name to be typed.
    *deepl.finds.lock().unwrap() = String::new();
    let (status, body) = ada.send("POST", TRANSLATION, name("Devis")).await;
    assert_eq!(
        (status.as_u16(), &body["error"]["reason"]),
        (409, &json!("service_unreadable"))
    );
    *deepl.refuses.lock().unwrap() = Some(StatusCode::from_u16(456).unwrap());
    let (status, body) = ada.send("POST", TRANSLATION, name("Devis")).await;
    assert_eq!(
        (status.as_u16(), &body["error"]["status"]),
        (409, &json!(456))
    );
}

#[sqlx::test(migrations = false)]
async fn only_those_who_build_ask_for_a_name(pool: PgPool) {
    let db = db(&pool).await;
    let (_, owner) = start(&db).await;
    let profile = owner.profile("Lecture", &["accounts.read"]).await;
    let reader = join_as(&owner, "reader", &profile["role_id"]).await;
    let (status, _) = reader.send("POST", TRANSLATION, name("Devis")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

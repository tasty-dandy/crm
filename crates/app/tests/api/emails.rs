//! The e-mails of the CRM: who links Listmonk, what leaves, and what opens with it.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use crm_kernel::Db;
use crm_kernel::auth::{self, Oidc, OidcConfig};
use crm_kernel::emails::send_emails;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

use crate::codes::{activate, login, reason, shown};
use crate::common::{Client, app_with, db, secret_key};

const PASSWORD: &str = "a long enough password";
const MAILER: &str = "/auth/mailer";
const KEY: &str = "the-key-of-listmonk";

/// Stands in for Listmonk, on this machine.
#[derive(Clone, Default)]
struct Listmonk {
    templates: Arc<Mutex<Vec<Value>>>,
    /// The bodies of those that were sent.
    sent: Arc<Mutex<Vec<Value>>>,
    fails: Arc<Mutex<bool>>,
}

async fn answer(State(listmonk): State<Listmonk>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    if parts.headers["authorization"] != format!("token crm:{KEY}") {
        return StatusCode::FORBIDDEN.into_response();
    }
    if *listmonk.fails.lock().unwrap() {
        return StatusCode::BAD_GATEWAY.into_response();
    }
    let body = axum::body::to_bytes(body, usize::MAX).await.unwrap();
    let mut body: Value = serde_json::from_slice(&body).unwrap_or_default();
    let mut templates = listmonk.templates.lock().unwrap();
    let call = format!("{} {}", parts.method, parts.uri.path());
    let data = match call.as_str() {
        "GET /api/templates" => json!(*templates),
        "POST /api/templates" => {
            body["id"] = json!(templates.len() + 7);
            templates.push(body.clone());
            body
        }
        "PUT /api/templates/7" => {
            body["id"] = json!(7);
            templates[0] = body.clone();
            body
        }
        "POST /api/tx" => {
            listmonk.sent.lock().unwrap().push(body);
            json!(true)
        }
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    axum::Json(json!({ "data": data })).into_response()
}

struct Site {
    db: Db,
    oidc: Arc<Oidc>,
    listmonk: Listmonk,
    address: String,
    /// Administers the CRM, and a tenant of their own.
    ada: Client,
}

impl Site {
    async fn start(pool: &PgPool) -> Self {
        let db = db(pool).await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let listmonk = Listmonk::default();
        let site = Router::new().fallback(answer).with_state(listmonk.clone());
        tokio::spawn(async move { axum::serve(listener, site).await });
        let oidc = || {
            Oidc::new(OidcConfig {
                public_url: "https://crm.example.com".to_owned(),
                secret_key: secret_key(),
                allow_private_network: true,
            })
            .unwrap()
        };
        let mut ada = Client {
            app: app_with(&db, oidc()),
            token: String::new(),
            tenant: None,
        };
        let account = json!({ "name": "Ada", "email": "ada@example.com", "password": PASSWORD });
        let session = ada.ok("POST", "/auth/setup", account).await;
        ada.token = session["token"].as_str().unwrap().to_owned();
        let profile = ada.create_tenant(json!({ "name": "Norélia" })).await;
        ada.tenant = Some(profile["tenants"][0]["id"].as_str().unwrap().to_owned());
        let oidc = Arc::new(oidc());
        Self {
            db,
            oidc,
            listmonk,
            address,
            ada,
        }
    }

    fn mailer(&self) -> Value {
        json!({
            "address": self.address, "api_user": "crm", "key": KEY,
            "sender_name": "CRM", "sender_email": "no-reply@example.com",
        })
    }

    async fn linked(pool: &PgPool) -> Self {
        let site = Self::start(pool).await;
        site.ada.ok("PUT", MAILER, site.mailer()).await;
        site
    }

    /// Sends what waits. Returns all those that left since the last time.
    async fn send(&self) -> Vec<Value> {
        send_emails(&self.db, &self.oidc).await.unwrap();
        std::mem::take(&mut *self.listmonk.sent.lock().unwrap())
    }

    /// The same for an e-mail that is queued after the answer.
    async fn soon(&self) -> Value {
        for _ in 0..100 {
            if let Some(email) = self.send().await.pop() {
                return email;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("no e-mail");
    }

    async fn profile_id(&self) -> Value {
        let profiles = self.ada.get("/profiles").await.1;
        let usual = |one: &&Value| one["builtin"] == "default";
        profiles.as_array().unwrap().iter().find(usual).unwrap()["id"].clone()
    }

    async fn invite(&self, email: &str) -> Value {
        let body = json!({ "email": email, "profile_id": self.profile_id().await });
        self.ada.ok("POST", "/users/invitations", body).await
    }

    fn someone(&self) -> Client {
        Client {
            app: self.ada.app.clone(),
            token: String::new(),
            tenant: None,
        }
    }

    async fn ask_password(&self, email: &str, slug: Option<&str>) -> u16 {
        let body = json!({ "email": email, "language": "fr", "slug": slug });
        let path = "/auth/password/forgotten";
        self.someone().status("POST", path, body).await
    }
}

fn html(email: &Value) -> &str {
    email["data"]["html"].as_str().unwrap()
}

/// What comes after « # » in the link of an e-mail.
fn token(email: &Value, page: &str) -> String {
    let start = format!("https://crm.example.com/{page}#");
    let (_, rest) = html(email).split_once(&start).expect("a link");
    rest.split('"').next().unwrap().to_owned()
}

#[sqlx::test(migrations = false)]
async fn listmonk_is_linked_once_it_answers(pool: PgPool) {
    let site = Site::start(&pool).await;
    let ada = &site.ada;
    let nothing = json!({ "mailer": null, "has_address": true, "unsent": [] });
    assert_eq!(ada.get(MAILER).await.1, nothing);
    assert_eq!(ada.get("/auth/site").await.1["sends_emails"], false);

    for (field, value, status, at, reason) in [
        ("key", json!("another"), 409, "key", "service_key_refused"),
        ("key", json!(null), 422, "key", "required"),
        (
            "address",
            json!("http://127.0.0.1:1"),
            409,
            "address",
            "service_silent",
        ),
        (
            "address",
            json!("ftp://a.example"),
            422,
            "address",
            "invalid_address",
        ),
        (
            "sender_email",
            json!("nobody"),
            422,
            "sender_email",
            "invalid_email",
        ),
    ] {
        let mut wrong = site.mailer();
        wrong[field] = value;
        let (found, body) = ada.send("PUT", MAILER, wrong).await;
        assert_eq!(found, status, "{body}");
        assert_eq!(body["error"]["field"], at);
        assert_eq!(body["error"]["reason"], reason);
    }
    assert_eq!(ada.get(MAILER).await.1, nothing);

    let linked = ada.ok("PUT", MAILER, site.mailer()).await;
    assert!(!linked.to_string().contains(KEY));
    assert_eq!(linked["mailer"]["sender_email"], "no-reply@example.com");
    assert_eq!(ada.get("/auth/site").await.1["sends_emails"], true);
    let kept: Vec<u8> = sqlx::query_scalar("SELECT access_key FROM system.mailer")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!String::from_utf8_lossy(&kept).contains(KEY));

    // The same template again, and the same key as long as it goes to the same place.
    let mut renamed = site.mailer();
    renamed["key"] = Value::Null;
    renamed["sender_name"] = json!("Norélia");
    ada.ok("PUT", MAILER, renamed.clone()).await;
    assert_eq!(site.listmonk.templates.lock().unwrap().len(), 1);
    renamed["address"] = json!("http://localhost:1");
    let (status, body) = ada.send("PUT", MAILER, renamed).await;
    assert_eq!(
        (status.as_u16(), &body["error"]["field"]),
        (422, &json!("key"))
    );

    // A trial only goes to whoever asks.
    let trial = format!("{MAILER}/trial");
    let tried = ada.ok("POST", &trial, json!({ "language": "fr" })).await;
    assert!(tried["mailer"]["tried_at"].is_string());
    let sent = std::mem::take(&mut *site.listmonk.sent.lock().unwrap());
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["subscriber_emails"], json!(["ada@example.com"]));
    assert_eq!(sent[0]["subscriber_mode"], "external");
    assert_eq!(sent[0]["template_id"], 7);
    assert_eq!(sent[0]["from_email"], "\"Norélia\" <no-reply@example.com>");

    // Only for whoever administers the CRM.
    let bob = json!({ "name": "Bob", "email": "bob@example.com", "password": PASSWORD });
    let session = ada.ok("POST", "/auth/sign-up", bob).await;
    let bob = Client {
        token: session["token"].as_str().unwrap().to_owned(),
        ..site.someone()
    };
    for (method, path) in [
        ("GET", MAILER),
        ("PUT", MAILER),
        ("DELETE", MAILER),
        ("POST", trial.as_str()),
        ("POST", "/auth/mailer/unsent/retry"),
    ] {
        let mut body = site.mailer();
        if path == trial {
            body = json!({ "language": "fr" });
        }
        assert_eq!(bob.status(method, path, body).await, 403, "{method} {path}");
    }

    ada.send("DELETE", MAILER, Value::Null).await;
    assert_eq!(ada.get(MAILER).await.1, nothing);
}

#[sqlx::test(migrations = false)]
async fn a_company_puts_its_e_mails_in_its_own_words(pool: PgPool) {
    let site = Site::linked(&pool).await;
    let ada = &site.ada;
    let cultures = json!({ "culture": "fr-FR", "cultures": ["fr-FR", "en-GB"] });
    ada.ok("PUT", "/tenant/cultures", cultures).await;
    let emails = ada.get("/emails").await.1;
    assert_eq!(emails["languages"], json!(["fr", "en"]));
    assert_eq!(emails["messages"][0]["message"], "invitation");
    assert!(emails["messages"][0]["texts"][0]["own"].is_null());

    let draft = json!({
        "subject": "Bienvenue chez {company}",
        "body": "Bonjour <b>vous</b>,\n\n{inviter} vous attend.",
        "button": "Entrer",
    });
    let french = "/emails/invitation/fr";
    let changed = ada.ok("PUT", french, draft.clone()).await;
    assert_eq!(changed["messages"][0]["texts"][0]["own"], draft);
    assert!(changed["messages"][0]["texts"][1]["own"].is_null());
    let pixel = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let look = json!({ "logo": "replace", "color": "#1B7A43", "content": pixel });
    let look = ada.ok("PUT", "/emails/look", look).await;
    let logo = look["look"]["logo"].as_str().unwrap().to_owned();
    assert_eq!(look["look"]["color"], "#1b7a43");

    let trial = json!({ "message": "invitation", "language": "fr", "draft": draft });
    let preview = ada.ok("POST", "/emails/preview", trial.clone()).await;
    assert_eq!(preview["subject"], "Bienvenue chez Norélia");
    assert_eq!(
        preview["paragraphs"],
        json!([["Bonjour <b>vous</b>,"], ["Ada vous attend."]])
    );
    let sent = ada.ok("POST", "/emails/trial", trial).await;
    assert_eq!(sent["to"], "ada@example.com");
    assert_eq!(site.listmonk.sent.lock().unwrap().drain(..).len(), 1);

    site.invite("bob@example.com").await;
    let sent = site.send().await;
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["data"]["subject"], "Bienvenue chez Norélia");
    let page = html(&sent[0]);
    assert!(page.contains("Bonjour &lt;b&gt;vous&lt;/b&gt;,"), "{page}");
    assert!(page.contains("background:#1b7a43"));
    assert!(page.contains(&format!("https://crm.example.com{logo}")));
    assert!(page.contains("Envoyé par le CRM pour Norélia."));

    // Whoever reads it sees the picture, without signing in.
    let request = axum::http::Request::get(&logo)
        .body(axum::body::Body::empty())
        .unwrap();
    let picture = ada.app.clone().oneshot(request).await.unwrap();
    assert_eq!(picture.status(), 200);
    assert_eq!(picture.headers()["content-type"], "image/png");
    assert_eq!(picture.headers()["x-content-type-options"], "nosniff");

    // English, and the other companies, keep the text of the CRM.
    let body = json!({
        "email": "carl@example.com", "profile_id": site.profile_id().await, "language": "en",
    });
    ada.ok("POST", "/users/invitations", body).await;
    let sent = site.send().await;
    assert_eq!(sent[0]["data"]["subject"], "Ada invites you to Norélia");
    let other = ada.create_tenant(json!({ "name": "Autre" })).await;
    let tenants = other["tenants"].as_array().unwrap();
    let other = tenants.iter().find(|one| one["name"] == "Autre").unwrap();
    let there = Client {
        token: ada.token.clone(),
        tenant: Some(other["id"].as_str().unwrap().to_owned()),
        ..site.someone()
    };
    let emails = there.get("/emails").await.1;
    assert!(emails["messages"][0]["texts"][0]["own"].is_null());
    assert!(emails["look"]["logo"].is_null());

    for (path, body, field) in [
        ("/emails/invitation/es", draft.clone(), "language"),
        (
            french,
            json!({ "subject": "a", "body": " ", "button": "b" }),
            "body",
        ),
        (
            "/emails/look",
            json!({ "logo": "keep", "color": "red" }),
            "color",
        ),
        (
            "/emails/look",
            json!({ "logo": "replace", "color": "#1b7a43", "content": "PHN2Zz4=" }),
            "logo",
        ),
    ] {
        let (status, body) = ada.send("PUT", path, body).await;
        assert_eq!(
            (status.as_u16(), &body["error"]["field"]),
            (422, &json!(field))
        );
    }
    let path = "/emails/customer_invitation/fr";
    assert_eq!(ada.status("PUT", path, draft.clone()).await, 404);

    // Back to the text of the CRM.
    let back = ada.ok("DELETE", french, Value::Null).await;
    assert!(back["messages"][0]["texts"][0]["own"].is_null());

    // A member who does not administer the company changes nothing.
    ada.send("DELETE", MAILER, Value::Null).await;
    let role = ada.profile("Lecture", &["accounts.read"]).await;
    let reader = crate::backups::join_as(ada, "reader", &role["role_id"]).await;
    assert_eq!(reader.status("PUT", french, draft).await, 403);
    assert_eq!(reader.get("/emails").await.0, 403);
}

#[sqlx::test(migrations = false)]
async fn an_invitation_leaves_by_itself(pool: PgPool) {
    let site = Site::start(&pool).await;
    let ada = &site.ada;
    // Without Listmonk, the link is handed over.
    let by_hand = site.invite("zoe@example.com").await;
    assert!(by_hand["token"].is_string());
    assert!(site.send().await.is_empty());

    ada.ok("PUT", MAILER, site.mailer()).await;
    let invited = site.invite("Bob@example.com").await;
    assert!(invited["token"].is_null());
    let pending = async || {
        let all = ada.get("/users/invitations").await.1;
        let all = all.as_array().unwrap().clone();
        all.into_iter().find(|one| one["id"] == invited["id"])
    };
    assert_eq!(pending().await.unwrap()["sending"]["state"], "waiting");
    let kept: Vec<u8> = sqlx::query_scalar("SELECT content FROM system.emails")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!String::from_utf8_lossy(&kept).contains("invitation#"));
    let sent = site.send().await;
    assert_eq!(sent[0]["subscriber_emails"], json!(["bob@example.com"]));
    assert_eq!(pending().await.unwrap()["sending"]["state"], "sent");
    let content: Option<Vec<u8>> = sqlx::query_scalar("SELECT content FROM system.emails")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(content.is_none(), "its link is forgotten");

    // Sent again, the former link opens nothing any more.
    let former = token(&sent[0], "invitation");
    let path = format!(
        "/users/invitations/{}/renew",
        invited["id"].as_str().unwrap()
    );
    let renewed = ada.ok("POST", &path, json!({ "by_email": true })).await;
    assert!(renewed["token"].is_null());
    let last = token(&site.send().await[0], "invitation");
    let accept = |token: String| json!({ "token": token, "name": "Bob", "password": PASSWORD });
    let join = "/auth/invitation";
    assert_eq!(ada.status("POST", join, accept(former)).await, 422);
    let by_hand = ada.ok("POST", &path, json!({ "by_email": false })).await;
    assert!(pending().await.unwrap()["sending"].is_null());
    assert_eq!(ada.status("POST", join, accept(last)).await, 422);
    let token = by_hand["token"].as_str().unwrap().to_owned();
    ada.ok("POST", join, accept(token)).await;

    // One that fails says why, and is tried again. Cancelled, it never leaves.
    *site.listmonk.fails.lock().unwrap() = true;
    let failing = site.invite("carl@example.com").await;
    assert!(site.send().await.is_empty());
    let all = ada.get("/users/invitations").await.1;
    let carl = all
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == failing["id"]);
    let failure = json!({ "reason": "service_refuses", "status": 502 });
    assert_eq!(
        carl.unwrap()["sending"],
        json!({ "state": "waiting", "failure": failure })
    );
    let unsent = ada.get(MAILER).await.1["unsent"].clone();
    assert_eq!(unsent[0]["recipient"], "carl@example.com");
    assert_eq!(unsent[0]["company"], "Norélia");
    *site.listmonk.fails.lock().unwrap() = false;
    assert!(site.send().await.is_empty(), "its turn has not come");
    // Given up after an hour, until someone asks.
    sqlx::query(
        "UPDATE system.emails SET state = 'failed', ended_at = now() WHERE failure IS NOT NULL",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert!(site.send().await.is_empty());
    let retry = "/auth/mailer/unsent/retry";
    ada.ok("POST", retry, Value::Null).await;
    assert_eq!(site.send().await.len(), 1);
    assert_eq!(ada.get(MAILER).await.1["unsent"], json!([]));

    let cancelled = site.invite("dan@example.com").await;
    let path = format!("/users/invitations/{}", cancelled["id"].as_str().unwrap());
    ada.ok("DELETE", &path, Value::Null).await;
    assert!(site.send().await.is_empty());

    // Nobody is flooded.
    let invited = site.invite("eve@example.com").await;
    let path = format!(
        "/users/invitations/{}/renew",
        invited["id"].as_str().unwrap()
    );
    for _ in 0..4 {
        ada.ok("POST", &path, json!({ "by_email": true })).await;
    }
    let again = ada.status("POST", &path, json!({ "by_email": true })).await;
    assert_eq!(again, 429);
}

#[sqlx::test(migrations = false)]
async fn a_customer_account_invites_by_e_mail(pool: PgPool) {
    let site = Site::linked(&pool).await;
    let ada = &site.ada;
    let customer = ada.customer().await;
    let invitations = format!("/auth/customers/{}/invitations", customer.as_str().unwrap());
    let body = json!({ "email": "bob@example.com", "language": "es" });
    let invited = ada.ok("POST", &invitations, body).await;
    assert!(invited["token"].is_null());
    let sent = site.send().await;
    assert_eq!(
        sent[0]["data"]["subject"],
        "Ada le invita a administrar Group"
    );
    let path = format!("{invitations}/{}/renew", invited["id"].as_str().unwrap());
    ada.ok("POST", &path, json!({ "by_email": true })).await;
    let sent = site.send().await;
    assert!(html(&sent[0]).contains("lang=\"es\""));
    let accepted = json!({
        "token": token(&sent[0], "invitation"), "name": "Bob", "password": PASSWORD,
    });
    ada.ok("POST", "/auth/customer-invitation", accepted).await;
}

#[sqlx::test(migrations = false)]
async fn a_forgotten_password_is_chosen_again(pool: PgPool) {
    let site = Site::start(&pool).await;
    let ada = &site.ada;
    assert_eq!(site.ask_password("ada@example.com", None).await, 409);
    ada.ok("PUT", MAILER, site.mailer()).await;
    let draft = json!({ "subject": "{company} : mot de passe", "body": "a", "button": "b" });
    ada.ok("PUT", "/emails/forgotten_password/fr", draft).await;

    // The same answer for someone unknown, and nothing leaves.
    assert_eq!(site.ask_password("nobody@example.com", None).await, 204);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(site.send().await.is_empty());

    assert_eq!(site.ask_password(" Ada@example.com", None).await, 204);
    let first = site.soon().await;
    assert_eq!(
        first["data"]["subject"],
        "Choisissez un nouveau mot de passe"
    );
    assert_eq!(
        site.ask_password("ada@example.com", Some("norelia")).await,
        204
    );
    let second = site.soon().await;
    assert_eq!(second["data"]["subject"], "Norélia : mot de passe");

    let (first, second) = (
        token(&first, "mot-de-passe"),
        token(&second, "mot-de-passe"),
    );
    let (preview, reset) = ("/auth/password/reset/preview", "/auth/password/reset");
    let someone = site.someone();
    let shown = someone.ok("POST", preview, json!({ "token": first })).await;
    assert_eq!(shown["email"], "ada@example.com");
    let weak = json!({ "token": first, "password": "short" });
    assert_eq!(someone.status("POST", reset, weak).await, 422);
    let chosen = json!({ "token": first, "password": "another long password" });
    let session = someone.ok("POST", reset, chosen.clone()).await;
    assert_eq!(session["user"]["email"], "ada@example.com");

    // It served once, closed what was open, and the other link is over too.
    assert_eq!(ada.get("/auth/me").await.0, 401);
    for token in [first, second] {
        let (status, body) = someone
            .send(
                "POST",
                reset,
                json!({ "token": token, "password": PASSWORD }),
            )
            .await;
        assert_eq!(status, 422);
        assert_eq!(body["error"]["reason"], "invalid_password_link");
    }
    let login = |password: &str| json!({ "email": "ada@example.com", "password": password });
    let former = someone.status("POST", "/auth/login", login(PASSWORD)).await;
    assert_eq!(former, 403);
    let login = login("another long password");
    let session = someone.ok("POST", "/auth/login", login).await;

    // Changing it ends the links too, and so does an hour.
    site.ask_password("ada@example.com", None).await;
    let link = token(&site.soon().await, "mot-de-passe");
    let again = Client {
        token: session["token"].as_str().unwrap().to_owned(),
        ..site.someone()
    };
    let change = json!({ "current": "another long password", "new": PASSWORD });
    again.ok("PUT", "/auth/password", change).await;
    let opened = someone
        .status("POST", preview, json!({ "token": link }))
        .await;
    assert_eq!(opened, 422);

    // Too many, whether the address is known or not.
    assert_eq!(site.ask_password("ada@example.com", None).await, 429);
    for _ in 0..2 {
        site.ask_password("nobody@example.com", None).await;
    }
    assert_eq!(site.ask_password("nobody@example.com", None).await, 429);
}

#[sqlx::test(migrations = false)]
async fn a_link_to_a_password_lasts_an_hour_and_a_company_only_writes_to_its_members(pool: PgPool) {
    let site = Site::linked(&pool).await;
    let ada = &site.ada;
    let draft = json!({ "subject": "{company} : mot de passe", "body": "a", "button": "b" });
    ada.ok("PUT", "/emails/forgotten_password/fr", draft).await;
    let bob = json!({ "name": "Bob", "email": "bob@example.com", "password": PASSWORD });
    ada.ok("POST", "/auth/sign-up", bob).await;
    site.ask_password("bob@example.com", Some("norelia")).await;
    let email = site.soon().await;
    assert_eq!(
        email["data"]["subject"],
        "Choisissez un nouveau mot de passe"
    );
    sqlx::query("UPDATE system.password_resets SET expires_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    let link = json!({ "token": token(&email, "mot-de-passe") });
    let path = "/auth/password/reset/preview";
    assert_eq!(ada.status("POST", path, link).await, 422);

    // Whoever has no password is told so.
    sqlx::query("UPDATE system.users SET password_hash = NULL WHERE email = 'bob@example.com'")
        .execute(&pool)
        .await
        .unwrap();
    site.ask_password("bob@example.com", None).await;
    let email = site.soon().await;
    assert_eq!(email["data"]["subject"], "Vous n'avez pas de mot de passe");
    assert!(!html(&email).contains("mot-de-passe#"));

    // The command line closes the links too.
    site.ask_password("ada@example.com", None).await;
    let link = json!({ "token": token(&site.soon().await, "mot-de-passe") });
    ada.ok("POST", path, link.clone()).await;
    auth::reset_password(&site.db, "ada@example.com")
        .await
        .unwrap();
    assert_eq!(ada.status("POST", path, link).await, 422);
}

#[sqlx::test(migrations = false)]
async fn a_lost_code_is_removed_and_the_person_is_told(pool: PgPool) {
    let site = Site::linked(&pool).await;
    site.invite("bob@example.com").await;
    let link = token(&site.soon().await, "invitation");
    let someone = site.someone();
    let accept = json!({ "token": link, "password": PASSWORD, "name": "Bob" });
    let session = someone.ok("POST", "/auth/invitation", accept).await;
    let bob = Client {
        token: session["token"].as_str().unwrap().to_owned(),
        tenant: site.ada.tenant.clone(),
        ..site.someone()
    };
    let (path, body) = (
        "/auth/codes/remove",
        json!({ "email": "Bob@example.com", "language": "fr" }),
    );
    assert_eq!(
        reason(&site.ada, "POST", path, body.clone()).await,
        "no_code"
    );
    activate(&pool, &bob).await;
    // Not even for an administrator of his company.
    assert_eq!(bob.status("POST", path, body.clone()).await, 403);
    let removed = site.ada.ok("POST", path, body).await;
    assert_eq!(removed, json!({ "name": "Bob", "told": true }));
    assert_eq!(bob.get("/auth/me").await.0, 401);
    let email = site.soon().await;
    assert_eq!(
        email["data"]["subject"],
        "Votre code de connexion a été retiré"
    );
    someone
        .ok("POST", "/auth/login", login("bob@example.com", None))
        .await;
}

#[sqlx::test(migrations = false)]
async fn a_new_password_does_not_replace_the_code(pool: PgPool) {
    let site = Site::linked(&pool).await;
    let (key, _) = activate(&pool, &site.ada).await;
    site.ask_password("ada@example.com", None).await;
    let link = token(&site.soon().await, "mot-de-passe");
    let someone = site.someone();
    let chosen = json!({ "token": link, "password": PASSWORD });
    let answer = someone.ok("POST", "/auth/password/reset", chosen).await;
    assert!(answer.is_null());
    let signing = |code| someone.send("POST", "/auth/login", login("ada@example.com", code));
    assert_eq!(signing(None).await.0, 403);
    assert_eq!(signing(Some(&shown(&key))).await.0, 200);
}

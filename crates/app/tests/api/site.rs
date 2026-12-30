//! Addresses: the host common to all tenants, and going from one to another.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::Router;
use axum::http::StatusCode;
use crm_kernel::Db;
use crm_kernel::auth::{self, Oidc, OidcConfig};
use crm_kernel::culture::Culture;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{Client, app_with, as_tenant, db, secret_key};

const PASSWORD: &str = "a long enough password";
const SETTINGS: &str = "/auth/site/settings";

fn app_at(db: &Db, public_url: &str) -> Router {
    let config = OidcConfig {
        public_url: public_url.to_owned(),
        secret_key: secret_key(),
        allow_private_network: false,
    };
    app_with(db, Oidc::new(config).unwrap())
}

fn with_token(app: &Router, session: &Value) -> Client {
    Client {
        app: app.clone(),
        token: session["token"].as_str().unwrap_or_default().to_owned(),
        tenant: None,
    }
}

/// The person who installed the CRM, with a tenant of their own.
async fn installer(app: &Router) -> Client {
    let account = json!({ "name": "Ada", "email": "ada@example.com", "password": PASSWORD });
    let session = with_token(app, &Value::Null)
        .ok("POST", "/auth/setup", account)
        .await;
    let mut ada = with_token(app, &session);
    let profile = ada.create_tenant(json!({ "name": "Norélia" })).await;
    ada.tenant = Some(profile["tenants"][0]["id"].as_str().unwrap().to_owned());
    ada
}

async fn member(db: &Db, app: &Router, tenant: Uuid, email: &str) -> Client {
    let token = auth::invite_administrator(db, tenant, email).await.unwrap();
    let body = json!({ "token": token, "name": "Bob", "password": PASSWORD });
    let session = with_token(app, &Value::Null)
        .ok("POST", "/auth/invitation", body)
        .await;
    let mut member = with_token(app, &session);
    member.tenant = Some(tenant.to_string());
    member
}

fn input(host: &str, names: &[&str]) -> Value {
    json!({ "host": host, "reserved_names": names })
}

async fn refusal(client: &Client, path: &str, body: Value) -> (u16, Value) {
    let (status, body) = client.send("PUT", path, body).await;
    (status.as_u16(), body["error"].clone())
}

/// The settings, once the host has been looked at.
async fn checked(client: &Client) -> Value {
    for _ in 0..200 {
        let settings = client.get(SETTINGS).await.1;
        if settings["obstacle"] != "checking" {
            return settings;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the host is never checked");
}

fn settings(host: Option<&str>, waiting: Option<(&str, &str)>, names: &[&str]) -> Value {
    json!({
        "host": host,
        "waiting_host": waiting.map(|(host, _)| host),
        "obstacle": waiting.map(|(_, obstacle)| obstacle),
        "reserved_names": names,
        "validate_emails": false,
    })
}

#[sqlx::test(migrations = false)]
async fn a_host_is_kept_and_used_once_it_leads_here(pool: PgPool) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let db = db(&pool).await;
    let oidc = |url: String| {
        let config = OidcConfig {
            public_url: url,
            secret_key: secret_key(),
            allow_private_network: false,
        };
        Arc::new(Oidc::new(config).unwrap())
    };
    let here = oidc(format!("http://127.0.0.1:{port}"));
    let app = crm_app::router(&crm_app::registry().unwrap(), db.clone(), here.clone());
    let served = app.clone();
    tokio::spawn(async move { axum::serve(listener, served).await });
    let ada = installer(&app).await;
    let anonymous = with_token(&app, &Value::Null);
    let address = "/tenant/address";
    let test = "/tenant/address/test";
    let nowhere = json!({ "url": null, "in_use": false });
    assert_eq!(ada.get(address).await.1, nowhere);
    assert_eq!(ada.status("GET", test, Value::Null).await, 404);

    let before = anonymous.ok("GET", "/auth/site", Value::Null).await;
    assert_eq!(before["host"], Value::Null);
    assert_eq!(before["general"], format!("http://127.0.0.1:{port}"));

    // Kept at once, without spaces nor capitals, then used.
    let saved = ada
        .ok("PUT", SETTINGS, input(" Localhost ", &[" Doc", "doc", " "]))
        .await;
    assert_eq!(
        saved,
        settings(None, Some(("localhost", "checking")), &["doc"])
    );
    assert_eq!(
        checked(&ada).await,
        settings(Some("localhost"), None, &["doc"])
    );
    assert_eq!(anonymous.get("/auth/site").await.1["host"], "localhost");

    let own = format!("http://norelia.localhost:{port}");
    assert_eq!(
        ada.get(address).await.1,
        json!({ "url": own, "in_use": true })
    );
    let leads_here = json!({ "obstacle": null });
    assert_eq!(ada.ok("GET", test, Value::Null).await, leads_here);

    // Another one that is not ready leaves the first in use.
    ada.ok("PUT", SETTINGS, input("t.example.com", &[])).await;
    let waiting = settings(Some("localhost"), Some(("t.example.com", "insecure")), &[]);
    assert_eq!(checked(&ada).await, waiting);
    assert_eq!(anonymous.get("/auth/site").await.1["host"], "localhost");
    // Its address is known, and can be tested, before it is used.
    let own = format!("http://norelia.t.example.com:{port}");
    assert_eq!(
        ada.get(address).await.1,
        json!({ "url": own, "in_use": false })
    );
    assert_eq!(
        ada.ok("GET", test, Value::Null).await,
        json!({ "obstacle": "insecure" })
    );
    // Other settings can change meanwhile.
    let saved = ada
        .ok("PUT", SETTINGS, input("t.example.com", &["doc"]))
        .await;
    assert_eq!(saved["obstacle"], "insecure");
    // Giving it up.
    let saved = ada.ok("PUT", SETTINGS, input("localhost", &[])).await;
    assert_eq!(saved, settings(Some("localhost"), None, &[]));
    let saved = ada.ok("PUT", SETTINGS, input("", &[])).await;
    assert_eq!(saved, settings(None, None, &[]));

    // Nothing answers there.
    let safe = Client {
        app: app_at(&db, "https://crm.example.com"),
        token: ada.token.clone(),
        tenant: None,
    };
    safe.ok("PUT", SETTINGS, input("crm.invalid", &[])).await;
    assert_eq!(
        checked(&ada).await,
        settings(None, Some(("crm.invalid", "unreachable")), &[])
    );

    // Another CRM, a site with an empty page, one without this page, and
    // one that is stopped behind what answers for it.
    let other = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let elsewhere = oidc(format!("http://{}", other.local_addr().unwrap()));
    let asked = Arc::new(AtomicUsize::new(0));
    let stranger =
        Router::new().fallback(async move || match asked.fetch_add(1, Ordering::Relaxed) {
            0 => (StatusCode::OK, json!({ "id": Uuid::now_v7() }).to_string()),
            1 => (StatusCode::OK, String::new()),
            2 => (StatusCode::NOT_FOUND, String::new()),
            _ => (StatusCode::BAD_GATEWAY, String::new()),
        });
    tokio::spawn(async move { axum::serve(other, stranger).await });
    sqlx::query("UPDATE system.site SET waiting_host = 'localhost', obstacle = 'checking'")
        .execute(&pool)
        .await
        .unwrap();
    for obstacle in ["elsewhere", "elsewhere", "elsewhere", "unreachable"] {
        auth::check_waiting_host(&db, &elsewhere).await.unwrap();
        assert_eq!(
            ada.get(SETTINGS).await.1,
            settings(None, Some(("localhost", obstacle)), &[])
        );
    }
    auth::check_waiting_host(&db, &Oidc::disabled())
        .await
        .unwrap();
    assert_eq!(ada.get(SETTINGS).await.1["obstacle"], "no_public_address");

    // Ready at last: a later look is enough.
    auth::check_waiting_host(&db, &here).await.unwrap();
    assert_eq!(
        ada.get(SETTINGS).await.1,
        settings(Some("localhost"), None, &[])
    );
}

#[sqlx::test(migrations = false)]
async fn only_the_global_administrator_sets_it(pool: PgPool) {
    let db = db(&pool).await;
    let app = app_at(&db, "https://crm.example.com");
    let ada = installer(&app).await;
    let norelia: Uuid = ada.tenant.as_ref().unwrap().parse().unwrap();
    let bob = member(&db, &app, norelia, "bob@example.com").await;
    assert_eq!(bob.get(SETTINGS).await.0, 403);
    assert_eq!(bob.status("PUT", SETTINGS, input("", &[])).await, 403);
    let anonymous = with_token(&app, &Value::Null);
    assert_eq!(anonymous.get(SETTINGS).await.0, 401);

    for host in ["https://example.com", "example", "10.0.0.1", "a b.com"] {
        let (status, refused) = refusal(&ada, SETTINGS, input(host, &[])).await;
        assert_eq!(status, 422, "{host}");
        assert_eq!(refused["field"], "host");
    }
    let (status, refused) = refusal(&ada, SETTINGS, input("", &["no relia"])).await;
    assert_eq!(status, 422);
    assert_eq!(refused["name"], "no relia");
    // An address already given is not another site.
    let (status, refused) = refusal(&ada, SETTINGS, input("", &["norelia"])).await;
    assert_eq!(status, 409);
    assert_eq!(refused["tenant"], "Norélia");

    // The general address, under the host, is kept for itself.
    auth::set_host(&db, "example.com").await.unwrap();
    let saved = ada
        .ok("PUT", SETTINGS, input("example.com", &["doc"]))
        .await;
    assert_eq!(saved["reserved_names"], json!(["crm", "doc"]));

    // Names of other sites are not given to tenants.
    let slug = auth::create_tenant(&db, "Doc", None, Culture::DEFAULT)
        .await
        .unwrap()
        .slug;
    assert_eq!(slug, "doc-2");
    assert!(
        auth::create_tenant(&db, "Doc", Some("doc"), Culture::DEFAULT)
            .await
            .is_err()
    );
    let doc = json!({ "name": "Norélia", "slug": "doc" });
    let (status, refused) = refusal(&ada, "/tenant", doc).await;
    assert_eq!(status, 422);
    assert_eq!(refused["reason"], "slug_reserved");
}

#[sqlx::test(migrations = false)]
async fn renaming_a_tenant(pool: PgPool) {
    let db = db(&pool).await;
    let app = app_at(&db, "https://crm.example.com");
    let ada = installer(&app).await;
    let id: Uuid = ada.tenant.as_ref().unwrap().parse().unwrap();
    let anonymous = with_token(&app, &Value::Null);
    auth::create_tenant(&db, "Atelier Brun", None, Culture::DEFAULT)
        .await
        .unwrap();

    let role = json!({ "name": "Lecture", "permissions": ["accounts.read"] });
    let role = ada.ok("POST", "/roles", role).await;
    let bob = json!({ "email": "bob@example.com", "role_id": role["id"] });
    let token = ada.ok("POST", "/users/invitations", bob).await["token"].clone();
    let body = json!({ "token": token, "name": "Bob", "password": PASSWORD });
    let mut bob = with_token(&app, &anonymous.ok("POST", "/auth/invitation", body).await);
    bob.tenant = ada.tenant.clone();
    let change = |name: &str, slug: &str| json!({ "name": name, "slug": slug });
    assert_eq!(bob.status("PUT", "/tenant", change("B", "bob")).await, 403);
    assert_eq!(bob.get("/tenant/address").await.0, 403);
    let test = "/tenant/address/test";
    assert_eq!(bob.status("GET", test, Value::Null).await, 403);

    // The address does not follow the name.
    let renamed = ada
        .ok("PUT", "/tenant", change(" Norélia Groupe ", "norelia"))
        .await;
    assert_eq!(
        renamed,
        json!({ "name": "Norélia Groupe", "slug": "norelia", "country": null })
    );
    ada.ok("PUT", "/tenant", change("Norélia Groupe", "norelia-groupe"))
        .await;
    // The former address still leads to it.
    for slug in ["norelia", "norelia-groupe"] {
        let page = anonymous
            .ok("GET", &format!("/auth/tenants/{slug}"), Value::Null)
            .await;
        assert_eq!(page["slug"], "norelia-groupe");
    }
    // Nobody else gets it.
    assert_eq!(
        auth::create_tenant(&db, "Norélia", None, Culture::DEFAULT)
            .await
            .unwrap()
            .slug,
        "norelia-2"
    );
    assert!(
        auth::create_tenant(&db, "Norélia", Some("norelia"), Culture::DEFAULT)
            .await
            .is_err()
    );

    for (name, slug, status, field, reason) in [
        ("", "norelia", 422, "name", "required"),
        ("N", "a", 422, "slug", "slug_format"),
        ("N", "no relia", 422, "slug", "slug_format"),
        ("N", "administration", 422, "slug", "slug_reserved"),
        ("N", "atelier-brun", 409, "slug", "slug_taken"),
    ] {
        let (found, refused) = refusal(&ada, "/tenant", change(name, slug)).await;
        assert_eq!(found, status, "{slug}");
        assert_eq!(refused["field"], field);
        assert_eq!(refused["reason"], reason);
        if reason == "slug_taken" {
            assert_eq!(refused["free"], "atelier-brun-2");
        }
    }
    // Its own former address can be taken back.
    ada.ok("PUT", "/tenant", change("Norélia Groupe", "norelia"))
        .await;
    let page = anonymous
        .ok("GET", "/auth/tenants/norelia-groupe", Value::Null)
        .await;
    assert_eq!(page["slug"], "norelia");

    let kinds: Vec<String> =
        sqlx::query_scalar("SELECT kind FROM system.events WHERE entity_id = $1 ORDER BY id")
            .bind(id)
            .fetch_all(&mut *as_tenant(&pool, id).await)
            .await
            .unwrap();
    // The name of its database may be taken by another test meanwhile.
    let kinds: Vec<_> = kinds.iter().filter(|k| *k != "tenant.moved").collect();
    assert_eq!(
        kinds,
        [
            "tenant.created",
            "tenant.opened",
            "tenant.renamed",
            "tenant.slug_changed",
            "tenant.slug_changed"
        ]
    );
    let mut names: Vec<String> = sqlx::query_scalar(
        "SELECT data ->> 'name' FROM system.tenants_history ORDER BY tracking_id",
    )
    .fetch_all(&mut *as_tenant(&pool, id).await)
    .await
    .unwrap();
    names.dedup();
    assert_eq!(names, ["Norélia", "Norélia Groupe"]);
}

#[sqlx::test(migrations = false)]
async fn a_session_goes_from_one_address_to_another(pool: PgPool) {
    let db = db(&pool).await;
    let app = app_at(&db, "https://crm.example.com");
    let ada = installer(&app).await;
    let anonymous = with_token(&app, &Value::Null);
    let ask = |slug: Value, verifier: &str| json!({ "slug": slug, "challenge": hex::encode(Sha256::digest(verifier)) });
    let give = "/auth/handoff";
    let open = |code: &Value, verifier: &str| json!({ "code": code, "verifier": verifier });
    let receive = "/auth/handoff/open";

    // Without host, there is a single address.
    assert_eq!(
        ada.status("POST", give, ask(json!("norelia"), "s")).await,
        404
    );
    auth::set_host(&db, "example.com").await.unwrap();
    // Not to the other sites of the host.
    assert_eq!(ada.status("POST", give, ask(json!("doc"), "s")).await, 404);
    assert_eq!(
        anonymous
            .status("POST", give, ask(json!("norelia"), "s"))
            .await,
        401
    );
    let general = ada.ok("POST", give, ask(Value::Null, "s")).await;
    assert_eq!(general["origin"], "https://crm.example.com");

    let given = ada.ok("POST", give, ask(json!("norelia"), "secret")).await;
    assert_eq!(given["origin"], "https://norelia.example.com");
    // The code is worth nothing without the secret, and is good once.
    assert_eq!(
        anonymous
            .status("POST", receive, open(&given["code"], "guess"))
            .await,
        401
    );
    let session = anonymous
        .ok("POST", receive, open(&given["code"], "secret"))
        .await;
    assert_eq!(
        anonymous
            .status("POST", receive, open(&given["code"], "secret"))
            .await,
        401
    );
    assert_eq!(session["user"]["email"], "ada@example.com");
    assert_eq!(session["administers_crm"], true);
    let there = with_token(&app, &session);
    assert_ne!(there.token, ada.token);

    // Expired.
    let given = ada.ok("POST", give, ask(json!("norelia"), "secret")).await;
    sqlx::query("UPDATE system.handoffs SET expires_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        anonymous
            .status("POST", receive, open(&given["code"], "secret"))
            .await,
        401
    );

    // Another browser is not concerned by what follows.
    let login = json!({ "email": "ada@example.com", "password": PASSWORD });
    let elsewhere = with_token(&app, &anonymous.ok("POST", "/auth/login", login).await);
    // Signing out at one address signs out at all of them.
    there.ok("POST", "/auth/logout", Value::Null).await;
    assert_eq!(ada.get("/auth/me").await.0, 401);
    assert_eq!(elsewhere.get("/auth/me").await.0, 200);
}

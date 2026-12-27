//! First opening of an empty CRM.

use axum::Router;
use crm_kernel::auth::{self, Oidc, SetupCode};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::Client;

async fn empty(pool: &PgPool) -> (Client, String) {
    let registry = crm_app::registry().unwrap();
    registry.prepare_database(pool).await.unwrap();
    let code = SetupCode::random();
    let app: Router = crm_app::router(&registry, pool.clone(), Oidc::disabled(), code.clone());
    let anonymous = Client {
        app,
        token: String::new(),
        tenant: None,
    };
    (anonymous, code.to_string())
}

fn account(code: &str) -> Value {
    json!({
        "code": code, "name": "Ada", "email": "Ada@Example.com",
        "password": "a long enough password",
    })
}

fn signed_in(anonymous: &Client, session: &Value) -> Client {
    Client {
        app: anonymous.app.clone(),
        token: session["token"].as_str().unwrap().to_owned(),
        tenant: None,
    }
}

async fn needed(client: &Client) -> Value {
    client.get("/auth/setup").await.1["needed"].clone()
}

async fn count(pool: &PgPool, table: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = false)]
async fn an_account_then_its_company(pool: PgPool) {
    let (anonymous, code) = empty(&pool).await;
    assert_eq!(needed(&anonymous).await, true);
    let company = json!({ "name": " Norélia " });
    let status = anonymous.status("POST", "/auth/tenants", company.clone());
    assert_eq!(status.await, 401);

    // As it may be typed.
    let typed = format!(" {} ", code.to_lowercase().replace('-', " "));
    let session = anonymous.ok("POST", "/auth/setup", account(&typed)).await;
    assert_eq!(session["user"]["email"], "ada@example.com");
    assert_eq!(session["tenants"], json!([]));
    assert_eq!(needed(&anonymous).await, false);
    // Only once, even with the right code.
    let again = anonymous
        .status("POST", "/auth/setup", account(&code))
        .await;
    assert_eq!(again, 409);

    let mut ada = signed_in(&anonymous, &session);
    let unnamed = json!({ "name": " " });
    assert_eq!(ada.status("POST", "/auth/tenants", unnamed).await, 422);
    let profile = ada.ok("POST", "/auth/tenants", company).await;
    let tenant = &profile["tenants"][0];
    assert_eq!(tenant["name"], "Norélia");
    assert_eq!(tenant["slug"], "norelia");
    assert_eq!(tenant["is_admin"], true);
    assert_eq!(needed(&anonymous).await, false);
    // Then as many as needed.
    let second = json!({ "name": "Atelier Brun" });
    let both = ada.ok("POST", "/auth/tenants", second).await;
    assert_eq!(both["tenants"].as_array().unwrap().len(), 2);

    ada.tenant = Some(tenant["id"].as_str().unwrap().to_owned());
    assert_eq!(ada.get("/users").await.1[0]["name"], "Ada");
    ada.create("ACME", None).await;
}

#[sqlx::test(migrations = false)]
async fn a_refused_answer_creates_nothing(pool: PgPool) {
    let (anonymous, code) = empty(&pool).await;
    for (field, value) in [
        ("code", "AAAA-AAAA-AAAA"),
        ("code", ""),
        ("name", ""),
        ("email", "ada"),
        ("password", "too short"),
    ] {
        let mut body = account(&code);
        body[field] = json!(value);
        let (status, body) = anonymous.send("POST", "/auth/setup", body).await;
        assert_eq!(status, 422, "{field}: {body}");
        let message = body["error"]["message"].as_str().unwrap();
        assert!(message.starts_with(&format!("{field} : ")), "{message}");
    }
    assert_eq!(count(&pool, "kernel.users").await, 0);
    anonymous.ok("POST", "/auth/setup", account(&code)).await;
}

#[sqlx::test(migrations = false)]
async fn twice_at_once_counts_only_once(pool: PgPool) {
    let (anonymous, code) = empty(&pool).await;
    let mut other = account(&code);
    other["email"] = json!("grace@example.com");
    let (first, second) = tokio::join!(
        anonymous.send("POST", "/auth/setup", account(&code)),
        anonymous.send("POST", "/auth/setup", other),
    );
    let mut answers = [first, second];
    answers.sort_by_key(|(status, _)| *status);
    assert_eq!(answers.each_ref().map(|a| a.0.as_u16()), [200, 409]);
    assert_eq!(count(&pool, "kernel.users").await, 1);
}

#[sqlx::test(migrations = false)]
async fn a_company_made_from_the_command_line_ends_the_setup(pool: PgPool) {
    let (anonymous, code) = empty(&pool).await;
    auth::create_tenant(&pool, "Norélia", None).await.unwrap();
    assert_eq!(needed(&anonymous).await, false);
    let status = anonymous
        .status("POST", "/auth/setup", account(&code))
        .await;
    assert_eq!(status, 409);
}

#[sqlx::test(migrations = false)]
async fn creating_a_company_takes_the_right_to(pool: PgPool) {
    let (anonymous, _) = empty(&pool).await;
    let id = auth::create_tenant(&pool, "Norélia", None)
        .await
        .unwrap()
        .id;
    let email = "grace@example.com";
    let token = auth::invite_administrator(&pool, id, email).await.unwrap();
    let body = json!({ "token": token, "name": "Grace", "password": "a long enough password" });
    let session = anonymous.ok("POST", "/auth/invitation", body).await;
    // Administering a company says nothing about the others.
    assert_eq!(session["can_create_tenants"], false);
    let grace = signed_in(&anonymous, &session);
    let create = || grace.status("POST", "/auth/tenants", json!({ "name": "Atelier Brun" }));
    assert_eq!(create().await, 403);

    auth::set_tenant_creator(&pool, email, true).await.unwrap();
    assert_eq!(grace.get("/auth/me").await.1["can_create_tenants"], true);
    assert_eq!(create().await, 200);

    auth::set_tenant_creator(&pool, email, false).await.unwrap();
    assert_eq!(create().await, 403);
}

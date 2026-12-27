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

fn answers(code: &str) -> Value {
    json!({
        "code": code, "company": " Norélia ", "name": "Ada",
        "email": "Ada@Example.com", "password": "a long enough password",
    })
}

async fn needed(anonymous: &Client) -> Value {
    anonymous.get("/auth/setup").await.1["needed"].clone()
}

async fn count(pool: &PgPool, table: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = false)]
async fn the_first_person_administers_their_company(pool: PgPool) {
    let (anonymous, code) = empty(&pool).await;
    assert_eq!(needed(&anonymous).await, true);

    // As it may be typed.
    let typed = format!(" {} ", code.to_lowercase().replace('-', " "));
    let session = anonymous.ok("POST", "/auth/setup", answers(&typed)).await;
    assert_eq!(session["user"]["email"], "ada@example.com");
    assert_eq!(session["tenants"][0]["name"], "Norélia");
    assert_eq!(session["tenants"][0]["slug"], "norelia");
    assert_eq!(session["tenants"][0]["is_admin"], true);

    let ada = Client {
        app: anonymous.app.clone(),
        token: session["token"].as_str().unwrap().to_owned(),
        tenant: Some(session["tenants"][0]["id"].as_str().unwrap().to_owned()),
    };
    assert_eq!(ada.get("/users").await.1[0]["name"], "Ada");
    ada.create("ACME", None).await;

    // Only once, even with the right code.
    assert_eq!(needed(&anonymous).await, false);
    let again = anonymous
        .status("POST", "/auth/setup", answers(&code))
        .await;
    assert_eq!(again, 409);
    assert_eq!(count(&pool, "kernel.tenants").await, 1);
}

#[sqlx::test(migrations = false)]
async fn a_refused_answer_creates_nothing(pool: PgPool) {
    let (anonymous, code) = empty(&pool).await;
    for (field, value) in [
        ("code", "AAAA-AAAA-AAAA"),
        ("code", ""),
        ("company", " "),
        ("name", ""),
        ("email", "ada"),
        ("password", "too short"),
    ] {
        let mut body = answers(&code);
        body[field] = json!(value);
        let (status, body) = anonymous.send("POST", "/auth/setup", body).await;
        assert_eq!(status, 422, "{field}: {body}");
        let message = body["error"]["message"].as_str().unwrap();
        assert!(message.starts_with(&format!("{field} : ")), "{message}");
    }
    assert_eq!(count(&pool, "kernel.tenants").await, 0);
    assert_eq!(count(&pool, "kernel.users").await, 0);
    anonymous.ok("POST", "/auth/setup", answers(&code)).await;
}

#[sqlx::test(migrations = false)]
async fn two_people_at_once_install_only_once(pool: PgPool) {
    let (anonymous, code) = empty(&pool).await;
    let mut other = answers(&code);
    other["email"] = json!("grace@example.com");
    let (first, second) = tokio::join!(
        anonymous.status("POST", "/auth/setup", answers(&code)),
        anonymous.status("POST", "/auth/setup", other),
    );
    let mut statuses = [first, second];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 409]);
    assert_eq!(count(&pool, "kernel.tenants").await, 1);
    assert_eq!(count(&pool, "kernel.users").await, 1);
}

#[sqlx::test(migrations = false)]
async fn a_company_made_from_the_command_line_ends_the_setup(pool: PgPool) {
    let (anonymous, code) = empty(&pool).await;
    auth::create_tenant(&pool, "Norélia", None).await.unwrap();
    assert_eq!(needed(&anonymous).await, false);
    let status = anonymous
        .status("POST", "/auth/setup", answers(&code))
        .await;
    assert_eq!(status, 409);
}

//! First opening of an empty CRM.

use crm_kernel::Db;
use crm_kernel::auth;
use crm_kernel::culture::Culture;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{Client, app, db};

fn empty(db: &Db) -> Client {
    Client {
        app: app(db),
        token: String::new(),
        tenant: None,
    }
}

fn account() -> Value {
    json!({
        "name": "Ada", "email": "Ada@Example.com",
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
    let db = db(&pool).await;
    let anonymous = empty(&db);
    assert_eq!(needed(&anonymous).await, true);
    let company = json!({ "name": " Norélia ", "customer_id": Uuid::nil() });
    let status = anonymous.status("POST", "/auth/tenants", company);
    assert_eq!(status.await, 401);

    let session = anonymous.ok("POST", "/auth/setup", account()).await;
    assert_eq!(session["user"]["email"], "ada@example.com");
    assert_eq!(session["tenants"], json!([]));
    assert_eq!(needed(&anonymous).await, false);
    // Only once.
    let again = anonymous.status("POST", "/auth/setup", account()).await;
    assert_eq!(again, 409);

    let mut ada = signed_in(&anonymous, &session);
    let unnamed = json!({ "name": " ", "customer_id": ada.customer().await });
    assert_eq!(ada.status("POST", "/auth/tenants", unnamed).await, 422);
    let profile = ada.create_tenant(json!({ "name": " Norélia " })).await;
    let tenant = &profile["tenants"][0];
    assert_eq!(tenant["name"], "Norélia");
    assert_eq!(tenant["slug"], "norelia");
    assert_eq!(needed(&anonymous).await, false);
    // Then as many as needed.
    let second = json!({ "name": "Atelier Brun" });
    let both = ada.create_tenant(second).await;
    assert_eq!(both["tenants"].as_array().unwrap().len(), 2);

    ada.tenant = Some(tenant["id"].as_str().unwrap().to_owned());
    assert_eq!(ada.get("/users").await.1[0]["name"], "Ada");
    ada.create("ACME", None).await;
}

#[sqlx::test(migrations = false)]
async fn a_refused_answer_creates_nothing(pool: PgPool) {
    let db = db(&pool).await;
    let anonymous = empty(&db);
    for (field, value) in [("name", ""), ("email", "ada"), ("password", "too short")] {
        let mut body = account();
        body[field] = json!(value);
        let (status, body) = anonymous.send("POST", "/auth/setup", body).await;
        assert_eq!(status, 422, "{field}: {body}");
        assert_eq!(body["error"]["field"], field);
    }
    assert_eq!(count(&pool, "system.users").await, 0);
    anonymous.ok("POST", "/auth/setup", account()).await;
}

#[sqlx::test(migrations = false)]
async fn twice_at_once_counts_only_once(pool: PgPool) {
    let db = db(&pool).await;
    let anonymous = empty(&db);
    let mut other = account();
    other["email"] = json!("grace@example.com");
    let (first, second) = tokio::join!(
        anonymous.send("POST", "/auth/setup", account()),
        anonymous.send("POST", "/auth/setup", other),
    );
    let mut answers = [first, second];
    answers.sort_by_key(|(status, _)| *status);
    assert_eq!(answers.each_ref().map(|a| a.0.as_u16()), [200, 409]);
    assert_eq!(count(&pool, "system.users").await, 1);
}

#[sqlx::test(migrations = false)]
async fn a_company_made_from_the_command_line_ends_the_setup(pool: PgPool) {
    let db = db(&pool).await;
    let anonymous = empty(&db);
    auth::create_tenant(&db, "Norélia", None, Culture::DEFAULT)
        .await
        .unwrap();
    assert_eq!(needed(&anonymous).await, false);
    let status = anonymous.status("POST", "/auth/setup", account()).await;
    assert_eq!(status, 409);
}

#[sqlx::test(migrations = false)]
async fn administering_the_crm_is_given_apart(pool: PgPool) {
    let db = db(&pool).await;
    let anonymous = empty(&db);
    let id = auth::create_tenant(&db, "Norélia", None, Culture::DEFAULT)
        .await
        .unwrap()
        .id;
    let email = "grace@example.com";
    let token = auth::invite_administrator(&db, id, email).await.unwrap();
    let body = json!({ "token": token, "name": "Grace", "password": "a long enough password" });
    let session = anonymous.ok("POST", "/auth/invitation", body).await;
    // Administering a company says nothing about the CRM.
    assert_eq!(session["administers_crm"], false);
    let grace = signed_in(&anonymous, &session);
    let servers = || grace.status("GET", "/auth/servers", Value::Null);
    assert_eq!(servers().await, 403);

    auth::set_crm_administrator(&db, email, true).await.unwrap();
    assert_eq!(grace.get("/auth/me").await.1["administers_crm"], true);
    assert_eq!(servers().await, 200);

    auth::set_crm_administrator(&db, email, false)
        .await
        .unwrap();
    assert_eq!(servers().await, 403);
}

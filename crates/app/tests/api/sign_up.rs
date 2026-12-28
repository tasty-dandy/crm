//! Creating one's account, then a customer account.

use axum::Extension;
use crm_kernel::Db;
use crm_kernel::auth::{self, ClientAddress};
use crm_kernel::culture::Culture;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, app, db};

/// Anyone, from this address.
fn visitor(db: &Db, address: &str) -> Client {
    Client {
        app: app(db).layer(Extension(ClientAddress(address.parse().unwrap()))),
        token: String::new(),
        tenant: None,
    }
}

/// A CRM with its administrator.
async fn installed(pool: &PgPool) -> (Db, Client) {
    let db = db(pool).await;
    let visitor = visitor(&db, "203.0.113.7");
    let ada = account("Ada", "ada@example.com");
    visitor.ok("POST", "/auth/setup", ada).await;
    (db, visitor)
}

fn account(name: &str, email: &str) -> Value {
    json!({ "name": name, "email": email, "password": "a long enough password" })
}

fn with_session(client: &Client, session: &Value) -> Client {
    Client {
        app: client.app.clone(),
        token: session["token"].as_str().unwrap().to_owned(),
        tenant: None,
    }
}

async fn count(pool: &PgPool, table: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = false)]
async fn an_account_then_its_customer(pool: PgPool) {
    let (_db, visitor) = installed(&pool).await;
    let body = account(" Claire Morvan ", "Claire@Norelia.test");
    let session = visitor.ok("POST", "/auth/sign-up", body).await;
    assert_eq!(session["user"]["name"], "Claire Morvan");
    assert_eq!(session["user"]["email"], "claire@norelia.test");
    assert_eq!(session["customers"], json!([]));
    assert_eq!(session["administers_crm"], false);

    let claire = with_session(&visitor, &session);
    let unnamed = claire.send("POST", "/auth/customers", json!({ "name": " " }));
    let (status, body) = unnamed.await;
    assert_eq!(
        (status.as_u16(), &body["error"]["field"]),
        (422, &json!("name"))
    );
    let named = json!({ "name": " Groupe Norélia " });
    let profile = claire.ok("POST", "/auth/customers", named.clone()).await;
    assert_eq!(profile["customers"][0]["name"], "Groupe Norélia");
    assert_eq!(
        claire.get("/auth/me").await.1["customers"],
        profile["customers"]
    );
    // It opens nothing by itself.
    assert_eq!(profile["customers"][0]["limits"], Value::Null);
    let tenant = json!({ "name": "Norélia", "customer_id": profile["customers"][0]["id"] });
    let (status, body) = claire.send("POST", "/auth/tenants", tenant).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"]["reason"], "no_resources");
    assert_eq!(claire.get("/auth/site/settings").await.0, 403);

    let (status, body) = claire.send("POST", "/auth/customers", named.clone()).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"]["reason"], "customer_exists");
    assert_eq!(visitor.status("POST", "/auth/customers", named).await, 401);
    assert_eq!(count(&pool, "system.customers").await, 1);
}

#[sqlx::test(migrations = false)]
async fn asking_twice_at_once_makes_one_customer(pool: PgPool) {
    let (_db, visitor) = installed(&pool).await;
    let body = account("Claire", "claire@norelia.test");
    let session = visitor.ok("POST", "/auth/sign-up", body).await;
    let claire = with_session(&visitor, &session);
    let ask = || claire.status("POST", "/auth/customers", json!({ "name": "Norélia" }));
    let mut answers: [u16; 2] = tokio::join!(ask(), ask()).into();
    answers.sort_unstable();
    assert_eq!(answers, [200, 409]);
    assert_eq!(count(&pool, "system.customers").await, 1);
}

#[sqlx::test(migrations = false)]
async fn a_refused_sign_up_creates_nothing(pool: PgPool) {
    let (_db, visitor) = installed(&pool).await;
    for (field, value) in [("name", ""), ("email", "claire"), ("password", "too short")] {
        let mut body = account("Claire", "claire@norelia.test");
        body[field] = json!(value);
        let (status, body) = visitor.send("POST", "/auth/sign-up", body).await;
        assert_eq!(status, 422, "{field}: {body}");
        assert_eq!(body["error"]["field"], field);
    }
    let taken = account("Someone else", " ADA@example.com ");
    let (status, body) = visitor.send("POST", "/auth/sign-up", taken).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"]["reason"], "email_taken");
    assert_eq!(body["error"]["field"], "email");
    let names: Vec<String> = sqlx::query_scalar("SELECT name FROM system.users")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(names, ["Ada"]);
}

/// Otherwise nobody could ever administer the CRM.
#[sqlx::test(migrations = false)]
async fn nobody_signs_up_before_the_administrator(pool: PgPool) {
    let db = db(&pool).await;
    let visitor = visitor(&db, "203.0.113.7");
    let body = account("Claire", "claire@norelia.test");
    let (status, answer) = visitor.send("POST", "/auth/sign-up", body.clone()).await;
    assert_eq!(status, 409);
    assert_eq!(answer["error"]["reason"], "not_installed");
    assert_eq!(visitor.get("/auth/setup").await.1["needed"], true);
}

#[sqlx::test(migrations = false)]
async fn too_many_sign_ups_from_one_place(pool: PgPool) {
    let (db, office) = installed(&pool).await;
    // Even refused: they tell who has an account.
    for _ in 0..10 {
        let taken = account("Ada", "ada@example.com");
        assert_eq!(office.status("POST", "/auth/sign-up", taken).await, 409);
    }
    let claire = account("Claire", "claire@norelia.test");
    let blocked = office.status("POST", "/auth/sign-up", claire.clone());
    assert_eq!(blocked.await, 429);
    // The others are not concerned, nor those who sign in.
    let elsewhere = visitor(&db, "203.0.113.8");
    elsewhere.ok("POST", "/auth/sign-up", claire).await;
    let login = json!({ "email": "ada@example.com", "password": "a long enough password" });
    office.ok("POST", "/auth/login", login).await;

    sqlx::query("UPDATE system.sign_ups SET started_at = now() - interval '16 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    let paul = account("Paul", "paul@norelia.test");
    office.ok("POST", "/auth/sign-up", paul).await;
}

#[sqlx::test(migrations = false)]
async fn an_address_proves_nothing(pool: PgPool) {
    let (db, visitor) = installed(&pool).await;
    let id = auth::create_tenant(&db, "Norélia", None, Culture::DEFAULT)
        .await
        .unwrap()
        .id;
    let email = "claire@norelia.test";
    let invitation = auth::invite_administrator(&db, id, email).await.unwrap();
    // Someone signs up with the address of the person invited.
    let session = visitor
        .ok("POST", "/auth/sign-up", account("Mallory", email))
        .await;
    assert_eq!(session["tenants"], json!([]));
    let mut mallory = with_session(&visitor, &session);
    mallory.tenant = Some(id.to_string());
    assert_eq!(mallory.get("/users").await.0, 403);
    // Only the link of the invitation opens the company.
    let body = json!({ "token": invitation, "password": "a long enough password" });
    let joined = visitor.ok("POST", "/auth/invitation", body).await;
    assert_eq!(joined["tenants"][0]["name"], "Norélia");
}

#[sqlx::test(migrations = false)]
async fn addresses_are_not_validated_yet(pool: PgPool) {
    let (_db, visitor) = installed(&pool).await;
    let login = json!({ "email": "ada@example.com", "password": "a long enough password" });
    let ada = with_session(&visitor, &visitor.ok("POST", "/auth/login", login).await);
    let settings = ada.get("/auth/site/settings").await.1;
    assert_eq!(settings["validate_emails"], false);
    // Never ignored.
    sqlx::query("UPDATE system.site SET validate_emails = true")
        .execute(&pool)
        .await
        .unwrap();
    let body = account("Claire", "claire@norelia.test");
    assert_eq!(visitor.status("POST", "/auth/sign-up", body).await, 503);
}

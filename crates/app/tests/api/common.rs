//! Helpers shared by the test files.

use std::time::Duration;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::request::Builder;
use axum::http::{Request, StatusCode};
use crm_kernel::auth::{self, Oidc};
use crm_kernel::culture::Culture;
use crm_kernel::{Db, Registry, SecretKey};
use serde_json::{Value, json};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{AssertSqlSafe, PgPool, Postgres, Transaction};
use tokio::sync::OnceCell;
use tower::ServiceExt;
use uuid::Uuid;

pub struct Client {
    pub app: Router,
    pub token: String,
    /// Tenant worked on, for sessions. API tokens belong to one.
    pub tenant: Option<String>,
}

impl Client {
    pub async fn send(&self, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let request = Request::builder().method(method).uri(format!("/api{path}"));
        self.finish(request, body).await
    }

    /// The same, whatever it takes from the views that programs read.
    pub async fn accept(&self, method: &str, path: &str, body: Value) -> Value {
        let request = Request::builder().method(method).uri(format!("/api{path}"));
        let request = request.header("x-accept-broken-views", "true");
        let (status, body) = self.finish(request, body).await;
        assert!(status.is_success(), "{method} {path}: {status} {body}");
        body
    }

    /// The same, for what looks like other records and is not one of them.
    pub async fn another(&self, method: &str, path: &str, body: Value) -> Value {
        let request = Request::builder().method(method).uri(format!("/api{path}"));
        let request = request.header("x-accept-similar", "true");
        let (status, body) = self.finish(request, body).await;
        assert!(status.is_success(), "{method} {path}: {status} {body}");
        body
    }

    /// The same as `send`, in spite of a rule that refuses it, for this reason.
    pub async fn insist(&self, why: &str, method: &str, path: &str, body: Value) -> (u16, Value) {
        let request = Request::builder().method(method).uri(format!("/api{path}"));
        let request = request.header("x-override-reason", crate::guards::percent(why));
        let (status, body) = self.finish(request, body).await;
        (status.as_u16(), body)
    }

    /// Asks for a file.
    pub async fn file(&self, path: &str, body: Value) -> (StatusCode, Vec<u8>) {
        let request = Request::builder().method("POST").uri(format!("/api{path}"));
        self.bytes(request, body.to_string()).await
    }

    /// Sends a file.
    pub async fn upload(&self, path: &str, file: Vec<u8>) -> (StatusCode, Value) {
        let request = Request::builder().method("POST").uri(format!("/api{path}"));
        let (status, bytes) = self.bytes(request, file).await;
        let answer = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, answer)
    }

    async fn finish(&self, request: Builder, body: Value) -> (StatusCode, Value) {
        let (status, bytes) = self.bytes(request, body.to_string()).await;
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn bytes(&self, mut request: Builder, body: impl Into<Body>) -> (StatusCode, Vec<u8>) {
        if let Some(tenant) = &self.tenant {
            request = request.header("x-tenant", tenant);
        }
        let request = request
            .header("authorization", format!("Bearer {}", self.token))
            .header("content-type", "application/json")
            .body(body.into())
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, bytes.to_vec())
    }

    /// Sends a request that must succeed.
    pub async fn ok(&self, method: &str, path: &str, body: Value) -> Value {
        let (status, body) = self.send(method, path, body).await;
        assert!(status.is_success(), "{method} {path}: {status} {body}");
        body
    }

    /// Sends a request and returns only its status.
    pub async fn status(&self, method: &str, path: &str, body: Value) -> u16 {
        self.send(method, path, body).await.0.as_u16()
    }

    pub async fn get(&self, path: &str) -> (StatusCode, Value) {
        self.send("GET", path, Value::Null).await
    }

    /// A profile with a role of its own, of the same name.
    pub async fn profile(&self, name: &str, permissions: &[&str]) -> Value {
        let role = json!({ "name": name, "permissions": permissions });
        let role = self.ok("POST", "/roles", role).await;
        let profile = json!({ "name": name, "role_id": role["id"] });
        self.ok("POST", "/profiles", profile).await
    }

    /// The customer account of this person, made if there is none. Whoever
    /// administers the CRM gives theirs all it wants.
    pub async fn customer(&self) -> Value {
        let mut profile = self.get("/auth/me").await.1;
        if profile["customers"] == json!([]) {
            let named = json!({ "name": "Group" });
            profile = self.ok("POST", "/auth/customers", named).await;
        }
        let customer = &profile["customers"][0];
        if customer["limits"].is_null() && profile["administers_crm"] == true {
            let main = self.get("/auth/servers").await.1[0]["id"].clone();
            let path = format!(
                "/auth/customers/{}/resources",
                customer["id"].as_str().unwrap()
            );
            let given = json!({ "server_id": main, "limits": null });
            self.ok("PUT", &path, given).await;
        }
        customer["id"].clone()
    }

    /// Asks for a tenant. Returns the profile once it is open, or failed.
    pub async fn create_tenant(&self, mut tenant: Value) -> Value {
        if tenant["customer_id"].is_null() {
            tenant["customer_id"] = self.customer().await;
        }
        let name = tenant["name"].as_str().unwrap().trim().to_owned();
        let profile = self.ok("POST", "/auth/tenants", tenant).await;
        self.settled(profile, &name).await
    }

    /// Waits for the end of a creation: on a busy machine, the answer comes
    /// before.
    pub async fn settled(&self, mut profile: Value, name: &str) -> Value {
        for _ in 0..300 {
            let creations = profile["creations"].as_array().unwrap();
            let goes_on = |c: &Value| c["name"] == name && c["failure"].is_null();
            if !creations.iter().any(goes_on) {
                return profile;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
            profile = self.get("/auth/me").await.1;
        }
        panic!("the creation never ends: {profile}");
    }

    pub async fn create(&self, name: &str, parent: Option<&str>) -> String {
        let (status, body) = self
            .send(
                "POST",
                "/accounts",
                json!({ "name": name, "status": "prospect", "parent_id": parent }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        body["id"].as_str().unwrap().to_owned()
    }
}

/// The modules of the CRM. Its scripts run in the program itself, not in that of the tests.
pub fn registry() -> Registry {
    let runner = crm_scripts::Runner::new(env!("CARGO_BIN_EXE_crm"));
    crm_app::registry().unwrap().with_scripts(runner)
}

/// Opens the CRM whose system database is that of the test.
pub async fn db(pool: &PgPool) -> Db {
    db_of(pool, &registry()).await
}

pub async fn db_of(pool: &PgPool, registry: &Registry) -> Db {
    // Once, before any other is made: a name given up is soon taken again.
    static SWEPT: OnceCell<()> = OnceCell::const_new();
    SWEPT.get_or_init(|| drop_leftovers(pool)).await;
    let opened = registry.open(pool.clone(), Some(secret_key())).await;
    opened.unwrap()
}

pub fn secret_key() -> SecretKey {
    SecretKey::new(&"ab".repeat(32)).unwrap()
}

pub fn app(db: &Db) -> Router {
    app_with(db, Oidc::disabled())
}

pub fn app_with(db: &Db, oidc: Oidc) -> Router {
    crm_app::router(&crm_app::registry().unwrap(), db.clone(), oidc)
}

pub async fn client(db: &Db, app: &Router, tenant: &str) -> Client {
    let tenant_id = auth::create_tenant(db, tenant, None, Culture::DEFAULT)
        .await
        .unwrap()
        .id;
    let token = auth::create_token(db, tenant_id, "test").await.unwrap();
    Client {
        app: app.clone(),
        token: token.secret,
        tenant: None,
    }
}

/// Goes straight into the database of the tenant of this name.
pub async fn inside(pool: &PgPool, tenant: &str) -> PgPool {
    let database: String =
        sqlx::query_scalar("SELECT database_name FROM system.tenants WHERE name = $1")
            .bind(tenant)
            .fetch_one(pool)
            .await
            .unwrap();
    let options = PgConnectOptions::clone(&pool.connect_options()).database(&database);
    PgPoolOptions::new()
        .max_connections(2)
        .connect_with(options)
        .await
        .unwrap()
}

/// Reads and changes the rows of a tenant in the system database.
pub async fn as_tenant(pool: &PgPool, id: Uuid) -> Transaction<'static, Postgres> {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query(
        "SELECT set_config('app.tenant_id', $1, true), set_config('app.actor', 'test', true),
                set_config('app.operation_id', gen_random_uuid()::text, true)",
    )
    .bind(id.to_string())
    .execute(&mut *tx)
    .await
    .unwrap();
    tx
}

/// sqlx deletes the database of a test that passed, and knows nothing of those
/// made for its tenants: they go at the next run.
async fn drop_leftovers(pool: &PgPool) {
    let leftovers: Vec<String> = sqlx::query_scalar(
        "SELECT datname::text FROM pg_database
         WHERE starts_with(shobj_description(oid, 'pg_database'), 'crm _sqlx_test_')",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    for name in leftovers {
        let drop = format!("DROP DATABASE \"{name}\"");
        let forced = format!("{drop} WITH (FORCE)");
        // An autovacuum refuses to be forced out, and leaves for a plain drop.
        if sqlx::raw_sql(AssertSqlSafe(forced))
            .execute(pool)
            .await
            .is_err()
        {
            let dropped = sqlx::raw_sql(AssertSqlSafe(drop)).execute(pool).await;
            dropped.unwrap();
        }
    }
    // With the accounts of those who read them.
    let accounts: Vec<String> = sqlx::query_scalar(
        "SELECT rolname::text FROM pg_roles
         WHERE rolname ~ '^crm_(g|r_[0-9a-f]{32})_[0-9a-f]{16}$' AND NOT EXISTS (
             SELECT FROM pg_database WHERE left(md5(datname::text), 16) = right(rolname::text, 16))",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    for account in accounts {
        let drop = format!("DROP ROLE IF EXISTS {account}");
        sqlx::raw_sql(AssertSqlSafe(drop))
            .execute(pool)
            .await
            .unwrap();
    }
}

/// Adds values to a list that the tenant made.
pub async fn fill(client: &Client, list: &str, names: &[&str]) {
    for name in names {
        let value = json!({ "labels": { "fr": name } });
        let path = format!("/schemas/lists/{list}/values");
        client.ok("POST", &path, value).await;
    }
}

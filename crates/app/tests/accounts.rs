//! End-to-end tests of the HTTP API, each on its own temporary database.

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use crm_kernel::{Db, Migration, Module, Registry, RegistryError, auth};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

struct Client {
    app: Router,
    token: String,
}

impl Client {
    async fn send(&self, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(format!("/api{path}"))
            .header("authorization", format!("Bearer {}", self.token))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn get(&self, path: &str) -> (StatusCode, Value) {
        self.send("GET", path, Value::Null).await
    }

    async fn create(&self, name: &str, parent: Option<&str>) -> String {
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

async fn app(pool: &PgPool) -> Router {
    let registry = crm_app::registry().unwrap();
    registry.prepare_database(pool).await.unwrap();
    registry.router(pool.clone())
}

async fn client(pool: &PgPool, app: &Router, tenant: &str) -> Client {
    let tenant_id = auth::create_tenant(pool, tenant).await.unwrap();
    let token = auth::create_token(pool, tenant_id, "test").await.unwrap();
    Client {
        app: app.clone(),
        token: token.secret,
    }
}

#[sqlx::test(migrations = false)]
async fn account_lifecycle(pool: PgPool) {
    let app = app(&pool).await;
    let client = client(&pool, &app, "Tenant").await;
    let id = client.create("  ACME  ", None).await;
    let path = format!("/accounts/{id}");

    let change = json!({ "version": 1, "account": { "name": "ACME SAS", "status": "customer" } });
    let (status, body) = client.send("PUT", &path, change.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        (&body["name"], &body["version"]),
        (&json!("ACME SAS"), &json!(2))
    );
    // Same version again: someone else's change must not be overwritten.
    assert_eq!(
        client.send("PUT", &path, change).await.0,
        StatusCode::CONFLICT
    );

    let address =
        json!({ "kind": "billing", "line1": "12 rue X", "city": "Paris", "country": "fr" });
    let (status, body) = client
        .send("POST", &format!("{path}/addresses"), address.clone())
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let address_path = format!("{path}/addresses/{}", body["id"].as_str().unwrap());
    let mut moved = address;
    moved["city"] = json!("Lyon");
    assert_eq!(
        client.send("PUT", &address_path, moved).await.0,
        StatusCode::OK
    );
    let (_, body) = client.get(&path).await;
    assert_eq!(body["addresses"][0]["city"], "Lyon");
    assert_eq!(body["addresses"][0]["country"], "FR");
    assert_eq!(
        client.send("DELETE", &address_path, Value::Null).await.0,
        StatusCode::NO_CONTENT
    );

    for _ in 0..2 {
        let (status, _) = client
            .send("POST", &format!("{path}/archive"), Value::Null)
            .await;
        assert_eq!(status, StatusCode::OK);
    }
    assert_eq!(client.get("/accounts").await.1["total"], 0);
    assert_eq!(client.get("/accounts?archived=true").await.1["total"], 1);
    client
        .send("POST", &format!("{path}/restore"), Value::Null)
        .await;
    assert_eq!(client.get("/accounts").await.1["total"], 1);

    let (_, history) = client.get(&format!("{path}/history")).await;
    let kinds: Vec<_> = history
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        [
            "account.restored",
            "account.archived",
            "account.address_removed",
            "account.address_updated",
            "account.address_added",
            "account.updated",
            "account.created",
        ]
    );
    assert_eq!(history[0]["actor"], "token:test");
}

#[sqlx::test(migrations = false)]
async fn list_searches_filters_and_paginates(pool: PgPool) {
    let app = app(&pool).await;
    let client = client(&pool, &app, "Tenant").await;
    for name in ["beta", "Alpha", "100% Bio"] {
        client.create(name, None).await;
    }
    let (_, page) = client.get("/accounts?limit=1&offset=1").await;
    assert_eq!(
        (&page["total"], &page["items"][0]["name"]),
        (&json!(3), &json!("Alpha"))
    );
    assert_eq!(client.get("/accounts?search=ALPH").await.1["total"], 1);
    assert_eq!(client.get("/accounts?search=%25").await.1["total"], 1);
    assert_eq!(client.get("/accounts?status=customer").await.1["total"], 0);
}

#[sqlx::test(migrations = false)]
async fn tenants_never_see_each_other(pool: PgPool) {
    let app = app(&pool).await;
    let first = client(&pool, &app, "First").await;
    let second = client(&pool, &app, "Second").await;
    let id = first.create("Secret", None).await;
    let path = format!("/accounts/{id}");

    assert_eq!(second.get("/accounts").await.1["total"], 0);
    let update = json!({ "version": 1, "account": { "name": "x", "status": "customer" } });
    let address = json!({ "kind": "other", "line1": "x", "city": "x", "country": "FR" });
    for (method, path, body) in [
        ("GET", path.clone(), Value::Null),
        ("PUT", path.clone(), update),
        ("POST", format!("{path}/archive"), Value::Null),
        ("GET", format!("{path}/history"), Value::Null),
        ("POST", format!("{path}/addresses"), address),
    ] {
        let (status, _) = second.send(method, &path, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
    }
    let child = json!({ "name": "x", "status": "prospect", "parent_id": id });
    assert_eq!(
        second.send("POST", "/accounts", child).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(first.get(&path).await.1["version"], 1);

    // Even a query without any tenant filter sees nothing: the database
    // itself enforces the isolation.
    for query in [
        "SELECT count(*) FROM accounts.accounts",
        "SELECT count(*) FROM kernel.events",
    ] {
        let visible: i64 = sqlx::query_scalar(query).fetch_one(&pool).await.unwrap();
        assert_eq!(visible, 0, "{query}");
    }
}

#[sqlx::test(migrations = false)]
async fn groups_cannot_loop(pool: PgPool) {
    let app = app(&pool).await;
    let client = client(&pool, &app, "Tenant").await;
    let top = client.create("Top", None).await;
    let middle = client.create("Middle", Some(&top)).await;
    let bottom = client.create("Bottom", Some(&middle)).await;
    for parent in [&top, &bottom] {
        let body = json!({
            "version": 1,
            "account": { "name": "Top", "status": "prospect", "parent_id": parent }
        });
        let (status, _) = client.send("PUT", &format!("/accounts/{top}"), body).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }
}

#[sqlx::test(migrations = false)]
async fn bad_requests_are_explained(pool: PgPool) {
    let app = app(&pool).await;
    let client = client(&pool, &app, "Tenant").await;
    for body in [
        json!({ "name": "  ", "status": "prospect" }),
        json!({ "name": "a\u{0}b", "status": "prospect" }),
        json!({ "name": "x".repeat(256), "status": "prospect" }),
        json!({ "name": "x", "status": "unknown" }),
        json!({ "name": "x", "status": "prospect", "typo": 1 }),
    ] {
        let (status, answer) = client.send("POST", "/accounts", body).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(answer["error"]["message"].is_string());
    }
    assert_eq!(
        client.get("/accounts/nope").await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        client.get("/accounts?limit=0").await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[sqlx::test(migrations = false)]
async fn access_requires_a_live_token(pool: PgPool) {
    let app = app(&pool).await;
    let tenant_id = auth::create_tenant(&pool, "Tenant").await.unwrap();
    let token = auth::create_token(&pool, tenant_id, "test").await.unwrap();
    let client = Client {
        app: app.clone(),
        token: token.secret,
    };
    assert_eq!(
        client.get("/modules").await,
        (StatusCode::OK, json!(["accounts"]))
    );
    auth::revoke_token(&pool, token.id).await.unwrap();
    assert_eq!(client.get("/accounts").await.0, StatusCode::UNAUTHORIZED);

    let anonymous = Request::get("/api/accounts").body(Body::empty()).unwrap();
    let response = app.oneshot(anonymous).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = false)]
async fn migrations_can_run_again(pool: PgPool) {
    for _ in 0..2 {
        crm_app::registry()
            .unwrap()
            .prepare_database(&pool)
            .await
            .unwrap();
    }
}

/// A second module plugged onto accounts, as future ones will be.
struct Plugin(&'static [Migration]);

impl Module for Plugin {
    fn name(&self) -> &'static str {
        "plugin"
    }
    fn dependencies(&self) -> &'static [&'static str] {
        &["accounts"]
    }
    fn migrations(&self) -> &'static [Migration] {
        self.0
    }
    fn routes(&self) -> Router<Db> {
        use axum::extract::State;
        use axum::routing::get;
        use crm_kernel::http::{Json, Path};
        use crm_kernel::{Context, Error, Result};

        async fn account_name(
            State(db): State<Db>,
            ctx: Context,
            Path(id): Path<uuid::Uuid>,
        ) -> Result<Json<String>> {
            let mut tx = db.begin(&ctx).await?;
            let account = crm_accounts::find(&mut tx, id).await?;
            Ok(Json(account.ok_or(Error::NotFound)?.name))
        }
        Router::new().route("/{id}", get(account_name))
    }
}

#[sqlx::test(migrations = false)]
async fn another_module_plugs_onto_accounts(pool: PgPool) {
    let registry = Registry::new(vec![
        Box::new(Plugin(&[])),
        Box::new(crm_accounts::Accounts),
    ])
    .unwrap();
    registry.prepare_database(&pool).await.unwrap();
    let app = registry.router(pool.clone());
    let client = client(&pool, &app, "Tenant").await;
    let id = client.create("ACME", None).await;
    assert_eq!(client.get(&format!("/plugin/{id}")).await.1, "ACME");
}

#[sqlx::test(migrations = false)]
async fn a_module_without_isolation_is_refused(pool: PgPool) {
    let unsafe_module = Plugin(&[Migration {
        version: 1,
        sql: "CREATE TABLE plugin.leaky (id int)",
    }]);
    let registry = Registry::new(vec![
        Box::new(unsafe_module),
        Box::new(crm_accounts::Accounts),
    ])
    .unwrap();
    assert!(matches!(
        registry.prepare_database(&pool).await,
        Err(RegistryError::UnprotectedTable { .. })
    ));
}

//! Helpers shared by the test files.

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use crm_kernel::Registry;
use crm_kernel::auth::{self, Oidc};
use crm_kernel::culture::Culture;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

pub struct Client {
    pub app: Router,
    pub token: String,
    /// Tenant worked on, for sessions. API tokens belong to one.
    pub tenant: Option<String>,
}

impl Client {
    pub async fn send(&self, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let mut request = Request::builder().method(method).uri(format!("/api{path}"));
        if let Some(tenant) = &self.tenant {
            request = request.header("x-tenant", tenant);
        }
        let request = request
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

pub async fn app(pool: &PgPool) -> Router {
    app_with(pool, Oidc::disabled()).await
}

pub async fn app_with(pool: &PgPool, oidc: Oidc) -> Router {
    app_of(pool, &crm_app::registry().unwrap(), oidc).await
}

pub async fn app_of(pool: &PgPool, registry: &Registry, oidc: Oidc) -> Router {
    registry.prepare_database(pool).await.unwrap();
    crm_app::router(registry, pool.clone(), oidc)
}

pub async fn client(pool: &PgPool, app: &Router, tenant: &str) -> Client {
    let tenant_id = auth::create_tenant(pool, tenant, None, Culture::DEFAULT)
        .await
        .unwrap()
        .id;
    let token = auth::create_token(pool, tenant_id, "test").await.unwrap();
    Client {
        app: app.clone(),
        token: token.secret,
        tenant: None,
    }
}

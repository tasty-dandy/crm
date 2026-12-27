//! Helpers shared by the test files.

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use crm_kernel::auth;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

pub struct Client {
    pub app: Router,
    pub token: String,
}

impl Client {
    pub async fn send(&self, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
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
    let registry = crm_app::registry().unwrap();
    registry.prepare_database(pool).await.unwrap();
    registry.router(pool.clone())
}

pub async fn client(pool: &PgPool, app: &Router, tenant: &str) -> Client {
    let tenant_id = auth::create_tenant(pool, tenant).await.unwrap();
    let token = auth::create_token(pool, tenant_id, "test").await.unwrap();
    Client {
        app: app.clone(),
        token: token.secret,
    }
}

//! The screens, served next to the API.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::json;
use sqlx::PgPool;
use tower::ServiceExt;

use crate::common::{app, client, db};

#[sqlx::test(migrations = false)]
async fn screens_never_hide_the_api(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let (status, body) = client.get("/nothing").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], json!("not_found"));

    let status = async |method: &str, path: &str| {
        let request = Request::builder().method(method).uri(path);
        let request = request.body(Body::empty()).unwrap();
        app.clone().oneshot(request).await.unwrap().status()
    };
    // A missing asset must not be answered with a page.
    assert_eq!(status("GET", "/assets/old.js").await, 404);
    assert_eq!(status("POST", "/tenant").await, 405);
    assert_eq!(status("GET", "/health").await, 200);
}

use crate::common::{Client, app, client, db, db_of, inside};
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use crm_kernel::culture::Culture;
use crm_kernel::{Db, Error, Migration, Module, Registry, auth};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

#[sqlx::test(migrations = false)]
async fn account_lifecycle(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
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

    let (_, first) = client.get(&format!("{path}/history?limit=3")).await;
    let last = &first[2]["id"];
    let (_, next) = client
        .get(&format!("{path}/history?limit=3&before={last}"))
        .await;
    assert_eq!(next[0], history[3]);
}

#[sqlx::test(migrations = false)]
async fn list_searches_filters_and_paginates(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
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
    let db = db(&pool).await;
    let app = app(&db);
    let first = client(&db, &app, "First").await;
    let second = client(&db, &app, "Second").await;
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

    // They are in databases of their own.
    for (tenant, expected) in [("First", 1), ("Second", 0)] {
        let found: i64 = sqlx::query_scalar("SELECT count(*) FROM accounts.accounts")
            .fetch_one(&inside(&pool, tenant).await)
            .await
            .unwrap();
        assert_eq!(found, expected, "{tenant}");
    }
}

#[sqlx::test(migrations = false)]
async fn groups_cannot_loop(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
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
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    for body in [
        json!({ "name": "  ", "status": "prospect" }),
        json!({ "name": "a\u{0}b", "status": "prospect" }),
        json!({ "name": "x".repeat(256), "status": "prospect" }),
        json!({ "name": "x", "status": "unknown" }),
        json!({ "name": "x", "status": "prospect", "typo": 1 }),
    ] {
        let (status, answer) = client.send("POST", "/accounts", body).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(answer["error"]["code"].is_string());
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
    let db = db(&pool).await;
    let app = app(&db);
    let tenant_id = auth::create_tenant(&db, "Tenant", None, Culture::DEFAULT)
        .await
        .unwrap()
        .id;
    let token = auth::create_token(&db, tenant_id, "test").await.unwrap();
    let client = Client {
        app: app.clone(),
        token: token.secret,
        tenant: None,
    };
    assert_eq!(
        client.get("/modules").await,
        (
            StatusCode::OK,
            json!([
                "schemas",
                "guards",
                "presets",
                "services",
                "widgets",
                "webhooks",
                "agenda",
                "workflows",
                "relations",
                "refusals",
                "records",
                "linked",
                "territories",
                "accounts",
                "contacts",
                "transactions",
                "imports",
                "public_forms",
                "feed",
                "views",
                "search"
            ])
        )
    );
    auth::revoke_token(&db, tenant_id, token.id).await.unwrap();
    assert_eq!(client.get("/accounts").await.0, StatusCode::UNAUTHORIZED);

    let anonymous = Request::get("/api/accounts").body(Body::empty()).unwrap();
    let response = app.oneshot(anonymous).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

/// As after a new start of the program.
#[sqlx::test(migrations = false)]
async fn what_is_up_to_date_opens_again(pool: PgPool) {
    let first = db(&pool).await;
    let mut client = client(&first, &app(&first), "Tenant").await;
    client.create("ACME", None).await;
    client.app = app(&db(&pool).await);
    assert_eq!(client.get("/accounts").await.1["total"], 1);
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
            let mut tx = db.begin(&ctx, crm_accounts::READ).await?;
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
        Box::new(crm_guards::Guards),
        Box::new(crm_schemas::Schemas {
            tables: &[crm_accounts::TABLE],
        }),
    ])
    .unwrap();
    let db = db_of(&pool, &registry).await;
    let app = registry.router(db.clone(), auth::Oidc::disabled());
    let client = client(&db, &app, "Tenant").await;
    let id = client.create("ACME", None).await;
    assert_eq!(client.get(&format!("/plugin/{id}")).await.1, "ACME");
}

const UNTRACKED: [Migration; 1] = [Migration {
    version: 1,
    sql: "CREATE TABLE plugin.t (id uuid)",
}];
const UNGUARDED: [Migration; 1] = [Migration {
    version: 1,
    sql: "CREATE TABLE plugin.t (id uuid); SELECT kernel.track_table('plugin.t');",
}];

/// No tenant can be made with a module that does not track or guard its tables.
#[sqlx::test(migrations = false)]
async fn unsafe_modules_are_refused(pool: PgPool) {
    for (migrations, forgotten) in [
        (&UNTRACKED, "kernel.track_table"),
        (&UNGUARDED, "kernel.guard_records"),
    ] {
        let registry = Registry::new(vec![
            Box::new(Plugin(migrations)),
            Box::new(crm_accounts::Accounts),
            Box::new(crm_guards::Guards),
            Box::new(crm_schemas::Schemas {
                tables: &[crm_accounts::TABLE],
            }),
        ])
        .unwrap();
        let db = db_of(&pool, &registry).await;
        let refused = auth::create_tenant(&db, "Tenant", None, Culture::DEFAULT).await;
        let Err(Error::Internal(why)) = refused else {
            panic!("accepted without {forgotten}");
        };
        assert!(why.contains("plugin.t") && why.contains(forgotten), "{why}");
    }
    // Nothing remains of it.
    let left: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM system.tenants)
              + (SELECT count(*) FROM pg_database
                 WHERE shobj_description(oid, 'pg_database')
                     LIKE concat('crm ', current_database(), ' %'))",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(left, 0);
}

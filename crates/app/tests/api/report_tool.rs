//! Going to the tool for reports, and staying there only as long as the CRM allows it. Here a
//! little server stands in for it: the real one is tried by `superset/tests/live.py`.

use axum::Router;
use axum::routing::get;
use crm_kernel::Db;
use crm_kernel::auth::ReportTool;
use crm_kernel::services::Url;
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use sqlx::postgres::PgConnectOptions;
use sqlx::{Connection, PgConnection, PgPool};

use crate::backups::join_as;
use crate::common::{Client, app, db, db_of, registry};
use crate::feed::expose;
use crate::users::tenant;

const SECRET: &str = "a secret that the tool and the CRM share";
const OPEN: &str = "/auth/report-tool";

/// As the tool makes them: `superset/crm.py`.
fn secret_for(purpose: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(SECRET.as_bytes()).unwrap();
    mac.update(purpose.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

fn tool_at(internal: &str) -> ReportTool {
    let address = "https://reports.example.com".parse().unwrap();
    let internal: Url = internal.parse().unwrap();
    ReportTool::new(address, internal, SECRET.to_owned()).unwrap()
}

/// That nobody started.
pub fn tool() -> ReportTool {
    tool_at("http://127.0.0.1:9")
}

/// The database that the CRM makes for it, as the tool enters it.
pub async fn enter(pool: &PgPool) -> PgConnection {
    let system: String = sqlx::query_scalar("SELECT current_database()::text")
        .fetch_one(pool)
        .await
        .unwrap();
    let name = format!("{}_superset", &system[..system.len().min(50)]);
    let options = PgConnectOptions::clone(&pool.connect_options())
        .username(&name)
        .password(&secret_for("database"))
        .database(&name);
    PgConnection::connect_with(&options).await.unwrap()
}

async fn running() -> ReportTool {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let site = Router::new().route("/health", get(async || "OK"));
    tokio::spawn(async move { axum::serve(listener, site).await });
    tool_at(&address)
}

/// What the tool asks to the CRM.
async fn asks(db: &Db, what: &str, body: Value, secret: &str) -> (u16, Value) {
    let tool = Client {
        app: app(db),
        token: secret.to_owned(),
        tenant: None,
    };
    let path = format!("/incoming/report-tool/{what}");
    let (status, answer) = tool.send("POST", &path, body).await;
    (status.as_u16(), answer)
}

fn going(company: &Client) -> Value {
    json!({ "tenant_id": company.tenant, "language": "es" })
}

async fn code(person: &Client) -> String {
    let way = person.ok("POST", OPEN, going(person)).await;
    let url: Url = way["url"].as_str().unwrap().parse().unwrap();
    assert_eq!(url.host_str(), Some("reports.example.com"));
    assert_eq!(url.path(), "/login/");
    assert!(url.query().unwrap().ends_with("&lang=es"));
    let (_, code) = url.query_pairs().next().unwrap();
    code.into_owned()
}

/// Goes there. Returns what the CRM tells the tool.
async fn visit(db: &Db, person: &Client) -> Value {
    let body = json!({ "code": code(person).await });
    let (status, entered) = asks(db, "enter", body, &secret_for("calls")).await;
    assert_eq!(status, 200, "{entered}");
    entered
}

async fn goes_on(db: &Db, entered: &Value) -> bool {
    let body = json!({ "visit": entered["visit"] });
    match asks(db, "check", body, &secret_for("calls")).await.0 {
        204 => true,
        401 | 403 => false,
        status => panic!("{status}"),
    }
}

#[sqlx::test(migrations = false)]
async fn a_visit_lasts_as_long_as_the_crm_allows_it(pool: PgPool) {
    let db = db_of(&pool, &registry().with_report_tool(running().await)).await;
    let (company, ada) = tenant(&db, &app(&db), "Tenant", "ada@example.com").await;
    expose(&ada, &[("account", &[])]).await;
    let maker = json!({ "name": "Maker", "permissions": ["accounts.read", "reports.create"] });
    let maker = ada.ok("POST", "/roles", maker).await;
    let reader = json!({ "name": "Reader", "permissions": ["accounts.read"] });
    let reader = ada.ok("POST", "/roles", reader).await;
    let bob = join_as(&ada, "bob", &maker["id"]).await;
    let zoe = join_as(&ada, "zoe", &maker["id"]).await;
    let max = join_as(&ada, "max", &reader["id"]).await;

    // The button is only there for those who may.
    let told = bob.ok("GET", "/report-tool", Value::Null).await;
    assert_eq!(told["open"]["key"], "open");
    assert_eq!(told["open"]["off"], Value::Null);
    let told = max.ok("GET", "/report-tool", Value::Null).await;
    assert_eq!(told["open"], Value::Null);
    assert_eq!(max.status("POST", OPEN, going(&max)).await, 403);

    let entered = visit(&db, &bob).await;
    assert_eq!(entered["tenant"], json!(company));
    assert_eq!(entered["person_name"], "bob");
    let tables = entered["tables"].as_array().unwrap();
    let accounts = tables.iter().find(|one| one["name"] == "account").unwrap();
    let columns = accounts["columns"].as_array().unwrap();
    let id = json!({ "name": "id", "kind": "uuid" });
    assert!(columns.contains(&id), "{columns:?}");
    assert!(goes_on(&db, &entered).await);

    // A code is good once, and only for the tool.
    let once = json!({ "code": code(&bob).await });
    for wrong in ["", "wrong", &secret_for("database")] {
        assert_eq!(asks(&db, "enter", once.clone(), wrong).await.0, 401);
        let body = json!({ "visit": entered["visit"] });
        assert_eq!(asks(&db, "check", body, wrong).await.0, 401);
    }
    let good = secret_for("calls");
    assert_eq!(asks(&db, "enter", once.clone(), &good).await.0, 200);
    assert_eq!(asks(&db, "enter", once, &good).await.0, 401);
    let late = json!({ "code": code(&bob).await });
    let later = "UPDATE system.report_visits SET expires_at = now() - interval '1 second'";
    sqlx::query(later).execute(&pool).await.unwrap();
    assert_eq!(asks(&db, "enter", late, &good).await.0, 401);
    // What is over is only the code: who is there stays.
    assert!(goes_on(&db, &entered).await);

    // Without the right, out of the company, or signed out.
    let of_zoe = visit(&db, &zoe).await;
    let of_ada = visit(&db, &ada).await;
    let path = format!("/roles/{}", maker["id"].as_str().unwrap());
    let less = json!({ "name": "Maker", "permissions": ["accounts.read"] });
    ada.ok("PUT", &path, less).await;
    assert!(!goes_on(&db, &entered).await);
    let more = json!({ "name": "Maker", "permissions": ["accounts.read", "reports.create"] });
    ada.ok("PUT", &path, more).await;
    assert!(goes_on(&db, &entered).await);
    let path = format!("/users/{}", of_zoe["person"].as_str().unwrap());
    ada.ok("DELETE", &path, Value::Null).await;
    assert!(!goes_on(&db, &of_zoe).await);
    bob.ok("POST", "/auth/logout", Value::Null).await;
    assert!(!goes_on(&db, &entered).await);
    assert!(goes_on(&db, &of_ada).await);
}

#[sqlx::test(migrations = false)]
async fn the_crm_does_without_the_tool(pool: PgPool) {
    // None at all.
    let without = db(&pool).await;
    let (_, ada) = tenant(&without, &app(&without), "Tenant", "ada@example.com").await;
    let told = ada.ok("GET", "/report-tool", Value::Null).await;
    assert_eq!(told["open"], Value::Null);
    assert_eq!(ada.status("POST", OPEN, going(&ada)).await, 404);
    let any = json!({ "code": "rapport_0" });
    assert_eq!(asks(&without, "enter", any, "").await.0, 404);

    // One that is stopped: the rest works, and the button says why it does not.
    let stopped = db_of(&pool, &registry().with_report_tool(tool())).await;
    let ada = Client {
        app: app(&stopped),
        ..ada
    };
    let (status, answer) = ada.send("POST", OPEN, going(&ada)).await;
    assert_eq!(status, 409, "{answer}");
    assert_eq!(answer["error"]["reason"], "report_tool_stopped");
    ada.ok("GET", "/accounts", Value::Null).await;
}

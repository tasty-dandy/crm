//! Servers of databases, seen and set by whoever administers the CRM.

use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::postgres::PgConnectOptions;
use uuid::Uuid;

use crate::common::{Client, app, as_tenant, db, db_of, secret_key};

const PASSWORD: &str = "a long enough password";
const SERVERS: &str = "/auth/servers";

async fn administrator(db: &Db) -> Client {
    let mut client = Client {
        app: app(db),
        token: String::new(),
        tenant: None,
    };
    let account = json!({ "name": "Ada", "email": "ada@example.com", "password": PASSWORD });
    let session = client.ok("POST", "/auth/setup", account).await;
    client.token = session["token"].as_str().unwrap().to_owned();
    client
}

/// The server of the tests, as if it were another one.
fn login() -> Value {
    let url = std::env::var("DATABASE_URL").unwrap();
    let options: PgConnectOptions = url.parse().unwrap();
    let password = url.split_once("://").unwrap().1.split_once('@').unwrap().0;
    json!({
        "host": "127.0.0.1",
        "port": options.get_port(),
        "username": options.get_username(),
        "password": password.split_once(':').unwrap().1,
    })
}

fn with(mut value: Value, name: &str, other: Value) -> Value {
    value[name] = other;
    value
}

fn server(name: &str, login: Value) -> Value {
    json!({ "name": name, "space_gb": 250, "login": login })
}

/// Says that the database of a tenant is on another server.
async fn place(pool: &PgPool, id: &str, server: &str) {
    let id: Uuid = id.parse().unwrap();
    let mut tx = as_tenant(pool, id).await;
    for sql in [
        "INSERT INTO system.events (kind, version, entity_id)
         SELECT 'tenant.moved', 1, $1 WHERE $2 <> ''",
        "UPDATE system.tenants SET server_id = $2::uuid WHERE id = $1",
    ] {
        let query = sqlx::query(sql).bind(id).bind(server);
        query.execute(&mut *tx).await.unwrap();
    }
    tx.commit().await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn a_server_is_added_once_it_suits(pool: PgPool) {
    let ada = administrator(&db(&pool).await).await;
    let test = format!("{SERVERS}/test");
    let found = ada.ok("POST", &test, login()).await;
    assert!(found["version"].as_i64().unwrap() >= 16);

    for (name, value, status, reason) in [
        ("host", json!(" "), 422, "required"),
        (
            "host",
            json!("/var/run/postgresql"),
            422,
            "server_host_format",
        ),
        ("port", json!(0), 422, "out_of_range"),
        ("port", json!(70_000), 422, "out_of_range"),
        ("username", json!(""), 422, "required"),
        ("password", json!(""), 422, "required"),
        // Nobody answers there.
        ("port", json!(1), 422, "server_unreachable"),
        ("password", json!("wrong"), 422, "server_refuses"),
    ] {
        let wrong = with(login(), name, value);
        let (found, body) = ada.send("POST", &test, wrong.clone()).await;
        assert_eq!(
            (found.as_u16(), &body["error"]["reason"]),
            (status, &json!(reason))
        );
        // Nothing that was typed comes back.
        assert!(!body.to_string().contains("127.0.0.1"), "{body}");
        let (added, body) = ada.send("POST", SERVERS, server("Nantes", wrong)).await;
        assert_eq!(
            (added.as_u16(), &body["error"]["reason"]),
            (status, &json!(reason))
        );
    }
    let bare = json!({ "name": "Nantes", "space_gb": 0, "login": login() });
    assert_eq!(ada.status("POST", SERVERS, bare).await, 422);
    let unknown = json!({ "name": "Nantes", "space_gb": 1, "login": null });
    assert_eq!(ada.status("POST", SERVERS, unknown).await, 422);
    assert_eq!(ada.get(SERVERS).await.1.as_array().unwrap().len(), 1);

    let added = ada.ok("POST", SERVERS, server(" Nantes ", login())).await;
    assert_eq!(added["databases"], json!([]));
    let servers = ada.get(SERVERS).await.1;
    assert_eq!(servers[0]["name"], "CRM");
    assert_eq!(servers[0]["host"], Value::Null);
    assert_eq!(servers[0]["databases"], 1);
    assert!(servers[0]["used"].as_i64().unwrap() > 0);
    assert_eq!(servers[1], added["server"]);
    assert_eq!(servers[1]["name"], "Nantes");
    assert_eq!(servers[1]["space_gb"], 250);
    assert_eq!(servers[1]["used"], 0);
    assert_eq!(servers[1]["unreachable_since"], Value::Null);
    assert!(servers[1].get("password").is_none());

    // One connection for each server, and for each name.
    let (status, body) = ada.send("POST", SERVERS, server("Lyon", login())).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"]["reason"], "server_exists");
    assert_eq!(body["error"]["name"], "Nantes");
    let other = with(login(), "host", json!("LOCALHOST"));
    let (status, body) = ada.send("POST", SERVERS, server("Nantes", other)).await;
    assert_eq!(
        (status.as_u16(), &body["error"]["field"]),
        (409, &json!("name"))
    );

    let stored: Vec<u8> =
        sqlx::query_scalar("SELECT password FROM system.servers WHERE name = 'Nantes'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let id = servers[1]["id"].as_str().unwrap().parse().unwrap();
    let kept = secret_key().decrypt(id, &stored).unwrap();
    assert_eq!(json!(kept), login()["password"]);
}

#[sqlx::test(migrations = false)]
async fn a_tenant_works_on_another_server(pool: PgPool) {
    let db = db(&pool).await;
    let mut ada = administrator(&db).await;
    let profile = ada.create_tenant(json!({ "name": "Norélia" })).await;
    let tenant = profile["tenants"][0]["id"].as_str().unwrap().to_owned();
    let main = ada.get(SERVERS).await.1[0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let content = ada.get(&format!("{SERVERS}/{main}")).await.1;
    assert_eq!(content["server"]["databases"], 2);
    let tenants = content["databases"].as_array().unwrap();
    assert!(tenants.iter().any(|d| d["tenant"].is_null()));
    assert!(tenants.iter().all(|d| d["size"].as_i64().unwrap() > 0));

    let added = ada.ok("POST", SERVERS, server("Nantes", login())).await;
    let id = added["server"]["id"].as_str().unwrap().to_owned();
    let path = format!("{SERVERS}/{id}");
    place(&pool, &tenant, &id).await;
    ada.tenant = Some(tenant.clone());
    assert_eq!(ada.status("GET", "/users", Value::Null).await, 200);
    let content = ada.get(&path).await.1;
    assert_eq!(content["databases"][0]["tenant"], "Norélia");
    assert_eq!(content["databases"][0]["size"], content["server"]["used"]);

    let (status, body) = ada.send("DELETE", &path, Value::Null).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"]["reason"], "server_in_use");
    assert_eq!(body["error"]["count"], 1);

    // Its database is not there: the connection leads elsewhere.
    let sql = "UPDATE system.tenants SET database_name = $1 WHERE id = $2::text::uuid";
    let rename = async |name: String| {
        let mut tx = as_tenant(&pool, tenant.parse().unwrap()).await;
        let event = "INSERT INTO system.events (kind, version, entity_id)
                     SELECT 'tenant.moved', 1, $2::text::uuid WHERE $1 <> ''";
        for sql in [event, sql] {
            let query = sqlx::query(sql).bind(&name).bind(&tenant);
            query.execute(&mut *tx).await.unwrap();
        }
        tx.commit().await.unwrap();
    };
    let name = content["databases"][0]["name"].as_str().unwrap().to_owned();
    rename("elsewhere".to_owned()).await;
    let other = with(login(), "host", json!("localhost"));
    let (status, body) = ada
        .send("PUT", &path, server("Nantes", other.clone()))
        .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"]["reason"], "server_lacks_databases");
    assert_eq!(ada.get(&path).await.1["databases"][0]["size"], Value::Null);
    rename(name).await;
    let changed = ada.ok("PUT", &path, server("Nantes", other)).await;
    assert_eq!(changed["server"]["host"], "localhost");
    assert_eq!(ada.status("GET", "/users", Value::Null).await, 200);

    place(&pool, &tenant, &main).await;
    assert_eq!(ada.status("DELETE", &path, Value::Null).await, 204);
    assert_eq!(ada.get(&path).await.0, 404);
    assert_eq!(ada.status("DELETE", &path, Value::Null).await, 404);
}

#[sqlx::test(migrations = false)]
async fn a_silent_server_does_not_hide_the_others(pool: PgPool) {
    let ada = administrator(&db(&pool).await).await;
    let added = ada.ok("POST", SERVERS, server("Nantes", login())).await;
    let id = added["server"]["id"].as_str().unwrap();
    let path = format!("{SERVERS}/{id}");
    let set_port = async |port: Value| {
        sqlx::query("UPDATE system.servers SET port = $1 WHERE name = 'Nantes'")
            .bind(i32::try_from(port.as_i64().unwrap()).unwrap())
            .execute(&pool)
            .await
            .unwrap();
    };
    set_port(json!(1)).await;
    let servers = ada.get(SERVERS).await.1;
    assert!(servers[0]["used"].is_i64());
    assert_eq!(servers[1]["used"], Value::Null);
    let since = servers[1]["unreachable_since"].clone();
    assert!(since.is_string());
    // Since the first time.
    assert_eq!(ada.get(SERVERS).await.1[1]["unreachable_since"], since);
    let (status, body) = ada.send("POST", &format!("{path}/test"), Value::Null).await;
    assert_eq!(
        (status.as_u16(), &body["error"]["reason"]),
        (422, &json!("server_unreachable"))
    );

    // What does not need it can be changed.
    let renamed = ada.ok("PUT", &path, server("Loire", Value::Null)).await;
    assert_eq!(renamed["server"]["name"], "Loire");
    sqlx::query("UPDATE system.servers SET name = 'Nantes' WHERE name = 'Loire'")
        .execute(&pool)
        .await
        .unwrap();
    set_port(login()["port"].clone()).await;
    assert_eq!(
        ada.get(&path).await.1["server"]["unreachable_since"],
        Value::Null
    );
    ada.ok("POST", &format!("{path}/test"), Value::Null).await;
}

#[sqlx::test(migrations = false)]
async fn the_server_of_the_crm_stays(pool: PgPool) {
    let ada = administrator(&db(&pool).await).await;
    let main = ada.get(SERVERS).await.1[0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("{SERVERS}/{main}");
    let named = ada.ok("PUT", &path, server("Principal", Value::Null)).await;
    assert_eq!(named["server"]["name"], "Principal");
    assert_eq!(named["server"]["space_gb"], 250);
    for (method, path, body) in [
        ("PUT", &path, server("Principal", login())),
        ("DELETE", &path, Value::Null),
        ("POST", &format!("{path}/test"), Value::Null),
    ] {
        let (status, body) = ada.send(method, path, body).await;
        assert_eq!(
            (status.as_u16(), &body["error"]["reason"]),
            (409, &json!("main_server"))
        );
    }
}

#[sqlx::test(migrations = false)]
async fn only_the_administrator_of_the_crm_sees_them(pool: PgPool) {
    let mut ada = administrator(&db(&pool).await).await;
    let account = json!({ "name": "Eve", "email": "eve@example.com", "password": PASSWORD });
    let session = ada.ok("POST", "/auth/sign-up", account).await;
    ada.token = session["token"].as_str().unwrap().to_owned();
    let some = format!("{SERVERS}/{}", Uuid::nil());
    for (method, path, body) in [
        ("GET", SERVERS, Value::Null),
        ("POST", SERVERS, server("Nantes", login())),
        ("POST", &format!("{SERVERS}/test"), login()),
        ("GET", &some, Value::Null),
        ("PUT", &some, server("Nantes", login())),
        ("DELETE", &some, Value::Null),
        ("POST", &format!("{some}/test"), Value::Null),
    ] {
        assert_eq!(ada.status(method, path, body).await, 403, "{method} {path}");
    }
}

#[sqlx::test(migrations = false)]
async fn without_a_key_no_password_is_taken(pool: PgPool) {
    db_of(&pool, &crm_app::registry().unwrap()).await;
    let db = crm_app::registry().unwrap().open(pool, None).await.unwrap();
    let ada = administrator(&db).await;
    let (status, body) = ada.send("POST", SERVERS, server("Nantes", login())).await;
    assert_eq!(
        (status.as_u16(), &body["error"]["reason"]),
        (409, &json!("no_secret_key"))
    );
    let test = format!("{SERVERS}/test");
    assert_eq!(ada.status("POST", &test, login()).await, 409);
}

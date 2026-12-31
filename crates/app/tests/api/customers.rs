//! What customer accounts may use, given by whoever administers the CRM.

use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{Client, app, as_tenant, db, secret_key};

const PASSWORD: &str = "a long enough password";
const CUSTOMERS: &str = "/auth/customers";

async fn enter(db: &Db, route: &str, name: &str) -> Client {
    let mut client = Client {
        app: app(db),
        token: String::new(),
        tenant: None,
    };
    let email = format!("{}@example.com", name.to_lowercase());
    let account = json!({ "name": name, "email": email, "password": PASSWORD });
    let session = client.ok("POST", route, account).await;
    client.token = session["token"].as_str().unwrap().to_owned();
    client
}

/// Ada administers the CRM. Claire then Hugo have a customer account.
async fn start(pool: &PgPool) -> (Client, Client) {
    let db = db(pool).await;
    let ada = enter(&db, "/auth/setup", "Ada").await;
    let claire = enter(&db, "/auth/sign-up", "Claire").await;
    let hugo = enter(&db, "/auth/sign-up", "Hugo").await;
    for (client, name) in [(&claire, "Groupe Norélia"), (&hugo, "Scierie Morel")] {
        client.ok("POST", CUSTOMERS, json!({ "name": name })).await;
    }
    (ada, claire)
}

fn given(server: &Value, tenants: i64, space_gb: i64) -> Value {
    json!({ "server_id": server, "limits": { "tenants": tenants, "space_gb": space_gb } })
}

/// A server that nothing listens to.
async fn silent_server(pool: &PgPool) -> Value {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO system.servers (id, name, host, port, username, password, space_gb)
         VALUES ($1, 'Nantes', '127.0.0.1', 1, 'crm', $2, 100)",
    )
    .bind(id)
    .bind(secret_key().encrypt(id, "secret").unwrap())
    .execute(pool)
    .await
    .unwrap();
    json!(id)
}

#[sqlx::test(migrations = false)]
async fn a_customer_account_waits_for_its_resources(pool: PgPool) {
    let (ada, _) = start(&pool).await;
    let customers = ada.get(CUSTOMERS).await.1;
    // The latest first.
    assert_eq!(customers[0]["name"], "Scierie Morel");
    let claire = customers[1].clone();
    assert_eq!(claire["creator"], "Claire");
    assert_eq!(claire["creator_email"], "claire@example.com");
    assert_eq!(claire["resources"], Value::Null);
    assert_eq!(
        (&claire["tenants"], &claire["used"]),
        (&json!(0), &json!(0))
    );

    let path = format!("{CUSTOMERS}/{}", claire["id"].as_str().unwrap());
    let nantes = silent_server(&pool).await;
    let before = ada.get(&path).await.1;
    assert_eq!(before["customer"], claire);
    let main = before["servers"][0]["id"].clone();
    assert_eq!(before["servers"][0]["space_gb"], Value::Null);
    let choice = json!({ "id": nantes, "name": "Nantes", "space_gb": 100, "allocated_gb": 0 });
    assert_eq!(before["servers"][1], choice);

    let resources = format!("{path}/resources");
    for (name, value) in [
        ("tenants", 0),
        ("tenants", 1001),
        ("space_gb", 0),
        ("space_gb", -5),
    ] {
        let mut wrong = given(&main, 3, 50);
        wrong["limits"][name] = json!(value);
        let (status, body) = ada.send("PUT", &resources, wrong).await;
        assert_eq!(
            (status.as_u16(), &body["error"]["field"]),
            (422, &json!(name))
        );
    }
    let gone = given(&json!(Uuid::nil()), 3, 50);
    let (status, body) = ada.send("PUT", &resources, gone).await;
    assert_eq!(
        (status.as_u16(), &body["error"]["reason"]),
        (409, &json!("server_gone"))
    );
    let nobody = format!("{CUSTOMERS}/{}/resources", Uuid::nil());
    assert_eq!(ada.status("PUT", &nobody, given(&main, 3, 50)).await, 404);

    let after = ada.ok("PUT", &resources, given(&nantes, 3, 50)).await;
    let resources_of = json!({ "server_id": nantes, "tenants": 3, "space_gb": 50 });
    assert_eq!(after["customer"]["resources"], resources_of);
    // Its own are not in the way of its next ones.
    assert_eq!(after["servers"][1]["allocated_gb"], 0);
    let customers = ada.get(CUSTOMERS).await.1;
    assert_eq!(customers[0]["resources"], Value::Null);
    assert_eq!(customers[1]["name"], "Groupe Norélia");

    // More than the server holds: accepted.
    let hugo = customers[0]["id"].as_str().unwrap();
    let hugo = format!("{CUSTOMERS}/{hugo}/resources");
    let content = ada.ok("PUT", &hugo, given(&nantes, 1, 80)).await;
    assert_eq!(content["servers"][1]["allocated_gb"], 50);
    let servers = ada.get("/auth/servers").await.1;
    assert_eq!(servers[1]["allocated_gb"], 130);
    assert_eq!(servers[0]["allocated_gb"], 0);

    // Kept for them, even without any database.
    let server = format!("/auth/servers/{}", nantes.as_str().unwrap());
    let (status, body) = ada.send("DELETE", &server, Value::Null).await;
    assert_eq!(
        (status.as_u16(), &body["error"]["reason"]),
        (409, &json!("server_allocated"))
    );
    assert_eq!(body["error"]["count"], 2);
}

#[sqlx::test(migrations = false)]
async fn what_a_customer_account_uses_is_known(pool: PgPool) {
    let (ada, _) = start(&pool).await;
    let customer = ada.get(CUSTOMERS).await.1[1]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("{CUSTOMERS}/{customer}");
    let profile = ada.create_tenant(json!({ "name": "Norélia" })).await;
    let tenant: Uuid = profile["tenants"][0]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let change = async |sql: &'static str, id: Uuid| {
        let mut tx = as_tenant(&pool, tenant).await;
        sqlx::query(
            "INSERT INTO system.events (kind, version, entity_id) VALUES ('tenant.moved', 1, $1)",
        )
        .bind(tenant)
        .execute(&mut *tx)
        .await
        .unwrap();
        let query = sqlx::query(sql).bind(tenant).bind(id);
        query.execute(&mut *tx).await.unwrap();
        tx.commit().await.unwrap();
    };
    let id = customer.parse().unwrap();
    change(
        "UPDATE system.tenants SET customer_id = $2 WHERE id = $1",
        id,
    )
    .await;
    let content = ada.get(&path).await.1;
    assert_eq!(content["customer"]["tenants"], 1);
    assert!(content["customer"]["used"].as_i64().unwrap() > 0);
    // Less than what it has is accepted: nothing is removed.
    let main = &content["servers"][0]["id"];
    let resources = format!("{path}/resources");
    let content = ada.ok("PUT", &resources, given(main, 1, 1)).await;
    assert_eq!(content["customer"]["tenants"], 1);

    let nantes = silent_server(&pool).await;
    let id = nantes.as_str().unwrap().parse().unwrap();
    change("UPDATE system.tenants SET server_id = $2 WHERE id = $1", id).await;
    let customers = ada.get(CUSTOMERS).await.1;
    let known = customers.as_array().unwrap().iter();
    let norelia = known
        .clone()
        .find(|c| c["id"] == customer.as_str())
        .unwrap();
    // As it was when its server last answered.
    assert_eq!(norelia["tenants"], 1);
    assert_eq!(norelia["used"], content["customer"]["used"]);
}

#[sqlx::test(migrations = false)]
async fn only_the_administrator_of_the_crm_gives_resources(pool: PgPool) {
    let (ada, claire) = start(&pool).await;
    let customer = ada.get(CUSTOMERS).await.1[1]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("{CUSTOMERS}/{customer}");
    let main = ada.get(&path).await.1["servers"][0]["id"].clone();
    for (method, path, body) in [
        ("GET", CUSTOMERS.to_owned(), Value::Null),
        ("GET", path.clone(), Value::Null),
        ("PUT", format!("{path}/resources"), given(&main, 3, 50)),
    ] {
        assert_eq!(
            claire.status(method, &path, body).await,
            403,
            "{method} {path}"
        );
    }
}

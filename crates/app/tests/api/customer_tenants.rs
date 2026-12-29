//! Tenants created by customer accounts, within what they were given.

use crm_kernel::Db;
use crm_kernel::auth;
use crm_kernel::culture::Culture;
use serde_json::{Value, json};
use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

use crate::common::{Client, app, db, secret_key};

const PASSWORD: &str = "a long enough password";
const TENANTS: &str = "/auth/tenants";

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

/// The server of the tests, as if it were another one, at this port.
async fn add_server(pool: &PgPool, name: &str, port: Option<u16>) -> Uuid {
    let url = std::env::var("DATABASE_URL").unwrap();
    let options: PgConnectOptions = url.parse().unwrap();
    let login = url.split_once("://").unwrap().1.split_once('@').unwrap().0;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO system.servers (id, name, host, port, username, password, space_gb)
         VALUES ($1, $2, '127.0.0.1', $3, $4, $5, 100)",
    )
    .bind(id)
    .bind(name)
    .bind(i32::from(port.unwrap_or(options.get_port())))
    .bind(options.get_username())
    .bind(
        secret_key()
            .encrypt(id, login.split_once(':').unwrap().1)
            .unwrap(),
    )
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn give(ada: &Client, customer: &Value, server: Uuid, tenants: i64) {
    let path = format!("/auth/customers/{}/resources", customer.as_str().unwrap());
    let limits = json!({ "tenants": tenants, "space_gb": 50 });
    ada.ok(
        "PUT",
        &path,
        json!({ "server_id": server, "limits": limits }),
    )
    .await;
}

fn count(customer: &Value) -> usize {
    customer["tenants"].as_array().unwrap().len()
}

async fn run(pool: &PgPool, sql: String) {
    sqlx::raw_sql(AssertSqlSafe(sql))
        .execute(pool)
        .await
        .unwrap();
}

#[sqlx::test(migrations = false)]
async fn a_customer_account_creates_its_tenants_on_its_server(pool: PgPool) {
    let db = db(&pool).await;
    let ada = enter(&db, "/auth/setup", "Ada").await;
    let claire = enter(&db, "/auth/sign-up", "Claire").await;
    let customer = claire.customer().await;
    let nantes = add_server(&pool, "Nantes", None).await;
    give(&ada, &customer, nantes, 2).await;
    let profile = claire.get("/auth/me").await.1;
    assert_eq!(
        profile["customers"],
        json!([{ "id": customer, "name": "Group",
                 "limits": { "tenants": 2, "space_gb": 50 }, "tenants": [],
                 "space_level": null }])
    );

    // The name that it would get there is that of someone else's database.
    let id = Uuid::now_v7().simple().to_string();
    let name = format!("T{}", &id[20..]);
    let other = format!("{}_production", name.to_lowercase());
    run(&pool, format!("CREATE DATABASE \"{other}\"")).await;
    let tenant = |name: &str| json!({ "name": name, "customer_id": customer });
    let mut profile = claire.create_tenant(tenant(&name)).await;
    run(&pool, format!("DROP DATABASE \"{other}\"")).await;
    let found: (Uuid, Uuid, String) =
        sqlx::query_as("SELECT server_id, customer_id, database_name FROM system.tenants")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        (found.0, json!(found.1), found.2),
        (nantes, customer.clone(), format!("{other}_2"))
    );
    let mut inside = enter(&db, "/auth/login", "Claire").await;
    inside.tenant = Some(profile["tenants"][0]["id"].as_str().unwrap().to_owned());
    assert_eq!(inside.get("/users").await.1[0]["name"], "Claire");
    // Whoever gives the resources does not enter for all that.
    let mut outside = enter(&db, "/auth/login", "Ada").await;
    outside.tenant.clone_from(&inside.tenant);
    assert_eq!(outside.get("/users").await.0, 403);

    let path = format!("/auth/customers/{}/use", customer.as_str().unwrap());
    assert!(claire.get(&path).await.1["used"].as_i64().unwrap() > 0);
    assert_eq!(ada.get(&path).await.0, 404);
    let someone = ada.send("POST", TENANTS, tenant("Mine")).await.0;
    assert_eq!(someone, 404);

    // Two at once for the last place.
    let ask = |name: &'static str| claire.send("POST", TENANTS, tenant(name));
    let (first, second) = tokio::join!(ask("Lyon"), ask("Brest"));
    let (won, lost, name) = match first.0.as_u16() {
        200 => (first.1, second, "Lyon"),
        _ => (second.1, first, "Brest"),
    };
    assert_eq!(lost.0, 409);
    assert_eq!(lost.1["error"]["reason"], "tenant_limit_reached");
    assert_eq!(lost.1["error"]["max"], 2);
    profile = claire.settled(won, name).await;
    assert_eq!(profile["tenants"].as_array().unwrap().len(), 2);
    assert_eq!(count(&profile["customers"][0]), 2);
    // One more place, one more tenant.
    give(&ada, &customer, nantes, 3).await;
    let profile = claire.create_tenant(tenant("Dijon")).await;
    assert_eq!(profile["tenants"].as_array().unwrap().len(), 3);
}

#[sqlx::test(migrations = false)]
async fn a_silent_server_holds_nobody_back(pool: PgPool) {
    let db = db(&pool).await;
    let ada = enter(&db, "/auth/setup", "Ada").await;
    let claire = enter(&db, "/auth/sign-up", "Claire").await;
    let customer = claire.customer().await;
    // Port 1 answers to nobody.
    let silent = add_server(&pool, "Silent", Some(1)).await;
    give(&ada, &customer, silent, 1).await;
    let tenant = json!({ "name": "Norélia", "customer_id": customer });
    let profile = claire.create_tenant(tenant.clone()).await;
    assert_eq!(profile["creations"][0]["failure"], "unreachable");
    // It holds its place until it is given up.
    assert_eq!(count(&profile["customers"][0]), 1);
    let id = profile["creations"][0]["id"].as_str().unwrap().to_owned();
    let path = format!("/auth/creations/{id}");
    let profile = claire
        .ok("POST", &format!("{path}/retry"), Value::Null)
        .await;
    let profile = claire.settled(profile, "Norélia").await;
    assert_eq!(profile["creations"][0]["failure"], "unreachable");
    let profile = claire.ok("DELETE", &path, Value::Null).await;
    assert_eq!(profile["creations"], json!([]));
    assert_eq!(count(&profile["customers"][0]), 0);

    give(&ada, &customer, add_server(&pool, "Nantes", None).await, 1).await;
    let profile = claire.create_tenant(tenant).await;
    assert_eq!(profile["tenants"][0]["slug"], "norelia");
}

/// As left by the version before customer accounts created anything.
#[sqlx::test(migrations = false)]
async fn former_tenants_join_the_administrator(pool: PgPool) {
    let former = db(&pool).await;
    enter(&former, "/auth/setup", "Ada").await;
    for name in ["Norélia", "Atelier Brun"] {
        auth::create_tenant(&former, name, None, Culture::DEFAULT)
            .await
            .unwrap();
    }
    run(
        &pool,
        "ALTER TABLE system.users RENAME administers_crm TO can_create_tenants;
         ALTER TABLE system.customer_resources DROP CONSTRAINT customer_resources_check,
             ALTER tenants SET NOT NULL, ALTER space_gb SET NOT NULL;
         DELETE FROM system.migrations WHERE version = 9"
            .to_owned(),
    )
    .await;

    let db = db(&pool).await;
    let ada = enter(&db, "/auth/login", "Ada").await;
    let profile = ada.get("/auth/me").await.1;
    assert_eq!(profile["administers_crm"], true);
    let customer = &profile["customers"][0];
    assert_eq!(customer["name"], "Ada");
    assert_eq!(
        customer["limits"],
        json!({ "tenants": null, "space_gb": null })
    );
    assert_eq!(count(customer), 2);
    let events: i64 =
        sqlx::query_scalar("SELECT count(*) FROM system.events WHERE kind = 'tenant.attached'")
            .fetch_one(&pool)
            .await
            .unwrap();
    // Each tenant only sees its own.
    assert_eq!(events, 0);
    let profile = ada.create_tenant(json!({ "name": "Lyon" })).await;
    assert_eq!(count(&profile["customers"][0]), 3);
}

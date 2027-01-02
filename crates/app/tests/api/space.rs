//! What happens when the tenants of a customer account take all its space.

use crm_kernel::Db;
use crm_kernel::auth;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{Client, app, as_tenant, db, secret_key};
use crate::mcp;

const PASSWORD: &str = "a long enough password";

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

/// As if the databases of the tenants had grown that much, in millions of bytes.
async fn grow(pool: &PgPool, tenant: Uuid, millions: i64) {
    sqlx::query(
        "INSERT INTO system.tenant_sizes (tenant_id, bytes, measured_at) VALUES ($1, $2, now())
         ON CONFLICT (tenant_id) DO UPDATE SET bytes = excluded.bytes",
    )
    .bind(tenant)
    .bind(millions * 1_000_000)
    .execute(pool)
    .await
    .unwrap();
}

struct Start {
    db: Db,
    /// Administers the CRM.
    ada: Client,
    /// Administers the customer account and its tenant.
    claire: Client,
    tenant: Uuid,
    customer: String,
}

impl Start {
    async fn give(&self, space_gb: i64) {
        let path = format!("/auth/customers/{}/resources", self.customer);
        let main = self.ada.get("/auth/servers").await.1[0]["id"].clone();
        let limits = json!({ "tenants": 5, "space_gb": space_gb });
        let given = json!({ "server_id": main, "limits": limits });
        self.ada.ok("PUT", &path, given).await;
    }
}

/// Claire has a tenant and 50 billions of bytes.
async fn start(pool: &PgPool) -> Start {
    let db = db(pool).await;
    let ada = enter(&db, "/auth/setup", "Ada").await;
    let mut claire = enter(&db, "/auth/sign-up", "Claire").await;
    let customer = claire.customer().await.as_str().unwrap().to_owned();
    let mut start = Start {
        db,
        ada,
        claire: Client {
            app: claire.app.clone(),
            token: claire.token.clone(),
            tenant: None,
        },
        tenant: Uuid::nil(),
        customer,
    };
    start.give(50).await;
    let profile = claire.create_tenant(json!({ "name": "Norélia" })).await;
    claire.tenant = Some(profile["tenants"][0]["id"].as_str().unwrap().to_owned());
    start.tenant = claire.tenant.as_ref().unwrap().parse().unwrap();
    start.claire = claire;
    start
}

fn account(name: &str) -> Value {
    json!({ "name": name, "status": "prospect", "parent_id": null })
}

#[sqlx::test(migrations = false)]
async fn entries_stop_and_start_again_with_the_space(pool: PgPool) {
    let start = start(&pool).await;
    let Start { claire, tenant, .. } = &start;
    let access = format!("/auth/access/{tenant}");
    let told = async || claire.get(&access).await.1["space"].clone();
    let kept = claire.create("Kept", None).await;
    let token = auth::create_token(&start.db, *tenant, "test").await;
    let software = Client {
        app: claire.app.clone(),
        token: token.unwrap().secret,
        tenant: None,
    };

    assert_eq!(told().await, Value::Null);
    for (millions, level) in [(42_500, "soon_full"), (50_000, "full")] {
        grow(&pool, *tenant, millions).await;
        assert_eq!(
            told().await,
            json!({ "level": level,
                    "details": { "used": millions * 1_000_000, "space_gb": 50 } })
        );
        claire.create(level, None).await;
    }
    // One more tenant is already refused.
    let profile = claire.get("/auth/me").await.1;
    assert_eq!(profile["customers"][0]["space_level"], "full");
    let another = json!({ "name": "Lyon", "customer_id": start.customer });
    let (status, body) = claire.send("POST", "/auth/tenants", another).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"]["reason"], "space_full");

    grow(&pool, *tenant, 55_000).await;
    assert_eq!(told().await["level"], "blocked");
    let path = format!("/accounts/{kept}");
    for client in [claire, &software] {
        for (method, path, body) in [
            ("POST", "/accounts", account("New")),
            ("PUT", &path, account("Changed")),
            ("POST", &format!("{path}/archive"), Value::Null),
            ("PUT", "/tenant", json!({ "name": "N", "slug": "n" })),
            ("POST", "/users/invitations", json!({})),
        ] {
            let (status, body) = client.send(method, path, body).await;
            assert_eq!(status, 403, "{method} {path}: {body}");
            assert_eq!(body["error"]["reason"], "entry_blocked");
        }
        assert_eq!(client.get(&path).await.0, 200);
    }
    // An agent asks with a POST, even to read.
    let asked = json!({ "view": "accounts" });
    let read = mcp::done(&software, "read_view", asked).await;
    assert_eq!(read["total"], 3);
    // It reads what it could do, and cannot do it.
    let asked = json!({ "view": "accounts", "action": "create" });
    let create = mcp::done(&software, "call_action", asked.clone()).await;
    assert_eq!(create["label"], "Nouveau compte");
    let path = "/v1/views/accounts/actions/create";
    assert_eq!(software.get(path).await.0, 200);
    let mut asked = asked;
    asked["values"] = json!({ "name": "New" });
    let error = mcp::refused(&software, "call_action", asked).await;
    assert_eq!(error["reason"], "entry_blocked");
    let values = json!({ "values": { "name": "New" } });
    assert_eq!(software.status("POST", path, values).await, 403);
    // Deleting still works: what follows is about the type, not the space.
    let nothing = format!("/address-types/{}", Uuid::nil());
    assert_eq!(claire.status("DELETE", &nothing, Value::Null).await, 404);

    // More space is enough, without any new measure.
    start.give(60).await;
    grow(&pool, *tenant, 55_000).await;
    assert_eq!(told().await["level"], "soon_full");
    claire.create("Again", None).await;
}

#[sqlx::test(migrations = false)]
async fn members_only_hear_of_a_block(pool: PgPool) {
    let start = start(&pool).await;
    let Start { claire, tenant, .. } = &start;
    let email = "bob@example.com";
    let profiles = claire.get("/profiles").await.1;
    let input = json!({ "email": email, "profile_id": profiles[0]["id"] });
    let invited = claire.ok("POST", "/users/invitations", input).await;
    let accept = json!({ "token": invited["token"], "name": "Bob", "password": PASSWORD });
    let mut bob = enter(&start.db, "/auth/login", "Claire").await;
    let session = bob.ok("POST", "/auth/invitation", accept).await;
    bob.token = session["token"].as_str().unwrap().to_owned();

    let access = format!("/auth/access/{tenant}");
    let told = async || bob.get(&access).await.1["space"].clone();
    grow(&pool, *tenant, 54_000).await;
    assert_eq!(told().await, Value::Null);
    grow(&pool, *tenant, 55_000).await;
    assert_eq!(told().await, json!({ "level": "blocked", "details": null }));
    // Withdrawing an access never waits for more space.
    let path = format!("/users/{}", session["user"]["id"].as_str().unwrap());
    assert_eq!(claire.status("DELETE", &path, Value::Null).await, 204);
}

#[sqlx::test(migrations = false)]
async fn a_silent_server_keeps_its_last_measure(pool: PgPool) {
    let start = start(&pool).await;
    let Start { claire, tenant, .. } = &start;
    let measured = async || {
        auth::measure_tenants(&start.db).await.unwrap();
        let bytes: i64 = sqlx::query_scalar("SELECT bytes FROM system.tenant_sizes")
            .fetch_one(&pool)
            .await
            .unwrap();
        bytes
    };
    grow(&pool, *tenant, 55_000).await;
    let real = measured().await;
    assert!((1_000_000..1_000_000_000).contains(&real));
    claire.create("Measured", None).await;

    let silent = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO system.servers (id, name, host, port, username, password, space_gb)
         VALUES ($1, 'Nantes', '127.0.0.1', 1, 'crm', $2, 100)",
    )
    .bind(silent)
    .bind(secret_key().encrypt(silent, "secret").unwrap())
    .execute(&pool)
    .await
    .unwrap();
    let mut tx = as_tenant(&pool, *tenant).await;
    for sql in [
        "INSERT INTO system.events (kind, version, entity_id)
         SELECT 'tenant.moved', 1, t.id FROM system.tenants t, (SELECT $1::uuid) one",
        "UPDATE system.tenants SET server_id = $1",
    ] {
        let query = sqlx::query(sql).bind(silent);
        query.execute(&mut *tx).await.unwrap();
    }
    tx.commit().await.unwrap();
    assert_eq!(measured().await, real);

    let path = format!("/auth/customers/{}/use", start.customer);
    assert_eq!(
        claire.get(&path).await.1,
        json!({
            "used": real, "level": null, "tenants": [{ "id": tenant, "used": real }],
            "copies": { "count": 0, "used": 0, "level": null },
        })
    );
    grow(&pool, *tenant, 55_000).await;
    let customers = start.ada.get("/auth/customers").await.1;
    let account = &customers[0];
    assert_eq!(account["used"], 55_000_000_000_i64);
    assert_eq!(account["space_level"], "blocked");
}

//! Creations of tenants that stop half-way, or fail.

use crm_kernel::Db;
use crm_kernel::auth::finish_creations;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

use crate::common::{Client, app, as_tenant, db, inside, secret_key};

const PASSWORD: &str = "a long enough password";
const DEAD: Uuid = Uuid::from_u128(1);

/// Someone who may create tenants.
async fn founder(db: &Db) -> Client {
    let mut client = Client {
        app: app(db),
        token: String::new(),
        tenant: None,
    };
    let account = json!({ "name": "Ada", "email": "ada@example.com", "password": PASSWORD });
    let session = client.ok("POST", "/auth/setup", account).await;
    client.token = session["token"].as_str().unwrap().to_owned();
    client.customer().await;
    client
}

/// What the first step leaves, as if the program stopped just after it.
/// Returns the id of the tenant and the name of its database.
async fn begin(pool: &PgPool, name: &str) -> (Uuid, String) {
    let id = Uuid::now_v7();
    let database = format!("stopped_{}", id.simple());
    let mut tx = as_tenant(pool, id).await;
    sqlx::query(
        "INSERT INTO system.tenants (id, name, slug, server_id, database_name, customer_id)
         SELECT $1, $2, system.free_slug($2), s.id, $3, c.id
         FROM system.servers s, system.customers c WHERE s.host IS NULL",
    )
    .bind(id)
    .bind(name)
    .bind(&database)
    .execute(&mut *tx)
    .await
    .unwrap();
    for sql in [
        "INSERT INTO system.creations (tenant_id, founder_id, culture)
         SELECT $1, id, 'de-DE' FROM system.users",
        "INSERT INTO system.events (kind, version, entity_id) VALUES ('tenant.created', 1, $1)",
    ] {
        sqlx::query(sql).bind(id).execute(&mut *tx).await.unwrap();
    }
    tx.commit().await.unwrap();
    (id, database)
}

/// Says that the database of a tenant is on another server, or back.
async fn place(pool: &PgPool, id: Uuid, server: &str) {
    let mut tx = as_tenant(pool, id).await;
    for sql in [
        "INSERT INTO system.events (kind, version, entity_id)
         SELECT 'tenant.moved', 1, $1 WHERE $2 <> ''",
        "UPDATE system.tenants t SET server_id = s.id FROM system.servers s
         WHERE t.id = $1 AND s.name = $2",
    ] {
        sqlx::query(sql)
            .bind(id)
            .bind(server)
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    tx.commit().await.unwrap();
}

/// Port 1 answers to nobody.
async fn add_dead_server(pool: &PgPool) {
    let password = secret_key().encrypt(DEAD, "crm").unwrap();
    sqlx::query(
        "INSERT INTO system.servers (id, name, host, port, username, password)
         VALUES ($1, 'Dead', '127.0.0.1', 1, 'crm', $2)",
    )
    .bind(DEAD)
    .bind(password)
    .execute(pool)
    .await
    .unwrap();
}

async fn run(pool: &PgPool, sql: String) {
    sqlx::raw_sql(AssertSqlSafe(sql))
        .execute(pool)
        .await
        .unwrap();
}

/// The database of a tenant, as the program makes it.
async fn make(pool: &PgPool, database: &str, id: Uuid) {
    run(pool, format!("CREATE DATABASE \"{database}\"")).await;
    let ours = format!(
        "COMMENT ON DATABASE \"{database}\" IS 'crm {} {id}'",
        pool.connect_options().get_database().unwrap()
    );
    run(pool, ours).await;
}

async fn databases(pool: &PgPool, id: Uuid) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM pg_database
         WHERE shobj_description(oid, 'pg_database') LIKE '%' || $1",
    )
    .bind(id.to_string())
    .fetch_one(pool)
    .await
    .unwrap()
}

fn names(list: &Value) -> Vec<&str> {
    let list = list.as_array().unwrap();
    list.iter().map(|t| t["name"].as_str().unwrap()).collect()
}

#[sqlx::test(migrations = false)]
async fn a_creation_stopped_anywhere_is_finished_once(pool: PgPool) {
    let db = db(&pool).await;
    let mut ada = founder(&db).await;

    let (bare, _) = begin(&pool, "Bare").await;
    // Its database is made, but nothing is in it.
    let (made, database) = begin(&pool, "Made").await;
    make(&pool, &database, made).await;
    // Everything is in it, but nobody may enter.
    ada.create_tenant(json!({ "name": "Filled" })).await;
    let filled: Uuid = sqlx::query_scalar("SELECT id FROM system.tenants WHERE name = 'Filled'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let mut tx = as_tenant(&pool, filled).await;
    for sql in [
        "INSERT INTO system.events (kind, version, entity_id)
         SELECT 'tenant.created', 1, tenant_id FROM system.accesses",
        "UPDATE system.tenants SET state = 'creating' WHERE name = 'Filled'",
        "INSERT INTO system.creations (tenant_id, founder_id, culture)
         SELECT tenant_id, user_id, 'fr-FR' FROM system.accesses",
        "DELETE FROM system.accesses",
    ] {
        sqlx::query(sql).execute(&mut *tx).await.unwrap();
    }
    tx.commit().await.unwrap();

    let profile = ada.get("/auth/me").await.1;
    assert_eq!(names(&profile["tenants"]), [""; 0]);
    assert_eq!(names(&profile["creations"]), ["Bare", "Filled", "Made"]);
    assert_eq!(profile["creations"][0]["failure"], Value::Null);
    ada.tenant = Some(bare.to_string());
    assert_eq!(ada.status("GET", "/users", Value::Null).await, 403);

    // Two programs start at once, then a third one.
    let (first, second) = tokio::join!(finish_creations(&db), finish_creations(&db));
    first.unwrap();
    second.unwrap();
    finish_creations(&db).await.unwrap();

    let profile = ada.get("/auth/me").await.1;
    assert_eq!(names(&profile["tenants"]), ["Bare", "Filled", "Made"]);
    assert_eq!(profile["creations"], json!([]));
    for id in [bare, made, filled] {
        assert_eq!(databases(&pool, id).await, 1);
        ada.tenant = Some(id.to_string());
        let members = ada.ok("GET", "/users", Value::Null).await;
        assert_eq!(names(&members), ["Ada"]);
    }
    let culture: String = sqlx::query_scalar("SELECT culture FROM kernel.settings")
        .fetch_one(&inside(&pool, "Bare").await)
        .await
        .unwrap();
    assert_eq!(culture, "de-DE");
}

/// Same name on the server, but nothing proves that it was made for us.
#[sqlx::test(migrations = false)]
async fn the_database_of_another_is_left_alone(pool: PgPool) {
    let db = db(&pool).await;
    let ada = founder(&db).await;
    let (id, database) = begin(&pool, "Norélia").await;
    run(&pool, format!("CREATE DATABASE \"{database}\"")).await;
    run(&pool, format!("COMMENT ON DATABASE \"{database}\" IS 'x'")).await;

    finish_creations(&db).await.unwrap();
    let profile = ada.get("/auth/me").await.1;
    assert_eq!(names(&profile["tenants"]), ["Norélia"]);
    let used: String = sqlx::query_scalar("SELECT database_name FROM system.tenants")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_ne!(used, database);
    assert_eq!(databases(&pool, id).await, 1);
    // Fails if it is gone.
    run(&pool, format!("DROP DATABASE \"{database}\"")).await;
}

#[sqlx::test(migrations = false)]
async fn a_failure_waits_for_the_person(pool: PgPool) {
    let db = db(&pool).await;
    let ada = founder(&db).await;
    add_dead_server(&pool).await;
    let (id, _) = begin(&pool, "Norélia").await;
    place(&pool, id, "Dead").await;
    let failed = json!([{ "id": id, "name": "Norélia", "failure": "unreachable" }]);

    finish_creations(&db).await.unwrap();
    assert_eq!(ada.get("/auth/me").await.1["creations"], failed);
    // Nobody insists.
    place(&pool, id, "CRM").await;
    finish_creations(&db).await.unwrap();
    assert_eq!(ada.get("/auth/me").await.1["creations"], failed);

    // Trying again without success, then with. Always the same one.
    let retry = format!("/auth/creations/{id}/retry");
    place(&pool, id, "Dead").await;
    let profile = ada.ok("POST", &retry, Value::Null).await;
    let profile = ada.settled(profile, "Norélia").await;
    assert_eq!(profile["creations"], failed);
    place(&pool, id, "CRM").await;
    // Asking for the same name is the same as trying again.
    let same = json!({ "name": "Norélia" });
    let profile = ada.create_tenant(same).await;
    assert_eq!(profile["creations"], json!([]));
    assert_eq!(profile["tenants"][0]["id"], json!(id));
    assert_eq!(profile["tenants"].as_array().unwrap().len(), 1);
    assert_eq!(databases(&pool, id).await, 1);
    // It is open: nothing to try again, nor to give up.
    assert_eq!(ada.status("POST", &retry, Value::Null).await, 404);
    let path = format!("/auth/creations/{id}");
    assert_eq!(ada.status("DELETE", &path, Value::Null).await, 404);
}

#[sqlx::test(migrations = false)]
async fn giving_up_frees_the_name(pool: PgPool) {
    let db = db(&pool).await;
    let ada = founder(&db).await;
    add_dead_server(&pool).await;
    let (id, database) = begin(&pool, "Norélia").await;
    let path = format!("/auth/creations/{id}");
    // Not while it goes on.
    assert_eq!(ada.status("DELETE", &path, Value::Null).await, 404);
    place(&pool, id, "Dead").await;
    finish_creations(&db).await.unwrap();
    place(&pool, id, "CRM").await;
    make(&pool, &database, id).await;
    assert_eq!(databases(&pool, id).await, 1);

    // Only the person who asked for it sees it, or touches it.
    let hash = "INSERT INTO system.users (id, email, name, password_hash, administers_crm)
        SELECT gen_random_uuid(), 'eve@example.com', 'Eve', password_hash, true FROM system.users";
    run(&pool, hash.to_owned()).await;
    let login = json!({ "email": "eve@example.com", "password": PASSWORD });
    let session = ada.ok("POST", "/auth/login", login).await;
    assert_eq!(session["creations"], json!([]));
    let eve = Client {
        app: ada.app.clone(),
        token: session["token"].as_str().unwrap().to_owned(),
        tenant: None,
    };
    assert_eq!(eve.status("DELETE", &path, Value::Null).await, 404);
    let retry = format!("{path}/retry");
    assert_eq!(eve.status("POST", &retry, Value::Null).await, 404);

    let profile = ada.ok("DELETE", &path, Value::Null).await;
    assert_eq!(profile["creations"], json!([]));
    assert_eq!(databases(&pool, id).await, 0);
    let again = ada.create_tenant(json!({ "name": "Norélia" }));
    assert_eq!(again.await["tenants"][0]["slug"], "norelia");
}

#[sqlx::test(migrations = false)]
async fn asking_twice_at_once_makes_one(pool: PgPool) {
    let db = db(&pool).await;
    let ada = founder(&db).await;
    let create = || ada.create_tenant(json!({ "name": "Norélia" }));
    let (first, second) = tokio::join!(create(), create());
    assert_eq!(names(&first["tenants"]), ["Norélia"]);
    assert_eq!(first["tenants"], second["tenants"]);
}

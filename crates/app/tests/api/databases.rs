//! One database for each tenant, next to the system one.

use crm_kernel::auth;
use crm_kernel::culture::Culture;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{Client, app, as_tenant, client, db, inside};

const PASSWORD: &str = "a long enough password";

async fn id_of(pool: &PgPool, tenant: &str) -> Uuid {
    sqlx::query_scalar("SELECT id FROM system.tenants WHERE name = $1")
        .bind(tenant)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn database_of(pool: &PgPool, tenant: &str) -> String {
    sqlx::query_scalar("SELECT database_name FROM system.tenants WHERE name = $1")
        .bind(tenant)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Says that the database of a tenant is another one.
async fn point(pool: &PgPool, tenant: &str, database: &str) {
    let id = id_of(pool, tenant).await;
    let mut tx = as_tenant(pool, id).await;
    for sql in [
        "INSERT INTO system.events (kind, version, entity_id)
         SELECT 'tenant.moved', 1, $1 WHERE $2 <> ''",
        "UPDATE system.tenants SET database_name = $2 WHERE id = $1",
    ] {
        sqlx::query(sql)
            .bind(id)
            .bind(database)
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    tx.commit().await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn a_new_tenant_gets_its_database(pool: PgPool) {
    let db = db(&pool).await;
    let mut names = Vec::new();
    for name in ["Norélia Nord", "Norélia-Nord", "3 Suisses", "株式会社"] {
        let tenant = auth::create_tenant(&db, name, None, Culture::DEFAULT).await;
        let database = database_of(&pool, name).await;
        let (owner, comment): (Uuid, String) = sqlx::query_as(
            "SELECT id, (SELECT shobj_description(oid, 'pg_database') FROM pg_database
                         WHERE datname = current_database())
             FROM kernel.settings",
        )
        .fetch_one(&inside(&pool, name).await)
        .await
        .unwrap();
        assert_eq!(owner, tenant.unwrap().id);
        assert!(comment.ends_with(&owner.to_string()), "{comment}");
        names.push(database);
    }
    // A number may follow: other tests use the same server.
    for (name, start) in names.iter().zip([
        "norelia_nord_production",
        "norelia_nord_production_",
        "crm_3_suisses_production",
        "entreprise_production",
    ]) {
        assert!(name.starts_with(start), "{name}");
    }
}

/// The name of a tenant never leaves the values of the queries.
#[sqlx::test(migrations = false)]
async fn a_hostile_name_is_only_a_name(pool: PgPool) {
    let db = db(&pool).await;
    let long = "x".repeat(150);
    for name in ["\"; DROP TABLE system.users; --", "a'b\"c", &long] {
        auth::create_tenant(&db, name, None, Culture::DEFAULT)
            .await
            .unwrap();
        let database = database_of(&pool, name).await;
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
        assert!(
            database.len() <= 63 && database.chars().all(plain),
            "{database}"
        );
    }
}

#[sqlx::test(migrations = false)]
async fn a_database_in_trouble_only_stops_its_tenant(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let first = client(&db, &app, "First").await;
    let second = client(&db, &app, "Second").await;
    first.create("ACME", None).await;
    second.create("Other", None).await;
    let refused = async |client: &Client| {
        // The second time, it answers without trying again.
        for _ in 0..2 {
            let (status, body) = client.get("/accounts").await;
            assert_eq!(status, 503, "{body}");
            assert_eq!(body["error"]["code"], "unavailable");
        }
    };
    let total = async |client: &Client| client.get("/accounts").await.1["total"].clone();

    let home = database_of(&pool, "First").await;
    point(&pool, "First", "crm_no_such_database").await;
    refused(&first).await;
    assert_eq!(total(&second).await, 1);

    // The database of another: never its data, and nothing is written there.
    let theirs = database_of(&pool, "Second").await;
    point(&pool, "Second", "crm_nor_this_one").await;
    point(&pool, "First", &theirs).await;
    refused(&first).await;
    let new = json!({ "name": "Lost", "status": "prospect" });
    assert_eq!(first.status("POST", "/accounts", new).await, 503);

    // Back to normal without starting the program again.
    point(&pool, "First", &home).await;
    point(&pool, "Second", &theirs).await;
    assert_eq!(total(&first).await, 1);
    assert_eq!(total(&second).await, 1);
}

/// Two databases change: stopped in between, doing it again finishes the job.
#[sqlx::test(migrations = false)]
async fn an_access_given_by_halves_opens_nothing(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let admin = client(&db, &app, "First").await;
    let first = id_of(&pool, "First").await;
    let home = database_of(&pool, "First").await;
    let token = auth::invite_administrator(&db, first, "ada@example.com").await;
    let token = token.unwrap();
    let accept = json!({ "token": token, "name": "Ada", "password": PASSWORD });

    // Out of reach: nothing is done, and the invitation is still good.
    point(&pool, "First", "crm_no_such_database").await;
    let refused = admin.status("POST", "/auth/invitation", accept.clone());
    assert_eq!(refused.await, 503);
    let accounts: i64 = sqlx::query_scalar("SELECT count(*) FROM system.users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(accounts, 0);
    point(&pool, "First", &home).await;

    // As if the program stopped after the database of the tenant.
    let inside = inside(&pool, "First").await;
    let mut tx = inside.begin().await.unwrap();
    sqlx::query(
        "SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
                set_config('app.actor', 'migration', true)",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    let user: Uuid = sqlx::query_scalar("SELECT id FROM system.invitations")
        .fetch_one(&mut *as_tenant(&pool, first).await)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO kernel.members (user_id, name, profile_id)
         SELECT $1, 'Ada', id FROM kernel.profiles WHERE builtin = 'admin'",
    )
    .bind(user)
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(admin.get("/users").await.1, json!([]));

    let session = admin.ok("POST", "/auth/invitation", accept).await;
    assert_eq!(session["user"]["id"], json!(user));
    let members = admin.ok("GET", "/users", Value::Null).await;
    assert_eq!(members.as_array().unwrap().len(), 1);
    assert_eq!(members[0]["email"], "ada@example.com");

    // A member without access does not enter.
    let ada = Client {
        app,
        token: session["token"].as_str().unwrap().to_owned(),
        tenant: Some(first.to_string()),
    };
    assert_eq!(ada.status("GET", "/accounts", Value::Null).await, 200);
    let mut tx = as_tenant(&pool, first).await;
    for sql in [
        "INSERT INTO system.events (kind, version, entity_id)
         SELECT 'access.withdrawn', 1, user_id FROM system.accesses",
        "DELETE FROM system.accesses",
    ] {
        sqlx::query(sql).execute(&mut *tx).await.unwrap();
    }
    tx.commit().await.unwrap();
    assert_eq!(ada.status("GET", "/accounts", Value::Null).await, 403);
    let access = format!("/auth/access/{first}");
    assert_eq!(ada.status("GET", &access, Value::Null).await, 403);
}

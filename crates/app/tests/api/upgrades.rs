//! A new version of the CRM changes its tables: the system database first, then
//! that of each tenant, one by one.

use std::time::{Duration, Instant};

use axum::Router;
use crm_kernel::auth::{self, Oidc};
use crm_kernel::culture::Culture;
use crm_kernel::{
    Db, Migration, Module, Registry, RegistryError, tenant_upgrades, upgrade_tenants,
};
use serde_json::Value;
use sqlx::PgPool;

use crate::common::{Client, db_of, inside, secret_key};

const FIRST: Migration = Migration {
    version: 1,
    sql: "CREATE TABLE growing.things (
              id   uuid PRIMARY KEY DEFAULT gen_random_uuid(),
              name text NOT NULL
          );
          SELECT kernel.track_table('growing.things', 'id');
          -- Not records: these would follow one of the two standards.
          SELECT kernel.guard_settings('growing.things');",
};
/// Refused where two things have the same name, after a first change.
const SECOND: Migration = Migration {
    version: 2,
    sql: "ALTER TABLE growing.things ADD colour text;
          CREATE UNIQUE INDEX things_by_name ON growing.things (name);",
};
const FORMER: &[Migration] = &[FIRST];
const NEW: &[Migration] = &[FIRST, SECOND];
const ALTERED: &[Migration] = &[Migration {
    version: 1,
    sql: "SELECT 1",
}];

struct Growing(&'static [Migration]);

impl Module for Growing {
    fn name(&self) -> &'static str {
        "growing"
    }
    fn migrations(&self) -> &'static [Migration] {
        self.0
    }
    fn routes(&self) -> Router<Db> {
        Router::new()
    }
}

/// A version of the CRM.
fn version(migrations: &'static [Migration]) -> Registry {
    Registry::new(vec![Box::new(Growing(migrations))]).unwrap()
}

/// Tenants of the former version. The second one cannot follow the new one.
async fn tenants(pool: &PgPool, names: &[&str]) -> Vec<Client> {
    let registry = version(FORMER);
    let db = db_of(pool, &registry).await;
    let mut clients = Vec::new();
    for name in names {
        let tenant = auth::create_tenant(&db, name, None, Culture::DEFAULT).await;
        let token = auth::create_token(&db, tenant.unwrap().id, "test").await;
        clients.push(Client {
            app: registry.router(db.clone(), Oidc::disabled()),
            token: token.unwrap().secret,
            tenant: None,
        });
    }
    change(
        &inside(pool, names[1]).await,
        "INSERT INTO growing.things (name) VALUES ('same'), ('same')",
    )
    .await;
    clients
}

async fn change(pool: &PgPool, sql: &'static str) {
    let mut tx = pool.begin().await.unwrap();
    sqlx::raw_sql(
        "SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
                set_config('app.actor', 'migration', true)",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::raw_sql(sql).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
}

async fn status(client: &Client) -> u16 {
    client.status("GET", "/users", Value::Null).await
}

/// Steps of the module done in the database of the tenant.
async fn steps(pool: &PgPool, tenant: &str) -> (i64, bool) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM kernel.migrations WHERE module = 'growing'),
                EXISTS (SELECT FROM information_schema.columns
                        WHERE table_schema = 'growing' AND column_name = 'colour')",
    )
    .fetch_one(&inside(pool, tenant).await)
    .await
    .unwrap()
}

#[sqlx::test(migrations = false)]
async fn a_failed_upgrade_only_closes_its_tenant(pool: PgPool) {
    let mut clients = tenants(&pool, &["First", "Second", "Third"]).await;
    let registry = version(NEW);
    let db = db_of(&pool, &registry).await;
    for client in &mut clients {
        client.app = registry.router(db.clone(), Oidc::disabled());
    }

    // The program does it by itself when it starts.
    let running = registry.dispatcher(db.clone()).start();
    let start = Instant::now();
    loop {
        let states = tenant_upgrades(&db).await.unwrap();
        let ready = states.iter().filter(|state| state.is_up_to_date()).count();
        if ready == 2 && states[1].error.is_some() {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "{states:?}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(status(&clients[0]).await, 200);
    assert_eq!(status(&clients[1]).await, 503);
    assert_eq!(status(&clients[2]).await, 200);

    // All or nothing.
    assert_eq!(steps(&pool, "First").await, (2, true));
    assert_eq!(steps(&pool, "Second").await, (1, false));
    let states = tenant_upgrades(&db).await.unwrap();
    let second = &states[1];
    assert_eq!(second.name, "Second");
    assert_eq!(second.done, Some(second.expected - 1));
    let error = second.error.as_deref().unwrap();
    assert!(error.contains("things_by_name"), "{error}");

    // Trying again changes nothing as long as the cause is there.
    upgrade_tenants(&db, None).await.unwrap();
    assert_eq!(status(&clients[1]).await, 503);

    // A new tenant has the last version at once.
    auth::create_tenant(&db, "Fourth", None, Culture::DEFAULT)
        .await
        .unwrap();
    assert_eq!(steps(&pool, "Fourth").await, (2, true));

    // The command is another program: the one at work lets the tenant in again.
    change(
        &inside(&pool, "Second").await,
        "UPDATE growing.things SET name = id::text",
    )
    .await;
    let command = db_of(&pool, &version(NEW)).await;
    upgrade_tenants(&command, Some(second.id)).await.unwrap();
    assert_eq!(status(&clients[1]).await, 200);
    assert_eq!(steps(&pool, "Second").await, (2, true));
    let states = tenant_upgrades(&db).await.unwrap();
    assert!(
        states.iter().all(|state| state.is_up_to_date()),
        "{states:?}"
    );
    running.stop().await;
}

#[sqlx::test(migrations = false)]
async fn programs_started_together_upgrade_once(pool: PgPool) {
    tenants(&pool, &["First", "Second"]).await;
    let (one, other) = (
        db_of(&pool, &version(NEW)).await,
        db_of(&pool, &version(NEW)).await,
    );
    let (one, other) = tokio::join!(upgrade_tenants(&one, None), upgrade_tenants(&other, None));
    one.unwrap();
    other.unwrap();
    assert_eq!(steps(&pool, "First").await, (2, true));
    let failures: i64 = sqlx::query_scalar("SELECT count(*) FROM system.failed_upgrades")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(failures, 1);
}

/// Someone uses a table that changes: the upgrade gives up instead of making
/// everybody wait, and whoever asks does not wait for it.
#[sqlx::test(migrations = false)]
async fn a_busy_database_does_not_block(pool: PgPool) {
    let mut clients = tenants(&pool, &["First", "Second"]).await;
    let first = inside(&pool, "First").await;
    let mut busy = first.begin().await.unwrap();
    sqlx::raw_sql("LOCK TABLE growing.things")
        .execute(&mut *busy)
        .await
        .unwrap();
    let registry = version(NEW);
    let db = db_of(&pool, &registry).await;
    clients[0].app = registry.router(db.clone(), Oidc::disabled());

    let start = Instant::now();
    assert_eq!(status(&clients[0]).await, 503);
    assert!(start.elapsed() < Duration::from_secs(8));
    // It went on after the one who asked had left.
    let id = tenant_upgrades(&db).await.unwrap()[0].id;
    upgrade_tenants(&db, Some(id)).await.unwrap();
    assert!(start.elapsed() < Duration::from_secs(30));
    let error = tenant_upgrades(&db).await.unwrap().remove(0).error;
    assert!(error.unwrap().contains("lock timeout"));

    busy.rollback().await.unwrap();
    upgrade_tenants(&db, Some(id)).await.unwrap();
    assert_eq!(status(&clients[0]).await, 200);
}

/// The rule holds for both kinds of databases.
#[sqlx::test(migrations = false)]
async fn a_released_migration_cannot_be_modified(pool: PgPool) {
    tenants(&pool, &["First", "Second"]).await;
    let db = db_of(&pool, &version(ALTERED)).await;
    upgrade_tenants(&db, None).await.unwrap();
    for state in tenant_upgrades(&db).await.unwrap() {
        let error = state.error.unwrap();
        assert!(error.contains("modified after being applied"), "{error}");
    }

    sqlx::query("UPDATE system.migrations SET sql = sql || ' ' WHERE version = 1")
        .execute(&pool)
        .await
        .unwrap();
    let opened = version(NEW).open(pool, Some(secret_key())).await;
    assert!(matches!(
        opened.err(),
        Some(RegistryError::MigrationChanged {
            module: "system",
            version: 1
        })
    ));
}

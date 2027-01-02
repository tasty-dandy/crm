//! Many tenants share few connections.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::{Duration, Instant};

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Extension, Router};
use crm_kernel::auth::{self, Oidc};
use crm_kernel::culture::Culture;
use crm_kernel::{Context, Db, Migration, Module, Permission, Registry, Result};
use futures_util::future::join_all;
use serde_json::Value;
use sqlx::PgPool;
use tokio::sync::Semaphore;

use crate::common::{Client, db_of};

const LIMIT: u32 = 20;

/// Connections to the databases of tenants.
async fn connections(pool: &PgPool) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM pg_stat_activity a
         JOIN system.tenants t ON t.database_name = a.datname",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn quiet(pool: &PgPool) {
    let start = Instant::now();
    while connections(pool).await > 0 {
        assert!(start.elapsed() < Duration::from_secs(25));
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn tenant(db: &Db, name: &str) -> String {
    let tenant = auth::create_tenant(db, name, None, Culture::DEFAULT);
    let id = tenant.await.unwrap().id;
    let token = auth::create_token(db, id, "test").await.unwrap();
    token.secret
}

#[sqlx::test(migrations = false)]
async fn sixty_tenants_share_twenty_connections(pool: PgPool) {
    let registry = crm_app::registry().unwrap().with_connections(LIMIT);
    // All of them are served in turn: how fast depends on the machine.
    let registry = registry.with_patience(Duration::from_secs(60));
    let db = db_of(&pool, &registry).await;
    let mut clients = Vec::new();
    for part in 0..20 {
        let names: Vec<_> = (0..3).map(|i| format!("Tenant {part} {i}")).collect();
        let made = join_all(names.iter().map(|name| tenant(&db, name)));
        clients.extend(made.await.into_iter().map(|token| Client {
            app: crm_app::router(&registry, db.clone(), Oidc::disabled()),
            token,
            tenant: None,
        }));
    }
    quiet(&pool).await;

    // As after a restart: everything is to be opened again.
    let db = db_of(&pool, &registry).await;
    for client in &mut clients {
        client.app = crm_app::router(&registry, db.clone(), Oidc::disabled());
    }
    let most = Arc::new(AtomicI64::new(0));
    let done = Arc::new(AtomicBool::new(false));
    let watch = tokio::spawn({
        let (pool, most, done) = (pool.clone(), most.clone(), done.clone());
        async move {
            while !done.load(Ordering::Relaxed) {
                most.fetch_max(connections(&pool).await, Ordering::Relaxed);
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
        }
    });
    let running = registry.dispatcher(db.clone()).start();
    // In a test, connecting takes far longer: not all at once.
    for size in [10, 60, 60] {
        for some in clients.chunks(size) {
            let asked = some
                .iter()
                .map(|client| client.status("GET", "/accounts", Value::Null));
            let answers = join_all(asked).await;
            assert!(answers.iter().all(|status| *status == 200), "{answers:?}");
        }
    }
    done.store(true, Ordering::Relaxed);
    watch.await.unwrap();
    let most = most.load(Ordering::Relaxed);
    let allowed = i64::from(LIMIT - pool.options().get_max_connections());
    assert!(0 < most && most <= allowed, "{most} connections");

    quiet(&pool).await;
    running.stop().await;
}

/// Transactions in the databases of tenants so far.
async fn transactions(pool: &PgPool) -> i64 {
    sqlx::query_scalar(
        "SELECT COALESCE(sum(xact_commit + xact_rollback), 0)::bigint
         FROM pg_stat_database d JOIN system.tenants t ON t.database_name = d.datname",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = false)]
async fn a_tenant_with_nothing_to_do_is_left_alone(pool: PgPool) {
    let registry = crm_app::registry().unwrap();
    let db = db_of(&pool, &registry).await;
    tenant(&db, "Quiet").await;
    let running = registry.dispatcher(db.clone()).start();
    // First, what comes with a new tenant.
    let start = Instant::now();
    loop {
        let before = transactions(&pool).await;
        tokio::time::sleep(Duration::from_secs(5)).await;
        let some = transactions(&pool).await - before;
        // A module that saves when it has nothing to do is asked again at once, for ever.
        if some <= 5 {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(40), "{some} more");
    }
    running.stop().await;
}

/// Keeps connections until the test lets them go, however slow the machine is.
#[derive(Clone)]
struct Slow {
    held: Arc<Semaphore>,
    over: Arc<Semaphore>,
}

impl Module for Slow {
    fn name(&self) -> &'static str {
        "slow"
    }
    fn migrations(&self) -> &'static [Migration] {
        &[]
    }
    fn routes(&self) -> Router<Db> {
        let hold = get(hold).layer(Extension(self.clone()));
        Router::new().route("/hold", hold)
    }
}

async fn hold(
    State(db): State<Db>,
    ctx: Context,
    Extension(slow): Extension<Slow>,
) -> Result<StatusCode> {
    let _tx = db.begin(&ctx, Permission::Admin).await?;
    slow.held.add_permits(1);
    slow.over.acquire().await.unwrap().forget();
    Ok(StatusCode::NO_CONTENT)
}

#[sqlx::test(migrations = false)]
async fn a_busy_tenant_leaves_room_to_the_others(pool: PgPool) {
    let slow = Slow {
        held: Arc::new(Semaphore::new(0)),
        over: Arc::new(Semaphore::new(0)),
    };
    let registry = Registry::new(vec![Box::new(slow.clone())]).unwrap();
    let registry = registry.with_connections(LIMIT);
    let db = db_of(&pool, &registry).await;
    let mut clients = Vec::new();
    for name in ["Busy", "Other"] {
        clients.push(Client {
            app: registry.router(db.clone(), Oidc::disabled()),
            token: tenant(&db, name).await,
            tenant: None,
        });
    }
    let status = async |client: &Client, path| client.status("GET", path, Value::Null).await;
    let [busy, other] = &clients[..] else {
        panic!()
    };
    assert_eq!(status(busy, "/users").await, 200);

    let held = join_all((0..5).map(|_| status(busy, "/slow/hold")));
    let others = async {
        slow.held.acquire_many(5).await.unwrap().forget();
        // They give up after a moment, and take nobody's place meanwhile.
        let gave_up = AtomicBool::new(false);
        let refused = async {
            let refused = join_all((0..40).map(|_| status(busy, "/users"))).await;
            gave_up.store(true, Ordering::Relaxed);
            refused
        };
        let quick = async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert_eq!(status(other, "/users").await, 200);
            assert!(!gave_up.load(Ordering::Relaxed));
        };
        let (refused, ()) = tokio::join!(refused, quick);
        slow.over.add_permits(5);
        refused
    };
    let (held, refused) = tokio::join!(held, others);
    assert_eq!(held, [204; 5]);
    assert_eq!(refused, [503; 40]);
    assert_eq!(status(busy, "/users").await, 200);
}

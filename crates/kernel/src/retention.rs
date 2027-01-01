//! Nobody is kept for ever: once nothing has happened about someone for as long as the
//! company chose, they are anonymised. This tells how long, and when to look. Each module
//! knows who its people are, and what counts: see [`Module::retire`](crate::Module::retire).

use std::ops::RangeInclusive;
use std::time::Duration;

use uuid::Uuid;

use crate::auth::TENANT_RETENTION_CHANGED;
use crate::environments::check_production;
use crate::{Context, Db, Error, Permission, Reason, Result, TenantTx, events};

/// What a company can choose.
pub const YEARS: RangeInclusive<i32> = 1..=10;
/// Between two looks at who is to be anonymised.
const PAUSE: Duration = Duration::from_secs(60 * 60);

/// How many years the company keeps them. Refused in a copy, where nobody can be recognised.
pub async fn years(tx: &TenantTx) -> Result<i32> {
    let (years, copy): (i32, bool) = sqlx::query_as(
        "SELECT retention_years, production_id IS NOT NULL FROM system.tenants WHERE id = $1",
    )
    .bind(tx.tenant_id())
    .fetch_one(&tx.system)
    .await?;
    if copy {
        return Err(Error::conflict(Reason::CopyRefuses));
    }
    Ok(years)
}

pub fn check(years: i32) -> Result<()> {
    if YEARS.contains(&years) {
        return Ok(());
    }
    let (min, max) = (i64::from(*YEARS.start()), i64::from(*YEARS.end()));
    Err(Error::invalid(Reason::OutOfRange { min, max }).on("years"))
}

/// The journal tells it.
pub async fn set(db: &Db, ctx: &Context, years: i32) -> Result<()> {
    ctx.require(Permission::Admin)?;
    check_production(db, ctx.tenant_id()).await?;
    check(years)?;
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    let id = tx.tenant_id();
    let changed = sqlx::query(
        "UPDATE system.tenants SET retention_years = $2 WHERE id = $1 AND retention_years <> $2",
    )
    .bind(id)
    .bind(years)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if changed > 0 {
        events::record_system(&mut tx, TENANT_RETENTION_CHANGED, id).await?;
    }
    tx.commit().await
}

/// Goes on for as long as the program runs. Whatever was to be done while it was stopped is
/// done first.
pub async fn keep_retiring(db: Db) {
    loop {
        if let Err(error) = retire(&db).await {
            tracing::error!(?error, "people without activity cannot be looked after");
        }
        tokio::time::sleep(PAUSE).await;
    }
}

/// Has each module do what is to be done by now in every production, unless another program
/// is at it. Copies have nobody to recognise.
pub async fn retire(db: &Db) -> Result<()> {
    let mut guard = db.system().begin().await?;
    let alone: bool = sqlx::query_scalar(
        "SELECT pg_try_advisory_xact_lock(hashtextextended('system.retention', 0))",
    )
    .fetch_one(&mut *guard)
    .await?;
    if !alone {
        return Ok(());
    }
    let tenants: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM system.tenants t
         WHERE state = 'open' AND production_id IS NULL
             -- Nothing changes there until the version is in place.
             AND NOT EXISTS (SELECT FROM system.running_updates r WHERE r.tenant_id = t.id)
         ORDER BY id",
    )
    .fetch_all(db.system())
    .await?;
    for tenant in tenants {
        let ctx = Context::unrestricted(tenant, "system:retention");
        for module in db.settings().modules() {
            // The trouble of a tenant is not that of the others.
            if let Err(error) = module.retire(db, &ctx).await {
                tracing::error!(?error, tenant_id = %tenant, "people without activity remain");
            }
        }
    }
    guard.rollback().await?;
    Ok(())
}

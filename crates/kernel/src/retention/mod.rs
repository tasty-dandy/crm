//! Nobody is kept for ever: once nothing has happened about a record for as long as the
//! company chose, it is anonymised. The contacts have their duration here; that of each other
//! object is in its settings. Each module tells its types of record: see
//! [`Module::kept`](crate::Module::kept). When they leave is worked out in [`leaving`].

pub mod leaving;
mod routes;

use std::ops::RangeInclusive;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::auth::TENANT_RETENTION_CHANGED;
use crate::culture::Labels;
use crate::environments::check_production;
use crate::{Context, Db, Error, Module, Permission, Reason, Result, TenantTx, events};
pub(crate) use routes::routes;

use leaving::Kept;

/// The records of a type that a change of the settings has leave sooner.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "RecordsSooner")]
pub struct Sooner {
    pub object: String,
    /// Several of them.
    pub names: Labels,
    /// How many leave within 30 days, that would not have.
    #[ts(type = "number")]
    pub count: i64,
    /// Whether something of them is emptied then. Otherwise, they are only archived.
    pub empties: bool,
}

/// What a company can choose.
pub const YEARS: RangeInclusive<i32> = 1..=10;
/// Between two looks at who is to be anonymised.
const PAUSE: Duration = Duration::from_secs(60 * 60);

/// Of records told at once.
const MAX: i64 = 200;

/// How many years the company keeps its contacts. Refused in a copy, where nobody can be
/// recognised.
pub async fn years(tx: &TenantTx) -> Result<i32> {
    check_production(tx.db(), tx.tenant_id()).await?;
    chosen(tx).await
}

/// The same anywhere: a copy has that of its production when it was made.
pub async fn chosen(tx: &TenantTx) -> Result<i32> {
    Ok(
        sqlx::query_scalar("SELECT retention_years FROM system.tenants WHERE id = $1")
            .bind(tx.tenant_id())
            .fetch_one(&tx.system)
            .await?,
    )
}

/// A page of those that leave.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Asked {
    pub limit: Option<i64>,
    #[serde(default)]
    pub offset: i64,
}

impl Asked {
    /// How many, and from which one.
    pub fn check(&self) -> Result<(i64, i64)> {
        let limit = self.limit.unwrap_or(50);
        if !(1..=MAX).contains(&limit) || self.offset < 0 {
            return Err(Error::invalid(Reason::OutOfRange { min: 1, max: MAX }).on("limit"));
        }
        Ok((limit, self.offset))
    }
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
        // The trouble of a tenant is not that of the others.
        if let Err(error) = retire_all(db, &ctx).await {
            tracing::error!(?error, tenant_id = %tenant, "records whose time has come remain");
        }
    }
    guard.rollback().await?;
    Ok(())
}

/// Every type of record that leaves after a while, or that could, whichever module has it.
pub async fn kept(tx: &mut TenantTx) -> Result<Vec<Kept>> {
    let settings = tx.settings();
    let mut all = Vec::new();
    for module in settings.modules() {
        all.extend(module.kept(tx).await?);
    }
    Ok(all)
}

async fn retire_all(db: &Db, ctx: &Context) -> Result<()> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    let all = kept(&mut tx).await?;
    leaving::forget_others(&mut tx, &all).await?;
    tx.commit().await?;
    for module in db.settings().modules() {
        let mut tx = db.begin(ctx, Permission::Admin).await?;
        let all = module.kept(&mut tx).await?;
        drop(tx);
        for kept in all {
            // Nor is that of a type of record that of the others.
            if let Err(error) = retire_these(db, ctx, module.as_ref(), &kept).await {
                let object = kept.object.name;
                tracing::error!(?error, object, "records whose time has come remain");
            }
        }
    }
    Ok(())
}

/// Each record leaves apart: one that cannot is tried again the next time, and does not stop
/// the others.
async fn retire_these(db: &Db, ctx: &Context, module: &dyn Module, kept: &Kept) -> Result<()> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    leaving::announce(&mut tx, kept).await?;
    let due = leaving::due(&mut tx, kept).await?;
    tx.commit().await?;
    for id in due {
        if let Err(error) = retire_one(db, ctx, module, (kept, id)).await {
            let object = kept.object.name;
            tracing::error!(?error, object, record = %id, "a record whose time has come remains");
        }
    }
    Ok(())
}

async fn retire_one(
    db: &Db,
    ctx: &Context,
    module: &dyn Module,
    (kept, id): (&Kept, Uuid),
) -> Result<()> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    // The company may have changed its mind since.
    let now = module.kept(&mut tx).await?.into_iter();
    let mut now = now.filter(|one| one.object.name == kept.object.name);
    if let Some(now) = now.next()
        && leaving::is_due(&mut tx, &now, id).await?
    {
        module.leave(&mut tx, &now, id).await?;
    }
    tx.commit().await
}

//! The space that the tenants of a customer account take, against the one that
//! it was given: a warning first, then no more tenants, then no more entries.
//!
//! Databases are measured now and then, not at each change. The files of the records count
//! with them. A server that does
//! not answer keeps its last measures: nobody is blocked by an outage.
//!
//! Copies have a space of their own, with the same levels.

use std::collections::HashMap;
use std::time::Duration;

use axum::http::Method;
use serde::Serialize;
use sqlx::PgExecutor;
use ts_rs::TS;
use uuid::Uuid;

use super::servers::sizes_by_server;
use super::sign_in::SignedIn;
use crate::{Context, Db, Error, Reason, Result};

/// Between two measures.
const PAUSE: Duration = Duration::from_secs(120);

const GIGABYTE: i128 = 1_000_000_000;

/// How near a customer account is to the end of its space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SpaceLevel {
    /// From 85 %.
    SoonFull,
    /// From 100 %: no more tenants.
    Full,
    /// From 110 %: nothing can be added or changed in its tenants.
    Blocked,
}

impl SpaceLevel {
    /// `space_gb` is `None` without limit.
    pub fn of(used: i64, space_gb: Option<i32>) -> Option<Self> {
        let used = i128::from(used) * 100;
        let space = i128::from(space_gb?) * GIGABYTE;
        [
            (110, Self::Blocked),
            (100, Self::Full),
            (85, Self::SoonFull),
        ]
        .into_iter()
        .find_map(|(percent, level)| (used >= space * percent).then_some(level))
    }
}

/// What shares the same space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Share {
    /// The tenants where people work.
    Tenants,
    Copies,
}

/// The database of a tenant.
pub struct TenantSize {
    pub tenant_id: Uuid,
    pub customer_id: Uuid,
    pub share: Share,
    /// The last one known if its server does not answer. `None` if there is
    /// none.
    pub bytes: Option<i64>,
}

/// Measures the tenants of a customer account, or of all of them.
pub async fn measure(db: &Db, customer: Option<Uuid>) -> Result<Vec<TenantSize>> {
    let tenants: Vec<(Uuid, Uuid, Uuid, String, bool)> = sqlx::query_as(
        "SELECT id, customer_id, server_id, database_name, production_id IS NOT NULL FROM system.tenants
         WHERE customer_id IS NOT NULL AND ($1 IS NULL OR customer_id = $1)",
    )
    .bind(customer)
    .fetch_all(db.system())
    .await?;
    let mut by_server: HashMap<Uuid, Vec<String>> = HashMap::new();
    for (_, _, server, name, _) in &tenants {
        by_server.entry(*server).or_default().push(name.clone());
    }
    let sizes = sizes_by_server(db, by_server).await?;
    let (mut measured, mut bytes) = (Vec::new(), Vec::new());
    for (id, _, server, name, _) in &tenants {
        if let Some(sizes) = &sizes[server] {
            measured.push(*id);
            // A database that is not made yet takes no room.
            bytes.push(sizes.get(name).copied().unwrap_or(0));
        }
    }
    // One may have been given up meanwhile. In order, so that two measures
    // never wait for each other.
    sqlx::query(
        "INSERT INTO system.tenant_sizes (tenant_id, bytes, measured_at)
         SELECT t.id, m.bytes + COALESCE((SELECT sum(f.bytes)::bigint FROM system.files f
                                         WHERE f.tenant_id = t.id AND f.erased_at IS NULL), 0), now()
         FROM unnest($1::uuid[], $2::bigint[]) m (id, bytes) JOIN system.tenants t USING (id)
         ORDER BY t.id
         ON CONFLICT (tenant_id) DO UPDATE
         SET bytes = excluded.bytes, measured_at = excluded.measured_at",
    )
    .bind(&measured)
    .bind(&bytes)
    .execute(db.system())
    .await?;
    let known: HashMap<Uuid, i64> =
        sqlx::query_as("SELECT tenant_id, bytes FROM system.tenant_sizes")
            .fetch_all(db.system())
            .await?
            .into_iter()
            .collect();
    Ok(tenants
        .into_iter()
        .map(|(tenant_id, customer_id, _, _, copy)| TenantSize {
            tenant_id,
            customer_id,
            share: if copy { Share::Copies } else { Share::Tenants },
            bytes: known.get(&tenant_id).copied(),
        })
        .collect())
}

/// Measures all of them once.
pub async fn measure_tenants(db: &Db) -> Result<()> {
    measure(db, None).await.map(drop)
}

/// Measures again and again, for as long as the program runs.
pub async fn keep_measuring(db: Db) {
    loop {
        if let Err(error) = measure_tenants(&db).await {
            tracing::error!(?error, "the databases of tenants cannot be measured");
        }
        tokio::time::sleep(PAUSE).await;
    }
}

/// What a customer account has, from the last measures.
#[derive(Clone, Copy, sqlx::FromRow)]
pub struct Use {
    pub used: i64,
    pub space_gb: Option<i32>,
}

impl Use {
    pub fn level(&self) -> Option<SpaceLevel> {
        SpaceLevel::of(self.used, self.space_gb)
    }
}

pub async fn use_of(db: impl PgExecutor<'_>, customer: Uuid, share: Share) -> Result<Use> {
    Ok(sqlx::query_as(
        "SELECT (SELECT COALESCE(sum(s.bytes), 0)::bigint
                 FROM system.tenant_sizes s JOIN system.tenants t ON t.id = s.tenant_id
                 WHERE t.customer_id = $1 AND (t.production_id IS NOT NULL) = $2) AS used,
                CASE WHEN $2
                     THEN (SELECT space_gb FROM system.customer_copies WHERE customer_id = $1)
                     ELSE (SELECT space_gb FROM system.customer_resources WHERE customer_id = $1)
                END AS space_gb",
    )
    .bind(customer)
    .bind(share == Share::Copies)
    .fetch_one(db)
    .await?)
}

/// The one of the customer account that a tenant belongs to, if any.
pub async fn use_around(db: &Db, tenant: Uuid) -> Result<Option<(Uuid, Use)>> {
    let (customer, copy): (Option<Uuid>, bool) = sqlx::query_as(
        "SELECT customer_id, production_id IS NOT NULL FROM system.tenants WHERE id = $1",
    )
    .bind(tenant)
    .fetch_one(db.system())
    .await?;
    let share = if copy { Share::Copies } else { Share::Tenants };
    match customer {
        Some(id) => Ok(Some((id, use_of(db.system(), id, share).await?))),
        None => Ok(None),
    }
}

/// Refuses what would add or change something in a tenant without any space
/// left. Reading and deleting go on, whatever the module: a request that
/// changes nothing must be a GET.
pub async fn check_entry(db: &Db, tenant: Uuid, method: &Method) -> Result<()> {
    if method.is_safe() || method == Method::DELETE {
        return Ok(());
    }
    let around = use_around(db, tenant).await?;
    match around.and_then(|(_, found)| found.level()) {
        Some(SpaceLevel::Blocked) => Err(Error::forbidden(Reason::EntryBlocked)),
        _ => Ok(()),
    }
}

/// Refuses a file of this size that would leave no space, or any without space left.
pub(crate) async fn check_room(db: &Db, tenant: Uuid, bytes: u64) -> Result<()> {
    let Some((_, mut around)) = use_around(db, tenant).await? else {
        return Ok(());
    };
    around.used = (around.used).saturating_add(i64::try_from(bytes).unwrap_or(i64::MAX));
    match around.level() {
        Some(SpaceLevel::Blocked) => Err(Error::forbidden(Reason::EntryBlocked)),
        _ => Ok(()),
    }
}

/// The same for a program whose way to call says nothing of what it does: whoever answers
/// it asks for this before it changes anything.
pub async fn check_change(db: &Db, ctx: &Context) -> Result<()> {
    check_entry(db, ctx.tenant_id, &Method::POST).await
}

/// What is left of the space that a tenant shares, from the last measures. `None` without
/// any limit.
pub async fn space_left(db: &Db, ctx: &Context) -> Result<Option<i64>> {
    let around = use_around(db, ctx.tenant_id).await?;
    let Some((_, Use { used, space_gb })) = around else {
        return Ok(None);
    };
    let left = space_gb.map(|space| i128::from(space) * GIGABYTE - i128::from(used));
    Ok(left.map(|left| i64::try_from(left.max(0)).unwrap_or(i64::MAX)))
}

/// What someone is told of it in a tenant.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct TenantSpace {
    level: SpaceLevel,
    /// Only for those who administer the customer account.
    details: Option<SpaceDetails>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct SpaceDetails {
    /// In bytes.
    #[ts(type = "number")]
    used: i64,
    /// In billions of bytes.
    space_gb: Option<i32>,
}

/// Before the end, only those who can do something about it are warned.
pub async fn told_to(db: &Db, tenant: Uuid, person: &SignedIn) -> Result<Option<TenantSpace>> {
    let Some((customer, found)) = use_around(db, tenant).await? else {
        return Ok(None);
    };
    let Some(level) = found.level() else {
        return Ok(None);
    };
    // A session opened by a provider knows nothing of customer accounts.
    let administers =
        person.check_whole().is_ok() && administers(db.system(), customer, person.user.id).await?;
    if !administers && level != SpaceLevel::Blocked {
        return Ok(None);
    }
    Ok(Some(TenantSpace {
        level,
        details: administers.then_some(SpaceDetails {
            used: found.used,
            space_gb: found.space_gb,
        }),
    }))
}

/// Whether someone administers a customer account.
pub async fn administers(db: impl PgExecutor<'_>, customer: Uuid, user: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.customer_admins
                        WHERE customer_id = $1 AND user_id = $2)",
    )
    .bind(customer)
    .bind(user)
    .fetch_one(db)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_level_starts_at_its_share_of_the_space() {
        let level = |millions: i64| SpaceLevel::of(millions * 1_000_000, Some(50));
        assert_eq!(level(42_499), None);
        assert_eq!(level(42_500), Some(SpaceLevel::SoonFull));
        assert_eq!(level(49_999), Some(SpaceLevel::SoonFull));
        assert_eq!(level(50_000), Some(SpaceLevel::Full));
        assert_eq!(level(54_999), Some(SpaceLevel::Full));
        assert_eq!(level(55_000), Some(SpaceLevel::Blocked));
        assert_eq!(SpaceLevel::of(i64::MAX, None), None);
    }
}

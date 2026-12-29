//! What the people who look after the CRM need after installing a new version:
//! which tenants are up to date, and how to try again those that are not.

use std::time::Duration;

use futures_util::{StreamExt, stream};
use sqlx::Connection;
use uuid::Uuid;

use crate::db::{Address, reach};
use crate::{Db, Error, Result, migrate};

/// Databases brought up to date, or looked at, at the same time.
const AT_ONCE: usize = 4;
/// Longest look at a database.
const LOOK: Duration = Duration::from_secs(5);

/// State of the database of a tenant.
#[derive(Debug)]
pub struct TenantUpgrade {
    pub id: Uuid,
    pub name: String,
    pub server: String,
    pub database: String,
    /// Steps of its schema already done. `None` if it does not answer.
    pub done: Option<usize>,
    /// Those of this version of the CRM.
    pub expected: usize,
    /// Why its last upgrade failed.
    pub error: Option<String>,
}

impl TenantUpgrade {
    pub fn is_up_to_date(&self) -> bool {
        self.done == Some(self.expected) && self.error.is_none()
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    name: String,
    server: String,
    #[sqlx(flatten)]
    address: Address,
    error: Option<String>,
}

/// State of all tenants that can be entered. Nothing is changed.
pub async fn tenant_upgrades(db: &Db) -> Result<Vec<TenantUpgrade>> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT t.id, t.name, s.name AS server, f.error,
                t.server_id, s.host, s.port, s.username, s.password,
                t.database_name AS database
         FROM system.tenants t
         JOIN system.servers s ON s.id = t.server_id
         LEFT JOIN system.failed_upgrades f ON f.tenant_id = t.id
         WHERE t.state = 'open' ORDER BY t.name, t.id",
    )
    .fetch_all(db.system())
    .await?;
    let expected = migrate::tenant_steps(db.settings().modules());
    let looks = stream::iter(rows).map(async |row| {
        let steps = tokio::time::timeout(LOOK, steps_done(db, &row.address)).await;
        let done = match steps.unwrap_or(Err(Error::Unavailable)) {
            Ok(done) => Some(done),
            Err(error) => {
                tracing::warn!(?error, tenant_id = %row.id, "the database of a tenant does not answer");
                None
            }
        };
        TenantUpgrade {
            id: row.id,
            name: row.name,
            server: row.server,
            database: row.address.database,
            done,
            expected,
            error: row.error,
        }
    });
    Ok(looks.buffered(AT_ONCE).collect().await)
}

/// Brings up to date the database of all tenants, or of one. A program at work
/// then lets them in again, without being restarted.
pub async fn upgrade_tenants(db: &Db, only: Option<Uuid>) -> Result<()> {
    let mut tenants = db.open_tenants().await?;
    if let Some(only) = only {
        tenants.retain(|tenant| *tenant == only);
        if tenants.is_empty() {
            return Err(Error::NotFound);
        }
    }
    let upgrades = stream::iter(tenants).map(async |tenant| {
        // What fails is logged, and told by `tenant_upgrades`.
        let _ = db.enter_tenant(tenant, true).await;
    });
    upgrades.buffer_unordered(AT_ONCE).collect::<()>().await;
    Ok(())
}

async fn steps_done(db: &Db, address: &Address) -> Result<usize> {
    let mut database = reach(&db.options(address)?).await?;
    let done: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel.migrations")
        .fetch_one(&mut database)
        .await?;
    let _ = database.close().await;
    Ok(usize::try_from(done).unwrap_or_default())
}

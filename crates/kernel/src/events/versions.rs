//! What came with each version of the contract of a service.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::{Result, TenantTx};

/// The messages of one version.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct VersionReceived {
    pub version: String,
    /// The last one that came.
    pub last: DateTime<Utc>,
    /// Those in error, that can still be asked for again.
    pub errors: i64,
}

pub async fn versions_received(tx: &mut TenantTx, service: Uuid) -> Result<Vec<VersionReceived>> {
    Ok(sqlx::query_as(
        "SELECT contract_version AS version, max(received_at) AS last,
                count(*) FILTER (WHERE error IS NOT NULL AND abandoned_at IS NULL
                                     AND content IS NOT NULL) AS errors
         FROM kernel.incoming WHERE service_id = $1 AND contract_version IS NOT NULL
         GROUP BY contract_version",
    )
    .bind(service)
    .fetch_all(tx.conn())
    .await?)
}

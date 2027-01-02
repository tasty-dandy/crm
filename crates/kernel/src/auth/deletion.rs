//! What remains of a tenant that nobody enters any more, and its end. Its
//! history in the system database stays.

use sqlx::AssertSqlSafe;
use uuid::Uuid;

use super::new_tenant::{LIMIT, address_of};
use super::{objects, tenant_database};
use crate::{Context, Db, Error, Permission, Result, events, files};

/// All that is about a tenant alone, in an order that nothing refuses.
const TABLES: [&str; 28] = [
    "report_visits",
    "sessions",
    "oidc_flows",
    "unclaimed_identities",
    "user_identities",
    "oidc_provider_secrets",
    "oidc_providers",
    "api_tokens",
    "connection_keys",
    "agent_codes",
    "agent_tokens",
    "agent_grants",
    "invitations",
    "email_texts",
    "email_looks",
    "email_logos",
    "accesses",
    "former_slugs",
    "service_failures",
    "service_keys",
    "service_access",
    "approved_sites",
    "snowflake_states",
    "snowflake_keys",
    "snowflake",
    "receiver_refusals",
    "receiver_keys",
    "receivers",
];

/// Drops the database of a tenant being deleted, then forgets the tenant. Can
/// be done again until it is over: the row goes last.
pub async fn erase(db: &Db, id: Uuid) -> Result<()> {
    let mut guard = db.system().begin().await?;
    let deleting: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM system.tenants WHERE id = $1 AND state = 'deleting'
         FOR NO KEY UPDATE SKIP LOCKED",
    )
    .bind(id)
    .fetch_optional(&mut *guard)
    .await?;
    if deleting.is_none() {
        // Over, or someone else is seeing to it.
        return Ok(());
    }
    let address = address_of(db, id).await?;
    let mark = tenant_database::mark(db.system(), id).await?;
    let work = async {
        let mut server = db.enter(&address.server).await?;
        tenant_database::drop(&mut server, &address.database, &mark).await
    };
    let done = tokio::time::timeout(LIMIT, work).await;
    done.unwrap_or(Err(Error::Unavailable))?;
    files::erase_tenant(db, id).await?;
    guard.rollback().await?;

    let ctx = Context::unrestricted(id, "system:deletion");
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    for table in TABLES {
        let query = format!("DELETE FROM system.{table} WHERE tenant_id = $1");
        sqlx::query(AssertSqlSafe(query))
            .bind(id)
            .execute(tx.conn())
            .await?;
    }
    let gone = sqlx::query("DELETE FROM system.tenants WHERE id = $1 AND state = 'deleting'")
        .bind(id)
        .execute(tx.conn())
        .await?
        .rows_affected();
    if gone == 0 {
        return Ok(());
    }
    events::record_system(&mut tx, objects::TENANT_DELETED, id).await?;
    tx.commit().await
}

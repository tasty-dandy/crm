//! The database of a tenant on its server: choosing its name, making it, and
//! dropping it. A comment on each one tells to whom it belongs: one without the
//! right comment is never touched.

use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

use crate::Result;
use crate::db::SystemTx;

/// The choice of names, one at a time until the end of the transaction.
pub async fn lock_names(tx: &mut SystemTx) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('system.databases', 0))")
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// A name for the database of a tenant that nothing uses on the server.
pub async fn free_name(tx: &mut SystemTx, name: &str) -> Result<String> {
    // Two tenants created at once do not choose the same.
    lock_names(tx).await?;
    Ok(sqlx::query_scalar(
        "SELECT candidate FROM (
             SELECT i, CASE WHEN plain ~ '^[a-z]' THEN '' ELSE 'crm_' END || plain || '_production'
                       || CASE WHEN i > 1 THEN '_' || i ELSE '' END AS candidate
             FROM replace(system.plain_name($1), '-', '_') plain, generate_series(1, 100000) i
         ) candidates
         WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = candidate)
           AND NOT EXISTS (SELECT FROM system.tenants t JOIN system.servers s ON s.id = t.server_id
                           WHERE s.host IS NULL AND t.database_name = candidate)
         ORDER BY i LIMIT 1",
    )
    .bind(name)
    .fetch_one(tx.conn())
    .await?)
}

/// Whether the database is there, and made for this tenant.
async fn is_ours(system: &PgPool, name: &str, tenant_id: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM pg_database
                        WHERE datname = $1 AND shobj_description(oid, 'pg_database')
                            = concat_ws(' ', 'crm', current_database(), $2))",
    )
    .bind(name)
    .bind(tenant_id.to_string())
    .fetch_one(system)
    .await?)
}

/// Makes the database unless it was already made for this tenant. Returns
/// `false` if the name is that of another one.
///
/// Stopped just before the comment, it leaves an empty database that nothing
/// proves to be ours: it stays there, and the tenant gets another one.
pub async fn make(system: &PgPool, name: &str, tenant_id: Uuid) -> Result<bool> {
    if is_ours(system, name, tenant_id).await? {
        return Ok(true);
    }
    // `name` is made of [a-z0-9_].
    let created = sqlx::raw_sql(AssertSqlSafe(format!(
        "CREATE DATABASE \"{name}\" TEMPLATE template0"
    )))
    .execute(system)
    .await;
    if let Err(error) = created {
        let code = error.as_database_error().and_then(|e| e.code());
        // Taken, or being taken at this very moment.
        return match code.as_deref() {
            Some("42P04" | "23505") => Ok(false),
            _ => Err(error.into()),
        };
    }
    let owner: String = sqlx::query_scalar("SELECT current_database()::text")
        .fetch_one(system)
        .await?;
    let owner = owner.replace('\'', "''");
    sqlx::raw_sql(AssertSqlSafe(format!(
        "COMMENT ON DATABASE \"{name}\" IS 'crm {owner} {tenant_id}'"
    )))
    .execute(system)
    .await?;
    Ok(true)
}

/// Drops the database, if it was made for this tenant.
pub async fn drop(system: &PgPool, name: &str, tenant_id: Uuid) -> Result<()> {
    if is_ours(system, name, tenant_id).await? {
        sqlx::raw_sql(AssertSqlSafe(format!(
            "DROP DATABASE \"{name}\" WITH (FORCE)"
        )))
        .execute(system)
        .await?;
    }
    Ok(())
}

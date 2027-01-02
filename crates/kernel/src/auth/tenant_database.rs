//! The database of a tenant on its server: choosing its name, making it, and
//! dropping it. A comment on each one tells to whom it belongs: one without the
//! right comment is never touched.

use sqlx::{AssertSqlSafe, PgConnection, PgPool};
use uuid::Uuid;

use crate::db::{Address, SystemTx};
use crate::report_readers::drop_accounts;
use crate::{Db, Error, Result};

/// The choice of names, one at a time until the end of the transaction.
pub async fn lock_names(tx: &mut SystemTx) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('system.databases', 0))")
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Every database of the server entered.
pub async fn names(server: &mut PgConnection) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar("SELECT datname::text FROM pg_database")
        .fetch_all(server)
        .await?)
}

/// What marks the databases that come from this system database.
pub async fn mark(system: &PgPool, tenant_id: Uuid) -> Result<String> {
    Ok(
        sqlx::query_scalar("SELECT concat_ws(' ', 'crm', current_database(), $1)")
            .bind(tenant_id.to_string())
            .fetch_one(system)
            .await?,
    )
}

/// A name for the database of a tenant, made from its own, that no other tenant has on the server
/// and that is not among those `taken`.
pub async fn free_name(
    tx: &mut SystemTx,
    server_id: Uuid,
    name: &str,
    ending: &str,
    taken: &[String],
) -> Result<String> {
    // Two tenants created at once do not choose the same.
    lock_names(tx).await?;
    Ok(sqlx::query_scalar(
        // One more than those that are taken: one of them is free.
        "SELECT candidate FROM (
             SELECT i, CASE WHEN plain ~ '^[a-z]' THEN '' ELSE 'crm_' END || plain || $4
                       || CASE WHEN i > 1 THEN '_' || i ELSE '' END AS candidate
             FROM replace(system.plain_name($1), '-', '_') plain, generate_series(1, 1
                 + cardinality($3) + (SELECT count(*) FROM system.tenants WHERE server_id = $2)) i
         ) candidates
         WHERE candidate <> ALL ($3)
           AND NOT EXISTS (SELECT FROM system.tenants t
                           WHERE t.server_id = $2 AND t.database_name = candidate)
         ORDER BY i LIMIT 1",
    )
    .bind(name)
    .bind(server_id)
    .bind(taken)
    .bind(ending)
    .fetch_one(tx.conn())
    .await?)
}

pub async fn database_exists(server: &mut PgConnection, name: &str) -> Result<bool> {
    Ok(names(server).await?.iter().any(|known| known == name))
}

/// Makes the database of a tenant that lost it, empty.
pub async fn make_again(
    db: &Db,
    tenant: Uuid,
    address: &Address,
    server: &mut PgConnection,
) -> Result<()> {
    let mark = mark(db.system(), tenant).await?;
    if make(server, &address.database, &mark).await? {
        Ok(())
    } else {
        Err(Error::Internal(format!(
            "another database is called {}",
            address.database
        )))
    }
}

pub async fn drop_again(
    db: &Db,
    tenant: Uuid,
    address: &Address,
    server: &mut PgConnection,
) -> Result<()> {
    db.forget(tenant);
    let mark = mark(db.system(), tenant).await?;
    drop(server, &address.database, &mark).await
}

/// Whether the database is there, with this mark.
async fn is_ours(server: &mut PgConnection, name: &str, mark: &str) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM pg_database
                        WHERE datname = $1 AND shobj_description(oid, 'pg_database') = $2)",
    )
    .bind(name)
    .bind(mark)
    .fetch_one(server)
    .await?)
}

/// Makes the database unless it was already made with this mark. Returns
/// `false` if the name is that of another one.
///
/// Stopped just before the comment, it leaves an empty database that nothing
/// proves to be ours: it stays there, and the tenant gets another one.
pub async fn make(server: &mut PgConnection, name: &str, mark: &str) -> Result<bool> {
    if is_ours(server, name, mark).await? {
        return Ok(true);
    }
    // `name` is made of [a-z0-9_].
    let created = sqlx::raw_sql(AssertSqlSafe(format!(
        "CREATE DATABASE \"{name}\" TEMPLATE template0"
    )))
    .execute(&mut *server)
    .await;
    if let Err(error) = created {
        let code = error.as_database_error().and_then(|e| e.code());
        // Taken, or being taken at this very moment.
        return match code.as_deref() {
            Some("42P04" | "23505") => Ok(false),
            _ => Err(error.into()),
        };
    }
    let mark = mark.replace('\'', "''");
    sqlx::raw_sql(AssertSqlSafe(format!(
        "COMMENT ON DATABASE \"{name}\" IS '{mark}'"
    )))
    .execute(server)
    .await?;
    Ok(true)
}

/// Drops the database, if it has this mark, whoever is still in it.
pub async fn drop(server: &mut PgConnection, name: &str, mark: &str) -> Result<()> {
    const TRIES: usize = 5;
    for last in (0..TRIES).rev() {
        if !is_ours(server, name, mark).await? {
            return Ok(());
        }
        // `FORCE` sends our own connections away, but is refused as long as
        // PostgreSQL cleans the tables. Without it, the cleaning is stopped,
        // but our connections are waited for in vain.
        let forced = format!("DROP DATABASE \"{name}\" WITH (FORCE)");
        let Err(error) = sqlx::raw_sql(AssertSqlSafe(forced))
            .execute(&mut *server)
            .await
        else {
            return drop_accounts(server, name).await;
        };
        if last == 0 || !has_code(&error, "42501") {
            return Err(error.into());
        }
        let plain = format!("DROP DATABASE \"{name}\"");
        match sqlx::raw_sql(AssertSqlSafe(plain))
            .execute(&mut *server)
            .await
        {
            Ok(_) => return drop_accounts(server, name).await,
            Err(error) if !has_code(&error, "55006") => return Err(error.into()),
            Err(_) => {}
        }
    }
    Ok(())
}

fn has_code(error: &sqlx::Error, code: &str) -> bool {
    let found = error.as_database_error().and_then(|error| error.code());
    found.as_deref() == Some(code)
}

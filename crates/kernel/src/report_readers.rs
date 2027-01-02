//! The people who read the views for reports with a tool that speaks SQL. Each one has an
//! account of their own in PostgreSQL, that can do nothing else. What they see is not written
//! in the views, that are the same for everyone: each query asks for it, so a change of role
//! counts at once. See `migrations/company/0041_report_readers.sql`.
//!
//! - An account is made when it is first needed, and goes with the database.
//! - Its name has that of nobody: only an identifier, and a mark of the database.
//! - Without the right to make accounts, the CRM works as before, without such tools.

use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, Connection, PgConnection};
use uuid::Uuid;

use crate::secrets::sign;
use crate::{Db, Error, Permission, Result, TenantTx, quoted};

/// Where the views are.
pub const SCHEMA: &str = "report";
/// Queries of a person at once.
const MOST_QUERIES: u32 = 5;
/// Longest one, and longest time that one keeps the database waiting for its next query.
const LONGEST: &str = "5s";
/// The way in, that everyone has at first, is closed this many times if others do the same.
const TRIES: usize = 5;

/// How someone enters the database of a company to read its views.
#[derive(Clone, Debug)]
pub struct Entry {
    pub role: String,
    pub password: String,
    /// None for the server of the CRM itself: whoever connects knows the way.
    pub host: Option<String>,
    pub port: Option<u16>,
    pub database: String,
}

/// Ends the names of the accounts of a database.
const MARK: &str = "left(md5(current_database()::text), 16)";

fn group() -> String {
    format!("'crm_g_' || {MARK}")
}

/// The condition for whoever reads to have a permission. Asked once for each query.
pub fn allowed(permission: &str) -> String {
    format!("(SELECT kernel.reader_allows({}))", quoted(permission))
}

/// The condition for a row of this table to be seen by whoever reads, as
/// [`seen`](crate::seen) has it for whoever asks the API.
pub fn seen(permission: &str, table: &str, column: &str, row: &str) -> String {
    let permission = quoted(permission);
    format!(
        "((SELECT kernel.reader_sees_all({permission}))
          OR COALESCE({row}.\"{column}\" = ANY ((SELECT kernel.reader_owners({permission}))::uuid[]), false)
          OR {row}.id IN (SELECT {SCHEMA}.\"{}\"()))",
        open(table)
    )
}

/// The records of a table that are open to whoever reads because a field names them.
fn open(table: &str) -> String {
    use sha2::{Digest, Sha256};
    // Of a length that any name can have.
    let mark = Sha256::digest(table);
    format!("open_{}", hex::encode(&mark[..8]))
}

/// What makes [`open`]: with the rights of the owner, as whoever reads the views reads no table.
pub fn open_sql(table: &str) -> String {
    let body = quoted(&format!("SELECT {table}_open()"));
    format!(
        "CREATE FUNCTION {SCHEMA}.\"{}\"() RETURNS SETOF uuid LANGUAGE sql STABLE
             SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS {body}",
        open(table)
    )
}

/// Whether the views are there as they were last made, with this mark, and open to those who
/// read them.
pub async fn are_made(tx: &mut TenantTx, mark: Option<&str>) -> Result<bool> {
    let sql = format!(
        "SELECT COALESCE(
             (SELECT ($1::text IS NULL OR obj_description(n.oid, 'pg_namespace') = $1)
                 AND NOT EXISTS (SELECT FROM pg_roles r WHERE r.rolname = {}
                     AND NOT has_schema_privilege(r.oid, n.oid, 'USAGE'))
              FROM pg_namespace n WHERE n.nspname = '{SCHEMA}'), false)",
        group()
    );
    let made = sqlx::query_scalar(AssertSqlSafe(sql)).bind(mark);
    Ok(made.fetch_one(tx.conn()).await?)
}

/// Lets those who have an account read the views as they are now.
pub async fn open_views(database: &mut PgConnection) -> Result<()> {
    let sql = format!(
        "SELECT rolname::text, current_database()::text FROM pg_roles WHERE rolname = {}",
        group()
    );
    let found: Option<(String, String)> = sqlx::query_as(AssertSqlSafe(sql))
        .fetch_optional(&mut *database)
        .await?;
    if let Some((group, name)) = found {
        let name = name.replace('"', "\"\"");
        sqlx::raw_sql(AssertSqlSafe(format!(
            "GRANT CONNECT ON DATABASE \"{name}\" TO {group};
             GRANT USAGE ON SCHEMA {SCHEMA} TO {group};
             GRANT SELECT ON ALL TABLES IN SCHEMA {SCHEMA} TO {group};"
        )))
        .execute(database)
        .await?;
    }
    Ok(())
}

impl Db {
    /// The way in of a person who is a member of a company, made if they have none. Their
    /// password only depends on `secret`, for the tool that has the same one to find it again.
    /// `None` if the CRM may not make accounts on this server.
    pub async fn report_entry(
        &self,
        tenant: Uuid,
        person: Uuid,
        secret: &str,
    ) -> Result<Option<Entry>> {
        let ctx = crate::Context::unrestricted(tenant, crate::events::SYSTEM);
        let mut tx = self.begin(&ctx, Permission::Admin).await?;
        let known: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM kernel.members WHERE user_id = $1 AND active)",
        )
        .bind(person)
        .fetch_one(tx.conn())
        .await?;
        if !known {
            return Err(Error::NotFound);
        }
        let able: bool = sqlx::query_scalar(
            "SELECT (rolcreaterole OR rolsuper) AND current_setting('server_version_num')::int >= 160000
             FROM pg_roles WHERE rolname = current_user",
        )
        .fetch_one(tx.conn())
        .await?;
        if !able {
            return Ok(None);
        }
        let sql = format!("SELECT {}, {MARK}, current_database()::text", group());
        let (group, mark, database): (String, String, String) = sqlx::query_as(AssertSqlSafe(sql))
            .fetch_one(tx.conn())
            .await?;
        drop(tx);
        let address = self.address_of(tenant).await?;
        let options = self.options(&address)?;
        let role = role(person, &mark);
        let password = sign(secret, &role);
        let mut last = Ok(());
        for _ in 0..TRIES {
            last = make(&options, &group, &role, &password).await;
            match &last {
                // Someone else changes the same accounts or the same databases right now.
                Err(Error::Database(error)) if is_crowded(error) => {}
                _ => break,
            }
        }
        last?;
        let login = self.login(&address.server)?;
        let (host, port) = login.map(|login| (login.host, login.port)).unzip();
        Ok(Some(Entry {
            role,
            password,
            host,
            port,
            database,
        }))
    }
}

/// Changes nothing if all is already there, but the password and the limits: whoever has an
/// account could change those of their own.
async fn make(options: &PgConnectOptions, group: &str, role: &str, password: &str) -> Result<()> {
    let mut server = PgConnection::connect_with(options).await?;
    let mut tx = server.begin().await?;
    for (name, login) in [(group, false), (role, true)] {
        let known: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT FROM pg_roles WHERE rolname = $1)")
                .bind(name)
                .fetch_one(&mut *tx)
                .await?;
        if !known {
            let kind = if login { "LOGIN" } else { "NOLOGIN" };
            // They are made of [a-z0-9_].
            sqlx::raw_sql(AssertSqlSafe(format!("CREATE ROLE {name} {kind}")))
                .execute(&mut *tx)
                .await?;
        }
    }
    sqlx::raw_sql(AssertSqlSafe(format!(
        "ALTER ROLE {role} LOGIN PASSWORD '{password}' CONNECTION LIMIT {MOST_QUERIES};
         ALTER ROLE {role} RESET ALL;
         ALTER ROLE {role} SET default_transaction_read_only = on;
         ALTER ROLE {role} SET statement_timeout = '{LONGEST}';
         ALTER ROLE {role} SET idle_in_transaction_session_timeout = '{LONGEST}';
         ALTER ROLE {role} SET search_path = {SCHEMA};
         GRANT {group} TO {role};
         GRANT {role} TO CURRENT_USER WITH INHERIT TRUE, SET FALSE;"
    )))
    .execute(&mut *tx)
    .await?;
    let made: bool = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT to_regnamespace('{SCHEMA}') IS NOT NULL"
    )))
    .fetch_one(&mut *tx)
    .await?;
    if made {
        open_views(&mut tx).await?;
    }
    tx.commit().await?;
    close_others(&mut server).await
}

/// Everyone may enter every database at first. Those of the CRM only let in who they have to.
async fn close_others(server: &mut PgConnection) -> Result<()> {
    let open: Vec<String> = sqlx::query_scalar(
        "SELECT d.datname::text FROM pg_database d JOIN pg_roles r ON r.oid = d.datdba
         WHERE r.rolname = current_user AND EXISTS (
             SELECT FROM aclexplode(COALESCE(d.datacl, acldefault('d', d.datdba))) a
             WHERE a.grantee = 0)",
    )
    .fetch_all(&mut *server)
    .await?;
    for name in open {
        let name = name.replace('"', "\"\"");
        let closed = sqlx::raw_sql(AssertSqlSafe(format!(
            "REVOKE ALL ON DATABASE \"{name}\" FROM PUBLIC"
        )))
        .execute(&mut *server)
        .await;
        // It is closed right now by someone else, or gone.
        if let Err(error) = closed
            && !is_crowded(&error)
            && code(&error) != "3D000"
        {
            return Err(error.into());
        }
    }
    Ok(())
}

/// Once a database is gone, nobody can enter it: their accounts go too.
pub(crate) async fn drop_accounts(server: &mut PgConnection, database: &str) -> Result<()> {
    let accounts: Vec<String> = sqlx::query_scalar(
        "SELECT rolname::text FROM pg_roles
         WHERE rolname ~ '^crm_(g|r_[0-9a-f]{32})_[0-9a-f]{16}$'
             AND right(rolname::text, 16) = left(md5($1), 16)
         ORDER BY rolname DESC",
    )
    .bind(database)
    .fetch_all(&mut *server)
    .await?;
    for account in accounts {
        let dropped = sqlx::raw_sql(AssertSqlSafe(format!("DROP ROLE IF EXISTS {account}")))
            .execute(&mut *server)
            .await;
        // It opens nothing: it may stay.
        if let Err(error) = dropped {
            tracing::warn!(%error, "an account of a database that is gone stays");
        }
    }
    Ok(())
}

fn role(person: Uuid, mark: &str) -> String {
    format!("crm_r_{}_{mark}", person.simple())
}

fn code(error: &sqlx::Error) -> String {
    let error = error.as_database_error();
    let code = error.and_then(|error| error.code());
    code.unwrap_or_default().into_owned()
}

/// Two programs changed the same account or the same database at once.
fn is_crowded(error: &sqlx::Error) -> bool {
    // « tuple concurrently updated » has no code of its own.
    matches!(code(error).as_str(), "XX000" | "23505" | "42710" | "40P01")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_has_a_name_that_postgresql_keeps_whole() {
        let role = role(Uuid::max(), "0123456789abcdef");
        assert!(role.len() <= 63 && role.starts_with("crm_r_ffff"));
        assert!(open("m_sales.a_very_long_name").len() <= 63);
    }

    #[test]
    fn a_password_changes_with_the_account_and_the_secret() {
        let one = sign("secret", "a");
        assert_eq!(one, sign("secret", "a"));
        assert!(one != sign("secret", "b") && one != sign("other", "a"));
    }
}

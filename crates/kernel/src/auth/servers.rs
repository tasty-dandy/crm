//! PostgreSQL servers that hold the databases of the tenants, for whoever
//! administers the CRM. Says how much room each one has left, never how to
//! enter it: the password is not shown again.

use std::collections::HashMap;
use std::net::IpAddr;
use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use chrono::{DateTime, Utc};
use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgConnectOptions;
use sqlx::{Connection, PgConnection, PgExecutor, PgPool};
use ts_rs::TS;
use uuid::Uuid;

use super::sign_in::{Services, SignedIn};
use super::site::check_right;
use crate::db::{ENTRY, Login, Server};
use crate::http::{Json, Path};
use crate::text::required;
use crate::{Db, Error, Reason, Result};

/// Longest wait for a server.
const ANSWER: Duration = Duration::from_secs(5);
/// The oldest version that the tables of the CRM work with.
const MIN_VERSION: i32 = 16;
/// A million billions of bytes: more than any disk.
const MAX_SPACE: i64 = 1_000_000;
const MAX_PASSWORD: usize = 1000;

pub fn routes() -> Router<Services> {
    Router::new()
        .route("/servers", get(list).post(add))
        .route("/servers/test", post(test))
        .route("/servers/{id}", get(read).put(update).delete(remove))
        .route("/servers/{id}/test", post(test_known))
}

#[derive(Serialize, TS)]
#[ts(export)]
struct DatabaseServer {
    id: Uuid,
    name: String,
    /// `None` for the server of the system database, always the first.
    host: Option<String>,
    port: Option<i32>,
    username: Option<String>,
    /// What the CRM may use, in billions of bytes, if it was told.
    space_gb: Option<i32>,
    /// Size of the databases of the CRM, in bytes. `None` if the server does
    /// not answer.
    #[ts(type = "number | null")]
    used: Option<i64>,
    databases: usize,
    /// What customer accounts were given there, in billions of bytes.
    #[ts(type = "number")]
    allocated_gb: i64,
    /// Since when it was found not to answer.
    unreachable_since: Option<DateTime<Utc>>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct ServerDatabase {
    /// `None` for the system database.
    tenant: Option<String>,
    name: String,
    /// In bytes. `None` if the database is not there, or its server does not
    /// answer.
    #[ts(type = "number | null")]
    size: Option<i64>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct ServerContent {
    server: DatabaseServer,
    /// The largest first.
    databases: Vec<ServerDatabase>,
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct ServerLogin {
    host: String,
    #[ts(type = "number")]
    port: i64,
    username: String,
    password: String,
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct ServerInput {
    name: String,
    #[ts(type = "number")]
    space_gb: i64,
    /// Needed for a new server. `None` leaves that of a known one as it is.
    login: Option<ServerLogin>,
}

/// What was found by entering a server that suits the CRM.
#[derive(Serialize, TS)]
#[ts(export)]
struct ServerTest {
    /// Major version of PostgreSQL.
    version: i32,
    encrypted: bool,
}

#[derive(sqlx::FromRow)]
struct Row {
    name: String,
    #[sqlx(flatten)]
    server: Server,
    space_gb: Option<i32>,
    allocated_gb: i64,
    unreachable_since: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct TenantDatabase {
    server_id: Uuid,
    tenant: String,
    name: String,
}

async fn rows(pool: &PgPool, id: Option<Uuid>) -> Result<Vec<Row>> {
    Ok(sqlx::query_as(
        "SELECT name, id AS server_id, host, port, username, password, space_gb,
                unreachable_since,
                (SELECT COALESCE(sum(r.space_gb), 0) FROM system.server_shares r
                 WHERE r.server_id = servers.id) AS allocated_gb
         FROM system.servers WHERE $1 IS NULL OR id = $1
         ORDER BY host IS NOT NULL, lower(name)",
    )
    .bind(id)
    .fetch_all(pool)
    .await?)
}

async fn row(pool: &PgPool, id: Uuid) -> Result<Row> {
    let mut rows = rows(pool, Some(id)).await?;
    rows.pop().ok_or(Error::NotFound)
}

async fn tenant_databases(pool: &PgPool, id: Option<Uuid>) -> Result<Vec<TenantDatabase>> {
    Ok(sqlx::query_as(
        "SELECT t.server_id, concat_ws(' · ', p.name, t.name) AS tenant, t.database_name AS name
         FROM system.tenants t LEFT JOIN system.tenants p ON p.id = t.production_id
         WHERE $1 IS NULL OR t.server_id = $1 ORDER BY t.name",
    )
    .bind(id)
    .fetch_all(pool)
    .await?)
}

async fn list(State(db): State<Db>, signed_in: SignedIn) -> Result<Json<Vec<DatabaseServer>>> {
    check_right(&signed_in)?;
    let rows = rows(db.system(), None).await?;
    let mut databases: HashMap<Uuid, Vec<TenantDatabase>> = HashMap::new();
    for database in tenant_databases(db.system(), None).await? {
        let same_server = databases.entry(database.server_id).or_default();
        same_server.push(database);
    }
    // At once: one that does not answer does not hold up the others.
    let looks = rows.into_iter().map(|row| {
        let databases = databases.remove(&row.server.id).unwrap_or_default();
        look(&db, row, databases)
    });
    let found: Result<Vec<_>> = join_all(looks).await.into_iter().collect();
    Ok(Json(found?.into_iter().map(|found| found.server).collect()))
}

async fn read(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Json<ServerContent>> {
    check_right(&signed_in)?;
    Ok(Json(content(&db, id).await?))
}

async fn content(db: &Db, id: Uuid) -> Result<ServerContent> {
    let row = row(db.system(), id).await?;
    let databases = tenant_databases(db.system(), Some(id)).await?;
    look(db, row, databases).await
}

/// Asks a server for the size of its databases, and remembers whether it
/// answered.
async fn look(db: &Db, row: Row, tenants: Vec<TenantDatabase>) -> Result<ServerContent> {
    let mut databases: Vec<_> = tenants
        .into_iter()
        .map(|TenantDatabase { tenant, name, .. }| (Some(tenant), name))
        .collect();
    let sizes = match db.login(&row.server) {
        // An error there is that of the CRM itself.
        Ok(None) => {
            let name = sqlx::query_scalar("SELECT current_database()::text")
                .fetch_one(db.system())
                .await?;
            databases.push((None, name));
            Ok(sizes(db.system(), &names(&databases)).await?)
        }
        Ok(Some(login)) => remote_sizes(&login, &names(&databases)).await,
        Err(error) => {
            tracing::error!(%error, server_id = %row.server.id, "no way to enter a server");
            Err(Error::Unavailable)
        }
    };
    let unreachable_since = match (&sizes, row.unreachable_since) {
        (Ok(_), None) => None,
        (Err(_), Some(since)) => Some(since),
        (answered, _) => note(db.system(), row.server.id, answered.is_ok()).await?,
    };
    let known = sizes.as_ref().ok();
    let mut databases: Vec<_> = databases
        .into_iter()
        .map(|(tenant, name)| ServerDatabase {
            size: known.and_then(|sizes| sizes.get(&name).copied()),
            tenant,
            name,
        })
        .collect();
    databases.sort_by_key(|database| std::cmp::Reverse(database.size));
    let Server {
        id,
        host,
        port,
        username,
        ..
    } = row.server;
    Ok(ServerContent {
        server: DatabaseServer {
            id,
            name: row.name,
            host,
            port,
            username,
            space_gb: row.space_gb,
            used: known.map(|sizes| sizes.values().sum()),
            databases: databases.len(),
            allocated_gb: row.allocated_gb,
            unreachable_since,
        },
        databases,
    })
}

fn names(databases: &[(Option<String>, String)]) -> Vec<String> {
    databases.iter().map(|(_, name)| name.clone()).collect()
}

async fn note(pool: &PgPool, id: Uuid, answered: bool) -> Result<Option<DateTime<Utc>>> {
    tracing::info!(server_id = %id, answered, "a server changed");
    // Another look may have noted it already. The server may also be gone.
    let since: Option<Option<DateTime<Utc>>> = sqlx::query_scalar(
        "UPDATE system.servers
         SET unreachable_since = CASE WHEN NOT $2 THEN COALESCE(unreachable_since, now()) END
         WHERE id = $1 RETURNING unreachable_since",
    )
    .bind(id)
    .bind(answered)
    .fetch_optional(pool)
    .await?;
    Ok(since.flatten())
}

/// Those that are not there are left out.
async fn sizes(server: impl PgExecutor<'_>, names: &[String]) -> Result<HashMap<String, i64>> {
    let sizes: Vec<(String, Option<i64>)> = sqlx::query_as(
        "SELECT datname::text, pg_database_size(oid) FROM pg_database WHERE datname = ANY ($1)",
    )
    .bind(names)
    .fetch_all(server)
    .await?;
    let known = |(name, size): (String, Option<i64>)| Some((name, size?));
    Ok(sizes.into_iter().filter_map(known).collect())
}

/// What each server says of its databases of these names. `None` for a server
/// that does not answer. At once: one does not hold up the others.
pub async fn sizes_by_server(
    db: &Db,
    names: HashMap<Uuid, Vec<String>>,
) -> Result<HashMap<Uuid, Option<HashMap<String, i64>>>> {
    let asked = names.into_iter().map(async |(id, names)| {
        let found = match db.login(&row(db.system(), id).await?.server) {
            Ok(None) => Some(sizes(db.system(), &names).await?),
            Ok(Some(login)) => remote_sizes(&login, &names).await.ok(),
            Err(_) => None,
        };
        Ok((id, found))
    });
    join_all(asked).await.into_iter().collect()
}

async fn remote_sizes(login: &Login, names: &[String]) -> Result<HashMap<String, i64>> {
    enter(login.options(), async |server| sizes(server, names).await).await
}

/// Why nothing can be put in a server now, if nothing can.
pub async fn probe(db: &Db, id: Uuid) -> Result<Option<Reason>> {
    let Some(login) = db.login(&row(db.system(), id).await?.server)? else {
        return Ok(None);
    };
    let asked = tokio::time::timeout(ANSWER, async {
        let options = login.options().database(ENTRY);
        PgConnection::connect_with(&options).await?.close().await
    });
    Ok(match asked.await {
        Ok(Ok(())) => None,
        Ok(Err(error)) => Some(problem(&error)),
        Err(_) => Some(Reason::ServerUnreachable),
    })
}

/// Does something in a server, or tells why it cannot be done.
async fn enter<T>(
    options: PgConnectOptions,
    ask: impl AsyncFnOnce(&mut PgConnection) -> Result<T>,
) -> Result<T> {
    let options = options.database(ENTRY);
    let visit = async {
        let mut server = PgConnection::connect_with(&options).await?;
        let answer = ask(&mut server).await?;
        // It has answered: how it takes leave does not matter.
        let _ = server.close().await;
        Ok(answer)
    };
    match tokio::time::timeout(ANSWER, visit).await {
        Ok(Err(Error::Database(error))) => Err(Error::invalid(problem(&error))),
        Ok(answer) => answer,
        Err(_) => Err(Error::invalid(Reason::ServerUnreachable)),
    }
}

/// Without what the error says: it can hold the address, or the user.
fn problem(error: &sqlx::Error) -> Reason {
    match error {
        sqlx::Error::Tls(_) => Reason::ServerUnencrypted,
        sqlx::Error::Database(error) => match error.code().as_deref() {
            Some("28000" | "28P01") => Reason::ServerRefuses,
            code => Reason::ServerFails {
                code: code.unwrap_or("?").to_owned(),
            },
        },
        _ => Reason::ServerUnreachable,
    }
}

/// Checks that the databases of tenants can be made there.
async fn examine(login: &Login) -> Result<ServerTest> {
    let (version, creator, encrypted): (i32, bool, bool) = enter(login.options(), async |server| {
        Ok(sqlx::query_as(
            "SELECT current_setting('server_version_num')::int / 10000,
                        rolcreatedb OR rolsuper,
                        COALESCE((SELECT ssl FROM pg_stat_ssl WHERE pid = pg_backend_pid()), false)
                 FROM pg_roles WHERE rolname = current_user",
        )
        .fetch_one(server)
        .await?)
    })
    .await?;
    if version < MIN_VERSION {
        return Err(Error::invalid(Reason::ServerTooOld {
            found: version,
            min: MIN_VERSION,
        }));
    }
    if !creator {
        return Err(Error::invalid(Reason::ServerCannotCreate));
    }
    Ok(ServerTest { version, encrypted })
}

async fn test(
    State(db): State<Db>,
    signed_in: SignedIn,
    Json(login): Json<ServerLogin>,
) -> Result<Json<ServerTest>> {
    check_right(&signed_in)?;
    // Told now rather than once everything is filled.
    db.secret_key()?;
    Ok(Json(examine(&login.check()?).await?))
}

/// With the password that was kept.
async fn test_known(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Json<ServerTest>> {
    check_right(&signed_in)?;
    let row = row(db.system(), id).await?;
    let login = db.login(&row.server)?;
    let login = login.ok_or_else(|| Error::conflict(Reason::MainServer))?;
    Ok(Json(examine(&login).await?))
}

async fn add(
    State(db): State<Db>,
    signed_in: SignedIn,
    Json(input): Json<ServerInput>,
) -> Result<(StatusCode, Json<ServerContent>)> {
    check_right(&signed_in)?;
    let (name, space_gb) = (required("name", input.name)?, check_space(input.space_gb)?);
    let login = input
        .login
        .ok_or_else(|| Error::invalid(Reason::Required).on("host"))?
        .check()?;
    let id = Uuid::now_v7();
    let password = db.secret_key()?.encrypt(id, &login.password)?;
    examine(&login).await?;
    let added = sqlx::query(
        "INSERT INTO system.servers (id, name, space_gb, host, port, username, password)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(name)
    .bind(space_gb)
    .bind(&login.host)
    .bind(i32::from(login.port))
    .bind(&login.username)
    .bind(password)
    .execute(db.system())
    .await;
    if let Err(error) = added {
        return Err(taken(&db, error, &login).await);
    }
    Ok((StatusCode::CREATED, Json(content(&db, id).await?)))
}

async fn update(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path(id): Path<Uuid>,
    Json(input): Json<ServerInput>,
) -> Result<Json<ServerContent>> {
    check_right(&signed_in)?;
    let (name, space_gb) = (required("name", input.name)?, check_space(input.space_gb)?);
    let row = row(db.system(), id).await?;
    let login = match input.login {
        None => None,
        Some(_) if row.server.host.is_none() => return Err(Error::conflict(Reason::MainServer)),
        // Always with its password: the one kept is not for another address.
        Some(login) => {
            let login = login.check()?;
            let password = db.secret_key()?.encrypt(id, &login.password)?;
            examine(&login).await?;
            check_databases(&db, id, &login).await?;
            Some((login, password))
        }
    };
    let mut tx = db.system().begin().await?;
    if let Some((login, password)) = login {
        let changed = sqlx::query(
            "UPDATE system.servers SET host = $2, port = $3, username = $4, password = $5
             WHERE id = $1",
        )
        .bind(id)
        .bind(&login.host)
        .bind(i32::from(login.port))
        .bind(&login.username)
        .bind(password)
        .execute(&mut *tx)
        .await;
        if let Err(error) = changed {
            tx.rollback().await?;
            return Err(taken(&db, error, &login).await);
        }
    }
    let changed = sqlx::query("UPDATE system.servers SET name = $2, space_gb = $3 WHERE id = $1")
        .bind(id)
        .bind(name)
        .bind(space_gb)
        .execute(&mut *tx)
        .await
        .map_err(name_taken)?;
    if changed.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    tx.commit().await?;
    Ok(Json(content(&db, id).await?))
}

/// The databases of the tenants must be wherever the connection now leads.
async fn check_databases(db: &Db, id: Uuid, login: &Login) -> Result<()> {
    let expected = tenant_databases(db.system(), Some(id)).await?;
    let expected: Vec<String> = expected.into_iter().map(|d| d.name).collect();
    let there = remote_sizes(login, &expected).await?;
    match expected.len() - there.len() {
        0 => Ok(()),
        count => Err(Error::conflict(Reason::ServerLacksDatabases { count })),
    }
}

/// Forgets a server, where nothing changes.
async fn remove(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    check_right(&signed_in)?;
    let row = row(db.system(), id).await?;
    if row.server.host.is_none() {
        return Err(Error::conflict(Reason::MainServer));
    }
    let removed = sqlx::query("DELETE FROM system.servers WHERE id = $1")
        .bind(id)
        .execute(db.system())
        .await;
    match removed {
        Ok(_) => Ok(StatusCode::NO_CONTENT),
        Err(sqlx::Error::Database(error)) if error.is_foreign_key_violation() => {
            let count = tenant_databases(db.system(), Some(id)).await?.len();
            if count > 0 {
                return Err(Error::conflict(Reason::ServerInUse { count }));
            }
            let count = sqlx::query_scalar(
                "SELECT count(DISTINCT customer_id) FROM system.server_shares WHERE server_id = $1",
            )
            .bind(id)
            .fetch_one(db.system())
            .await?;
            Err(Error::conflict(Reason::ServerAllocated { count }))
        }
        Err(error) => Err(error.into()),
    }
}

impl ServerLogin {
    fn check(self) -> Result<Login> {
        let port = u16::try_from(self.port).ok().filter(|port| *port > 0);
        Ok(Login {
            host: normalized_host(&self.host)?,
            port: port.ok_or_else(|| {
                let max = i64::from(u16::MAX);
                Error::invalid(Reason::OutOfRange { min: 1, max }).on("port")
            })?,
            username: required("username", self.username)?,
            password: check_password(self.password)?,
        })
    }
}

/// A name or an IP address. Never the path of a local socket.
fn normalized_host(host: &str) -> Result<String> {
    let host = host.trim().to_lowercase();
    if host.is_empty() {
        return Err(Error::invalid(Reason::Required).on("host"));
    }
    let bare = host.strip_prefix('[').and_then(|h| h.strip_suffix(']'));
    if let Ok(address) = bare.unwrap_or(&host).parse::<IpAddr>() {
        return Ok(address.to_string());
    }
    let label = |label: &str| {
        (1..=63).contains(&label.len())
            && !label.starts_with('-')
            && !label.ends_with('-')
            && (label.bytes()).all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    if host.len() <= 253 && host.split('.').all(label) {
        Ok(host)
    } else {
        Err(Error::invalid(Reason::ServerHostFormat).on("host"))
    }
}

/// Kept as it is, spaces included.
fn check_password(password: String) -> Result<String> {
    let reason = if password.is_empty() {
        Reason::Required
    } else if password.len() > MAX_PASSWORD {
        Reason::TooLong { max: MAX_PASSWORD }
    } else if password.chars().any(char::is_control) {
        Reason::ForbiddenCharacter
    } else {
        return Ok(password);
    };
    Err(Error::invalid(reason).on("password"))
}

pub fn check_space(space: i64) -> Result<i32> {
    let allowed = i32::try_from(space).ok();
    let allowed = allowed.filter(|space| (1..=MAX_SPACE).contains(&i64::from(*space)));
    allowed.ok_or_else(|| {
        let max = MAX_SPACE;
        Error::invalid(Reason::OutOfRange { min: 1, max }).on("space_gb")
    })
}

fn name_taken(error: sqlx::Error) -> Error {
    match error.as_database_error() {
        Some(database) if database.is_unique_violation() => {
            Error::conflict(Reason::ServerNameTaken).on("name")
        }
        _ => error.into(),
    }
}

/// The name, or the address: `name` then tells which connection has it.
async fn taken(db: &Db, error: sqlx::Error, login: &Login) -> Error {
    let constraint = error.as_database_error().and_then(|e| e.constraint());
    if constraint != Some("servers_address_key") {
        return name_taken(error);
    }
    let found = sqlx::query_scalar("SELECT name FROM system.servers WHERE host = $1 AND port = $2")
        .bind(&login.host)
        .bind(i32::from(login.port))
        .fetch_one(db.system())
        .await;
    match found {
        Ok(name) => Error::conflict(Reason::ServerExists { name }).on("host"),
        Err(error) => error.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_are_names_or_addresses() {
        for (typed, kept) in [
            (" DB.Example.com ", "db.example.com"),
            ("postgres", "postgres"),
            ("crm_db-1", "crm_db-1"),
            ("10.0.0.1", "10.0.0.1"),
            ("[::1]", "::1"),
        ] {
            assert_eq!(normalized_host(typed).unwrap(), kept);
        }
        for refused in [
            "",
            "/var/run/postgresql",
            "https://db.example.com",
            "db.example.com:5432",
            "db..example.com",
            "user@db.example.com",
        ] {
            assert!(normalized_host(refused).is_err(), "{refused}");
        }
    }
}

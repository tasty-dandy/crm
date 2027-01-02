//! The database where the tool for reports keeps what people made there. The CRM makes it, on
//! its own server, and saves it each night with the system database: see
//! [`crate::auth::ReportTool`].

use std::path::{Path, PathBuf};
use std::time::Duration;

use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, PgConnection};

use crate::environments::tools;
use crate::{Db, Result};

/// Before another try.
const PAUSE: Duration = Duration::from_secs(60);
/// In the folder of the backup of the system database.
const FOLDER: &str = "reports";

/// Makes the database and the account of the tool, if it is there, as soon as it can be done.
/// The tool waits for them.
pub async fn keep_report_tool_ready(db: Db) {
    while let Err(error) = make(&db).await {
        tracing::error!(%error, "the tool for reports has no database yet");
        tokio::time::sleep(PAUSE).await;
    }
}

/// How the tool enters its database, which has the name of its account.
async fn way(db: &Db) -> Result<Option<(PgConnectOptions, String)>> {
    let Some(tool) = db.report_tool() else {
        return Ok(None);
    };
    let system: String = sqlx::query_scalar("SELECT current_database()::text")
        .fetch_one(db.system())
        .await?;
    // PostgreSQL would cut a longer one, into that of the system database.
    let start: String = system.chars().take(50).collect();
    let name = format!("{start}_superset");
    let options = PgConnectOptions::clone(&db.system().connect_options())
        .username(&name)
        .password(&tool.secret_for("database"))
        .database(&name);
    Ok(Some((options, name)))
}

async fn exists(db: &Db, name: &str) -> Result<bool> {
    Ok(
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM pg_database WHERE datname = $1)")
            .bind(name)
            .fetch_one(db.system())
            .await?,
    )
}

/// Changes nothing if all is already there, but the password: the secret may be a new one.
pub async fn make(db: &Db) -> Result<()> {
    let (Some((_, name)), Some(tool)) = (way(db).await?, db.report_tool()) else {
        return Ok(());
    };
    let password = tool.secret_for("database");
    let name = name.replace('"', "\"\"");
    let mut server = db.system().acquire().await?;
    let server: &mut PgConnection = &mut server;
    let known: bool = sqlx::query_scalar("SELECT EXISTS (SELECT FROM pg_roles WHERE rolname = $1)")
        .bind(&name)
        .fetch_one(&mut *server)
        .await?;
    let verb = if known { "ALTER" } else { "CREATE" };
    let mut statements = vec![
        format!("{verb} ROLE \"{name}\" LOGIN PASSWORD '{password}'"),
        // To make its database, and to send it away from it.
        format!("GRANT \"{name}\" TO CURRENT_USER WITH INHERIT TRUE, SET TRUE"),
    ];
    if !exists(db, &name).await? {
        statements.push(format!("CREATE DATABASE \"{name}\" OWNER \"{name}\""));
    }
    statements.push(format!("REVOKE ALL ON DATABASE \"{name}\" FROM PUBLIC"));
    for statement in statements {
        sqlx::raw_sql(AssertSqlSafe(statement))
            .execute(&mut *server)
            .await?;
    }
    Ok(())
}

/// Adds it to this backup of the system database.
pub async fn save(db: &Db, place: &Path) -> Result<()> {
    match way(db).await? {
        Some((database, name)) if exists(db, &name).await? => {
            tools::back_up(&database, &place.join(FOLDER)).await
        }
        _ => Ok(()),
    }
}

/// Whether it is to be put back.
pub async fn is_missing(db: &Db) -> Result<bool> {
    match way(db).await? {
        Some((_, name)) => Ok(!exists(db, &name).await?),
        None => Ok(false),
    }
}

/// Puts back what this backup has of it, instead of whatever is there. Nothing is there after a
/// failure.
pub async fn restore(db: &Db, place: &Path) -> Result<()> {
    let from: PathBuf = place.join(FOLDER);
    let Some((database, name)) = way(db).await? else {
        return Ok(());
    };
    if !from.is_dir() {
        return Ok(());
    }
    drop(db, &name).await?;
    make(db).await?;
    let restored = tools::restore(&from, &database).await;
    if restored.is_err() {
        drop(db, &name).await?;
    }
    restored
}

async fn drop(db: &Db, name: &str) -> Result<()> {
    let name = name.replace('"', "\"\"");
    let statement = format!("DROP DATABASE IF EXISTS \"{name}\" WITH (FORCE)");
    sqlx::raw_sql(AssertSqlSafe(statement))
        .execute(db.system())
        .await?;
    Ok(())
}

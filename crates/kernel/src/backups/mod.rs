//! The backups of all the databases: each night, and before each update of a production.
//!
//! - Greenmask writes them and reads them. People go on working meanwhile.
//! - They are kept [on the machine](folder) of the CRM, and in a [second place](storage) once
//!   someone linked one. What is in one and not in the other is sent, or brought back.
//! - The [files](crate::files) of the records never change: each one is saved once, apart.
//! - They hold the real data of people: nothing here gives them to anyone.
//! - The system database tells where everything is: it is saved after the others. With both,
//!   the CRM can be [made again](rebuild) on a new machine.

mod night;
mod rebuild;
mod report_tool;
mod settings;
mod storage;

use std::collections::HashSet;
use std::fs::{self, DirBuilder};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use axum::Router;
use axum::routing::{get, put};
use chrono::{DateTime, Duration, Utc};
use sqlx::postgres::PgConnectOptions;
use sqlx::{PgConnection, Postgres, QueryBuilder};
use uuid::Uuid;

use crate::auth::Services;
use crate::environments::{tools, versions};
use crate::{Context, Db, Error, Permission, Result};

pub use night::{back_up as back_up_all, keep_backing_up};
pub use rebuild::{Outcome, Rebuilt, rebuild};
pub use report_tool::{keep_report_tool_ready, make as make_report_tool_database};
pub use storage::StorageLogin;
pub(crate) use storage::{LIMITS, Problem, Storage};

/// Backups made before an update that each tenant keeps.
const KEPT: i64 = 5;

/// For whoever administers the CRM.
pub(crate) fn routes() -> Router<Services> {
    Router::new()
        .route("/backups", get(settings::show).put(settings::plan))
        .route(
            "/backups/storage",
            put(settings::link).delete(settings::unlink),
        )
}

/// Where those of a tenant are, or those of the system database, on the machine and in the
/// second place.
fn place(tenant: Option<Uuid>) -> String {
    tenant.map_or_else(|| "system".to_owned(), |id| id.to_string())
}

fn folder(db: &Db, tenant: Option<Uuid>) -> PathBuf {
    db.backups().join(place(tenant))
}

/// The folder of a backup on the machine.
pub(crate) fn path(db: &Db, tenant: Option<Uuid>, id: Uuid) -> PathBuf {
    folder(db, tenant).join(id.to_string())
}

/// Where the files of the records are saved, a folder for each tenant.
pub(crate) fn files_folder(db: &Db) -> PathBuf {
    db.backups().join("files")
}

pub(crate) fn make_folder(path: &Path) -> Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true).mode(0o700);
    builder.create(path).map_err(tools::file_error)
}

/// A backup that was just made.
pub(crate) struct Made {
    pub id: Uuid,
    tenant: Option<Uuid>,
    nightly: bool,
    version: Option<Uuid>,
    last_event: Option<Uuid>,
    bytes: Option<u64>,
}

/// Saves the database of a tenant. Nobody is kept waiting. To be recorded afterwards.
pub(crate) async fn save(
    db: &Db,
    ctx: &Context,
    database: &PgConnectOptions,
    id: Uuid,
    version: Option<Uuid>,
    nightly: bool,
) -> Result<Made> {
    let tenant = Some(ctx.tenant_id);
    let mut company = db.begin(ctx, Permission::Admin).await?;
    // Read first: what comes during the backup may not be in it.
    let last_event = sqlx::query_scalar("SELECT uid FROM kernel.events ORDER BY id DESC LIMIT 1")
        .fetch_optional(company.conn())
        .await?;
    drop(company);
    let place = path(db, tenant, id);
    tools::back_up(database, &place).await?;
    Ok(Made {
        id,
        tenant,
        nightly,
        version,
        last_event,
        bytes: tools::size_of(&place),
    })
}

pub(crate) async fn record(tx: &mut PgConnection, made: &Made) -> Result<()> {
    sqlx::query(
        "INSERT INTO system.backups (id, tenant_id, nightly, made_at, version_id, last_event, bytes)
         VALUES ($1, $2, $3, clock_timestamp(), $4, $5, $6)",
    )
    .bind(made.id)
    .bind(made.tenant)
    .bind(made.nightly)
    .bind(made.version)
    .bind(made.last_event)
    .bind(made.bytes.and_then(|bytes| i64::try_from(bytes).ok()))
    .execute(tx)
    .await?;
    Ok(())
}

/// The turn of a tenant, until the end of the transaction: its database is never saved while
/// a version is put there, which would have to wait and give up.
pub(crate) async fn take_turn(tx: &mut PgConnection, tenant: Uuid, wait: bool) -> Result<bool> {
    let query = if wait {
        "SELECT true FROM pg_advisory_xact_lock(hashtextextended('system.backups:' || $1, 0))"
    } else {
        "SELECT pg_try_advisory_xact_lock(hashtextextended('system.backups:' || $1, 0))"
    };
    Ok(sqlx::query_scalar(query)
        .bind(tenant.to_string())
        .fetch_one(tx)
        .await?)
}

/// Removes from the machine the backups that are too old. Those of the second place go later.
pub(crate) async fn tidy(db: &Db, tenant: Option<Uuid>) {
    // One too many does not prevent anything.
    if let Err(error) = remove_old(db, tenant).await {
        tracing::error!(?error, ?tenant, "old backups remain");
    }
}

async fn remove_old(db: &Db, tenant: Option<Uuid>) -> Result<()> {
    // First: one that is made meanwhile is not seen as a stranger.
    let found = found(&folder(db, tenant))?;
    let days: i16 = sqlx::query_scalar("SELECT days FROM system.backup_settings")
        .fetch_one(db.system())
        .await?;
    let oldest = Utc::now() - Duration::days(days.into());
    let mut query = QueryBuilder::<Postgres>::new(
        "WITH mine AS (SELECT * FROM system.backups WHERE expired_at IS NULL AND tenant_id ",
    );
    match tenant {
        Some(id) => query.push("= ").push_bind(id),
        None => query.push("IS NULL"),
    };
    query
        .push(
            ")
         UPDATE system.backups b SET expired_at = now() FROM mine
         WHERE b.id = mine.id
           AND CASE WHEN b.nightly
                   -- The last one stays, for as long as no other can be made.
                   THEN b.made_at < ",
        )
        .push_bind(oldest)
        .push(
            " AND b.id <> (SELECT id FROM mine WHERE nightly ORDER BY made_at DESC LIMIT 1)
                   ELSE b.id NOT IN (SELECT id FROM mine WHERE NOT nightly
                                     ORDER BY made_at DESC LIMIT ",
        )
        .push_bind(KEPT)
        .push(
            ")
               END
           -- Someone is going back to it.
           AND b.id NOT IN (SELECT u.restored_id FROM system.running_updates r
                                JOIN system.settings_updates u ON u.id = r.update_id
                            WHERE u.restored_id IS NOT NULL)",
        );
    let known = "SELECT id FROM system.backups WHERE expired_at IS NULL
                 UNION ALL SELECT update_id FROM system.running_updates";
    let kept: Vec<Uuid> = match tenant {
        Some(id) => {
            let ctx = Context::unrestricted(id, "system:backups");
            let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
            // Nobody starts going back to one meanwhile.
            versions::lock(&mut tx).await?;
            query.build().execute(tx.conn()).await?;
            let kept = sqlx::query_scalar(known).fetch_all(tx.conn()).await?;
            tx.commit().await?;
            kept
        }
        None => {
            query.build().execute(db.system()).await?;
            sqlx::query_scalar(known).fetch_all(db.system()).await?
        }
    };
    let gone: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM system.backups WHERE expired_at IS NOT NULL")
            .fetch_all(db.system())
            .await?;
    let (kept, gone): (HashSet<_>, HashSet<_>) =
        (kept.into_iter().collect(), gone.into_iter().collect());
    for (id, path) in found {
        // One that nothing tells of was left half-way, or comes from a system database that is
        // no more: it may be the only one left.
        let lost = !kept.contains(&id) && moment_of(id).is_none_or(|made| made < oldest);
        if gone.contains(&id) || lost {
            fs::remove_dir_all(path).map_err(tools::file_error)?;
        }
    }
    Ok(())
}

/// The backups of a folder, whole or not.
fn found(folder: &Path) -> Result<Vec<(Uuid, PathBuf)>> {
    if !folder.exists() {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).map_err(tools::file_error)? {
        let path = entry.map_err(tools::file_error)?.path();
        let id = path
            .file_stem()
            .and_then(|name| name.to_str()?.parse().ok());
        found.extend(id.map(|id| (id, path)));
    }
    Ok(found)
}

/// When an id was made.
fn moment_of(id: Uuid) -> Option<DateTime<Utc>> {
    let (seconds, nanoseconds) = id.get_timestamp()?.to_unix();
    DateTime::from_timestamp(i64::try_from(seconds).ok()?, nanoseconds)
}

/// What a backup is called in the second place.
fn name(tenant: Option<Uuid>, id: Uuid) -> String {
    format!("{}/{id}", place(tenant))
}

fn unexpected(what: &str) -> Error {
    Error::Internal(what.to_owned())
}

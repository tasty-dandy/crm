//! Makes the whole CRM again on a new machine, from what is in the second place of the
//! backups: the system database first, that knows the tenants, then the database of each one.
//! Nobody is to be using the CRM meanwhile.
//!
//! It can be done again until it is over: a database that is there is never touched.

use std::path::{Path, PathBuf};

use sqlx::postgres::PgConnectOptions;
use sqlx::{PgPool, Row as _};
use uuid::Uuid;

use super::report_tool;
use super::storage::{Storage, StorageLogin};
use crate::auth;
use crate::environments::{close_copy, tools, versions};
use crate::outside::Http;
use crate::{Context, Db, Error, Permission, Registry, Result, SecretKey, events, files, people};

/// What became of a tenant.
pub struct Rebuilt {
    pub name: String,
    pub outcome: Outcome,
}

pub enum Outcome {
    /// As it was then.
    Restored(chrono::DateTime<chrono::Utc>),
    /// On another server, for instance.
    StillThere,
    /// Copies are never saved: it is given up.
    CopyLost,
    /// No backup of it is in the second place.
    NoBackup,
    Failed(Error),
}

/// `allow_private` lets the storage be on an internal network.
pub async fn rebuild(
    registry: &Registry,
    system: PgPool,
    secret_key: Option<SecretKey>,
    login: &StorageLogin,
    allow_private: bool,
) -> Result<Vec<Rebuilt>> {
    let http = Http::within(allow_private, super::LIMITS)
        .map_err(|error| Error::Internal(error.to_string()))?;
    let storage = Storage::new(login)?;
    let new = is_empty(&system).await?;
    if new {
        restore_system(registry, &system, &storage, &http).await?;
    }
    let db = registry
        .open(system, secret_key)
        .await
        .map_err(|error| Error::Internal(error.to_string()))?;
    let crm: Uuid = sqlx::query_scalar("SELECT crm_id FROM system.backup_settings")
        .fetch_one(db.system())
        .await?;
    if storage.owner(&http).await? != Some(crm) {
        return Err(Error::Internal(
            "these backups are those of another CRM".to_owned(),
        ));
    }
    // That of a new CRM may be there, with nothing in it.
    if new || report_tool::is_missing(&db).await? {
        let folder = registry.backups().join(super::place(None));
        let place = last_of_system(&folder, &storage, &http).await?;
        report_tool::restore(&db, &place).await?;
    }
    let tenants: Vec<(Uuid, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, name, production_id FROM system.tenants
         WHERE state = 'open' ORDER BY production_id IS NOT NULL, lower(name)",
    )
    .fetch_all(db.system())
    .await?;
    files::fetch_all(&db, &storage, &http, None).await?;
    let mut done = Vec::new();
    for (id, name, production) in tenants {
        let outcome = rebuild_tenant(&db, &storage, &http, id, production).await;
        done.push(Rebuilt {
            name,
            outcome: outcome.unwrap_or_else(Outcome::Failed),
        });
    }
    Ok(done)
}

/// Whether nobody ever used this system database: the program may just have made its tables.
async fn is_empty(system: &PgPool) -> Result<bool> {
    let made: bool = sqlx::query_scalar("SELECT to_regclass('system.tenants') IS NOT NULL")
        .fetch_one(system)
        .await?;
    if !made {
        return Ok(true);
    }
    let used = "SELECT EXISTS (SELECT FROM system.tenants) OR EXISTS (SELECT FROM system.users)";
    Ok(!sqlx::query(used)
        .fetch_one(system)
        .await?
        .try_get::<bool, _>(0)?)
}

/// Brings the last backup of the system database here, in this folder, and says where.
async fn last_of_system(folder: &Path, storage: &Storage, http: &Http) -> Result<PathBuf> {
    let latest = storage.latest(http, "system/").await?;
    let id = latest.ok_or_else(|| super::unexpected("no backup of the system database there"))?;
    let place = folder.join(id.to_string());
    if !place.is_dir() {
        storage.fetch(http, &super::name(None, id), &place).await?;
    }
    Ok(place)
}

async fn restore_system(
    registry: &Registry,
    system: &PgPool,
    storage: &Storage,
    http: &Http,
) -> Result<()> {
    let folder = registry.backups().join(super::place(None));
    let place = last_of_system(&folder, storage, http).await?;
    let clear = "DROP SCHEMA IF EXISTS system CASCADE";
    sqlx::raw_sql(clear).execute(system).await?;
    let options = PgConnectOptions::clone(&system.connect_options());
    let restored = tools::restore(&place, &options).await;
    if restored.is_err() {
        // Half of it would look like a CRM in use.
        sqlx::raw_sql(clear).execute(system).await?;
    }
    restored
}

async fn rebuild_tenant(
    db: &Db,
    storage: &Storage,
    http: &Http,
    id: Uuid,
    production: Option<Uuid>,
) -> Result<Outcome> {
    let address = auth::address_of(db, id).await?;
    let mut server = db.enter(&address.server).await?;
    if auth::database_exists(&mut server, &address.database).await? {
        // Refused if it is that of something else.
        db.knock(id).await?;
        return Ok(Outcome::StillThere);
    }
    if let Some(production) = production {
        let ctx = Context::unrestricted(production, "system:rebuild");
        let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
        versions::lock(&mut tx).await?;
        close_copy(&mut tx, id).await?;
        tx.commit().await?;
        return Ok(Outcome::CopyLost);
    }
    let known: Vec<(Uuid, chrono::DateTime<chrono::Utc>, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, made_at, version_id FROM system.backups
         WHERE tenant_id = $1 AND expired_at IS NULL ORDER BY made_at DESC",
    )
    .bind(id)
    .fetch_all(db.system())
    .await?;
    let mut found = None;
    for (backup, made_at, version) in known {
        let place = super::path(db, Some(id), backup);
        let name = super::name(Some(id), backup);
        if place.is_dir() || storage.fetch(http, &name, &place).await? {
            found = Some((place, made_at, version));
            break;
        }
    }
    let Some((place, made_at, version)) = found else {
        return Ok(Outcome::NoBackup);
    };
    auth::make_again(db, id, &address, &mut server).await?;
    let restored = async {
        let options = db.options(&address)?;
        tools::restore(&place, &options).await?;
        let pool = db.connect(&address)?;
        // It may have been saved while its records waited.
        let resumed = sqlx::query("UPDATE kernel.settings_lock SET update_id = NULL")
            .execute(&pool)
            .await;
        pool.close().await;
        resumed?;
        db.knock(id).await?;
        // The system database may be more recent than this backup.
        let ctx = Context::unrestricted(id, "system:rebuild");
        let mut tx = db.begin(&ctx, Permission::Admin).await?;
        people::redo(db, &mut tx).await?;
        tx.commit().await?;
        // Nobody reads there what had to go since.
        let pool = db.connect(&address)?;
        let cleaned = events::clean(db, &ctx, &pool).await;
        pool.close().await;
        cleaned
    };
    if let Err(error) = restored.await {
        auth::drop_again(db, id, &address, &mut server).await?;
        return Err(error);
    }
    if let Some(version) = version {
        let ctx = Context::unrestricted(id, "system:rebuild");
        let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
        versions::give(&mut tx, id, version).await?;
        tx.commit().await?;
    }
    files::fetch_all(db, storage, http, Some(id)).await?;
    files::settle(db, id).await?;
    Ok(Outcome::Restored(made_at))
}

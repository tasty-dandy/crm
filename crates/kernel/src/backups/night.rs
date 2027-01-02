//! What is done while nobody is looking: each night, the database of every production and the
//! system one are saved. Then what is only in one place goes to the other, and what is too
//! old goes away.

use std::time::Duration;

use chrono::{DateTime, Days, NaiveTime, Utc};
use chrono_tz::Tz;
use sqlx::postgres::PgConnectOptions;
use uuid::Uuid;

use super::storage::{self, Problem, Storage};
use crate::auth::{self, Failure, Oidc};
use crate::environments::tools;
use crate::outside::Http;
use crate::{Context, Db, Permission, Result, files, timezone};

/// Between two looks at what is to be done.
const PAUSE: Duration = Duration::from_secs(60);

/// Goes on for as long as the program runs.
pub async fn keep_backing_up(db: Db, oidc: std::sync::Arc<Oidc>) {
    loop {
        if let Err(error) = back_up(&db, &oidc).await {
            tracing::error!(?error, "backups cannot be looked after");
        }
        tokio::time::sleep(PAUSE).await;
    }
}

/// Does what is to be done by now, unless another program is at it.
pub async fn back_up(db: &Db, oidc: &Oidc) -> Result<()> {
    let mut guard = db.system().begin().await?;
    let alone: bool = sqlx::query_scalar(
        "SELECT pg_try_advisory_xact_lock(hashtextextended('system.nightly_backups', 0))",
    )
    .fetch_one(&mut *guard)
    .await?;
    if !alone {
        return Ok(());
    }
    let (hour, zone): (i16, String) =
        sqlx::query_as("SELECT hour, timezone FROM system.backup_settings")
            .fetch_one(db.system())
            .await?;
    let due = last_due(Utc::now(), timezone::named(&zone)?, hour);
    let waiting: Vec<Uuid> = sqlx::query_scalar(
        "SELECT t.id FROM system.tenants t
         WHERE t.state = 'open' AND t.production_id IS NULL AND t.created_at < $1
           AND NOT EXISTS (SELECT FROM system.backups b
                           WHERE b.tenant_id = t.id AND b.nightly AND b.made_at >= $1)
           -- Another try each hour.
           AND NOT EXISTS (SELECT FROM system.backup_failures f
                           WHERE f.tenant_id = t.id AND f.tried_at >= $1
                             AND f.tried_at > now() - interval '1 hour')
         ORDER BY t.id",
    )
    .bind(due)
    .fetch_all(db.system())
    .await?;
    for tenant in waiting {
        match save_tenant(db, tenant).await {
            Ok(false) => {}
            Ok(true) => {
                note(db, Some(tenant), None).await?;
                super::tidy(db, Some(tenant)).await;
            }
            Err(error) => {
                tracing::error!(?error, tenant_id = %tenant, "a tenant could not be saved");
                note(db, Some(tenant), Some(Failure::of(&error))).await?;
            }
        }
    }
    exchange(db, oidc).await?;
    // Last: it then knows where the others are.
    let system_waits: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.tenants WHERE state = 'open' AND created_at < $1)
            AND NOT EXISTS (SELECT FROM system.backups
                            WHERE tenant_id IS NULL AND made_at >= $1)
            AND NOT EXISTS (SELECT FROM system.backup_failures
                            WHERE tenant_id IS NULL AND tried_at >= $1
                              AND tried_at > now() - interval '1 hour')",
    )
    .bind(due)
    .fetch_one(db.system())
    .await?;
    if system_waits {
        let failure = save_system(db).await.err().map(|error| {
            tracing::error!(?error, "the system database could not be saved");
            Failure::of(&error)
        });
        note(db, None, failure).await?;
        super::tidy(db, None).await;
        exchange(db, oidc).await?;
    }
    guard.rollback().await?;
    Ok(())
}

/// The last time that it was this hour there.
fn last_due(now: DateTime<Utc>, zone: Tz, hour: i16) -> DateTime<Utc> {
    let hour = u32::try_from(hour).unwrap_or_default();
    let time = NaiveTime::from_hms_opt(hour, 0, 0).unwrap_or_default();
    let today = now.with_timezone(&zone).date_naive();
    let due = timezone::moment(zone, today.and_time(time));
    if due <= now {
        return due;
    }
    let yesterday = today.checked_sub_days(Days::new(1)).unwrap_or(today);
    timezone::moment(zone, yesterday.and_time(time))
}

/// Returns `false` if it is not the moment: a version is being put there.
async fn save_tenant(db: &Db, tenant: Uuid) -> Result<bool> {
    let _place = db.creations().acquire().await.expect("never closed");
    let mut turn = db.system().begin().await?;
    if !super::take_turn(&mut turn, tenant, false).await? {
        return Ok(false);
    }
    // Read once alone. Its database may have changed since, and its version too.
    let found: Option<Option<Uuid>> = sqlx::query_scalar(
        "SELECT version_id FROM system.tenants t WHERE id = $1 AND state = 'open'
             AND NOT EXISTS (SELECT FROM system.running_updates r WHERE r.tenant_id = t.id)",
    )
    .bind(tenant)
    .fetch_optional(db.system())
    .await?;
    let Some(version) = found else {
        return Ok(false);
    };
    let ctx = Context::unrestricted(tenant, "system:backups");
    let database = db.options(&auth::address_of(db, tenant).await?)?;
    let made = super::save(db, &ctx, &database, Uuid::now_v7(), version, true).await?;
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    super::record(tx.conn(), &made).await?;
    tx.commit().await?;
    turn.rollback().await?;
    files::save_new(db, Some(tenant)).await?;
    Ok(true)
}

async fn save_system(db: &Db) -> Result<()> {
    let database = PgConnectOptions::clone(&db.system().connect_options());
    let id = Uuid::now_v7();
    let place = super::path(db, None, id);
    tools::back_up_system(&database, &place).await?;
    let made = super::Made {
        id,
        tenant: None,
        nightly: true,
        version: None,
        last_event: None,
        bytes: tools::size_of(&place),
    };
    super::record(&mut *db.system().acquire().await?, &made).await?;
    files::save_new(db, None).await
}

async fn note(db: &Db, tenant: Option<Uuid>, failure: Option<Failure>) -> Result<()> {
    sqlx::query("DELETE FROM system.backup_failures WHERE tenant_id IS NOT DISTINCT FROM $1")
        .bind(tenant)
        .execute(db.system())
        .await?;
    if failure.is_some() {
        sqlx::query("INSERT INTO system.backup_failures (tenant_id, failure) VALUES ($1, $2)")
            .bind(tenant)
            .bind(failure)
            .execute(db.system())
            .await?;
    }
    Ok(())
}

#[derive(sqlx::FromRow)]
struct Kept {
    id: Uuid,
    tenant_id: Option<Uuid>,
    sent_to: Option<Uuid>,
}

/// Forgets what is too old, and brings each place what it does not have. What cannot be done
/// now is done the next time.
async fn exchange(db: &Db, oidc: &Oidc) -> Result<()> {
    let linked = storage::row(db).await?;
    let Some(row) = linked else {
        return Ok(forget(db, None).await?);
    };
    let http = oidc.storage()?;
    let storage = Storage::new(&row.login(db)?)?;
    let done = async {
        forget(db, Some((&storage, &http, row.place_id))).await?;
        let kept: Vec<Kept> = sqlx::query_as(
            "SELECT id, tenant_id, sent_to FROM system.backups
             WHERE expired_at IS NULL ORDER BY made_at",
        )
        .fetch_all(db.system())
        .await
        .map_err(crate::Error::from)?;
        for backup in kept {
            exchange_one(db, &storage, &http, row.place_id, &backup).await?;
        }
        files::exchange(db, &storage, &http, row.place_id).await
    }
    .await;
    let failure = match done {
        Ok(()) => None,
        Err(Problem::Here(error)) => return Err(error),
        Err(Problem::Storage(failure)) => {
            tracing::warn!(
                ?failure,
                "the storage of the backups does not do what it should"
            );
            Some(failure)
        }
    };
    if failure != row.failure {
        sqlx::query("UPDATE system.backup_storage SET failure = $1 WHERE id = $2")
            .bind(failure.map(sqlx::types::Json))
            .bind(row.id)
            .execute(db.system())
            .await?;
    }
    Ok(())
}

async fn exchange_one(
    db: &Db,
    storage: &Storage,
    http: &Http,
    place: Uuid,
    backup: &Kept,
) -> std::result::Result<(), Problem> {
    let folder = super::path(db, backup.tenant_id, backup.id);
    let name = super::name(backup.tenant_id, backup.id);
    match (folder.is_dir(), backup.sent_to == Some(place)) {
        (true, false) => {
            storage.send(http, &folder, &name).await?;
            sqlx::query("UPDATE system.backups SET sent_to = $1 WHERE id = $2")
                .bind(place)
                .bind(backup.id)
                .execute(db.system())
                .await
                .map_err(crate::Error::from)?;
        }
        // The machine is a new one.
        (false, true) if !storage.fetch(http, &name, &folder).await? => {
            sqlx::query("UPDATE system.backups SET sent_to = NULL WHERE id = $1")
                .bind(backup.id)
                .execute(db.system())
                .await
                .map_err(crate::Error::from)?;
        }
        _ => {}
    }
    Ok(())
}

/// Removes the files of those that are too old. In a place that is no longer linked, they
/// stay.
async fn forget(
    db: &Db,
    linked: Option<(&Storage, &Http, Uuid)>,
) -> std::result::Result<(), Problem> {
    let old: Vec<Kept> = sqlx::query_as(
        "SELECT id, tenant_id, sent_to FROM system.backups
         WHERE expired_at IS NOT NULL AND removed_at IS NULL",
    )
    .fetch_all(db.system())
    .await
    .map_err(crate::Error::from)?;
    for backup in old {
        let folder = super::path(db, backup.tenant_id, backup.id);
        if folder.is_dir() {
            std::fs::remove_dir_all(&folder)?;
        }
        if let Some((storage, http, place)) = linked
            && backup.sent_to == Some(place)
        {
            let name = super::name(backup.tenant_id, backup.id);
            storage.erase(http, &name).await?;
        }
        sqlx::query("UPDATE system.backups SET removed_at = now() WHERE id = $1")
            .bind(backup.id)
            .execute(db.system())
            .await
            .map_err(crate::Error::from)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_night_is_that_of_the_place() {
        let zone: Tz = "Europe/Paris".parse().unwrap();
        let at = |text: &str| text.parse::<DateTime<Utc>>().unwrap();
        // Two o'clock there is one o'clock here in winter, midnight in summer.
        let due = |now: &str| last_due(at(now), zone, 2);
        assert_eq!(due("2027-01-02T00:59:00Z"), at("2027-01-01T01:00:00Z"));
        assert_eq!(due("2027-01-02T01:00:00Z"), at("2027-01-02T01:00:00Z"));
        assert_eq!(due("2027-07-02T12:00:00Z"), at("2027-07-02T00:00:00Z"));
        // That night, it is never two o'clock: three comes just after.
        assert_eq!(due("2027-03-28T12:00:00Z"), at("2027-03-28T01:00:00Z"));
    }
}

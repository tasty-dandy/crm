//! What whoever administers the CRM sees and chooses: when databases are saved, for how long,
//! where else, and what goes wrong.

use axum::extract::State;
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::storage::{self, Problem, Storage, StorageFailure, StorageLogin};
use crate::auth::{Failure, Services, SignedIn, check_right};
use crate::http::Json;
use crate::services::{Secret, ServiceFailure};
use crate::text::required;
use crate::{Db, Error, Reason, Result, timezone};

const MAX_DAYS: i16 = 365;

#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct BackupSettings {
    /// Each day at this hour, in this timezone.
    hour: i16,
    timezone: String,
    /// How long the backups of the night are kept.
    days: i16,
    /// The last backups of the night. `None` as long as there is none.
    last: Option<LastBackups>,
    /// What could not be saved the last time.
    failed: Vec<FailedBackup>,
    /// The second place. `None` if there is none.
    storage: Option<BackupStorage>,
}

/// The last one of each production.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct LastBackups {
    made_at: DateTime<Utc>,
    #[ts(type = "number")]
    companies: i64,
    #[ts(type = "number")]
    bytes: i64,
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct FailedBackup {
    /// `None` for the system database.
    company: Option<String>,
    failure: Failure,
    /// Of the last one that there is.
    last_at: Option<DateTime<Utc>>,
}

/// The second place. Its secret is never shown again.
#[derive(Serialize, TS)]
#[ts(export)]
struct BackupStorage {
    address: String,
    bucket: String,
    region: String,
    key_id: String,
    /// Why the last ones did not go there, if they did not.
    failure: Option<StorageFailure>,
    /// How many backups are not there yet.
    #[ts(type = "number")]
    waiting: i64,
}

async fn content(db: &Db) -> Result<Json<BackupSettings>> {
    let (hour, timezone, days) =
        sqlx::query_as("SELECT hour, timezone, days FROM system.backup_settings")
            .fetch_one(db.system())
            .await?;
    let last = sqlx::query_as(
        "SELECT max(made_at) AS made_at, count(tenant_id) AS companies,
                COALESCE(sum(bytes), 0)::bigint AS bytes
         FROM (SELECT DISTINCT ON (b.tenant_id) b.*
               FROM system.backups b LEFT JOIN system.tenants t ON t.id = b.tenant_id
               WHERE b.nightly AND b.expired_at IS NULL
                 AND (b.tenant_id IS NULL OR t.state = 'open')
               ORDER BY b.tenant_id, b.made_at DESC) latest
         HAVING count(*) > 0",
    )
    .fetch_optional(db.system())
    .await?;
    let failed = sqlx::query_as(
        "SELECT t.name AS company, f.failure,
                (SELECT max(b.made_at) FROM system.backups b
                 WHERE b.tenant_id IS NOT DISTINCT FROM f.tenant_id AND b.expired_at IS NULL)
                    AS last_at
         FROM system.backup_failures f LEFT JOIN system.tenants t ON t.id = f.tenant_id
         WHERE f.tenant_id IS NULL OR t.state = 'open'
         ORDER BY t.name NULLS FIRST",
    )
    .fetch_all(db.system())
    .await?;
    let storage = match storage::row(db).await? {
        None => None,
        Some(row) => Some(BackupStorage {
            waiting: sqlx::query_scalar(
                "SELECT count(*) FROM system.backups
                 WHERE expired_at IS NULL AND sent_to IS DISTINCT FROM $1",
            )
            .bind(row.place_id)
            .fetch_one(db.system())
            .await?,
            address: row.address,
            bucket: row.bucket,
            region: row.region,
            key_id: row.key_id,
            failure: row.failure,
        }),
    };
    Ok(Json(BackupSettings {
        hour,
        timezone,
        days,
        last,
        failed,
        storage,
    }))
}

pub(super) async fn show(
    State(Services { db, .. }): State<Services>,
    signed_in: SignedIn,
) -> Result<Json<BackupSettings>> {
    check_right(&signed_in)?;
    content(&db).await
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub(super) struct BackupPlanInput {
    hour: i16,
    /// Of whoever chooses the hour.
    timezone: String,
    days: i16,
}

pub(super) async fn plan(
    State(Services { db, .. }): State<Services>,
    signed_in: SignedIn,
    Json(BackupPlanInput {
        hour,
        timezone,
        days,
    }): Json<BackupPlanInput>,
) -> Result<Json<BackupSettings>> {
    check_right(&signed_in)?;
    timezone::named(&timezone).map_err(|error| error.on("timezone"))?;
    if !(0..24).contains(&hour) {
        return Err(Error::invalid(Reason::OutOfRange { min: 0, max: 23 }).on("hour"));
    }
    if !(1..=MAX_DAYS).contains(&days) {
        return Err(Error::invalid(Reason::OutOfRange {
            min: 1,
            max: MAX_DAYS.into(),
        })
        .on("days"));
    }
    sqlx::query("UPDATE system.backup_settings SET hour = $1, timezone = $2, days = $3")
        .bind(hour)
        .bind(timezone)
        .bind(days)
        .execute(db.system())
        .await?;
    content(&db).await
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub(super) struct BackupStorageInput {
    address: String,
    bucket: String,
    region: String,
    key_id: String,
    /// The one that is known stays, if this is empty and it goes to the same address.
    secret: Option<String>,
}

fn plain(field: &'static str, typed: String) -> Result<String> {
    let typed = required(field, typed)?;
    let known = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    if typed.chars().all(known) {
        Ok(typed)
    } else {
        Err(Error::invalid(Reason::ForbiddenCharacter).on(field))
    }
}

/// Nothing is kept unless a file can be written there, read and deleted.
pub(super) async fn link(
    State(Services { db, oidc }): State<Services>,
    signed_in: SignedIn,
    Json(input): Json<BackupStorageInput>,
) -> Result<Json<BackupSettings>> {
    check_right(&signed_in)?;
    let secret_key = db.secret_key()?;
    let address = oidc.caller().address(input.address)?;
    let bucket = plain("bucket", input.bucket)?;
    let region = plain("region", input.region)?;
    let key_id = required("key_id", input.key_id)?;
    let known = storage::row(&db).await?;
    let typed = input.secret.filter(|secret| !secret.trim().is_empty());
    let kept = || {
        // It would go to someone else otherwise.
        let same = |row: &&storage::Row| row.address == address.as_str() && row.key_id == key_id;
        // It may be one that the key does not open any more.
        Some(known.as_ref().filter(same)?.login(&db).ok()?.secret)
    };
    let secret = match typed {
        Some(secret) => Secret::new("secret", &secret)?,
        None => kept().ok_or_else(|| Error::invalid(Reason::Required).on("secret"))?,
    };
    let login = StorageLogin {
        address,
        bucket,
        region,
        key_id,
        secret,
    };
    let storage = Storage::new(&login)?;
    let http = oidc.storage()?;
    let crm: Uuid = sqlx::query_scalar("SELECT crm_id FROM system.backup_settings")
        .fetch_one(db.system())
        .await?;
    let tried = async {
        storage.try_it(&http).await?;
        storage.claim(&http, crm).await
    };
    tried.await.map_err(|problem| match problem {
        Problem::Here(error) => error,
        Problem::Storage(failure) => {
            let field = match failure {
                ServiceFailure::ServiceKeyRefused => "secret",
                ServiceFailure::ServiceRefuses { status: 404 } => "bucket",
                _ => "address",
            };
            Error::from(failure).on(field)
        }
    })?;
    let id = Uuid::now_v7();
    let same = known
        .filter(|row| row.address == login.address.as_str() && row.bucket == login.bucket)
        .map(|row| row.place_id);
    sqlx::query(
        "INSERT INTO system.backup_storage
             (id, place_id, address, bucket, region, key_id, secret)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (single) DO UPDATE SET
             id = excluded.id, place_id = excluded.place_id, address = excluded.address,
             bucket = excluded.bucket, region = excluded.region, key_id = excluded.key_id,
             secret = excluded.secret, failure = NULL",
    )
    .bind(id)
    .bind(same.unwrap_or_else(Uuid::now_v7))
    .bind(login.address.as_str())
    .bind(&login.bucket)
    .bind(&login.region)
    .bind(&login.key_id)
    .bind(secret_key.encrypt(id, login.secret.reveal())?)
    .execute(db.system())
    .await?;
    content(&db).await
}

/// What is there stays there.
pub(super) async fn unlink(
    State(Services { db, .. }): State<Services>,
    signed_in: SignedIn,
) -> Result<StatusCode> {
    check_right(&signed_in)?;
    sqlx::query("DELETE FROM system.backup_storage")
        .execute(db.system())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

//! The public addresses of an environment, where other programs send messages without
//! signing in: who each one leads to, and what proves that a message comes from there.
//! What a service is, and how it proves it, is for the module that has them.
//!
//! - An address ends with a token that nobody can guess. It leads to a single service of a
//!   single environment: a message says nothing of the tenant that it is for.
//! - The address and the secret belong to the environment. They are neither in the
//!   settings, nor in a copy, nor in the history.
//! - The secret is encrypted, and never given back to anyone.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{AssertSqlSafe, Row as _};
use ts_rs::TS;
use uuid::Uuid;

use crate::db::SystemTx;
use crate::environments::{RECEIVER_CREATED, RECEIVER_FORGOTTEN, RECEIVER_SECRET_GIVEN};
use crate::events::{self, SYSTEM};
use crate::services::Secret;
use crate::{Context, Db, Error, Permission, Result, TenantTx, auth, timezone};

/// Start of the tokens, to tell what they are wherever one is found.
const PREFIX: &str = "whk";
/// How long refusals are told, in days.
const KEPT: i32 = 30;

/// A secret, and what it is for.
#[derive(Debug)]
pub struct Proving {
    /// As it was given to [`set_secret`].
    pub proof: String,
    pub secret: Secret,
}

/// Where an address leads.
#[derive(Debug)]
pub struct Receiver {
    pub tenant: Uuid,
    pub service: Uuid,
    /// None: everything is refused.
    pub proving: Option<Proving>,
}

/// An address, as the administrators of its tenant see it.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ReceiverView {
    /// End of the address.
    pub token: String,
    /// It is not a production.
    pub copy: bool,
    /// What its secret proves, and since when it is there. The secret itself is never told.
    pub secret_for: Option<String>,
    pub secret_at: Option<DateTime<Utc>>,
    pub refused: Refused,
}

/// The messages that were not let in.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Refused {
    /// Since midnight, where the tenant is.
    #[ts(type = "number")]
    pub today: i64,
    /// In the last thirty days.
    #[ts(type = "number")]
    pub lately: i64,
    pub last_at: Option<DateTime<Utc>>,
    /// As it was given to [`note_refusal`].
    pub last_reason: Option<String>,
}

/// What this environment has for a service. Its address is made the first time that
/// someone looks at it: a service can come with the settings, which have none.
pub async fn of_service(db: &Db, ctx: &Context, service: Uuid, name: &str) -> Result<ReceiverView> {
    let mut company = db.begin(ctx, Permission::Admin).await?;
    let zone = timezone::of_company(&mut company).await?;
    drop(company);
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    let id = made(&mut tx, service, name).await?;
    type Found = (String, bool, Option<String>, Option<DateTime<Utc>>);
    let (token, copy, secret_for, secret_at): Found = sqlx::query_as(
        "SELECT k.token, t.production_id IS NOT NULL, r.secret_for, r.secret_at
         FROM system.receivers r JOIN system.receiver_keys k ON k.receiver_id = r.id
             JOIN system.tenants t ON t.id = r.tenant_id
         WHERE r.id = $1",
    )
    .bind(id)
    .fetch_one(tx.conn())
    .await?;
    let refused = sqlx::query(
        "SELECT COALESCE(sum(count) FILTER (WHERE quarter >=
                    date_trunc('day', now() AT TIME ZONE $2) AT TIME ZONE $2), 0)::bigint,
                COALESCE(sum(count), 0)::bigint, max(last_at),
                (array_agg(last_reason ORDER BY last_at DESC))[1]
         FROM system.receiver_refusals
         WHERE service_id = $1 AND quarter > now() - make_interval(days => $3)",
    )
    .bind(service)
    .bind(zone.name())
    .bind(KEPT)
    .fetch_one(tx.conn())
    .await?;
    let refused = Refused {
        today: refused.try_get(0)?,
        lately: refused.try_get(1)?,
        last_at: refused.try_get(2)?,
        last_reason: refused.try_get(3)?,
    };
    tx.commit().await?;
    Ok(ReceiverView {
        token,
        copy,
        secret_for,
        secret_at,
        refused,
    })
}

/// The id of the address of a service, made if there is none.
async fn made(tx: &mut SystemTx, service: Uuid, name: &str) -> Result<Uuid> {
    let known = "SELECT id FROM system.receivers WHERE service_id = $1";
    let known: Option<Uuid> = sqlx::query_scalar(known)
        .bind(service)
        .fetch_optional(tx.conn())
        .await?;
    if let Some(id) = known {
        return Ok(id);
    }
    // Someone else may look at it for the first time too: the first one makes it.
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO system.receivers (id, service_id, name) VALUES ($1, $2, $3)
         ON CONFLICT (tenant_id, service_id) DO UPDATE SET service_id = EXCLUDED.service_id
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(service)
    .bind(name)
    .fetch_one(tx.conn())
    .await?;
    let token = auth::new_secret(PREFIX);
    sqlx::query(
        "INSERT INTO system.receiver_keys (receiver_id, token, token_hash) VALUES ($1, $2, $3)
         ON CONFLICT (receiver_id) DO NOTHING",
    )
    .bind(id)
    .bind(&token)
    .bind(auth::hash_secret(&token))
    .execute(tx.conn())
    .await?;
    events::record_system(tx, RECEIVER_CREATED, id).await?;
    Ok(id)
}

/// Gives this environment the secret of a service, instead of the former one. It is not a
/// setting: it can be done in a production whose settings are locked. `proof`: how it
/// proves who sends, since a secret is no good for another way.
pub async fn set_secret(
    db: &Db,
    ctx: &Context,
    service: Uuid,
    name: &str,
    proof: &str,
    secret: &Secret,
) -> Result<()> {
    let secret_key = db.secret_key()?;
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    let id = made(&mut tx, service, name).await?;
    sqlx::query(
        "UPDATE system.receivers SET name = $2, secret_for = $3, secret_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(name)
    .bind(proof)
    .execute(tx.conn())
    .await?;
    sqlx::query("UPDATE system.receiver_keys SET secret = $2 WHERE receiver_id = $1")
        .bind(id)
        .bind(secret_key.encrypt(id, secret.reveal())?)
        .execute(tx.conn())
        .await?;
    events::record_system(&mut tx, RECEIVER_SECRET_GIVEN, id).await?;
    tx.commit().await
}

/// These services are gone from this environment: so are their addresses. Another one
/// never gets them.
pub async fn forget(db: &Db, ctx: &Context, services: &[Uuid]) -> Result<()> {
    if services.is_empty() {
        return Ok(());
    }
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    sqlx::query("DELETE FROM system.receiver_refusals WHERE service_id = ANY ($1)")
        .bind(services)
        .execute(tx.conn())
        .await?;
    let gone: Vec<Uuid> =
        sqlx::query_scalar("DELETE FROM system.receivers WHERE service_id = ANY ($1) RETURNING id")
            .bind(services)
            .fetch_all(tx.conn())
            .await?;
    for id in gone {
        events::record_system(&mut tx, RECEIVER_FORGOTTEN, id).await?;
    }
    tx.commit().await
}

/// Where this token leads, if it is one.
pub async fn find(db: &Db, token: &str) -> Result<Option<Receiver>> {
    let hash = auth::hash_secret(token);
    let mut tx = db.system().begin().await?;
    sqlx::query("SELECT set_config('app.presented_secret', $1, true)")
        .bind(&hash)
        .execute(&mut *tx)
        .await?;
    let found: Option<(Uuid, Uuid, Option<Vec<u8>>)> = sqlx::query_as(
        "SELECT receiver_id, tenant_id, secret FROM system.receiver_keys WHERE token_hash = $1",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let Some((id, tenant, secret)) = found else {
        return Ok(None);
    };
    let mut tx = db.begin_system(&system(tenant), Permission::Admin).await?;
    let found: Option<(Uuid, Option<String>)> =
        sqlx::query_as("SELECT service_id, secret_for FROM system.receivers WHERE id = $1")
            .bind(id)
            .fetch_optional(tx.conn())
            .await?;
    drop(tx);
    let Some((service, proof)) = found else {
        return Ok(None);
    };
    let proving = match (proof, secret) {
        (Some(proof), Some(secret)) => Some(Proving {
            proof,
            secret: Secret::stored(db.secret_key()?.decrypt(id, &secret)?),
        }),
        _ => None,
    };
    Ok(Some(Receiver {
        tenant,
        service,
        proving,
    }))
}

fn system(tenant: Uuid) -> Context {
    Context::unrestricted(tenant, SYSTEM)
}

impl Receiver {
    /// Opens a transaction in the database of the tenant, to keep a message there. It is
    /// [`Error::Unavailable`] while nothing can be kept: whoever sends tries again later.
    pub async fn begin(&self, db: &Db) -> Result<TenantTx> {
        let full = auth::check_entry(db, self.tenant, &axum::http::Method::POST).await;
        match full {
            Err(Error::Forbidden(_)) => return Err(Error::Unavailable),
            other => other?,
        }
        let mut tx = db.begin(&system(self.tenant), Permission::Admin).await?;
        // While a version of the settings is put there, what is written may be lost with
        // the former database. Whoever starts it waits for the messages being kept.
        let goes_on = "SELECT FROM kernel.settings_lock WHERE update_id IS NULL FOR SHARE";
        let goes_on = sqlx::query(goes_on).fetch_optional(tx.conn()).await?;
        match goes_on {
            Some(_) => Ok(tx),
            None => Err(Error::Unavailable),
        }
    }
}

/// Counts a message that was not let in. Nothing of it is kept but this word.
pub async fn note_refusal(db: &Db, receiver: &Receiver, reason: &str) -> Result<()> {
    let mut tx = (db.begin_system(&system(receiver.tenant), Permission::Admin)).await?;
    let quarter = "date_bin('15 minutes', now(), 'epoch')";
    let query = format!(
        "INSERT INTO system.receiver_refusals AS r (service_id, quarter, last_reason)
         VALUES ($1, {quarter}, $2)
         ON CONFLICT (tenant_id, service_id, quarter) DO UPDATE
             SET count = LEAST(r.count, 1000000000) + 1, last_at = now(),
                 last_reason = EXCLUDED.last_reason
         RETURNING count = 1"
    );
    let first: bool = sqlx::query_scalar(AssertSqlSafe(query))
        .bind(receiver.service)
        .bind(reason)
        .fetch_one(tx.conn())
        .await?;
    if first {
        sqlx::query(
            "DELETE FROM system.receiver_refusals
             WHERE service_id = $1 AND quarter <= now() - make_interval(days => $2)",
        )
        .bind(receiver.service)
        .bind(KEPT)
        .execute(tx.conn())
        .await?;
    }
    tx.commit().await
}

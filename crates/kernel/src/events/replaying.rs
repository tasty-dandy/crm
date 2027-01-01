//! A message in error that someone asks for again once its cause is corrected, or gives up.
//!
//! - Asked for again, it goes the whole way with the settings of now: its service compares
//!   it with its contract, what it is about is worked out if need be, then it is done as
//!   the next ones are. It stays in error until its service said that it is not any more:
//!   those that wait for it never go before it.
//! - Given up, it is never done, and those that wait for it go on. It stays in the journal.
//! - Both say that they did nothing if someone else did either just before.

use std::panic::AssertUnwindSafe;
use std::time::Duration;

use chrono::{DateTime, Utc};
use futures_util::FutureExt;
use serde_json::json;
use sqlx::types::Json;
use uuid::Uuid;

use super::reminders;
use super::{
    CalledOut, Identifying, IncomingError, Known, SYSTEM, VersionFrom, identifiers, incoming,
};
use crate::{Context, Db, Error, Permission, Result, TenantTx};

/// Whoever checks a message again keeps it for this long.
const TAKEN: Duration = Duration::from_secs(90);

/// A message that was in error.
#[derive(Clone, Debug)]
pub struct Former {
    pub event: Uuid,
    pub service: Uuid,
    /// As it was found when it came, even if the contract had none of this name.
    pub method: Option<String>,
    /// The version of the contract that it follows, or that it said. `None` if nobody
    /// knows, and if it was only chosen because nobody knew.
    pub version: Option<String>,
    /// How that one was found.
    pub version_from: Option<VersionFrom>,
    /// What was sent, in JSON, without the fields of the CRM.
    pub content: String,
}

/// What its service says of it now.
#[derive(Clone, Debug)]
pub struct Checked {
    pub known: Option<Known>,
    pub version_from: Option<VersionFrom>,
    pub error: Option<IncomingError>,
    pub identifying: Option<Identifying>,
}

/// Asks for these again, and tells which ones it does: the others are not in error any
/// more, or someone did it just before.
pub(super) async fn replay(tx: &mut TenantTx, events: &[Uuid]) -> Result<Vec<Uuid>> {
    Ok(sqlx::query_scalar(
        "UPDATE kernel.incoming SET replay_at = now()
         WHERE event_id = ANY ($1) AND error IS NOT NULL AND abandoned_at IS NULL
             AND content IS NOT NULL AND replay_at IS NULL
         RETURNING event_id",
    )
    .bind(events)
    .fetch_all(tx.conn())
    .await?)
}

/// Gives one up. Returns whether it was still in error, and nobody had asked for it again.
pub(super) async fn abandon(tx: &mut TenantTx, event: Uuid) -> Result<bool> {
    let done = sqlx::query(
        "UPDATE kernel.incoming
         SET abandoned_at = now(), abandoned_by = kernel.current_actor(), identify_at = NULL
         WHERE event_id = $1 AND error IS NOT NULL AND abandoned_at IS NULL
             AND content IS NOT NULL AND replay_at IS NULL",
    )
    .bind(event)
    .execute(tx.conn())
    .await?;
    Ok(done.rows_affected() > 0)
}

struct Taken {
    /// Tells it from whoever takes it afterwards.
    until: DateTime<Utc>,
    former: Former,
    sender: String,
    contract: String,
    known: Option<Known>,
    version_from: Option<VersionFrom>,
    /// How what it is about was worked out.
    identifying: Option<Identifying>,
    is_identified: bool,
}

/// Checks one message again, if one waits for it.
pub(super) async fn check_next(db: &Db, tenant: Uuid) -> Result<CalledOut> {
    let ctx = Context::unrestricted(tenant, SYSTEM);
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    // The settings are being replaced: the end of it is noticed as anything that is saved.
    if reminders::is_paused(&mut tx).await? {
        return Ok(CalledOut::Nothing);
    }
    let Some((taken, is_whole)) = take(&mut tx).await? else {
        let next = next_in(&mut tx).await?;
        return Ok(next.map_or(CalledOut::Nothing, CalledOut::Within));
    };
    tx.commit().await?;
    let checked = match is_whole {
        true => {
            let checked = AssertUnwindSafe(check(db, &ctx, &taken)).catch_unwind();
            checked.await.unwrap_or_else(|_| {
                let why = "what checks the messages again panicked";
                Err(Error::Internal(why.to_owned()))
            })
        }
        // Too big once written out: nobody can read it.
        false => Ok(Checked {
            known: taken.known.clone(),
            version_from: taken.version_from,
            error: Some(IncomingError::Unchecked),
            identifying: taken.identifying.clone(),
        }),
    };
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    match checked {
        Ok(checked) => save(&mut tx, &taken, checked).await?,
        Err(error) => {
            let event = taken.former.event;
            tracing::error!(?error, %tenant, %event, "a message cannot be checked again");
            put_off(&mut tx, &taken).await?;
        }
    }
    tx.commit().await?;
    Ok(CalledOut::One)
}

async fn check(db: &Db, ctx: &Context, taken: &Taken) -> Result<Checked> {
    for module in db.settings().modules() {
        if let Some(checked) = module.check_again(db, ctx, &taken.former).await? {
            return Ok(checked);
        }
    }
    Ok(Checked {
        known: taken.known.clone(),
        version_from: taken.version_from,
        error: Some(IncomingError::ServiceGone),
        identifying: None,
    })
}

/// With whether its content could be written out.
async fn take(tx: &mut TenantTx) -> Result<Option<(Taken, bool)>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        event_id: Uuid,
        replay_at: DateTime<Utc>,
        service_id: Uuid,
        sender: String,
        contract_id: String,
        contract_version: Option<String>,
        method: Option<String>,
        version_from: Option<VersionFrom>,
        error: Json<IncomingError>,
        identifying: Option<Json<Identifying>>,
        is_identified: bool,
    }
    let row: Option<Row> = sqlx::query_as(
        "UPDATE kernel.incoming SET replay_at = now() + make_interval(secs => $1)
         WHERE event_id = (SELECT event_id FROM kernel.incoming WHERE replay_at <= now()
                           ORDER BY replay_at, received_at, event_id LIMIT 1
                           FOR UPDATE SKIP LOCKED)
         RETURNING event_id, replay_at, service_id, sender, contract_id, contract_version,
             method, version_from, error, identifying,
             external_id IS NOT NULL AS is_identified",
    )
    .bind(TAKEN.as_secs_f64())
    .fetch_optional(tx.conn())
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let content = identifiers::written(tx, row.event_id, &incoming::FIELDS).await?;
    let is_whole = content.is_some();
    let known = row.contract_version.zip(row.method);
    let known = known.map(|(version, method)| Known { version, method });
    // What it said, when nobody knew it.
    let (version, version_from, method) = match (&known, row.error.0) {
        (Some(Known { version, method }), _) => {
            let chosen = row.version_from == Some(VersionFrom::Policy);
            let version = (!chosen).then(|| version.clone());
            (version, row.version_from, Some(method.clone()))
        }
        (
            None,
            IncomingError::VersionUnknown { version, method }
            | IncomingError::VersionRemoved { version, method },
        ) => (Some(version), Some(VersionFrom::Said), method),
        (
            None,
            IncomingError::MethodUnknown { method }
            | IncomingError::VersionUnsure { method }
            | IncomingError::OffVersions { method, .. },
        ) => (None, None, Some(method)),
        _ => (None, None, None),
    };
    let taken = Taken {
        until: row.replay_at,
        former: Former {
            event: row.event_id,
            service: row.service_id,
            method,
            version,
            version_from,
            content: content
                .as_deref()
                .map(identifiers::compact)
                .unwrap_or_default(),
        },
        sender: row.sender,
        contract: row.contract_id,
        known,
        version_from: row.version_from,
        identifying: row.identifying.map(|Json(identifying)| identifying),
        is_identified: row.is_identified,
    };
    Ok(Some((taken, is_whole)))
}

async fn next_in(tx: &mut TenantTx) -> Result<Option<Duration>> {
    let seconds: Option<f64> = sqlx::query_scalar(
        "SELECT extract(epoch FROM min(replay_at) - now())::float8
         FROM kernel.incoming WHERE replay_at IS NOT NULL",
    )
    .fetch_one(tx.conn())
    .await?;
    Ok(seconds.map(|seconds| Duration::try_from_secs_f64(seconds).unwrap_or_default()))
}

/// Still in error, with the reason of now, or ready to be done. What it is about is worked
/// out again only if nobody knows it, or if the settings say it another way.
async fn save(tx: &mut TenantTx, taken: &Taken, checked: Checked) -> Result<()> {
    let Checked {
        known,
        version_from,
        error,
        identifying,
    } = checked;
    let identifies =
        identifying.is_some() && (!taken.is_identified || identifying != taken.identifying);
    let expected = match (&known, &error) {
        (Some(known), None) => incoming::is_expected(tx, taken.former.service, known).await?,
        _ => false,
    };
    let contract = &taken.contract;
    let source = known
        .as_ref()
        .map(|Known { version, method }| format!("{contract}/{version}/{method}"));
    let (version, method) = known
        .as_ref()
        .map(|known| (&known.version, &known.method))
        .unzip();
    let fields = json!({ "_contract_version": version, "_method": method, "_source": source });
    let saved = sqlx::query(
        "UPDATE kernel.incoming
         SET replay_at = NULL, error = $3, warnings = NULL, contract_version = $4, method = $5,
             version_from = $10, retention_rule = '',
             content = (content - CASE WHEN $6 THEN ARRAY['_external_id', '_external_id_full']
                                       ELSE '{}' END) || $7,
             identifying = COALESCE($8, identifying),
             identify_at = CASE WHEN $6 THEN now() END,
             process_at = CASE WHEN $9 THEN now() END
         WHERE event_id = $1 AND replay_at = $2",
    )
    .bind(taken.former.event)
    .bind(taken.until)
    .bind(error.map(Json))
    .bind(version)
    .bind(method)
    .bind(identifies)
    .bind(fields)
    .bind(identifying.map(Json))
    .bind(expected)
    .bind(version_from)
    .execute(tx.conn())
    .await?;
    if saved.rows_affected() > 0 {
        incoming::can_be_asked(tx, &taken.sender, contract, known.as_ref()).await?;
    }
    Ok(())
}

/// The CRM is the one that fails: it is tried again in a moment.
async fn put_off(tx: &mut TenantTx, taken: &Taken) -> Result<()> {
    sqlx::query(
        "UPDATE kernel.incoming SET replay_at = now() + interval '5 seconds'
         WHERE event_id = $1 AND replay_at = $2",
    )
    .bind(taken.former.event)
    .bind(taken.until)
    .execute(tx.conn())
    .await?;
    Ok(())
}

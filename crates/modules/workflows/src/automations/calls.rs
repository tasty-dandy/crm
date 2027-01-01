//! The outside services that the boxes call, with no transaction open. The same limits as
//! for the workflows, and one difference: a call that fails is not made again by itself.
//! The automation goes on where it says, and may come back to the box.
//!
//! A program claims a call before it makes it. If it stops before it saved the answer,
//! nobody knows whether the call went through: once the claim is over, the box is told to
//! have failed, for this reason. If the automation comes back to it, the service receives
//! the same id, and can tell that it is the same call.

use std::time::Duration;

use crm_kernel::events::{self, CalledOut};
use crm_kernel::services::{Caller, ServiceFailure};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx};
use crm_services::{Given, Inputs};
use serde_json::Value;
use sqlx::types::Json;
use uuid::Uuid;

use super::running::Answer;
use crate::Reason;
use crate::calling::{CLAIM, CROWDED, PATIENCE, PAUSES, is_crowded, prepared};

#[derive(sqlx::FromRow)]
struct Claimed {
    passage_id: Uuid,
    claim: Uuid,
    service: String,
    #[sqlx(json)]
    context: Given,
    #[sqlx(json)]
    values: Inputs,
    attempts: i32,
    call_key: Uuid,
}

/// Makes the next call that is due, if there is one.
pub async fn call_next(db: &Db, caller: &Caller, ctx: &Context) -> Result<CalledOut> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    if lost(&mut tx).await? {
        tx.commit().await?;
        return Ok(CalledOut::One);
    }
    let claimed: Option<Claimed> = sqlx::query_as(
        "UPDATE workflows.pending w
         SET claim = $1, claimed_until = now() + make_interval(secs => $2)
         FROM workflows.passages p
         WHERE p.id = w.passage_id AND w.passage_id = (
             SELECT passage_id FROM workflows.pending
             WHERE todo = 'call' AND claim IS NULL AND next_attempt_at <= now()
             ORDER BY rank LIMIT 1 FOR UPDATE SKIP LOCKED)
         RETURNING w.passage_id, w.claim, w.service, w.context, w.values, w.attempts, p.call_key",
    )
    .bind(Uuid::now_v7())
    .bind(CLAIM)
    .fetch_optional(tx.conn())
    .await?;
    let Some(claimed) = claimed else {
        return next(&mut tx).await;
    };
    tx.commit().await?;
    let came = make(db, caller, ctx, &claimed).await;
    for pause in PAUSES {
        tokio::time::sleep(Duration::from_secs(pause)).await;
        match save(db, ctx, &claimed, &came).await {
            Ok(()) => return Ok(CalledOut::One),
            Err(error) => {
                tracing::error!(?error, passage = %claimed.passage_id, "outcome not saved");
            }
        }
    }
    // It is lost once the claim is over.
    Err(Error::Unavailable)
}

/// The calls whose program stopped: how they went is unknown, and they are not made again.
async fn lost(tx: &mut TenantTx) -> Result<bool> {
    let answer = Answer {
        reason: Some(serde_json::to_value(Reason::ServiceResultUnknown)?),
        ..Answer::default()
    };
    let lost = sqlx::query(
        "UPDATE workflows.pending
         SET todo = 'answer', answer = $1, claim = NULL, claimed_until = NULL
         WHERE passage_id IN (
             SELECT passage_id FROM workflows.pending
             WHERE todo = 'call' AND claimed_until <= now() FOR UPDATE SKIP LOCKED)",
    )
    .bind(Json(answer))
    .execute(tx.conn())
    .await?;
    Ok(lost.rows_affected() > 0)
}

/// When there is something to do again: a call, or a box that had to wait a little.
async fn next(tx: &mut TenantTx) -> Result<CalledOut> {
    let seconds: Option<f64> = sqlx::query_scalar(
        "SELECT extract(epoch FROM min(greatest(next_attempt_at, claimed_until)) - now())::float8
         FROM workflows.pending
         WHERE todo = 'call' OR todo <> 'wait' AND next_attempt_at > now()",
    )
    .fetch_one(tx.conn())
    .await?;
    Ok(seconds.map_or(CalledOut::Nothing, |seconds| {
        CalledOut::Within(Duration::try_from_secs_f64(seconds).unwrap_or_default())
    }))
}

/// What came of a call.
enum Came {
    Answer(Box<Answer>),
    /// Nothing was called: it is for later, after this number of attempts.
    Later {
        retry_in: i32,
        attempts: i32,
    },
}

async fn make(db: &Db, caller: &Caller, ctx: &Context, claimed: &Claimed) -> Came {
    let failed = |error: &Error, silent: bool| {
        let (passage, service) = (claimed.passage_id, &claimed.service);
        tracing::warn!(?error, %passage, service, "service not called by an automation");
        let reason = error.reason().cloned().map(Value::Object);
        let unknown = || serde_json::to_value(Reason::ServiceResultUnknown).ok();
        Came::Answer(Box::new(Answer {
            // Nothing told what became of the call.
            reason: reason.or_else(|| silent.then(unknown).flatten()),
            ..Answer::default()
        }))
    };
    let given = (&*claimed.service, &claimed.context, &claimed.values);
    let call = match prepared(db, ctx, given).await {
        Ok(call) => call,
        // Nothing left yet.
        Err(error) if error.reason().is_none() && !matches!(error, Error::NotFound) => {
            return match events::retry_in(claimed.attempts) {
                Some(retry_in) => Came::Later {
                    retry_in,
                    attempts: claimed.attempts + 1,
                },
                None => failed(&error, false),
            };
        }
        Err(error) => return failed(&error, false),
    };
    let sent = call.send_once(db, caller, ctx, claimed.call_key);
    let sent = tokio::time::timeout(PATIENCE, sent).await;
    let sent = sent.unwrap_or_else(|_| Err(ServiceFailure::ServiceSilent.into()));
    match sent {
        Ok(answer) => Came::Answer(Box::new(Answer {
            succeeded: true,
            example: answer.example,
            ..Answer::default()
        })),
        Err(error) if is_crowded(&error) => Came::Later {
            retry_in: CROWDED,
            attempts: claimed.attempts,
        },
        Err(error) => failed(&error, true),
    }
}

/// Saves what came of a call, unless it was lost or the automation stopped meanwhile.
/// Written whatever is locked: the run goes on once it can.
async fn save(db: &Db, ctx: &Context, claimed: &Claimed, came: &Came) -> Result<()> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    let (answer, attempts, retry_in) = match came {
        Came::Answer(answer) => (Some(Json(answer)), claimed.attempts, 0),
        Came::Later { retry_in, attempts } => (None, *attempts, *retry_in),
    };
    sqlx::query(
        "UPDATE workflows.pending
         SET todo = CASE WHEN $3::jsonb IS NULL THEN 'call' ELSE 'answer' END, answer = $3,
             attempts = CASE WHEN $3::jsonb IS NULL THEN $4 ELSE 0 END,
             next_attempt_at = now() + make_interval(secs => $5),
             claim = NULL, claimed_until = NULL
         WHERE passage_id = $1 AND claim = $2",
    )
    .bind(claimed.passage_id)
    .bind(claimed.claim)
    .bind(answer)
    .bind(attempts)
    .bind(retry_in)
    .execute(tx.conn())
    .await?;
    tx.commit().await
}

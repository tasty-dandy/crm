//! The outside services that the actions of a step call. Nothing can undo that: the
//! passage only notes them, last, and they are called once it is saved. Whatever they
//! answer, the record stays at its new step.
//!
//! - A call that fails is made again later, like an event that could not be handled, then
//!   set aside until someone asks for it. The record says why.
//! - A program claims a call before it makes it: no other one does at the same time. If it
//!   stops meanwhile, another one takes over after a while.
//! - Once the answer is saved, nothing makes the call again. A program that stops after the
//!   service did its work and before that cannot know it: the service receives the same id
//!   each time, to tell that it is the same call.
//! - The calls of a record are made in order, but one that failed does not keep the next
//!   ones waiting.

use std::time::Duration;

use chrono::{DateTime, Utc};
use crm_kernel::culture::Labels;
use crm_kernel::deeds::{Deed, ScreenAction};
use crm_kernel::events::{self, CalledOut};
use crm_kernel::people::Person;
use crm_kernel::services::{Caller, ServiceFailure};
use crm_kernel::{Context, Db, Error, Permission, Reason as Common, Result, TenantTx, numbers};
use crm_services::{Answer, Call, Given, Inputs};
use serde::Serialize;
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::acting::Going;
use crate::does;
use crate::model::{Moment, Step};
use crate::objects::{CALL_DONE, CALL_FAILED};

/// Longest that a call can be, with all that it reads. A site has less than that.
pub const PATIENCE: Duration = Duration::from_secs(30);
/// Seconds that a claim lasts: enough to make the call, then to save how it went even if
/// the database rests for a moment.
pub const CLAIM: i32 = 120;
/// Seconds between the attempts to save it.
pub const PAUSES: [u64; 5] = [0, 1, 4, 15, 40];
/// Seconds before calling when there were too many calls. This is no failure.
pub const CROWDED: i32 = 60;

/// The turn of a call came: none before it, about the same record, waits for its first
/// attempt.
const READY: &str = "w.set_aside_at IS NULL AND NOT w.last AND NOT EXISTS (
    SELECT FROM workflows.waiting_calls p
    WHERE p.record_id = w.record_id AND p.rank < w.rank
        AND p.attempts = 0 AND p.set_aside_at IS NULL AND NOT p.last)";

/// A call that an action asks for, ready to be made.
pub struct Asked<'a> {
    pub step: &'a Step,
    pub moment: Moment,
    /// Full name of the service, then what people call it.
    pub service: &'a str,
    pub labels: Labels,
    pub context: &'a Given,
    pub values: Inputs,
}

/// Notes the calls of a passage, in its transaction.
pub async fn ask(tx: &mut TenantTx, going: &Going<'_>, calls: Vec<Asked<'_>>) -> Result<()> {
    let cause = events::cause(tx).await?;
    for call in calls {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO workflows.calls
                 (id, instance_id, object, record_id, labels, step, moment, service, asked_at)
             SELECT $1, i.id, $3, $4, v.labels, $5, $6, $7, $8
             FROM workflows.instances i JOIN workflows.versions v ON v.id = i.version_id
             WHERE i.id = $2",
        )
        .bind(id)
        .bind(going.instance)
        .bind(going.object)
        .bind(going.record)
        .bind(Json(&call.step.labels))
        .bind(call.moment.name())
        .bind(Json(&call.labels))
        .bind(going.at)
        .execute(tx.conn())
        .await?;
        sqlx::query(
            "INSERT INTO workflows.waiting_calls
                 (call_id, record_id, service, context, values, cause_id)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(id)
        .bind(going.record)
        .bind(call.service)
        .bind(Json(call.context))
        .bind(Json(call.values))
        .bind(cause)
        .execute(tx.conn())
        .await?;
    }
    Ok(())
}

#[derive(sqlx::FromRow)]
struct Claimed {
    call_id: Uuid,
    claim: Uuid,
    service: String,
    #[sqlx(json)]
    context: Given,
    #[sqlx(json)]
    values: Inputs,
    cause_id: Option<Uuid>,
    attempts: i32,
}

/// Makes the next call that is due, if there is one.
pub async fn call_next(db: &Db, caller: &Caller, ctx: &Context) -> Result<CalledOut> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    let claimed: Option<Claimed> = sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE workflows.waiting_calls
         SET claim = $1, claimed_until = now() + make_interval(secs => $2)
         WHERE call_id = (
             SELECT w.call_id FROM workflows.waiting_calls w
             WHERE {READY} AND w.next_attempt_at <= now()
                 AND (w.claimed_until IS NULL OR w.claimed_until <= now())
             ORDER BY w.rank LIMIT 1 FOR UPDATE SKIP LOCKED)
         RETURNING call_id, claim, service, context, values, cause_id, attempts"
    )))
    .bind(Uuid::now_v7())
    .bind(CLAIM)
    .fetch_optional(tx.conn())
    .await?;
    let Some(claimed) = claimed else {
        return next(&mut tx).await;
    };
    tx.commit().await?;
    let made = tokio::time::timeout(PATIENCE, make(db, caller, ctx, &claimed)).await;
    let made = made.unwrap_or_else(|_| Err(ServiceFailure::ServiceSilent.into()));
    for pause in PAUSES {
        tokio::time::sleep(Duration::from_secs(pause)).await;
        let saved = numbers::again(db, ctx.tenant_id(), || save(db, ctx, &claimed, &made));
        match saved.await {
            Ok(()) => return Ok(CalledOut::One),
            Err(error) => tracing::error!(?error, call = %claimed.call_id, "outcome not saved"),
        }
    }
    // Another attempt is made once the claim is over.
    Err(Error::Unavailable)
}

/// When the next call is due.
async fn next(tx: &mut TenantTx) -> Result<CalledOut> {
    let seconds: Option<f64> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT extract(epoch FROM min(greatest(w.next_attempt_at, w.claimed_until)) - now())::float8
         FROM workflows.waiting_calls w WHERE {READY}"
    )))
    .fetch_one(tx.conn())
    .await?;
    Ok(seconds.map_or(CalledOut::Nothing, |seconds| {
        CalledOut::Within(Duration::try_from_secs_f64(seconds).unwrap_or_default())
    }))
}

/// Calls the service as it is now, under the same rules as any other call. No transaction
/// is open while it answers.
async fn make(db: &Db, caller: &Caller, ctx: &Context, claimed: &Claimed) -> Result<Answer> {
    let given = (&*claimed.service, &claimed.context, &claimed.values);
    let call = prepared(db, ctx, given).await?;
    call.send_once(db, caller, ctx, claimed.call_id).await
}

/// A call of the service as it is now, if it still accepts what it is given.
pub async fn prepared(
    db: &Db,
    ctx: &Context,
    (service, context, values): (&str, &Given, &Inputs),
) -> Result<Call> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let service = crm_services::find(&mut tx, service).await?;
    service.prepare(&mut tx, context, values).await
}

/// Saves how a call went, unless another program took over.
async fn save(db: &Db, ctx: &Context, claimed: &Claimed, made: &Result<Answer>) -> Result<()> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    let mine = "SELECT last FROM workflows.waiting_calls
                WHERE call_id = $1 AND claim = $2 FOR UPDATE";
    let mine: Option<bool> = sqlx::query_scalar(mine)
        .bind(claimed.call_id)
        .bind(claimed.claim)
        .fetch_optional(tx.conn())
        .await?;
    let Some(last) = mine else {
        return Ok(());
    };
    if let Some(cause) = claimed.cause_id {
        events::follow(&mut tx, cause).await?;
    }
    let (changed, event) = match made {
        Ok(answer) => (done(&mut tx, claimed, answer).await?, CALL_DONE),
        Err(error) if is_crowded(error) && !last => {
            later(&mut tx, claimed, claimed.attempts, Some(CROWDED)).await?;
            (None, CALL_FAILED)
        }
        Err(error) => (failed(&mut tx, claimed, error).await?, CALL_FAILED),
    };
    if last {
        over(&mut tx, claimed.call_id).await?;
    }
    if let Some((object, record)) = changed {
        events::record_about(&mut tx, event, claimed.call_id, &[(&object, record)]).await?;
    }
    tx.commit().await
}

/// The record of a call that changed.
type Changed = Option<(String, Uuid)>;

/// A call is never made again.
async fn over(tx: &mut TenantTx, call: Uuid) -> Result<()> {
    sqlx::query("DELETE FROM workflows.waiting_calls WHERE call_id = $1")
        .bind(call)
        .execute(tx.conn())
        .await?;
    Ok(())
}

async fn done(tx: &mut TenantTx, claimed: &Claimed, answer: &Answer) -> Result<Changed> {
    over(tx, claimed.call_id).await?;
    Ok(sqlx::query_as(
        "UPDATE workflows.calls
         SET done_at = now(), example = $2, reason = NULL, failed_at = NULL
         WHERE id = $1 RETURNING object, record_id",
    )
    .bind(claimed.call_id)
    .bind(answer.example)
    .fetch_optional(tx.conn())
    .await?)
}

/// Its history tells it once for each reason, not at each attempt.
async fn failed(tx: &mut TenantTx, claimed: &Claimed, error: &Error) -> Result<Changed> {
    let retry_in = events::retry_in(claimed.attempts);
    let service = &claimed.service;
    tracing::warn!(?error, call = %claimed.call_id, service, retry_in, "service not called");
    later(tx, claimed, claimed.attempts + 1, retry_in).await?;
    // What is not a refusal says nothing to people.
    let reason = error.reason().cloned().map_or(Value::Null, Value::Object);
    Ok(sqlx::query_as(
        "UPDATE workflows.calls SET reason = $2, failed_at = now()
         WHERE id = $1 AND (failed_at IS NULL OR reason IS DISTINCT FROM $2)
         RETURNING object, record_id",
    )
    .bind(claimed.call_id)
    .bind(reason)
    .fetch_optional(tx.conn())
    .await?)
}

/// Gives a call back. Without `retry_in`, it is set aside.
async fn later(
    tx: &mut TenantTx,
    claimed: &Claimed,
    attempts: i32,
    retry_in: Option<i32>,
) -> Result<()> {
    sqlx::query(
        "UPDATE workflows.waiting_calls
         SET claim = NULL, claimed_until = NULL, attempts = $2,
             next_attempt_at = now() + make_interval(secs => COALESCE($3, 0)),
             set_aside_at = CASE WHEN $3 IS NULL THEN now() END
         WHERE call_id = $1",
    )
    .bind(claimed.call_id)
    .bind(attempts)
    .bind(retry_in)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// A record leaves a step: what was asked during it and did not go through is not made any
/// more. One that is being made ends, whatever comes of it. Gives how many were dropped.
pub async fn leave(tx: &mut TenantTx, instance: Uuid) -> Result<u32> {
    // Nobody claims them from now on.
    let calls: Vec<Uuid> = sqlx::query_scalar(
        "SELECT w.call_id FROM workflows.waiting_calls w JOIN workflows.calls c ON c.id = w.call_id
         WHERE c.instance_id = $1 AND c.moment = $2 FOR UPDATE OF w",
    )
    .bind(instance)
    .bind(Moment::During.name())
    .fetch_all(tx.conn())
    .await?;
    if calls.is_empty() {
        return Ok(0);
    }
    sqlx::query(
        "UPDATE workflows.waiting_calls SET last = true
         WHERE call_id = ANY ($1) AND claimed_until > now()",
    )
    .bind(&calls)
    .execute(tx.conn())
    .await?;
    let sql = "DELETE FROM workflows.waiting_calls WHERE call_id = ANY ($1) AND NOT last";
    let dropped = sqlx::query(sql).bind(&calls).execute(tx.conn()).await?;
    Ok(u32::try_from(dropped.rows_affected()).unwrap_or_default())
}

/// Someone is anonymised: the calls that wait, from their record or with one of their e-mails
/// or phones, are never made. What was asked stays told, without what it would have sent.
pub async fn forget(tx: &mut TenantTx, person: &Person) -> Result<()> {
    sqlx::query(
        "DELETE FROM workflows.waiting_calls w USING workflows.calls c
         WHERE c.id = w.call_id AND ((c.object = $1 AND c.record_id = $2)
             OR kernel.speaks_of(jsonb_build_array(w.context, w.values), $3, $4))",
    )
    .bind(person.object)
    .bind(person.id)
    .bind(&person.emails)
    .bind(&person.phones)
    .execute(tx.conn())
    .await?;
    Ok(())
}

pub fn is_crowded(error: &Error) -> bool {
    let reason = error.reason().and_then(|reason| reason.get("reason"));
    reason.is_some_and(|reason| reason == "service_too_many_calls")
}

/// A call that did not go through yet.
#[derive(Debug, sqlx::FromRow, Serialize, TS)]
#[ts(export, rename = "WorkflowCall")]
pub struct CallView {
    pub id: Uuid,
    /// To call again. None for whoever cannot change the record, or if it goes on by itself
    /// in a moment.
    #[sqlx(skip)]
    #[ts(as = "Option<ScreenAction>")]
    pub again: Option<Deed>,
    /// Name of the workflow.
    #[sqlx(json)]
    labels: Labels,
    /// The step that has the action.
    #[sqlx(json)]
    step: Labels,
    #[sqlx(try_from = "String")]
    moment: Moment,
    #[sqlx(json)]
    service: Labels,
    /// Since when it fails for this reason. None if it was not made yet.
    failed_at: Option<DateTime<Utc>>,
    /// As an error tells it. None for what says nothing to people.
    reason: Option<Value>,
    /// When it is made again. None if it waits for someone to ask for it.
    next_attempt_at: Option<DateTime<Utc>>,
    /// It is being made, or will be in a moment.
    soon: bool,
}

impl CallView {
    pub fn offer_again(&mut self, pause: Option<&Common>) {
        if self.failed_at.is_some() && !self.soon {
            self.again = Some(does::call_again(self.id, &self.service, pause));
        }
    }
}

/// Those of a record, the first asked first.
pub async fn waiting(tx: &mut TenantTx, object: &str, record: Uuid) -> Result<Vec<CallView>> {
    Ok(sqlx::query_as(
        "SELECT c.id, c.labels, c.step, c.moment, c.service, c.failed_at,
                NULLIF(c.reason, 'null') AS reason,
                CASE WHEN w.set_aside_at IS NULL THEN w.next_attempt_at END AS next_attempt_at,
                w.set_aside_at IS NULL AND (w.next_attempt_at <= now()
                    OR COALESCE(w.claimed_until > now(), false)) AS soon
         FROM workflows.calls c JOIN workflows.waiting_calls w ON w.call_id = c.id
         WHERE c.object = $1 AND c.record_id = $2 AND NOT w.last ORDER BY w.rank",
    )
    .bind(object)
    .bind(record)
    .fetch_all(tx.conn())
    .await?)
}

/// The record of a call.
pub async fn place_of(tx: &mut TenantTx, call: Uuid) -> Result<(String, Uuid)> {
    let place = sqlx::query_as("SELECT object, record_id FROM workflows.calls WHERE id = $1");
    let place = place.bind(call).fetch_optional(tx.conn()).await?;
    place.ok_or(Error::NotFound)
}

/// Someone asks for a call that failed: it is made in a moment, with all its attempts
/// again. Nothing if it went through since, or if it is being made.
pub async fn retry(tx: &mut TenantTx, call: Uuid) -> Result<()> {
    sqlx::query(
        "UPDATE workflows.waiting_calls
         SET set_aside_at = NULL, attempts = 0, next_attempt_at = now()
         WHERE call_id = $1 AND NOT last AND (claimed_until IS NULL OR claimed_until <= now())",
    )
    .bind(call)
    .execute(tx.conn())
    .await?;
    Ok(())
}

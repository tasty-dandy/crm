//! What is done with a message once it is known what it is about: a module of the program
//! does what the tenant asked for, see [`Module::receive_message`].
//!
//! The messages of a tenant are done one after the other, in the order that they came,
//! whatever the number of programs. One that cannot be done is told with its reason, until
//! someone asks for it again or gives it up: see [`super::replaying`]. When the CRM is the
//! one that fails, it waits and is tried again. In both cases, only those about the same
//! thing wait with it: see [`super::queues`].
//!
//! [`Module::receive_message`]: crate::Module::receive_message

use std::panic::AssertUnwindSafe;
use std::time::Duration;

use futures_util::FutureExt;
use sqlx::types::Json;
use uuid::Uuid;

use super::queues::{AllExpected, expected, held, with_expected};
use super::{CalledOut, IncomingError, SYSTEM, StepWarnings, identifiers, reminders};
use crate::{Context, Db, Error, Permission, Result, TenantTx, numbers};

/// Whoever takes a message keeps it for this long, and says again and again that it still
/// does. If it stops, someone else takes the message afterwards.
const TAKEN: Duration = Duration::from_secs(90);
const TOLD_AGAIN: Duration = Duration::from_secs(30);
/// When the first one waits for something else than the time.
const LOOK_AGAIN: Duration = Duration::from_secs(5);

/// A message that came, for the module that does something with it.
#[derive(Clone, Debug)]
pub struct Received {
    pub tenant: Uuid,
    pub event: Uuid,
    pub service: Uuid,
    pub sender: String,
    /// Of its contract.
    pub version: String,
    pub method: String,
    /// What it holds with the fields of the CRM, in JSON: each number as it was written.
    /// `None` if it is too big once written out.
    pub content: Option<String>,
    /// Tells it from whoever took the message before, or takes it afterwards.
    taken_by: Uuid,
}

/// What became of a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Processing {
    /// It is for another module, or for none any more.
    Nothing,
    /// [`Received::done`] was saved with what was done.
    Done,
    /// It never can be: nothing was saved. With what the scripts warned about before.
    Failed(IncomingError, StepWarnings),
    /// The CRM could not do it now: nothing was saved, and it is tried again.
    Later,
}

impl Received {
    /// A transaction for what is done because of this message, by the service that sent
    /// it: this is what the history tells.
    pub async fn begin(&self, db: &Db) -> Result<TenantTx> {
        let ctx = Context::unrestricted(self.tenant, format!("sender:{}", self.sender));
        let mut tx = db.begin(&ctx, Permission::Admin).await?;
        super::follow(&mut tx, self.event).await?;
        Ok(tx)
    }

    /// Crosses the message off, in the transaction that has all that was done with it, and
    /// keeps what the scripts warned about. It fails if someone else took the message
    /// meanwhile.
    pub async fn done(&self, tx: &mut TenantTx, warnings: StepWarnings) -> Result<()> {
        let done = sqlx::query(
            "UPDATE kernel.incoming SET process_at = NULL, taken_by = NULL, taken_until = NULL,
                 processed_at = now(), warnings = CASE WHEN content IS NOT NULL THEN $3 END
             WHERE event_id = $1 AND taken_by = $2",
        )
        .bind(self.event)
        .bind(self.taken_by)
        .bind(kept(warnings))
        .execute(tx.conn())
        .await?;
        match done.rows_affected() {
            0 => Err(Error::Unavailable),
            _ => Ok(()),
        }
    }
}

/// Does one message, if one waits for it now.
pub(super) async fn process_next(db: &Db, tenant: Uuid) -> Result<CalledOut> {
    let ctx = Context::unrestricted(tenant, SYSTEM);
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    // The records cannot be written. The end of it is noticed as anything that is saved.
    if reminders::is_paused(&mut tx).await? {
        return Ok(CalledOut::Nothing);
    }
    let all = AllExpected::read(&mut tx).await?;
    let Some(message) = take(&mut tx, tenant, &all).await? else {
        let next = next_in(&mut tx, &all).await?;
        return Ok(next.map_or(CalledOut::Nothing, CalledOut::Within));
    };
    tx.commit().await?;
    let work = numbers::again(db, tenant, || hand(db, &message));
    let work = AssertUnwindSafe(work).catch_unwind();
    let done = tokio::select! {
        done = work => done.unwrap_or_else(|_| {
            Err(Error::Internal("what reads the messages panicked".to_owned()))
        }),
        () = keep(db, &ctx, &message) => unreachable!("it never stops by itself"),
    };
    let done = done.unwrap_or_else(|error| {
        tracing::error!(?error, %tenant, event = %message.event, "a message cannot be done");
        Processing::Later
    });
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    match done {
        Processing::Done => return Ok(CalledOut::One),
        Processing::Nothing => end(&mut tx, &message, None, StepWarnings::default()).await?,
        Processing::Failed(error, warnings) => {
            end(&mut tx, &message, Some(error), warnings).await?;
        }
        Processing::Later => put_off(&mut tx, &message).await?,
    }
    tx.commit().await?;
    Ok(CalledOut::One)
}

/// To the module that does something with it.
async fn hand(db: &Db, message: &Received) -> Result<Processing> {
    for module in db.settings().modules() {
        match module.receive_message(db, message).await? {
            Processing::Nothing => {}
            done => return Ok(done),
        }
    }
    Ok(Processing::Nothing)
}

/// Says that it is still at work.
async fn keep(db: &Db, ctx: &Context, message: &Received) {
    loop {
        tokio::time::sleep(TOLD_AGAIN).await;
        let told = async {
            let mut tx = db.begin(ctx, Permission::Admin).await?;
            sqlx::query(
                "UPDATE kernel.incoming SET taken_until = now() + make_interval(secs => $3)
                 WHERE event_id = $1 AND taken_by = $2",
            )
            .bind(message.event)
            .bind(message.taken_by)
            .bind(TAKEN.as_secs_f64())
            .execute(tx.conn())
            .await?;
            tx.commit().await
        };
        if let Err(error) = told.await {
            tracing::warn!(?error, event = %message.event, "a message may be taken again");
        }
    }
}

/// The first that came, among those that wait for nothing else. None while another one is
/// being done.
async fn take(tx: &mut TenantTx, tenant: Uuid, all: &AllExpected) -> Result<Option<Received>> {
    // Two that take one at the same time would not see each other.
    let free: bool = sqlx::query_scalar(
        "SELECT pg_try_advisory_xact_lock(hashtextextended('kernel.incoming.process', 0))",
    )
    .fetch_one(tx.conn())
    .await?;
    if !free {
        return Ok(None);
    }
    let taken_by = Uuid::now_v7();
    let taken: Option<(Uuid, Uuid, String, String, String)> = sqlx::query_as(concat!(
        "WITH ",
        expected!(),
        "UPDATE kernel.incoming
         SET taken_by = $5, taken_until = now() + make_interval(secs => $6)
         WHERE event_id = (
             SELECT m.event_id FROM ",
        with_expected!("m", "o"),
        "    WHERE m.process_at <= now() AND m.identify_at IS NULL AND m.content IS NOT NULL
                 AND NOT EXISTS (SELECT FROM kernel.incoming t
                                 WHERE t.process_at IS NOT NULL AND t.taken_until > now())
                 AND NOT ",
        held!(),
        "    ORDER BY m.received_at, m.event_id LIMIT 1)
         RETURNING event_id, service_id, sender, contract_version, method"
    ))
    .bind(&all.services)
    .bind(&all.versions)
    .bind(&all.methods)
    .bind(&all.objects)
    .bind(taken_by)
    .bind(TAKEN.as_secs_f64())
    .fetch_optional(tx.conn())
    .await?;
    let Some((event, service, sender, version, method)) = taken else {
        return Ok(None);
    };
    let content = identifiers::written(tx, event, &[]).await?;
    Ok(Some(Received {
        tenant,
        event,
        service,
        sender,
        version,
        method,
        content: content.as_deref().map(identifiers::compact),
        taken_by,
    }))
}

/// Nothing is said of those that wait for another one: what becomes of it is noticed.
async fn next_in(tx: &mut TenantTx, all: &AllExpected) -> Result<Option<Duration>> {
    let seconds: Option<f64> = sqlx::query_scalar(concat!(
        "WITH ",
        expected!(),
        "SELECT extract(epoch FROM min(GREATEST(m.process_at, m.taken_until)) - now())::float8
         FROM ",
        with_expected!("m", "o"),
        " WHERE m.process_at IS NOT NULL AND m.content IS NOT NULL AND m.identify_at IS NULL
             AND NOT ",
        held!()
    ))
    .bind(&all.services)
    .bind(&all.versions)
    .bind(&all.methods)
    .bind(&all.objects)
    .fetch_one(tx.conn())
    .await?;
    // Ready, and yet not taken: it waits for another one.
    let wait = |seconds| Duration::try_from_secs_f64(seconds).unwrap_or(LOOK_AGAIN);
    Ok(seconds.map(wait))
}

fn kept(warnings: StepWarnings) -> Option<Json<StepWarnings>> {
    (!warnings.is_empty()).then_some(Json(warnings))
}

/// There is nothing more to do with it, or nothing can be done.
async fn end(
    tx: &mut TenantTx,
    message: &Received,
    error: Option<IncomingError>,
    warnings: StepWarnings,
) -> Result<()> {
    sqlx::query(
        "UPDATE kernel.incoming SET process_at = NULL, taken_by = NULL, taken_until = NULL,
             error = $3, warnings = CASE WHEN content IS NOT NULL THEN $4 END
         WHERE event_id = $1 AND taken_by = $2",
    )
    .bind(message.event)
    .bind(message.taken_by)
    .bind(error.map(Json))
    .bind(kept(warnings))
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// It is tried again as long as it takes, less and less often.
async fn put_off(tx: &mut TenantTx, message: &Received) -> Result<()> {
    sqlx::query(
        "UPDATE kernel.incoming SET taken_by = NULL, taken_until = NULL, process_at = now() +
             LEAST(GREATEST(now() - received_at, interval '5 seconds'), interval '5 minutes')
         WHERE event_id = $1 AND taken_by = $2",
    )
    .bind(message.event)
    .bind(message.taken_by)
    .execute(tx.conn())
    .await?;
    Ok(())
}

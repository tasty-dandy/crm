//! Hands events to the modules that listen, just after they are saved.
//!
//! The database notes who must receive an event in the transaction that
//! records it, so nothing is lost if the program stops. Each handling is a
//! transaction of its own, which also crosses the event off: its effect is
//! saved once. Events of a same object are handled in order, those of others
//! in parallel, by any number of programs.
//!
//! The same looks also have the modules call the outside services that they were asked
//! to, apart: a site that is slow to answer keeps no event waiting. The same goes for the
//! scripts that read the messages received.

use std::collections::HashMap;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::time::Duration;

use futures_util::FutureExt;
use sqlx::{Connection, PgConnection};
use tokio::sync::{Semaphore, watch};
use tokio::task::{JoinHandle, JoinSet};
use uuid::Uuid;

use super::{
    BoxFuture, Catalogue, MAX_CHAIN, Occurrence, SYSTEM, identifiers, occurrence, processing,
    reminders, replaying,
};
use crate::auth::Oidc;
use crate::culture::Names;
use crate::migrate::LOCK_TIMEOUT;
use crate::services::Caller;
use crate::{Context, Db, Error, Permission, Reason, Result, TenantTx, numbers};

/// Part of a module that reacts to events.
pub trait Listener: Send + Sync {
    /// Unique and never changed: `<module>.<name>`.
    fn name(&self) -> &'static str;

    /// As shown to people when it fails.
    fn names(&self) -> Names;

    /// Names of the events it wants, which modules declare.
    fn events(&self) -> Vec<&'static str>;

    /// The full name of an SQL function of its module, that says whether it wants the
    /// events of a name: `f(kind text) RETURNS boolean`. For one whose events depend on
    /// the settings of the tenant, those of its own objects included. Then
    /// [`Listener::events`] is empty.
    fn chosen_by(&self) -> Option<&'static str> {
        None
    }

    /// Whether it also wants those recorded before it exists.
    fn wants_past(&self) -> bool {
        false
    }

    /// Everything done with `tx` is saved with the fact that the event is
    /// handled, or not at all. An error means trying again later, more and more
    /// spaced out, then setting the event aside.
    ///
    /// Something done outside of the database may happen twice after a
    /// failure: give it the id of the event.
    fn handle<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        event: &'a Occurrence,
    ) -> BoxFuture<'a, Result<()>>;
}

/// Events handled at the same time by this program, and at most for a tenant.
const WORKERS: usize = 4;
/// Between two looks at what is expected.
const PAUSE: Duration = Duration::from_secs(1);
/// Wait after an unexpected failure.
const REST: Duration = Duration::from_secs(5);
/// Longest query of a listener: one that is stuck would keep a worker.
const STATEMENT_TIMEOUT: &str = "30s";
/// Long works that go on at the same time, in all and for a tenant: see
/// [`crate::Module::go_on`].
const LONG_WORKS: usize = 2;
const LONG_WORKS_OF_ONE: usize = 1;

/// Seconds before each new attempt. Then the event is set aside.
const RETRIES: [i32; 5] = [10, 60, 5 * 60, 30 * 60, 2 * 60 * 60];
/// Outside services called at the same time by this program for its modules, in all and
/// for a tenant.
const CALLS: usize = 16;
const CALLS_OF_ONE: usize = 4;
/// Scripts run at the same time for the messages received, in all and for a tenant: fewer
/// than [`crm_scripts::AT_ONCE`], so that whoever tries one does not wait.
const SCRIPTS: usize = 4;
const SCRIPTS_OF_ONE: usize = 1;

/// Seconds before trying once more what already failed this number of times before. None
/// when it must be set aside.
pub fn retry_in(failures: i32) -> Option<i32> {
    let failures = usize::try_from(failures).unwrap_or(usize::MAX);
    RETRIES.get(failures).copied()
}

/// What came of [`crate::Module::call_out`], and of whatever waits for its turn as it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalledOut {
    /// There is no call to make.
    Nothing,
    /// The next one is for later.
    Within(Duration),
    /// It made one, whatever the answer.
    One,
}

/// Tells the database of a tenant who listens to what.
pub(crate) async fn register(
    database: &mut PgConnection,
    listeners: &[Arc<dyn Listener>],
) -> sqlx::Result<()> {
    let names: Vec<_> = listeners.iter().map(|listener| listener.name()).collect();
    let mut tx = database.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('kernel.listeners', 0))")
        .execute(&mut *tx)
        .await?;
    sqlx::raw_sql(LOCK_TIMEOUT).execute(&mut *tx).await?;
    sqlx::query("UPDATE kernel.listeners SET active = false WHERE active AND name <> ALL ($1)")
        .bind(&names)
        .execute(&mut *tx)
        .await?;
    for listener in listeners {
        let known: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT FROM kernel.listeners WHERE name = $1)")
                .bind(listener.name())
                .fetch_one(&mut *tx)
                .await?;
        let past = !known && listener.wants_past();
        if past {
            // No event may slip between the past and what follows.
            sqlx::query("LOCK TABLE kernel.events IN SHARE ROW EXCLUSIVE MODE")
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query(
            "INSERT INTO kernel.listeners AS l (name, kinds, chosen_by) VALUES ($1, $2, $3)
             ON CONFLICT (name) DO UPDATE
                 SET kinds = EXCLUDED.kinds, chosen_by = EXCLUDED.chosen_by, active = true
             WHERE (l.kinds, l.chosen_by, l.active)
                 IS DISTINCT FROM (EXCLUDED.kinds, EXCLUDED.chosen_by, true)",
        )
        .bind(listener.name())
        .bind(listener.events())
        .bind(listener.chosen_by())
        .execute(&mut *tx)
        .await?;
        if past {
            sqlx::query(
                "INSERT INTO kernel.deliveries (listener, event_id, object_id)
                 SELECT $1, id, COALESCE(entity_id, uid) FROM kernel.events WHERE kind = ANY ($2)",
            )
            .bind(listener.name())
            .bind(listener.events())
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await
}

/// Whether a listener still has to handle something that just happened to this object,
/// or to another with it. What is set aside does not count: nobody knows until when.
pub async fn is_waiting(tx: &mut TenantTx, listener: &str, object: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel.deliveries d JOIN kernel.events e ON e.id = d.event_id
                        WHERE d.listener = $1 AND d.set_aside_at IS NULL AND d.attempts = 0
                            AND (d.object_id = $2 OR e.related @> $3))",
    )
    .bind(listener)
    .bind(object)
    .bind(super::about(object))
    .fetch_one(tx.conn())
    .await?)
}

/// Finds what is waiting, and has it handled.
#[derive(Clone)]
pub struct Dispatcher {
    db: Db,
    catalogue: Arc<Catalogue>,
    listeners: Arc<[Arc<dyn Listener>]>,
    /// None: outside services are left alone.
    caller: Option<Caller>,
}

/// A [`Dispatcher`] at work until it is stopped.
pub struct Running {
    stop: watch::Sender<bool>,
    work: JoinHandle<()>,
}

impl Running {
    /// Lets what is being handled finish.
    pub async fn stop(self) {
        self.stop.send_replace(true);
        if let Err(error) = self.work.await {
            tracing::error!(%error, "the handling of events failed");
        }
    }
}

#[derive(sqlx::FromRow)]
struct Delivery {
    id: Uuid,
    listener: String,
    event_id: i64,
    attempts: i32,
    approved: bool,
    uid: Uuid,
    kind: String,
    depth: i32,
}

/// Not behind another one of the same object: that one may be waiting for a new
/// attempt, or set aside.
const FIRST: &str = "d.listener = ANY ($1) AND d.set_aside_at IS NULL
     AND NOT EXISTS (SELECT FROM kernel.deliveries p
                     WHERE p.listener = d.listener
                         AND p.object_id = d.object_id AND p.event_id < d.event_id)";

impl Dispatcher {
    pub(crate) fn new(db: Db, catalogue: Catalogue, listeners: Vec<Arc<dyn Listener>>) -> Self {
        Self {
            db,
            catalogue: Arc::new(catalogue),
            listeners: listeners.into(),
            caller: None,
        }
    }

    /// Has the modules call outside services too, with the same limits as the API that has
    /// this configuration.
    pub fn calling(self, oidc: &Oidc) -> Self {
        let caller = Some(oidc.caller());
        Self { caller, ..self }
    }

    /// Works in the background from now on.
    pub fn start(self) -> Running {
        let (stop, stopped) = watch::channel(false);
        let work = tokio::spawn(self.work(stopped));
        Running { stop, work }
    }

    /// Visits the tenants where something is expected.
    async fn work(self, mut stopped: watch::Receiver<bool>) {
        let turns = Arc::new(Semaphore::new(WORKERS));
        let mut visits = JoinSet::new();
        let mut visited: HashMap<Uuid, usize> = HashMap::new();
        let places = Arc::new(Semaphore::new(CALLS));
        let mut calls = JoinSet::new();
        let mut called: HashMap<Uuid, usize> = HashMap::new();
        let seats = Arc::new(Semaphore::new(SCRIPTS));
        let mut scripts = JoinSet::new();
        let mut reading: HashMap<Uuid, usize> = HashMap::new();
        let desks = Arc::new(Semaphore::new(LONG_WORKS));
        let mut works = JoinSet::new();
        let mut working: HashMap<Uuid, usize> = HashMap::new();
        while !*stopped.borrow() {
            match self.db.open_tenants().await {
                Ok(tenants) => {
                    for tenant in tenants {
                        let count = visited.entry(tenant).or_default();
                        if *count < WORKERS && self.db.looks().take(tenant) {
                            *count += 1;
                            let visit = self.clone().visit(tenant, turns.clone(), stopped.clone());
                            // Told even if it panics.
                            let visit = AssertUnwindSafe(visit).catch_unwind();
                            visits.spawn(async move { (tenant, visit.await.is_ok()) });
                            // Those at work go on until there is nothing left.
                            let count = called.entry(tenant).or_default();
                            if self.caller.is_some() && *count < CALLS_OF_ONE {
                                *count += 1;
                                let call =
                                    self.clone().call(tenant, places.clone(), stopped.clone());
                                let call = AssertUnwindSafe(call).catch_unwind();
                                calls.spawn(async move { (tenant, call.await.is_ok()) });
                            }
                            let count = working.entry(tenant).or_default();
                            if *count < LONG_WORKS_OF_ONE {
                                *count += 1;
                                let work =
                                    self.clone().go_on(tenant, desks.clone(), stopped.clone());
                                let work = AssertUnwindSafe(work).catch_unwind();
                                works.spawn(async move { (tenant, work.await.is_ok()) });
                            }
                            let count = reading.entry(tenant).or_default();
                            if *count < SCRIPTS_OF_ONE {
                                *count += 1;
                                let work = self.clone().read_messages(
                                    tenant,
                                    seats.clone(),
                                    stopped.clone(),
                                );
                                let work = AssertUnwindSafe(work).catch_unwind();
                                scripts.spawn(async move { (tenant, work.await.is_ok()) });
                            } else {
                                // It may have finished just before something came.
                                self.db.looks().within(tenant, PAUSE);
                            }
                        }
                    }
                }
                Err(error) => tracing::error!(?error, "events cannot be handled"),
            }
            tokio::select! {
                _ = tokio::time::sleep(PAUSE) => {}
                _ = stopped.changed() => {}
            }
            for (tasks, counts) in [
                (&mut visits, &mut visited),
                (&mut calls, &mut called),
                (&mut scripts, &mut reading),
                (&mut works, &mut working),
            ] {
                while let Some(ended) = tasks.try_join_next() {
                    let Ok((tenant, fine)) = ended else { continue };
                    if !fine {
                        tracing::error!(%tenant, "a visit panicked");
                    }
                    counts.entry(tenant).and_modify(|count| *count -= 1);
                }
                counts.retain(|_, count| *count > 0);
            }
        }
        visits.join_all().await;
        calls.join_all().await;
        scripts.join_all().await;
        works.join_all().await;
    }

    /// Goes on with the long works of a tenant. Each part waits for its turn: the file of one
    /// does not keep that of another waiting.
    async fn go_on(self, tenant: Uuid, desks: Arc<Semaphore>, mut stopped: watch::Receiver<bool>) {
        let answers = tokio::select! {
            answer = self.db.knock(tenant) => answer.is_ok(),
            _ = stopped.wait_for(|stopped| *stopped) => false,
        };
        while answers && !*stopped.borrow() {
            let desk = desks.acquire().await.expect("never closed");
            let done = self.go_on_once(tenant).await;
            drop(desk);
            match done {
                Ok(true) => {}
                Ok(false) => break,
                Err(error) => {
                    if !matches!(error, Error::Unavailable) {
                        tracing::error!(?error, %tenant, "a long work cannot go on");
                    }
                    self.db.looks().within(tenant, REST);
                    break;
                }
            }
        }
    }

    /// Does a part of each long work of a tenant. Returns whether there was any.
    async fn go_on_once(&self, tenant: Uuid) -> Result<bool> {
        let mut one = false;
        for module in self.db.settings().modules() {
            let ctx = Context::unrestricted(tenant, format!("{SYSTEM}:{}", module.name()));
            match module.go_on(&self.db, &ctx).await? {
                CalledOut::One => one = true,
                CalledOut::Within(time) => self.db.looks().within(tenant, time),
                CalledOut::Nothing => {}
            }
        }
        Ok(one)
    }

    /// Does all that the messages received by a tenant wait for.
    async fn read_messages(
        self,
        tenant: Uuid,
        seats: Arc<Semaphore>,
        mut stopped: watch::Receiver<bool>,
    ) {
        let answers = tokio::select! {
            answer = self.db.knock(tenant) => answer.is_ok(),
            _ = stopped.wait_for(|stopped| *stopped) => false,
        };
        while answers && !*stopped.borrow() {
            let seat = seats.acquire().await.expect("never closed");
            // What a message is about comes first: nothing is done with it before.
            let done = match self.identify_next(tenant).await {
                Ok(false) => match self.check_next(tenant).await {
                    Ok(false) => self.process_next(tenant).await,
                    done => done,
                },
                done => done,
            };
            drop(seat);
            match done {
                Ok(true) => {}
                Ok(false) => break,
                Err(error) => {
                    if !matches!(error, Error::Unavailable) {
                        tracing::error!(?error, %tenant, "messages cannot be handled");
                    }
                    self.db.looks().within(tenant, REST);
                    break;
                }
            }
        }
    }

    /// Works out the identifier of one message, if one waits for it now. Returns whether
    /// there was one.
    async fn identify_next(&self, tenant: Uuid) -> Result<bool> {
        let ctx = Context::unrestricted(tenant, SYSTEM);
        match identifiers::identify_next(&self.db, &ctx).await? {
            CalledOut::One => return Ok(true),
            CalledOut::Within(time) => self.db.looks().within(tenant, time),
            CalledOut::Nothing => {}
        }
        Ok(false)
    }

    /// Checks again one message that was in error, if someone asked for one. Returns
    /// whether there was one.
    async fn check_next(&self, tenant: Uuid) -> Result<bool> {
        match replaying::check_next(&self.db, tenant).await? {
            CalledOut::One => return Ok(true),
            CalledOut::Within(time) => self.db.looks().within(tenant, time),
            CalledOut::Nothing => {}
        }
        Ok(false)
    }

    /// Does what the tenant asked for with one message, if one waits for it now. Returns
    /// whether there was one.
    async fn process_next(&self, tenant: Uuid) -> Result<bool> {
        match processing::process_next(&self.db, tenant).await? {
            CalledOut::One => return Ok(true),
            CalledOut::Within(time) => self.db.looks().within(tenant, time),
            CalledOut::Nothing => {}
        }
        Ok(false)
    }

    /// Calls all the outside services that are due for a tenant.
    async fn call(self, tenant: Uuid, places: Arc<Semaphore>, mut stopped: watch::Receiver<bool>) {
        let answers = tokio::select! {
            answer = self.db.knock(tenant) => answer.is_ok(),
            _ = stopped.wait_for(|stopped| *stopped) => false,
        };
        while answers && !*stopped.borrow() {
            let place = places.acquire().await.expect("never closed");
            let called = self.call_next(tenant).await;
            drop(place);
            match called {
                Ok(true) => {}
                Ok(false) => break,
                Err(error) => {
                    if !matches!(error, Error::Unavailable) {
                        tracing::error!(?error, %tenant, "outside services cannot be called");
                    }
                    self.db.looks().within(tenant, REST);
                    break;
                }
            }
        }
    }

    /// Calls one outside service, if one is due. Returns whether there was one.
    async fn call_next(&self, tenant: Uuid) -> Result<bool> {
        let Some(caller) = &self.caller else {
            return Ok(false);
        };
        let mut tx = self.begin(tenant).await?;
        let paused = reminders::is_paused(&mut tx).await?;
        drop(tx);
        // The end of it is noticed as anything that is saved.
        if paused {
            return Ok(false);
        }
        for module in self.db.settings().modules() {
            let ctx = Context::unrestricted(tenant, format!("{SYSTEM}:{}", module.name()));
            match module.call_out(&self.db, caller, &ctx).await? {
                CalledOut::One => return Ok(true),
                CalledOut::Within(time) => self.db.looks().within(tenant, time),
                CalledOut::Nothing => {}
            }
        }
        Ok(false)
    }

    /// Handles all that is ready for a tenant. Each event waits for its turn,
    /// so that a busy tenant does not keep the others waiting.
    async fn visit(self, tenant: Uuid, turns: Arc<Semaphore>, mut stopped: watch::Receiver<bool>) {
        // Without a turn: a database that does not answer only delays itself.
        let answers = tokio::select! {
            answer = self.db.knock(tenant) => answer.is_ok(),
            _ = stopped.wait_for(|stopped| *stopped) => false,
        };
        // Already logged, and tried again later.
        while answers && !*stopped.borrow() {
            let turn = turns.acquire().await.expect("never closed");
            let advanced = self.advance(tenant).await;
            drop(turn);
            match advanced {
                Ok(true) => {}
                Ok(false) => break,
                Err(error) => {
                    if !matches!(error, Error::Unavailable) {
                        tracing::error!(?error, %tenant, "events cannot be handled");
                    }
                    self.db.looks().within(tenant, REST);
                    break;
                }
            }
        }
    }

    /// Handles all that is ready now, everywhere, and what follows from it.
    pub async fn run_pending(&self) -> Result<()> {
        loop {
            let mut done = false;
            for tenant in self.db.open_tenants().await? {
                // The trouble of a tenant is not that of the others.
                let advanced = async {
                    Ok::<_, Error>(
                        self.advance(tenant).await?
                            || self.identify_next(tenant).await?
                            || self.check_next(tenant).await?
                            || self.process_next(tenant).await?
                            || self.go_on_once(tenant).await?
                            || self.call_next(tenant).await?,
                    )
                };
                match advanced.await {
                    Ok(advanced) => done |= advanced,
                    Err(error) => tracing::error!(?error, %tenant, "events cannot be handled"),
                }
            }
            if !done {
                return Ok(());
            }
        }
    }

    /// Handles one reminder and one event of a tenant, if there are. Returns
    /// whether something was done.
    async fn advance(&self, tenant: Uuid) -> Result<bool> {
        let mut tx = self.begin(tenant).await?;
        let fired = reminders::fire_next(&mut tx).await?;
        if fired {
            tx.commit().await?;
        } else {
            drop(tx);
        }
        let delivered = self.deliver_next(tenant).await?;
        if fired || delivered {
            return Ok(true);
        }
        if self.work_out(tenant).await? {
            return Ok(true);
        }
        self.plan(tenant).await?;
        Ok(false)
    }

    /// Lets the modules work out a part of what they have to, once everything else is
    /// done. Returns whether there was anything.
    async fn work_out(&self, tenant: Uuid) -> Result<bool> {
        for module in self.db.settings().modules() {
            let work = async || {
                let mut tx = self.begin(tenant).await?;
                // The settings are being replaced: what is worked out now is lost.
                if reminders::is_paused(&mut tx).await? || !module.work(&mut tx).await? {
                    return Ok(false);
                }
                tx.commit().await?;
                Ok::<_, Error>(true)
            };
            if numbers::again(&self.db, tenant, work).await? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Nothing is ready: notes when something will be.
    async fn plan(&self, tenant: Uuid) -> Result<()> {
        let mut tx = self.begin(tenant).await?;
        let ready = reminders::READY;
        let seconds: Option<f64> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT extract(epoch FROM least(
                 (SELECT min(due_at) FROM kernel.reminders WHERE {ready}),
                 (SELECT min(d.next_attempt_at) FROM kernel.deliveries d WHERE {FIRST})
             ) - now())::float8"
        )))
        .bind(self.listener_names())
        .fetch_one(tx.conn())
        .await?;
        if let Some(seconds) = seconds {
            let wait = Duration::try_from_secs_f64(seconds).unwrap_or_default();
            self.db.looks().within(tenant, wait);
        }
        Ok(())
    }

    fn listener_names(&self) -> Vec<&'static str> {
        self.listeners.iter().map(|l| l.name()).collect()
    }

    async fn begin(&self, tenant_id: Uuid) -> Result<TenantTx> {
        let context = Context::unrestricted(tenant_id, SYSTEM);
        self.db.begin(&context, Permission::Admin).await
    }

    /// Handles one event. Returns whether there was one.
    async fn deliver_next(&self, tenant_id: Uuid) -> Result<bool> {
        numbers::again(&self.db, tenant_id, || self.deliver_one(tenant_id)).await
    }

    async fn deliver_one(&self, tenant_id: Uuid) -> Result<bool> {
        let mut tx = self.begin(tenant_id).await?;
        // The lock keeps the other workers away until the end of the
        // transaction.
        let next: Option<Delivery> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT d.id, d.listener, d.event_id, d.attempts, d.approved, e.uid, e.kind, e.depth
             FROM kernel.deliveries d JOIN kernel.events e ON e.id = d.event_id
             WHERE {FIRST} AND d.next_attempt_at <= now()
             ORDER BY d.event_id LIMIT 1 FOR UPDATE OF d SKIP LOCKED"
        )))
        .bind(self.listener_names())
        .fetch_optional(tx.conn())
        .await?;
        let Some(delivery) = next else {
            return Ok(false);
        };
        // Meanwhile, another worker can take care of another object.
        self.db.looks().now(tenant_id);
        let listener = self
            .listeners
            .iter()
            .find(|l| l.name() == delivery.listener);
        let Some(listener) = listener else {
            return Ok(false);
        };
        if delivery.depth > MAX_CHAIN && !delivery.approved {
            let max = MAX_CHAIN;
            let error = Error::conflict(Reason::ChainTooLong { max });
            fail(&mut tx, &delivery, error, None).await?;
            tx.commit().await?;
            return Ok(true);
        }

        sqlx::query(
            "SELECT set_config('app.actor', $1, true), set_config('app.cause_id', $2, true),
                    set_config('statement_timeout', $3, true)",
        )
        .bind(format!("{SYSTEM}:{}", listener.name()))
        .bind(delivery.uid.to_string())
        .bind(STATEMENT_TIMEOUT)
        .execute(tx.conn())
        .await?;
        // A failure undoes what was done, not the lock.
        run(&mut tx, "SAVEPOINT handling").await?;
        let handled = AssertUnwindSafe(self.handle(&mut tx, listener.as_ref(), &delivery))
            .catch_unwind()
            .await
            .unwrap_or_else(|_| Err(Error::Internal("the listener panicked".to_owned())));
        match handled {
            Ok(()) => {
                sqlx::query("DELETE FROM kernel.deliveries WHERE id = $1")
                    .bind(delivery.id)
                    .execute(tx.conn())
                    .await?;
            }
            Err(error) => {
                run(&mut tx, "ROLLBACK TO SAVEPOINT handling").await?;
                fail(&mut tx, &delivery, error, retry_in(delivery.attempts)).await?;
            }
        }
        tx.commit().await?;
        Ok(true)
    }

    async fn handle(
        &self,
        tx: &mut TenantTx,
        listener: &dyn Listener,
        delivery: &Delivery,
    ) -> Result<()> {
        // With what the tenant linked to the object.
        let catalogue = self.catalogue.of(tx).await?;
        let event = occurrence::read(tx, &catalogue, delivery.event_id).await?;
        listener.handle(tx, &event).await?;
        // What is only checked at the end must fail now, while it can be undone.
        run(tx, "SET CONSTRAINTS ALL IMMEDIATE").await
    }
}

async fn run(tx: &mut TenantTx, command: &'static str) -> Result<()> {
    sqlx::query(command).execute(tx.conn()).await?;
    Ok(())
}

/// Notes a failure. Without `retry_in`, the event is set aside.
async fn fail(
    tx: &mut TenantTx,
    delivery: &Delivery,
    error: Error,
    retry_in: Option<i32>,
) -> Result<()> {
    let Delivery { uid, kind, .. } = delivery;
    let listener = &delivery.listener;
    tracing::warn!(?error, %uid, kind, listener, retry_in, "event not handled");
    sqlx::query(
        "UPDATE kernel.deliveries SET attempts = attempts + 1, error = $2,
             next_attempt_at = now() + make_interval(secs => COALESCE($3, 0)),
             set_aside_at = CASE WHEN $3 IS NULL THEN now() END
         WHERE id = $1",
    )
    .bind(delivery.id)
    .bind(serde_json::to_value(error.describe().1)?)
    .bind(retry_in)
    .execute(tx.conn())
    .await?;
    Ok(())
}

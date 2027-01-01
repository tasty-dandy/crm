//! How many calls each connection may make in a minute: a program that gets carried away
//! must not slow the CRM down.
//!
//! The calls are counted in the memory of each program, so that they write nothing. Those
//! that are refused are written by batches, for the people who look at the connection.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::extract::State;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::access::begin_reading;
use super::access_profiles::MANAGE_CONNECTIONS;
use super::connections::{TODAY, by_themselves};
use super::{Context, objects};
use crate::http::Json;
use crate::{Db, Error, Reason, Result, TenantTx, events};

const MINUTE: Duration = Duration::from_secs(60);
/// For a tenant that chose nothing.
const USUAL: u32 = 120;
/// What is refused is written at once, then no more often than this.
const TELLING: Duration = Duration::from_secs(5);
/// Above this, those that are over are forgotten.
const MANY: usize = 1_000;

/// From the first call of a connection to the end of its minute.
#[derive(Clone, Copy)]
struct Window {
    start: Instant,
    /// That of its start: another one waits for the next minute.
    limit: u32,
    calls: u32,
}

impl Window {
    /// What is left of it, if it still lasts.
    fn left(&self, now: Instant) -> Option<Duration> {
        let left = MINUTE.checked_sub(now.saturating_duration_since(self.start))?;
        (!left.is_zero()).then_some(left)
    }
}

pub(crate) struct Calls {
    /// Most that a tenant may choose.
    most: u32,
    windows: Mutex<HashMap<Uuid, Window>>,
    /// Refused and not written yet, for the connections that someone is writing about.
    refused: Mutex<HashMap<Uuid, u32>>,
}

impl Calls {
    pub(crate) fn new(most: u32) -> Self {
        Self {
            most: most.max(1),
            windows: Mutex::default(),
            refused: Mutex::default(),
        }
    }

    /// The limit of a tenant, from what it chose.
    fn limit(&self, chosen: Option<i32>) -> u32 {
        let chosen = chosen.and_then(|chosen| u32::try_from(chosen).ok());
        chosen.unwrap_or(USUAL).clamp(1, self.most)
    }

    /// How long a connection still has to wait, if it does.
    fn wait(&self, connection: Uuid, now: Instant) -> Option<Duration> {
        let windows = self.windows.lock().expect("never poisoned");
        let full = windows.get(&connection)?;
        let full = Some(full).filter(|window| window.calls >= window.limit)?;
        full.left(now)
    }

    /// Counts a call, or tells how long to wait.
    fn take(
        &self,
        connection: Uuid,
        limit: u32,
        now: Instant,
    ) -> std::result::Result<(), Duration> {
        let mut windows = self.windows.lock().expect("never poisoned");
        if windows.len() > MANY {
            windows.retain(|_, window| window.left(now).is_some());
        }
        let window = windows.entry(connection).or_insert(Window {
            start: now,
            limit,
            calls: 0,
        });
        let Some(left) = window.left(now) else {
            *window = Window {
                start: now,
                limit,
                calls: 1,
            };
            return Ok(());
        };
        if window.calls >= window.limit {
            return Err(left);
        }
        window.calls += 1;
        Ok(())
    }

    /// Counts a refusal. Whether someone has to start writing about this connection.
    fn refuse(&self, connection: Uuid) -> bool {
        let mut refused = self.refused.lock().expect("never poisoned");
        let count = refused.get_mut(&connection);
        let is_first = count.is_none();
        match count {
            Some(count) => *count = count.saturating_add(1),
            None => {
                refused.insert(connection, 1);
            }
        }
        is_first
    }

    /// How many were refused since the last time. Nothing more to write without any.
    fn refused(&self, connection: Uuid) -> Option<u32> {
        let mut refused = self.refused.lock().expect("never poisoned");
        let count = std::mem::take(refused.get_mut(&connection)?);
        if count == 0 {
            refused.remove(&connection);
            return None;
        }
        Some(count)
    }
}

/// What `kernel.api_limit` has, for a query.
pub(super) const CHOSEN: &str = "(SELECT calls_per_minute FROM kernel.api_limit)";

/// Refuses a connection that has to wait, before anything is read for it.
pub(super) fn check(db: &Db, tenant: Uuid, connection: Uuid) -> Result<()> {
    let wait = db.calls().wait(connection, Instant::now());
    wait.map_or(Ok(()), |left| Err(refuse(db, tenant, connection, left)))
}

/// Counts a call of a connection. `chosen`: the limit of its tenant, see [`CHOSEN`].
pub(super) fn count(db: &Db, tenant: Uuid, connection: Uuid, chosen: Option<i32>) -> Result<()> {
    let calls = db.calls();
    calls
        .take(connection, calls.limit(chosen), Instant::now())
        .map_err(|left| refuse(db, tenant, connection, left))
}

fn refuse(db: &Db, tenant: Uuid, connection: Uuid, left: Duration) -> Error {
    if db.calls().refuse(connection) {
        // Apart: whoever is refused does not wait for it.
        tokio::spawn(tell(db.clone(), tenant, connection));
    }
    Error::TooManyCalls(left)
}

/// Writes the refusals of a connection, for as long as there are some.
async fn tell(db: Db, tenant: Uuid, connection: Uuid) {
    while let Some(count) = db.calls().refused(connection) {
        if let Err(error) = write(&db, tenant, connection, count).await {
            tracing::warn!(%error, tenant_id = %tenant, "refused calls were not noted");
        }
        tokio::time::sleep(TELLING).await;
    }
}

async fn write(db: &Db, tenant: Uuid, connection: Uuid, count: u32) -> Result<()> {
    let mut tx = begin_reading(db, tenant).await?;
    let left = db.calls().wait(connection, Instant::now());
    let query = format!(
        "INSERT INTO kernel.connection_refusals AS r (connection_id, day, count, last_at, until)
         VALUES ($1, {TODAY}, $2, now(), now() + make_interval(secs => $3))
         ON CONFLICT (connection_id) DO UPDATE
         SET day = EXCLUDED.day, last_at = EXCLUDED.last_at, until = EXCLUDED.until,
             count = EXCLUDED.count + CASE WHEN r.day = EXCLUDED.day THEN r.count ELSE 0 END"
    );
    sqlx::query(sqlx::AssertSqlSafe(query))
        .bind(connection)
        .bind(i64::from(count))
        .bind(left.unwrap_or_default().as_secs_f64())
        .execute(tx.conn())
        .await?;
    tx.commit().await
}

/// The same for each connection of the tenant.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct ApiLimit {
    calls_per_minute: u32,
    /// Most that can be chosen, for the whole CRM.
    most: u32,
}

#[derive(Deserialize, TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
pub(super) struct ApiLimitInput {
    /// Refused without one, as any that is out of range.
    #[ts(type = "number | null")]
    calls_per_minute: Option<i64>,
}

pub(super) async fn limit(State(db): State<Db>, ctx: Context) -> Result<Json<ApiLimit>> {
    by_themselves(&ctx)?;
    let mut tx = db.begin(&ctx, MANAGE_CONNECTIONS).await?;
    let chosen = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT {CHOSEN}")))
        .fetch_one(tx.conn())
        .await?;
    Ok(Json(ApiLimit {
        calls_per_minute: db.calls().limit(chosen),
        most: db.calls().most,
    }))
}

/// Applies from the next minute of each connection, even where the settings are locked.
pub(super) async fn set_limit(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<ApiLimitInput>,
) -> Result<Json<ApiLimit>> {
    by_themselves(&ctx)?;
    let mut tx = db.begin(&ctx, MANAGE_CONNECTIONS).await?;
    let most = db.calls().most;
    let asked = input.calls_per_minute.and_then(|asked| {
        let asked = u32::try_from(asked).ok();
        asked.filter(|asked| (1..=most).contains(asked))
    });
    let asked = asked.ok_or_else(|| {
        let max = i64::from(most);
        Error::invalid(Reason::OutOfRange { min: 1, max }).on("calls_per_minute")
    })?;
    save(&mut tx, i32::try_from(asked).unwrap_or(i32::MAX)).await?;
    tx.commit().await?;
    Ok(Json(ApiLimit {
        calls_per_minute: asked,
        most,
    }))
}

async fn save(tx: &mut TenantTx, limit: i32) -> Result<()> {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO kernel.api_limit (calls_per_minute) VALUES ($1)
         ON CONFLICT (only_row) DO UPDATE SET calls_per_minute = EXCLUDED.calls_per_minute
         RETURNING id",
    )
    .bind(limit)
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, objects::API_LIMIT_UPDATED, id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: Uuid = Uuid::from_u128(1);
    const OTHER: Uuid = Uuid::from_u128(2);

    #[test]
    fn each_connection_waits_for_its_own_minute() {
        let calls = Calls::new(1_000);
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        for _ in 0..3 {
            assert_eq!(calls.take(ONE, 3, after(10)), Ok(()));
        }
        assert_eq!(calls.wait(OTHER, after(20)), None);
        let left = Duration::from_secs(50);
        assert_eq!(calls.take(ONE, 3, after(20)), Err(left));
        assert_eq!(calls.wait(ONE, after(20)), Some(left));
        assert_eq!(calls.take(OTHER, 3, after(20)), Ok(()));
        // Waiting is enough.
        assert_eq!(calls.wait(ONE, after(70)), None);
        assert_eq!(calls.take(ONE, 3, after(70)), Ok(()));
    }

    #[test]
    fn another_limit_waits_for_the_next_minute() {
        let calls = Calls::new(1_000);
        let start = Instant::now();
        for limit in [2, 1] {
            assert_eq!(calls.take(ONE, limit, start), Ok(()));
        }
        assert!(calls.take(ONE, 1, start).is_err());
        let next = start + MINUTE;
        assert_eq!(calls.take(ONE, 1, next), Ok(()));
        assert!(calls.take(ONE, 1, next).is_err());
    }

    #[test]
    fn a_tenant_never_goes_beyond_what_the_program_allows() {
        assert_eq!(Calls::new(600).limit(None), 120);
        assert_eq!(Calls::new(600).limit(Some(300)), 300);
        assert_eq!(Calls::new(600).limit(Some(900)), 600);
        assert_eq!(Calls::new(50).limit(None), 50);
    }

    #[test]
    fn refusals_are_written_together() {
        let calls = Calls::new(1);
        assert!(calls.refuse(ONE));
        assert!(!calls.refuse(ONE) && calls.refuse(OTHER));
        assert_eq!(calls.refused(ONE), Some(2));
        assert!(!calls.refuse(ONE));
        assert_eq!(calls.refused(ONE), Some(1));
        assert_eq!(calls.refused(ONE), None);
        // Someone has to start again.
        assert!(calls.refuse(ONE));
    }
}

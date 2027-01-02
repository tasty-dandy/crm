//! The Snowflake account that a production has its data sent to. What is sent, and how, is for
//! the module that has the data for reports. Here is what an environment has of its own for it:
//! where it is, the key that opens it, and how it goes.
//!
//! The key is made here and never leaves: it is encrypted in the system database. Snowflake
//! only knows its public half.

use axum::http::{Request, Response};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{Postgres, Transaction};
use ts_rs::TS;
use uuid::Uuid;

use crate::db::SystemTx;
use crate::environments::{
    SNOWFLAKE_LINKED, SNOWFLAKE_UNLINKED, SNOWFLAKE_UPDATED, check_production,
};
use crate::services::{Caller, Secret, ServiceFailure};
use crate::{Context, Db, Error, Permission, Reason, Result, events, timezone};

/// Where the data go, and who the CRM is there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "SnowflakePlace")]
pub struct Place {
    pub account: String,
    pub username: String,
    pub role: String,
    pub warehouse: String,
    pub database: String,
    pub schema: String,
}

/// What was sent the last time that it went well.
#[derive(Clone, Copy, Debug, Serialize, TS)]
#[ts(export, rename = "SnowflakeSent")]
pub struct Sent {
    pub at: DateTime<Utc>,
    pub tables: i32,
    #[ts(type = "number")]
    pub rows: i64,
}

#[derive(Debug)]
pub struct Link {
    pub place: Place,
    pub hour: i16,
    pub timezone: String,
    pub public_key: String,
    /// A try went well.
    pub ready: bool,
    /// Data are being sent, or will be in a moment.
    pub sending: bool,
    pub sent: Option<Sent>,
    /// Why the last time did not go well, and when it was.
    pub failure: Option<(Value, DateTime<Utc>)>,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    #[sqlx(flatten)]
    place: Place,
    hour: i16,
    timezone: String,
    public_key: String,
    ready_at: Option<DateTime<Utc>>,
    asked_at: Option<DateTime<Utc>>,
    tried_at: Option<DateTime<Utc>>,
    sent_at: Option<DateTime<Utc>>,
    sent_tables: Option<i32>,
    sent_rows: Option<i64>,
    failure: Option<Json<Value>>,
    tables: Vec<String>,
}

const ROWS: &str = "SELECT l.id, l.account, l.username, l.role, l.warehouse, l.database,
        l.schema, l.hour, l.timezone, l.public_key, s.ready_at, s.asked_at, s.tried_at,
        s.sent_at, s.sent_tables, s.sent_rows, s.failure, s.tables
    FROM system.snowflake l JOIN system.snowflake_states s ON s.link_id = l.id";

async fn row(tx: &mut SystemTx) -> Result<Option<Row>> {
    Ok(sqlx::query_as(ROWS).fetch_optional(tx.conn()).await?)
}

/// A person who administers the company decides it, for a production: what is there goes out
/// of the CRM. Tells why not.
pub async fn check(db: &Db, ctx: &Context) -> Result<()> {
    ctx.require(Permission::Admin)?;
    if ctx.is_program() {
        return Err(Error::forbidden(Reason::OnlyPeople));
    }
    check_production(db, ctx.tenant_id()).await
}

const ALONE: &str =
    "SELECT pg_try_advisory_xact_lock(hashtextextended('system.snowflake:' || $1::text, 0))";

/// What an administrator sees.
pub async fn link(db: &Db, ctx: &Context) -> Result<Option<Link>> {
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    let Some(row) = row(&mut tx).await? else {
        return Ok(None);
    };
    // Given back at once: whoever sends comes again within a minute.
    let free: bool = sqlx::query_scalar(ALONE)
        .bind(tx.tenant_id())
        .fetch_one(tx.conn())
        .await?;
    let sent = match (row.sent_at, row.sent_tables, row.sent_rows) {
        (Some(at), Some(tables), Some(rows)) => Some(Sent { at, tables, rows }),
        _ => None,
    };
    Ok(Some(Link {
        place: row.place,
        hour: row.hour,
        timezone: row.timezone,
        public_key: row.public_key,
        ready: row.ready_at.is_some(),
        sending: !free || row.asked_at.is_some(),
        sent,
        failure: row.failure.map(|failure| failure.0).zip(row.tried_at),
    }))
}

/// A new pair of keys: the secret one, then the one that Snowflake is given.
pub struct Keys {
    pub private: Secret,
    pub public: String,
}

/// Links it, or changes it. Another place has to be tried before anything is sent there.
/// `keys` are only for a new link: afterwards, they stay.
pub async fn save(
    db: &Db,
    ctx: &Context,
    place: &Place,
    hour: i16,
    timezone: &str,
    keys: Option<Keys>,
) -> Result<()> {
    check(db, ctx).await?;
    timezone::named(timezone).map_err(|error| error.on("timezone"))?;
    if !(0..24).contains(&hour) {
        return Err(Error::invalid(Reason::OutOfRange { min: 0, max: 23 }).on("hour"));
    }
    let secret_key = db.secret_key()?;
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    let known = row(&mut tx).await?;
    let (id, event) = match &known {
        Some(row) => (row.id, SNOWFLAKE_UPDATED),
        None => (Uuid::now_v7(), SNOWFLAKE_LINKED),
    };
    if let Some(row) = &known {
        if row.place == *place && row.hour == hour && row.timezone == timezone {
            return Ok(());
        }
        sqlx::query(
            "UPDATE system.snowflake SET account = $2, username = $3, role = $4, warehouse = $5,
                 database = $6, schema = $7, hour = $8, timezone = $9 WHERE id = $1",
        )
        .bind(id)
        .bind(&place.account)
        .bind(&place.username)
        .bind(&place.role)
        .bind(&place.warehouse)
        .bind(&place.database)
        .bind(&place.schema)
        .bind(hour)
        .bind(timezone)
        .execute(tx.conn())
        .await?;
        if row.place != *place {
            let there = |place: &Place| {
                let Place {
                    account,
                    database,
                    schema,
                    ..
                } = place.clone();
                (account, database, schema)
            };
            // What is somewhere else stays there: nothing is taken away from it any more.
            let moved = there(&row.place) != there(place);
            sqlx::query(
                "UPDATE system.snowflake_states
                 SET ready_at = NULL, asked_at = NULL, failure = NULL,
                     tables = CASE WHEN $2 THEN '{}' ELSE tables END
                 WHERE link_id = $1",
            )
            .bind(id)
            .bind(moved)
            .execute(tx.conn())
            .await?;
        }
    } else {
        let keys = keys.ok_or_else(|| Error::Internal("a new link has no keys".to_owned()))?;
        sqlx::query(
            "INSERT INTO system.snowflake (id, account, username, role, warehouse, database,
                 schema, hour, timezone, public_key)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        )
        .bind(id)
        .bind(&place.account)
        .bind(&place.username)
        .bind(&place.role)
        .bind(&place.warehouse)
        .bind(&place.database)
        .bind(&place.schema)
        .bind(hour)
        .bind(timezone)
        .bind(&keys.public)
        .execute(tx.conn())
        .await?;
        sqlx::query("INSERT INTO system.snowflake_keys (link_id, private_key) VALUES ($1, $2)")
            .bind(id)
            .bind(secret_key.encrypt(id, keys.private.reveal())?)
            .execute(tx.conn())
            .await?;
        sqlx::query("INSERT INTO system.snowflake_states (link_id) VALUES ($1)")
            .bind(id)
            .execute(tx.conn())
            .await?;
    }
    events::record_system(&mut tx, event, id).await?;
    tx.commit().await
}

/// Nothing is sent any more, and the key is forgotten. What is there stays there.
pub async fn unlink(db: &Db, ctx: &Context) -> Result<()> {
    check(db, ctx).await?;
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    let gone: Option<Uuid> = sqlx::query_scalar("DELETE FROM system.snowflake RETURNING id")
        .fetch_optional(tx.conn())
        .await?;
    if let Some(id) = gone {
        events::record_system(&mut tx, SNOWFLAKE_UNLINKED, id).await?;
    }
    tx.commit().await
}

/// How to enter it.
pub struct Login {
    id: Uuid,
    pub place: Place,
    pub private_key: Secret,
}

async fn open(db: &Db, tx: &mut SystemTx, row: &Row) -> Result<Login> {
    let key: Vec<u8> =
        sqlx::query_scalar("SELECT private_key FROM system.snowflake_keys WHERE link_id = $1")
            .bind(row.id)
            .fetch_one(tx.conn())
            .await?;
    Ok(Login {
        id: row.id,
        place: row.place.clone(),
        private_key: Secret::stored(db.secret_key()?.decrypt(row.id, &key)?),
    })
}

pub async fn login(db: &Db, ctx: &Context) -> Result<Login> {
    check(db, ctx).await?;
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    let row = row(&mut tx).await?.ok_or(Error::NotFound)?;
    open(db, &mut tx, &row).await
}

/// A try went well: data are sent from now on. Nothing is said of a place that was changed
/// since.
pub async fn ready(db: &Db, ctx: &Context, login: &Login) -> Result<()> {
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    if row(&mut tx)
        .await?
        .is_some_and(|row| row.id == login.id && row.place == login.place)
    {
        sqlx::query(
            "UPDATE system.snowflake_states
             SET ready_at = COALESCE(ready_at, now()), failure = NULL WHERE link_id = $1",
        )
        .bind(login.id)
        .execute(tx.conn())
        .await?;
    }
    tx.commit().await
}

/// Has the data sent without waiting for the night. `false` if no try went well.
pub async fn ask(db: &Db, ctx: &Context) -> Result<bool> {
    check(db, ctx).await?;
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    let asked = sqlx::query(
        "UPDATE system.snowflake_states SET asked_at = now() WHERE ready_at IS NOT NULL",
    )
    .execute(tx.conn())
    .await?;
    tx.commit().await?;
    Ok(asked.rows_affected() > 0)
}

#[derive(sqlx::FromRow)]
struct Waiting {
    tenant_id: Uuid,
    hour: i16,
    timezone: String,
    ready_at: DateTime<Utc>,
    asked_at: Option<DateTime<Utc>>,
    tried_at: Option<DateTime<Utc>>,
    sent_at: Option<DateTime<Utc>>,
}

impl Waiting {
    /// Since its hour came, nothing was sent. After a failure, another try each hour.
    fn is_due(&self, now: DateTime<Utc>) -> Result<bool> {
        if self.asked_at.is_some() {
            return Ok(true);
        }
        let due = timezone::last_due(now, timezone::named(&self.timezone)?, self.hour);
        let done = self.sent_at.max(Some(self.ready_at));
        let lately = now - chrono::Duration::hours(1);
        Ok(done < Some(due) && self.tried_at.is_none_or(|at| at < due || at < lately))
    }
}

/// The productions whose data are to be sent by now.
pub async fn due(db: &Db) -> Result<Vec<Uuid>> {
    let mut tx = db.system().begin().await?;
    sqlx::query("SELECT set_config('app.looks_after_snowflake', 'on', true)")
        .execute(&mut *tx)
        .await?;
    let waiting: Vec<Waiting> = sqlx::query_as(
        "SELECT l.tenant_id, l.hour, l.timezone, s.ready_at, s.asked_at, s.tried_at, s.sent_at
         FROM system.snowflake l JOIN system.snowflake_states s ON s.link_id = l.id
         JOIN system.tenants t ON t.id = l.tenant_id
         WHERE s.ready_at IS NOT NULL AND t.state = 'open' AND t.production_id IS NULL
             -- Nothing is read there until the version is in place.
             AND NOT EXISTS (SELECT FROM system.running_updates r WHERE r.tenant_id = t.id)
         ORDER BY s.sent_at NULLS FIRST, l.tenant_id",
    )
    .fetch_all(&mut *tx)
    .await?;
    let now = Utc::now();
    let mut due = Vec::new();
    for one in waiting {
        if one.is_due(now)? {
            due.push(one.tenant_id);
        }
    }
    Ok(due)
}

/// The time to send the data of a company. Nobody else does it meanwhile.
pub struct Turn {
    /// Holds the lock.
    alone: Transaction<'static, Postgres>,
    /// To read all the data.
    pub ctx: Context,
    asked_at: Option<DateTime<Utc>>,
    pub login: Login,
    /// The tables that may be there.
    pub tables: Vec<String>,
}

/// `None` if someone else is at it, or if there is nothing to do any more.
pub async fn take_turn(db: &Db, tenant: Uuid) -> Result<Option<Turn>> {
    let ctx = Context::unrestricted(tenant, "system:snowflake");
    let mut alone = db.system().begin().await?;
    let free: bool = sqlx::query_scalar(ALONE)
        .bind(tenant)
        .fetch_one(&mut *alone)
        .await?;
    // Looked at again once alone: it may just have been done.
    if !free || !due(db).await?.contains(&tenant) {
        return Ok(None);
    }
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let Some(row) = row(&mut tx).await? else {
        return Ok(None);
    };
    Ok(Some(Turn {
        alone,
        ctx,
        asked_at: row.asked_at,
        login: open(db, &mut tx, &row).await?,
        tables: row.tables,
    }))
}

impl Turn {
    /// Before they are made: none is forgotten there, whatever happens.
    pub async fn will_have(&self, db: &Db, tables: &[String]) -> Result<()> {
        let mut tx = db.begin_system(&self.ctx, Permission::Admin).await?;
        sqlx::query("UPDATE system.snowflake_states SET tables = $2 WHERE link_id = $1")
            .bind(self.login.id)
            .bind(tables)
            .execute(tx.conn())
            .await?;
        tx.commit().await
    }

    /// `done`: how many tables and rows went, or why not. `tables`: those that are there.
    pub async fn end(
        self,
        db: &Db,
        done: std::result::Result<(i32, i64), Value>,
        tables: Option<&[String]>,
    ) -> Result<()> {
        let mut tx = db.begin_system(&self.ctx, Permission::Admin).await?;
        // One who asked in the meantime is heard too.
        let heard = "tried_at = now(),
            asked_at = CASE WHEN asked_at IS DISTINCT FROM $2 THEN asked_at END";
        let query = match done {
            Ok(_) => format!(
                "UPDATE system.snowflake_states SET {heard}, sent_at = now(), sent_tables = $3,
                     sent_rows = $4, failure = NULL, tables = COALESCE($5, tables)
                 WHERE link_id = $1"
            ),
            Err(_) => format!(
                "UPDATE system.snowflake_states SET {heard}, failure = $3 WHERE link_id = $1"
            ),
        };
        let query = sqlx::query(sqlx::AssertSqlSafe(query))
            .bind(self.login.id)
            .bind(self.asked_at);
        let query = match done {
            Ok((count, rows)) => query.bind(count).bind(rows).bind(tables),
            Err(failure) => query.bind(Json(failure)),
        };
        query.execute(tx.conn()).await?;
        tx.commit().await?;
        self.alone.rollback().await?;
        Ok(())
    }
}

/// The way there. Any answer is given back: a refusal tells why.
pub async fn call(
    caller: &Caller,
    request: Request<Vec<u8>>,
) -> std::result::Result<Response<Vec<u8>>, ServiceFailure> {
    caller.ask_patiently(request).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_go_once_a_night_and_again_an_hour_after_a_failure() {
        let at = |text: &str| text.parse::<DateTime<Utc>>().unwrap();
        // Three o'clock there is two o'clock here.
        let waiting = |ready: &str, sent: Option<&str>, tried: Option<&str>, asked: bool| Waiting {
            tenant_id: Uuid::nil(),
            hour: 3,
            timezone: "Europe/Paris".to_owned(),
            ready_at: at(ready),
            asked_at: asked.then(|| at(ready)),
            tried_at: tried.map(at),
            sent_at: sent.map(at),
        };
        let now = at("2027-01-05T02:30:00Z");
        let due = |one: Waiting| one.is_due(now).unwrap();
        let old = "2027-01-01T10:00:00Z";
        assert!(due(waiting(old, None, None, false)));
        // Linked after the hour: it waits for the next night.
        assert!(!due(waiting("2027-01-05T02:10:00Z", None, None, false)));
        let (before, after) = ("2027-01-04T02:01:00Z", "2027-01-05T02:01:00Z");
        assert!(due(waiting(old, Some(before), Some(before), false)));
        assert!(!due(waiting(old, Some(after), Some(after), false)));
        assert!(!due(waiting(old, Some(before), Some(after), false)));
        assert!(due(waiting(old, Some(after), Some(after), true)));
        let later = waiting(old, Some(before), Some(after), false);
        assert!(later.is_due(at("2027-01-05T03:02:00Z")).unwrap());
    }
}

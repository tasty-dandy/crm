//! What becomes of each record with a rule: when its event leaves, or why it does not.
//!
//! - Everything is worked out again from what the record is now, so doing it twice changes
//!   nothing: see `Work::again`.
//! - An event about a record only looks at this one. The records that were there before a
//!   rule, or before it changed, are looked at once, in the background: see `fill`.
//! - One at a time in the database of a tenant, whoever does it: see `lock`.

use std::collections::HashMap;
use std::sync::Arc;

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use chrono_tz::Tz;
use crm_guards::{Catalogue, Subject};
use crm_kernel::culture::Names;
use crm_kernel::events::{self, BoxFuture, Due, Listener, Occurrence, Planned};
use crm_kernel::timezone::{self, Located};
use crm_kernel::{Error, Result, TenantTx};
use crm_presets::Fill;
use crm_schemas::Sending;
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::choices::{self, source};
use crate::rule::{Found, Known, Leaving, Outcome, Rule, State, outcome};
use crate::store::COLUMNS;

const FOLLOWING: &str = "agenda.dates";

/// Records looked at in one transaction, in the background.
const BATCH: i64 = 200;

pub fn listeners() -> Vec<Arc<dyn Listener>> {
    vec![Arc::new(Following)]
}

struct Following;

impl Listener for Following {
    fn name(&self) -> &'static str {
        FOLLOWING
    }

    fn names(&self) -> Names {
        Names::new(
            "Évènements à une date",
            "Events at a date",
            "Eventos en una fecha",
            "Ereignisse an einem Datum",
            "Eventi a una data",
        )
    }

    fn events(&self) -> Vec<&'static str> {
        Vec::new()
    }

    fn chosen_by(&self) -> Option<&'static str> {
        Some("agenda.wants")
    }

    fn handle<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        event: &'a Occurrence,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(happened(tx, event))
    }
}

/// Until the end of the transaction, nothing else works out departures: whoever read a
/// record first does not write last.
async fn lock(tx: &mut TenantTx) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('agenda.departures', 0))")
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Something happened to a record with a date, or to one that tells a time zone.
async fn happened(tx: &mut TenantTx, event: &Occurrence) -> Result<()> {
    let Some(id) = event.object_id else {
        return Ok(());
    };
    lock(tx).await?;
    let object = event.object_type.as_str();
    let rules: Vec<Rule> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM agenda.rules r
         WHERE agenda.is_live(module, object) AND $1 IN (object, timezone_of) ORDER BY id"
    )))
    .bind(object)
    .fetch_all(tx.conn())
    .await?;
    if rules.is_empty() {
        return Ok(());
    }
    let catalogue = Catalogue::load(tx).await?;
    let company = timezone::of_company(tx).await?;
    for rule in &rules {
        let Some(work) = Work::new(tx, &catalogue, rule, company) else {
            continue;
        };
        if rule.object == object {
            let because = match event.changed.contains(&rule.field) {
                true => Because::Typed,
                false => Because::Moved,
            };
            work.again(tx, &[id], because).await?;
        }
        if rule.timezone_of.as_deref() == Some(object) && rule.timezone_link.is_some() {
            let moved = work.moved_with(tx, id).await?;
            work.again(tx, &moved, Because::Moved).await?;
        }
    }
    Ok(())
}

/// Looks at a few records that were there before a rule or before it changed. Returns
/// whether there was anything to do.
pub async fn fill(tx: &mut TenantTx) -> Result<bool> {
    let next = "SELECT r.id FROM agenda.rules r LEFT JOIN agenda.fills f ON f.rule_id = r.id
                WHERE f.rule_id IS NULL OR NOT f.done OR f.basis <> agenda.basis(r)
                ORDER BY r.id LIMIT 1";
    let waits: Option<Uuid> = sqlx::query_scalar(next).fetch_optional(tx.conn()).await?;
    if waits.is_none() {
        return Ok(false);
    }
    // Someone else does it: another CRM, or an event being handled.
    let free: bool = sqlx::query_scalar(
        "SELECT pg_try_advisory_xact_lock(hashtextextended('agenda.departures', 0))",
    )
    .fetch_one(tx.conn())
    .await?;
    // What there was to do may have changed before the lock.
    let id: Option<Uuid> = match free {
        true => sqlx::query_scalar(next).fetch_optional(tx.conn()).await?,
        false => None,
    };
    let Some(id) = id else {
        return Ok(false);
    };
    // Starts again if the rule changed.
    let started: Option<(Option<Uuid>, bool)> = sqlx::query_as(
        "INSERT INTO agenda.fills AS f (rule_id, basis, done)
         SELECT r.id, agenda.basis(r), false FROM agenda.rules r WHERE r.id = $1
         ON CONFLICT (rule_id) DO UPDATE
             SET basis = EXCLUDED.basis, done = false,
                 after = CASE WHEN f.basis = EXCLUDED.basis THEN f.after END
         RETURNING after, (SELECT agenda.is_live(r.module, r.object)
                           FROM agenda.rules r WHERE r.id = $1)",
    )
    .bind(id)
    .fetch_optional(tx.conn())
    .await?;
    let Some((after, live)) = started else {
        return Ok(true);
    };
    let sql = format!("SELECT {COLUMNS} FROM agenda.rules r WHERE id = $1");
    let rule: Rule = sqlx::query_as(AssertSqlSafe(sql))
        .bind(id)
        .fetch_one(tx.conn())
        .await?;
    let catalogue = Catalogue::load(tx).await?;
    let company = timezone::of_company(tx).await?;
    let work = match live {
        true => Work::new(tx, &catalogue, &rule, company),
        false => None,
    };
    let Some(work) = work else {
        // Archived, or it lost what it is about: what already left stays known.
        sqlx::query(
            "DELETE FROM agenda.departures WHERE rule_id = $1 AND state IN ('planned', 'past')",
        )
        .bind(id)
        .execute(tx.conn())
        .await?;
        return finish(tx, id, None, true).await;
    };
    let records: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT r.id FROM {table} r
         WHERE ($1::uuid IS NULL OR r.id > $1)
             AND (r.\"{date}\" IS NOT NULL
                  OR EXISTS (SELECT FROM agenda.departures d
                             WHERE d.rule_id = $2 AND d.object_id = r.id))
         ORDER BY r.id LIMIT {BATCH}",
        table = work.table,
        date = work.date,
    )))
    .bind(after)
    .bind(id)
    .fetch_all(tx.conn())
    .await?;
    work.again(tx, &records, Because::Asked).await?;
    let done = i64::try_from(records.len()).is_ok_and(|count| count < BATCH);
    if done {
        // The records that are gone without a word, or that the rule was about before.
        sqlx::query(AssertSqlSafe(format!(
            "DELETE FROM agenda.departures d
             WHERE rule_id = $1 AND NOT EXISTS (SELECT FROM {} r WHERE r.id = d.object_id)",
            work.table
        )))
        .bind(id)
        .execute(tx.conn())
        .await?;
    }
    finish(tx, id, records.last().copied().or(after), done).await
}

async fn finish(tx: &mut TenantTx, id: Uuid, after: Option<Uuid>, done: bool) -> Result<bool> {
    sqlx::query("UPDATE agenda.fills SET after = $2, done = $3 WHERE rule_id = $1")
        .bind(id)
        .bind(after)
        .bind(done)
        .execute(tx.conn())
        .await?;
    Ok(true)
}

/// What a rule planned is due: sends its event, unless the record says otherwise now.
/// Returns whether it is a rule of this module.
pub async fn depart(tx: &mut TenantTx, due: &Due) -> Result<bool> {
    lock(tx).await?;
    let sql = format!(
        "SELECT {COLUMNS} FROM agenda.rules r WHERE id = $1 AND agenda.is_live(module, object)"
    );
    let rule: Option<Rule> = sqlx::query_as(AssertSqlSafe(sql))
        .bind(due.rule_id)
        .fetch_optional(tx.conn())
        .await?;
    let Some(rule) = rule else {
        return Ok(false);
    };
    let catalogue = Catalogue::load(tx).await?;
    let company = timezone::of_company(tx).await?;
    let Some(work) = Work::new(tx, &catalogue, &rule, company) else {
        return Ok(false);
    };
    // The rule or the record may have changed, and nothing have looked at it yet.
    work.again(tx, &[due.object_id], Because::Asked).await?;
    let still: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel.reminders
                        WHERE rule_id = $1 AND object_id = $2 AND due_at <= now())",
    )
    .bind(due.rule_id)
    .bind(due.object_id)
    .fetch_one(tx.conn())
    .await?;
    if !still {
        return Ok(true);
    }
    let ctx = tx.context().clone();
    if let Some(guard) = &rule.guard {
        let subject = Subject::Saved(due.object_id);
        let met = crm_guards::is_met(tx, &ctx, guard, &rule.object, subject, None).await?;
        if !met {
            events::unplan(tx, due.rule_id, due.object_id).await?;
            over(tx, due, State::Unmet, None).await?;
            return Ok(true);
        }
    }
    let values = values(tx, &catalogue, &rule, due.object_id).await?;
    let sending = Sending {
        key: &rule.event,
        by: &rule.module,
        record: None,
        values: &values,
    };
    sqlx::query("SAVEPOINT sending").execute(tx.conn()).await?;
    match crm_schemas::depart(tx, due, &rule.object, sending).await {
        Ok(()) => over(tx, due, State::Sent, None).await?,
        // The event does not accept what the record has: nothing would change later.
        Err(error) if error.reason().is_some() => {
            sqlx::query("ROLLBACK TO SAVEPOINT sending")
                .execute(tx.conn())
                .await?;
            events::unplan(tx, due.rule_id, due.object_id).await?;
            let mut told = error.reason().cloned().unwrap_or_default();
            if let Some(field) = error.field() {
                told.insert("field".to_owned(), field.into());
            }
            over(tx, due, State::Refused, Some(told.into())).await?;
        }
        Err(error) => return Err(error),
    }
    Ok(true)
}

async fn over(tx: &mut TenantTx, due: &Due, state: State, reason: Option<Value>) -> Result<()> {
    sqlx::query(
        "UPDATE agenda.departures SET state = $3, reason = $4
         WHERE rule_id = $1 AND object_id = $2",
    )
    .bind(due.rule_id)
    .bind(due.object_id)
    .bind(state)
    .bind(reason)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// What the fields of the event are given now. A source that has nothing gives nothing.
async fn values(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    rule: &Rule,
    id: Uuid,
) -> Result<Map<String, Value>> {
    let ctx = tx.context().clone();
    let mut values = Map::new();
    for (field, fill) in &rule.values {
        let key = match fill {
            Fill::Constant { value } => {
                values.insert(field.clone(), value.clone());
                continue;
            }
            Fill::Copy { source: key } => key,
            _ => continue,
        };
        let Some(source) = source(key) else { continue };
        let Some((object, column)) = choices::place_of(catalogue, &rule.object, &source) else {
            continue;
        };
        let there = match column {
            None => Some(id),
            Some(column) => {
                let record = catalogue.record(&rule.object).map_err(Error::conflict)?;
                let sql = format!(
                    "SELECT \"{column}\" FROM {} WHERE id = $1",
                    record.object.table
                );
                sqlx::query_scalar(AssertSqlSafe(sql))
                    .bind(id)
                    .fetch_one(tx.conn())
                    .await?
            }
        };
        let (Some(there), Ok(record)) = (there, catalogue.record(&object)) else {
            continue;
        };
        let row = crm_presets::row(tx, &ctx, record, there).await?;
        if let Some(value) = row.as_ref().and_then(|row| row.value(source.key)) {
            values.insert(field.clone(), value.clone());
        }
    }
    Ok(values)
}

/// Why records are looked at.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Because {
    /// Someone just gave them their date.
    Typed,
    /// Something else happened to them, or to what tells their time zone.
    Moved,
    /// Nothing that is known of: something may have, that is still to be handled.
    Asked,
}

/// A rule, and where all that it needs is.
struct Work<'a> {
    rule: &'a Rule,
    company: Tz,
    table: &'static str,
    /// The column of the date.
    date: String,
    archivable: bool,
    /// The addresses that tell the time zone, and the column that leads to their record.
    place: Option<(&'static Located, &'static str)>,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    day: Option<NaiveDate>,
    archived: bool,
    country: Option<String>,
    postal_code: Option<String>,
}

#[derive(sqlx::FromRow)]
struct KnownRow {
    object_id: Uuid,
    day: NaiveDate,
    local_time: NaiveDateTime,
    due_at: DateTime<Utc>,
    state: State,
}

impl<'a> Work<'a> {
    /// `None` if the records or their date are not there any more.
    fn new(tx: &TenantTx, catalogue: &Catalogue, rule: &'a Rule, company: Tz) -> Option<Self> {
        let record = catalogue.record(&rule.object).ok()?;
        let date = choices::dates(catalogue, &rule.object).find(|date| date.key == rule.field)?;
        // What no longer leads anywhere leaves the time zone of the tenant.
        let place = rule.place().and_then(|place| {
            let located = *choices::located(tx).get(place.object.as_str())?;
            let column = choices::column_to(catalogue, &rule.object, &place).ok()?;
            Some((located, column.unwrap_or(record.object.id)))
        });
        Some(Self {
            rule,
            company,
            table: record.object.table,
            date: date.told_in()?.to_owned(),
            archivable: record.object.archivable,
            place,
        })
    }

    fn zone(&self, country: Option<&str>, postal_code: Option<&str>) -> Tz {
        let found = country.and_then(|country| timezone::of_address(country, postal_code));
        found.unwrap_or(self.company)
    }

    /// The records that this one leads to the time zone of, and that waited in another:
    /// the ones that this rule already knows.
    async fn moved_with(&self, tx: &mut TenantTx, id: Uuid) -> Result<Vec<Uuid>> {
        let Some((there, column)) = self.place else {
            return Ok(Vec::new());
        };
        // Names only come from the code, or were checked: see `Object::table`.
        let address: Option<(String, Option<String>)> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT {}, {} FROM {} WHERE {} = $1 AND {}",
            there.country, there.postal_code, there.table, there.owner, there.is_main
        )))
        .bind(id)
        .fetch_optional(tx.conn())
        .await?;
        let (country, code) = address.unzip();
        let zone = self.zone(country.as_deref(), code.flatten().as_deref());
        Ok(sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT r.id FROM {} r JOIN agenda.departures d ON d.object_id = r.id
             WHERE r.\"{column}\" = $1 AND d.rule_id = $2 AND d.timezone <> $3
                 AND d.state IN ('planned', 'past')",
            self.table
        )))
        .bind(id)
        .bind(self.rule.id)
        .bind(zone.name())
        .fetch_all(tx.conn())
        .await?)
    }

    /// Works out these records again.
    async fn again(&self, tx: &mut TenantTx, ids: &[Uuid], because: Because) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let archived = match self.archivable {
            true => "r.archived_at IS NOT NULL",
            false => "false",
        };
        let (address, join) = match self.place {
            Some((there, column)) => (
                format!("a.{}, a.{}", there.country, there.postal_code),
                format!(
                    "LEFT JOIN {} a ON a.{} = r.\"{column}\" AND a.{}",
                    there.table, there.owner, there.is_main
                ),
            ),
            None => ("NULL::text, NULL::text".to_owned(), String::new()),
        };
        let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT * FROM (SELECT r.id, r.\"{}\", {archived}, {address}
                            FROM {} r {join} WHERE r.id = ANY ($1))
                 found (id, day, archived, country, postal_code)",
            self.date, self.table
        )))
        .bind(ids)
        .fetch_all(tx.conn())
        .await?;
        let rows: HashMap<Uuid, Row> = rows.into_iter().map(|row| (row.id, row)).collect();
        let known: Vec<KnownRow> = sqlx::query_as(
            "SELECT object_id, day, local_time, due_at, state FROM agenda.departures
             WHERE rule_id = $1 AND object_id = ANY ($2)",
        )
        .bind(self.rule.id)
        .bind(ids)
        .fetch_all(tx.conn())
        .await?;
        let known: HashMap<Uuid, KnownRow> =
            known.into_iter().map(|row| (row.object_id, row)).collect();
        let now: DateTime<Utc> = sqlx::query_scalar("SELECT now()")
            .fetch_one(tx.conn())
            .await?;
        for &id in ids {
            let known = known.get(&id).map(|known| Known {
                state: known.state,
                day: known.day,
                local: known.local_time,
                due_at: known.due_at,
            });
            let found = rows.get(&id).map_or(Found::Nothing, |row| self.found(row));
            self.settle(tx, id, known, found, because, now).await?;
        }
        Ok(())
    }

    fn found(&self, row: &Row) -> Found {
        if row.archived {
            return Found::Away;
        }
        let zone = self.zone(row.country.as_deref(), row.postal_code.as_deref());
        let leaving = row.day.and_then(|day| self.rule.leaving(day, zone));
        leaving.map_or(Found::Nothing, Found::Leaving)
    }

    async fn settle(
        &self,
        tx: &mut TenantTx,
        id: Uuid,
        known: Option<Known>,
        found: Found,
        because: Because,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let typed = because == Because::Typed;
        let outcome = outcome(self.rule, known, found, typed, now);
        let state = match outcome {
            Outcome::Keep => return Ok(()),
            Outcome::Forget => {
                sqlx::query("DELETE FROM agenda.departures WHERE rule_id = $1 AND object_id = $2")
                    .bind(self.rule.id)
                    .bind(id)
                    .execute(tx.conn())
                    .await?;
                return Ok(());
            }
            // Whoever handles what just happened to it tells whether the date was typed.
            Outcome::TooLate
                if because == Because::Asked && events::is_waiting(tx, FOLLOWING, id).await? =>
            {
                return events::unplan(tx, self.rule.id, id).await;
            }
            Outcome::Plan | Outcome::SendNow => State::Planned,
            Outcome::TooLate => State::Past,
        };
        let Found::Leaving(leaving) = found else {
            return Ok(());
        };
        self.save(tx, id, &leaving, state, typed).await?;
        if state == State::Past {
            return events::unplan(tx, self.rule.id, id).await;
        }
        let planned = Planned {
            rule_id: self.rule.id,
            record: (&self.rule.object, id),
            event: &self.rule.event,
        };
        let due_at = match outcome {
            Outcome::SendNow => now,
            _ => leaving.due_at,
        };
        events::plan(tx, &planned, due_at).await
    }

    async fn save(
        &self,
        tx: &mut TenantTx,
        id: Uuid,
        leaving: &Leaving,
        state: State,
        typed: bool,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO agenda.departures AS d
                 (rule_id, object_id, day, local_time, timezone, due_at, state, typed)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (rule_id, object_id) DO UPDATE
                 SET day = EXCLUDED.day, local_time = EXCLUDED.local_time,
                     timezone = EXCLUDED.timezone, due_at = EXCLUDED.due_at,
                     state = EXCLUDED.state, typed = EXCLUDED.typed, reason = NULL,
                     moved_at = CASE WHEN d.day = EXCLUDED.day THEN d.moved_at ELSE now() END",
        )
        .bind(self.rule.id)
        .bind(id)
        .bind(leaving.day)
        .bind(leaving.local)
        .bind(leaving.zone.name())
        .bind(leaving.due_at)
        .bind(state)
        .bind(typed)
        .execute(tx.conn())
        .await?;
        Ok(())
    }
}

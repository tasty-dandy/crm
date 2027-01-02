//! Which records leave, and when: the same for every type of record that has a duration.
//!
//! A module tells what it has of them in a [`Kept`], and what leaving is:
//! [`Module::leave`](crate::Module::leave). Everything else is here: what counts as an activity
//! is worked out a little at a time from what the tenant already has ([`catch_up`]), a record
//! is announced 30 days before, whatever was chosen since, and each one leaves apart.

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use chrono::{DateTime, NaiveDate, Utc};
use serde_json::Value;
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use super::YEARS;
use crate::culture::{Labels, Names};
use crate::events::{self, EventType, ObjectType};
use crate::people::{emails_in, phone_mark, texts};
use crate::{Error, Result, TenantTx};

/// Of messages read at once.
const MESSAGES: i64 = 500;
/// Nothing leaves sooner once it is told.
pub const NOTICE_DAYS: i64 = 30;

/// A type of record that leaves after a while, or that could. Its table has the columns of any
/// object, and `anonymised_at`.
#[derive(Clone, Debug)]
pub struct Kept {
    pub object: &'static ObjectType,
    /// Several of them.
    pub names: Labels,
    /// None: they stay for ever.
    pub years: Option<i32>,
    pub since: Since,
    /// Its column that starts an activity by itself: `updated_at` when whatever changes the
    /// record counts, `created_at` when a rule of the company that changes it alone does not.
    pub own_date: &'static str,
    /// How many fields say who someone is, as the settings show them.
    pub personal: usize,
    /// Whether there is anything to empty. Otherwise, they are only archived.
    pub empties: bool,
    /// The type itself is archived, or its module: its records still leave.
    pub archived: bool,
    /// The records that never leave, as a condition on `c`.
    pub but: Option<&'static str>,
    /// Where links lead to these records from: a table, and its column. Without one, it is
    /// somewhere in what its history tells.
    pub leading: Vec<(&'static str, Option<String>)>,
    /// Queries that give their e-mails, in small letters, each with the id of its record:
    /// `record_id` and `said`.
    pub emails: Vec<String>,
    /// The same for the phones, as `kernel.phone_mark` tells them.
    pub phones: Vec<String>,
    /// Someone kept one longer.
    pub kept: EventType,
}

/// What the duration is counted from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Since {
    Activity,
    /// A date of the record. It stays for as long as it is empty.
    Date {
        /// Of its table.
        column: String,
        names: Labels,
    },
}

/// A record that leaves if nothing happens.
#[derive(Debug, sqlx::FromRow)]
pub struct Leaving {
    pub id: Uuid,
    pub name: String,
    /// What the time is counted from.
    pub last_at: DateTime<Utc>,
    /// The date of the record, when it is counted from there and nobody kept it since.
    pub date: Option<NaiveDate>,
    pub due_at: DateTime<Utc>,
}

// The names of the tables and of the columns come from the code, or were checked when the
// fields were made.
impl Kept {
    fn table(&self) -> &'static str {
        self.object.table
    }

    /// Those that leave, with the last time that counts (`last_at`) and when they do
    /// (`due_at`). None if they stay for ever. One that was merged goes with the record that was
    /// kept.
    fn leaving(&self) -> Option<String> {
        let years = self.years?;
        let last = match &self.since {
            Since::Activity => format!("greatest(c.{}, a.last_at, a.kept_at)", self.own_date),
            // Nothing is after a date that is not there.
            Since::Date { column, .. } => format!(
                "CASE WHEN c.\"{column}\" IS NOT NULL
                      THEN greatest(c.\"{column}\"::timestamptz, a.kept_at) END"
            ),
        };
        let there = match self.empties {
            true => "true",
            false => "c.archived_at IS NULL",
        };
        let but = self.but.unwrap_or("true");
        Some(format!(
            "FROM {} c
             LEFT JOIN kernel.activity a ON a.record_id = c.id
             LEFT JOIN kernel.announced n ON n.record_id = c.id,
             LATERAL (SELECT {last} AS last_at) l,
             LATERAL (SELECT greatest(l.last_at + make_interval(years => {years}),
                                      COALESCE(n.announced_at, now())
                                          + interval '{NOTICE_DAYS} days') AS due_at) d
             WHERE c.anonymised_at IS NULL AND {there} AND {but}
                 AND NOT EXISTS (SELECT FROM kernel.merged m WHERE m.record_id = c.id)
                 AND l.last_at + make_interval(years => {years})
                     <= now() + interval '{NOTICE_DAYS} days'",
            self.table()
        ))
    }

    fn title(&self) -> String {
        let title = self.object.title.iter();
        let title: Vec<_> = title.map(|column| format!("c.{column}")).collect();
        format!("concat_ws(' ', {})", title.join(", "))
    }
}

/// Those that were told, or those that are not yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    Already,
    NotYet,
}

impl Told {
    fn sql(self) -> &'static str {
        match self {
            Self::Already => "n.record_id IS NOT NULL",
            Self::NotYet => "n.record_id IS NULL",
        }
    }
}

/// How many leave, and a page of them, the first ones first.
pub async fn page(
    tx: &mut TenantTx,
    kept: &Kept,
    told: Told,
    (limit, offset): (i64, i64),
) -> Result<(i64, Vec<Leaving>)> {
    let Some(leaving) = kept.leaving() else {
        return Ok((0, Vec::new()));
    };
    let only = told.sql();
    let total = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) {leaving} AND {only}"
    )))
    .fetch_one(tx.conn())
    .await?;
    let date = match &kept.since {
        Since::Activity => "NULL::date".to_owned(),
        Since::Date { column, .. } => format!(
            "CASE WHEN a.kept_at IS NULL OR a.kept_at <= c.\"{column}\"::timestamptz
                  THEN c.\"{column}\" END"
        ),
    };
    // The last names first, for people.
    let order = kept.object.title.iter().rev();
    let order: String = order.map(|column| format!("lower(c.{column}), ")).collect();
    let rows = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT c.id, {} AS name, l.last_at, {date} AS date, d.due_at {leaving} AND {only}
         ORDER BY d.due_at, {order}c.id LIMIT $1 OFFSET $2",
        kept.title()
    )))
    .bind(limit)
    .bind(offset)
    .fetch_all(tx.conn())
    .await?;
    Ok((total, rows))
}

/// How many more would leave within 30 days with `wanted` than with `now`, which are the same
/// type of record.
pub async fn added(tx: &mut TenantTx, now: &Kept, wanted: &Kept) -> Result<i64> {
    let Some(leaving) = wanted.leaving() else {
        return Ok(0);
    };
    for one in [now, wanted] {
        catch_up(tx, one).await?;
    }
    let but = now.leaving();
    let but = but.map_or(String::new(), |now| format!("EXCEPT SELECT c.id {now}"));
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM (SELECT c.id {leaving} {but}) added"
    )))
    .fetch_one(tx.conn())
    .await?)
}

/// How many stay because the date that it is counted from is empty.
pub async fn undated(tx: &mut TenantTx, kept: &Kept) -> Result<i64> {
    let Since::Date { column, .. } = &kept.since else {
        return Ok(0);
    };
    let (table, but) = (kept.table(), kept.but.unwrap_or("true"));
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM {table} c
         WHERE c.\"{column}\" IS NULL AND c.anonymised_at IS NULL AND {but}
             AND NOT EXISTS (SELECT FROM kernel.merged m WHERE m.record_id = c.id)"
    )))
    .fetch_one(tx.conn())
    .await?)
}

/// Ids of those whose day has come.
pub(super) async fn due(tx: &mut TenantTx, kept: &Kept) -> Result<Vec<Uuid>> {
    let Some(leaving) = kept.leaving() else {
        return Ok(Vec::new());
    };
    let told = Told::Already.sql();
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT c.id {leaving} AND {told} AND d.due_at <= now() ORDER BY d.due_at, c.id"
    )))
    .fetch_all(tx.conn())
    .await?)
}

/// Locks one, then looks again at whether its day has come: something may have happened since.
pub(super) async fn is_due(tx: &mut TenantTx, kept: &Kept, id: Uuid) -> Result<bool> {
    let Some(leaving) = kept.leaving() else {
        return Ok(false);
    };
    lock(tx, kept, &[id]).await?;
    catch_up(tx, kept).await?;
    forget_those_who_stay(tx, kept, Some(id)).await?;
    let told = Told::Already.sql();
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT {leaving} AND {told} AND d.due_at <= now() AND c.id = $1)"
    )))
    .bind(id)
    .fetch_one(tx.conn())
    .await?)
}

/// Those of these that are there, and can still leave.
async fn lock(tx: &mut TenantTx, kept: &Kept, ids: &[Uuid]) -> Result<Vec<Uuid>> {
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT id FROM {} WHERE id = ANY ($1) AND anonymised_at IS NULL ORDER BY id FOR UPDATE",
        kept.table()
    )))
    .bind(ids)
    .fetch_all(tx.conn())
    .await?)
}

/// Their time starts again from now.
pub async fn keep(tx: &mut TenantTx, kept: &Kept, id: Uuid) -> Result<()> {
    let known: bool = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT FROM {} WHERE id = $1)",
        kept.table()
    )))
    .bind(id)
    .fetch_one(tx.conn())
    .await?;
    match known {
        true => hold(tx, kept, &[id]).await,
        false => Err(Error::NotFound),
    }
}

/// The same for all those that were told.
pub async fn keep_all(tx: &mut TenantTx, kept: &Kept) -> Result<()> {
    let Some(leaving) = kept.leaving() else {
        return Ok(());
    };
    let told = Told::Already.sql();
    let ids: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT c.id {leaving} AND {told} ORDER BY c.id"
    )))
    .fetch_all(tx.conn())
    .await?;
    hold(tx, kept, &ids).await
}

/// Nothing of what the records say changes. The journal tells who did it, and that counts
/// as an activity.
async fn hold(tx: &mut TenantTx, kept: &Kept, ids: &[Uuid]) -> Result<()> {
    let ids = lock(tx, kept, ids).await?;
    events::record_all(tx, kept.kept, &ids).await?;
    sqlx::query(
        "WITH told AS (DELETE FROM kernel.announced WHERE record_id = ANY ($1))
         INSERT INTO kernel.activity (record_id, object, last_at, kept_at)
         SELECT id, $2, now(), now() FROM unnest($1::uuid[]) id
         ON CONFLICT (record_id) DO UPDATE
             SET last_at = excluded.last_at, kept_at = excluded.kept_at",
    )
    .bind(&ids)
    .bind(kept.object.name)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Nothing is left to follow about a record that left.
pub async fn forget(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    for delete in [
        "DELETE FROM kernel.activity WHERE record_id = $1",
        "DELETE FROM kernel.announced WHERE record_id = $1",
    ] {
        sqlx::query(delete).bind(id).execute(tx.conn()).await?;
    }
    Ok(())
}

/// What happened since a backup is lost: every record has 30 days again.
pub(crate) async fn brought_back(tx: &mut TenantTx) -> Result<()> {
    sqlx::query("DELETE FROM kernel.announced")
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Nothing is announced any more for the types that have no duration, or are gone: if they get
/// one again, it is told again 30 days before.
pub(super) async fn forget_others(tx: &mut TenantTx, all: &[Kept]) -> Result<()> {
    let limited = all.iter().filter(|one| one.years.is_some());
    let limited: Vec<&str> = limited.map(|one| one.object.name).collect();
    sqlx::query("DELETE FROM kernel.announced WHERE object <> ALL ($1)")
        .bind(limited)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Tells which ones leave, from now on, and forgets those that stay after all: if they have to
/// leave one day, it will be told again.
pub async fn announce(tx: &mut TenantTx, kept: &Kept) -> Result<()> {
    let Some(leaving) = kept.leaving() else {
        return Ok(());
    };
    catch_up(tx, kept).await?;
    forget_those_who_stay(tx, kept, None).await?;
    let not_yet = Told::NotYet.sql();
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO kernel.announced (record_id, object)
         SELECT c.id, $1 {leaving} AND {not_yet} ON CONFLICT DO NOTHING"
    )))
    .bind(kept.object.name)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// `only`: this record alone.
async fn forget_those_who_stay(tx: &mut TenantTx, kept: &Kept, only: Option<Uuid>) -> Result<()> {
    let Some(leaving) = kept.leaving() else {
        return Ok(());
    };
    sqlx::query(AssertSqlSafe(format!(
        "DELETE FROM kernel.announced told
         WHERE told.object = $1 AND ($2::uuid IS NULL OR told.record_id = $2)
             AND NOT EXISTS (SELECT {leaving} AND c.id = told.record_id
                                 AND l.last_at <= n.announced_at)"
    )))
    .bind(kept.object.name)
    .bind(only)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Notes what happened since the last time. An hour is looked at again: what was being saved
/// then was not seen. Nothing is to be known when a date of the record tells it all.
async fn catch_up(tx: &mut TenantTx, kept: &Kept) -> Result<()> {
    if kept.years.is_none() || kept.since != Since::Activity {
        return Ok(());
    }
    let name = kept.object.name;
    sqlx::query(
        "INSERT INTO kernel.activity_read (object, upto) VALUES ($1, '-infinity')
         ON CONFLICT DO NOTHING",
    )
    .bind(name)
    .execute(tx.conn())
    .await?;
    // One at a time.
    let since: DateTime<Utc> = sqlx::query_scalar(
        "SELECT CASE WHEN upto = '-infinity' THEN '0001-01-01Z'
                     ELSE upto - interval '1 hour' END
         FROM kernel.activity_read WHERE object = $1 FOR UPDATE",
    )
    .bind(name)
    .fetch_one(tx.conn())
    .await?;
    read_events(tx, kept, since).await?;
    read_links(tx, kept, since).await?;
    read_messages(tx, kept, since).await?;
    sqlx::query("UPDATE kernel.activity_read SET upto = now() WHERE object = $1")
        .bind(name)
        .execute(tx.conn())
        .await?;
    Ok(())
}

const LATEST: &str = "ON CONFLICT (record_id) DO UPDATE
                          SET last_at = greatest(activity.last_at, excluded.last_at)";

/// What happened to the records themselves, and whatever is about them. A rule of the company
/// that notices that nothing happens is not something that happens.
async fn read_events(tx: &mut TenantTx, kept: &Kept, since: DateTime<Utc>) -> Result<()> {
    let table = kept.table();
    // Where any change of the record counts, its events all do.
    let (own, others) = match kept.own_date {
        "updated_at" => (
            "SELECT entity_id AS id, occurred_at FROM kernel.events
             WHERE occurred_at >= $1 AND object_type = $2
             UNION ALL",
            "AND e.object_type <> $2",
        ),
        _ => ("", ""),
    };
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO kernel.activity (record_id, object, last_at)
         SELECT c.id, $2, max(e.occurred_at) FROM (
             {own}
             SELECT told.id, e.occurred_at
             FROM kernel.events e, LATERAL (
                 SELECT e.entity_id AS id
                 UNION SELECT (one ->> 'id')::uuid FROM jsonb_array_elements(e.related) one
                 UNION SELECT known.id FROM jsonb_each_text(
                           CASE WHEN e.object_type = 'event' THEN e.payload -> 'values' END) said
                       JOIN {table} known ON known.id::text = said.value) told
             WHERE e.occurred_at >= $1 {others}
                 AND COALESCE(e.root_actor, e.actor) !~ '^system(:|$)') e
         JOIN {table} c ON c.id = e.id
         GROUP BY c.id {LATEST}"
    )))
    .bind(since)
    .bind(kept.object.name)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// An id, in some JSON.
const ID: &str = "[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}";

/// The records that started to lead to these, or changed since.
async fn read_links(tx: &mut TenantTx, kept: &Kept, since: DateTime<Utc>) -> Result<()> {
    let object = kept.table();
    let by_someone = match kept.own_date {
        "updated_at" => "true",
        // Neither what the CRM works out by itself, nor what a rule does alone.
        _ => {
            "k.actor !~ '^system(:|$)' OR EXISTS (
                 SELECT FROM kernel.events e WHERE e.operation_id = k.operation_id
                     AND COALESCE(e.root_actor, e.actor) !~ '^system(:|$)')"
        }
    };
    for (table, column) in &kept.leading {
        let ids = match column {
            // One, or a list of them.
            Some(_) => {
                "SELECT jsonb_array_elements_text(
                     CASE jsonb_typeof(h.data -> $2) WHEN 'array' THEN h.data -> $2
                          ELSE jsonb_build_array(h.data -> $2) END)"
            }
            None => "SELECT DISTINCT found[1] FROM regexp_matches(h.data::text, $2, 'g') m (found)",
        };
        sqlx::query(AssertSqlSafe(format!(
            "INSERT INTO kernel.activity (record_id, object, last_at)
             SELECT c.id, $4, max(k.occurred_at)
             FROM kernel.tracking k
             JOIN {table}_history h ON h.tracking_id = k.id
             CROSS JOIN LATERAL ({ids}) led (id)
             JOIN {object} c ON c.id::text = led.id
             WHERE k.occurred_at >= $1 AND k.table_name = $3 AND k.action <> 'delete'
                 AND ({by_someone})
             GROUP BY c.id {LATEST}"
        )))
        .bind(since)
        .bind(column.as_deref().unwrap_or(ID))
        .bind(table)
        .bind(kept.object.name)
        .execute(tx.conn())
        .await?;
    }
    Ok(())
}

/// Those received with one of the e-mails or of the phones of someone.
async fn read_messages(tx: &mut TenantTx, kept: &Kept, since: DateTime<Utc>) -> Result<()> {
    if kept.emails.is_empty() && kept.phones.is_empty() {
        return Ok(());
    }
    let mut after = (since, Uuid::nil());
    loop {
        let messages: Vec<(Uuid, DateTime<Utc>, Value)> = sqlx::query_as(
            "SELECT event_id, received_at, content FROM kernel.incoming
             WHERE (received_at, event_id) > ($1, $2) AND content IS NOT NULL
             ORDER BY received_at, event_id LIMIT $3",
        )
        .bind(after.0)
        .bind(after.1)
        .bind(MESSAGES)
        .fetch_all(tx.conn())
        .await?;
        let Some((id, at, _)) = messages.last() else {
            return Ok(());
        };
        after = (*at, *id);
        let (emails, phones) = spoken_of(&messages);
        for (known, queries) in [(emails, &kept.emails), (phones, &kept.phones)] {
            if known.is_empty() || queries.is_empty() {
                continue;
            }
            let (said, times): (Vec<_>, Vec<_>) = known.into_iter().unzip();
            sqlx::query(AssertSqlSafe(format!(
                "INSERT INTO kernel.activity (record_id, object, last_at)
                 SELECT t.record_id, $3, max(m.at)
                 FROM unnest($1::text[], $2::timestamptz[]) m (said, at)
                 JOIN ({}) t ON t.said = m.said
                 GROUP BY t.record_id {LATEST}",
                queries.join(" UNION ALL ")
            )))
            .bind(said)
            .bind(times)
            .bind(kept.object.name)
            .execute(tx.conn())
            .await?;
        }
    }
}

type Times = HashMap<String, DateTime<Utc>>;

/// The e-mails and the phones that these messages have, each with the last time. They come
/// in their order.
fn spoken_of(messages: &[(Uuid, DateTime<Utc>, Value)]) -> (Times, Times) {
    let (mut emails, mut phones) = (Times::new(), Times::new());
    for (_, at, content) in messages {
        let mut said = Vec::new();
        texts(content, &mut said);
        for text in said {
            emails.extend(emails_in(&text).into_iter().map(|email| (email, *at)));
            phones.extend(phone_mark(&text).map(|mark| (mark, *at)));
        }
    }
    (emails, phones)
}

/// Those of these e-mails and phones that another record still has, whatever its type, while
/// nobody anonymised it: what is found by them may be about that one.
pub async fn still_used(
    tx: &mut TenantTx,
    but: Uuid,
    emails: &[String],
    phones: &[String],
) -> Result<(Vec<String>, Vec<String>)> {
    let (mut used_emails, mut used_phones) = (Vec::new(), Vec::new());
    for kept in super::kept(tx).await? {
        for (asked, queries, used) in [
            (emails, &kept.emails, &mut used_emails),
            (phones, &kept.phones, &mut used_phones),
        ] {
            if asked.is_empty() || queries.is_empty() {
                continue;
            }
            let found: Vec<String> = sqlx::query_scalar(AssertSqlSafe(format!(
                "SELECT DISTINCT t.said FROM ({}) t JOIN {} c ON c.id = t.record_id
                 WHERE t.said = ANY ($1) AND c.anonymised_at IS NULL
                     AND kernel.kept(c.id) <> $2",
                queries.join(" UNION ALL "),
                kept.table()
            )))
            .bind(asked)
            .bind(but)
            .fetch_all(tx.conn())
            .await?;
            used.extend(found);
        }
    }
    Ok((used_emails, used_phones))
}

/// « Garder 3 ans de plus », for each duration that can be chosen.
static KEEP: LazyLock<BTreeMap<i32, Names>> = LazyLock::new(|| {
    let told = |years: i32| {
        let of = |one: &str, several: &str| -> &'static str {
            let text = if years == 1 { one } else { several };
            text.replace('#', &years.to_string()).leak()
        };
        Names::new(
            of("Garder 1 an de plus", "Garder # ans de plus"),
            of("Keep 1 more year", "Keep # more years"),
            of("Conservar 1 año más", "Conservar # años más"),
            of("1 Jahr länger behalten", "# Jahre länger behalten"),
            of("Conserva per un altro anno", "Conserva per altri # anni"),
        )
    };
    YEARS.map(|years| (years, told(years))).collect()
});

/// What keeps a record for longer, in words.
pub fn keep_names(years: i32) -> Names {
    KEEP[&years]
}

pub const KEEP_ALL: Names = Names::new(
    "Tout garder",
    "Keep them all",
    "Conservar todos",
    "Alle behalten",
    "Conserva tutti",
);

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_last_message_about_someone_counts() {
        let day = |day: u32| NaiveDate::from_ymd_opt(2027, 1, day).unwrap();
        let day = |one: u32| day(one).and_hms_opt(8, 0, 0).unwrap().and_utc();
        let first = json!({ "client": { "email": "Julie@example.com" }, "count": 12 });
        let last = json!({ "to": ["julie@example.com"], "phone": "+33 6.12.34.56.78" });
        let messages = [(Uuid::nil(), day(1), first), (Uuid::nil(), day(2), last)];
        let (emails, phones) = spoken_of(&messages);
        assert_eq!(
            emails,
            HashMap::from([("julie@example.com".into(), day(2))])
        );
        assert_eq!(phones, HashMap::from([("612345678".into(), day(2))]));
    }

    #[test]
    fn keeping_someone_tells_for_how_long() {
        assert_eq!(keep_names(1).fr, "Garder 1 an de plus");
        assert_eq!(keep_names(3).fr, "Garder 3 ans de plus");
        assert_eq!(KEEP.len(), 10);
    }
}

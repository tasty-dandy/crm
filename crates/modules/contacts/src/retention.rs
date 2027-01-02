//! Nobody is kept for ever: a contact about whom nothing happened for as long as the company
//! chose is anonymised, and it is told long before. Accounts are not people: they stay.
//!
//! What counts is a change of their record, something linked to it, and a message received
//! that speaks of them. Opening their record does not. The last time is worked out a little
//! at a time from what the tenant already has: see [`catch_up`].

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use axum::extract::State;
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use crm_kernel::actions::Action;
use crm_kernel::culture::Names;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::people::phone_mark;
use crm_kernel::{
    Context, Db, Error, Permission, Reason as Common, Result, TenantTx, events, retention,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::anonymising::{self, emails_in, texts};
use crate::{TABLE, objects, store};

/// Of messages read at once.
const MESSAGES: i64 = 500;
/// Of contacts told at once.
const MAX: i64 = 200;

/// Who will be anonymised, with the last time that something happened about them (`last_at`)
/// and when it will be (`due_at`). $1 is how many years the company keeps them. It is told 30
/// days before: nobody goes sooner, whatever was chosen since. Whoever was merged goes with the
/// contact that was kept.
const LEAVING: &str = "
    FROM contacts.contacts c
    LEFT JOIN contacts.activity a ON a.contact_id = c.id
    LEFT JOIN contacts.announced n ON n.contact_id = c.id,
    LATERAL (SELECT greatest(c.updated_at, a.last_at) AS last_at) l,
    LATERAL (SELECT greatest(l.last_at + make_interval(years => $1),
                             COALESCE(n.announced_at, now()) + interval '30 days') AS due_at) d
    WHERE c.anonymised_at IS NULL
        AND NOT EXISTS (SELECT FROM kernel.merged m WHERE m.record_id = c.id)
        AND l.last_at + make_interval(years => $1) <= now() + interval '30 days'";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RetentionAction {
    Change,
    KeepAll,
    Keep,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ContactRetention")]
pub struct Retention {
    /// What the company chose.
    years: i32,
    /// How many contacts will be anonymised, and some of them, the first ones first.
    total: i64,
    items: Vec<Leaving>,
    actions: Vec<Action<RetentionAction>>,
}

/// Someone who will be anonymised if nothing happens.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ContactLeaving")]
struct Leaving {
    #[serde(flatten)]
    one: Row,
    /// Names of the accounts that they work with.
    accounts: Vec<String>,
    actions: Vec<Action<RetentionAction>>,
}

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
struct Row {
    id: Uuid,
    first_name: Option<String>,
    last_name: String,
    last_at: DateTime<Utc>,
    due_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct Asked {
    /// Tells those that would be added with this duration, rather than those of today.
    years: Option<i32>,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

pub async fn show(
    State(db): State<Db>,
    ctx: Context,
    Query(asked): Query<Asked>,
) -> Result<Json<Retention>> {
    let limit = asked.limit.unwrap_or(50);
    if !(1..=MAX).contains(&limit) || asked.offset < 0 {
        return Err(Error::invalid(Common::OutOfRange { min: 1, max: MAX }).on("limit"));
    }
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let years = retention::years(&tx).await?;
    announce(&mut tx, years).await?;
    let (wanted, only) = match asked.years {
        Some(wanted) => (wanted, "AND n.contact_id IS NULL"),
        None => (years, "AND n.contact_id IS NOT NULL"),
    };
    retention::check(wanted)?;
    let total = sqlx::query_scalar(AssertSqlSafe(format!("SELECT count(*) {LEAVING} {only}")))
        .bind(wanted)
        .fetch_one(tx.conn())
        .await?;
    let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT c.id, c.first_name, c.last_name, l.last_at, d.due_at {LEAVING} {only}
         ORDER BY d.due_at, lower(c.last_name), lower(c.first_name), c.id LIMIT $2 OFFSET $3"
    )))
    .bind(wanted)
    .bind(limit)
    .bind(asked.offset)
    .fetch_all(tx.conn())
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|one| one.id).collect();
    let mut accounts = store::accounts(&mut tx, &ids).await?;
    // It is told from now on.
    tx.commit().await?;
    let can = asked.years.is_none();
    let items = rows.into_iter().map(|one| Leaving {
        accounts: accounts
            .remove(&one.id)
            .unwrap_or_default()
            .into_iter()
            .map(|of| of.name)
            .collect(),
        actions: if can {
            vec![keep_action(years)]
        } else {
            Vec::new()
        },
        one,
    });
    Ok(Json(Retention {
        years,
        total,
        items: items.collect(),
        actions: if can { page_actions() } else { Vec::new() },
    }))
}

fn page_actions() -> Vec<Action<RetentionAction>> {
    let change = Names::new(
        "Changer la durée",
        "Change the duration",
        "Cambiar el plazo",
        "Dauer ändern",
        "Cambia la durata",
    );
    let keep = Names::new(
        "Tout garder",
        "Keep them all",
        "Conservar todos",
        "Alle behalten",
        "Conserva tutti",
    );
    vec![
        Action::new(RetentionAction::Change, change, None),
        Action::new(RetentionAction::KeepAll, keep, None),
    ]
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
    retention::YEARS.map(|years| (years, told(years))).collect()
});

fn keep_action(years: i32) -> Action<RetentionAction> {
    Action::new(RetentionAction::Keep, KEEP[&years], None)
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ContactRetentionInput")]
pub struct Input {
    years: i32,
}

/// Whoever goes because of that is told from now on, and stays for 30 days at least.
pub async fn change(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<Input>,
) -> Result<StatusCode> {
    retention::set(&db, &ctx, input.years).await?;
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    announce(&mut tx, input.years).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Their time starts again from now.
pub async fn keep(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    retention::years(&tx).await?;
    store::lock(&mut tx, id).await?;
    hold(&mut tx, &[id]).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The same for all those who were told.
pub async fn keep_all(State(db): State<Db>, ctx: Context) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let years = retention::years(&tx).await?;
    let ids: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT c.id {LEAVING} AND n.contact_id IS NOT NULL ORDER BY c.id"
    )))
    .bind(years)
    .fetch_all(tx.conn())
    .await?;
    hold(&mut tx, &ids).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Nothing of what their record says changes. The journal tells who did it, and that counts
/// as an activity.
async fn hold(tx: &mut TenantTx, ids: &[Uuid]) -> Result<()> {
    let kept: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM contacts.contacts WHERE id = ANY ($1) AND anonymised_at IS NULL
         ORDER BY id FOR UPDATE",
    )
    .bind(ids)
    .fetch_all(tx.conn())
    .await?;
    events::record_all(tx, objects::CONTACT_KEPT, &kept).await?;
    sqlx::query(
        "WITH told AS (DELETE FROM contacts.announced WHERE contact_id = ANY ($1))
         INSERT INTO contacts.activity (contact_id, last_at)
         SELECT id, now() FROM unnest($1::uuid[]) id
         ON CONFLICT (contact_id) DO UPDATE SET last_at = excluded.last_at",
    )
    .bind(&kept)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Anonymises those whose day has come, each one apart: one that cannot be is tried again
/// the next time, and does not stop the others.
pub async fn retire(db: &Db, ctx: &Context) -> Result<()> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    let years = retention::years(&tx).await?;
    announce(&mut tx, years).await?;
    let due: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT c.id {LEAVING} AND n.contact_id IS NOT NULL AND d.due_at <= now()
         ORDER BY d.due_at, c.id"
    )))
    .bind(years)
    .fetch_all(tx.conn())
    .await?;
    tx.commit().await?;
    for id in due {
        if let Err(error) = leave(db, ctx, id).await {
            tracing::error!(?error, contact = %id, "a contact without activity remains");
        }
    }
    Ok(())
}

async fn leave(db: &Db, ctx: &Context, id: Uuid) -> Result<()> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    store::lock(&mut tx, id).await?;
    // Something may have happened since, and the company may have changed its mind.
    let years = retention::years(&tx).await?;
    announce(&mut tx, years).await?;
    let still: bool = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT {LEAVING} AND n.contact_id IS NOT NULL AND d.due_at <= now()
                            AND c.id = $2)"
    )))
    .bind(years)
    .bind(id)
    .fetch_one(tx.conn())
    .await?;
    if !still {
        return tx.commit().await;
    }
    anonymising::for_good(&mut tx, id).await?;
    tx.commit().await
}

/// What happened since the backup is lost: everyone has 30 days again.
pub async fn brought_back(tx: &mut TenantTx) -> Result<()> {
    sqlx::query("DELETE FROM contacts.announced")
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Tells who will go, from now on, and forgets those who stay after all: if they have to go
/// one day, it will be told again.
async fn announce(tx: &mut TenantTx, years: i32) -> Result<()> {
    catch_up(tx).await?;
    sqlx::query(AssertSqlSafe(format!(
        "DELETE FROM contacts.announced told WHERE NOT EXISTS (
             SELECT {LEAVING} AND c.id = told.contact_id AND l.last_at <= n.announced_at)"
    )))
    .bind(years)
    .execute(tx.conn())
    .await?;
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO contacts.announced (contact_id)
         SELECT c.id {LEAVING} AND n.contact_id IS NULL ON CONFLICT DO NOTHING"
    )))
    .bind(years)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Notes what happened since the last time, but for what only changes the record of someone:
/// it has its own date. An hour is looked at again: what was being saved then was not seen.
async fn catch_up(tx: &mut TenantTx) -> Result<()> {
    // One at a time.
    let since: DateTime<Utc> = sqlx::query_scalar(
        "SELECT CASE WHEN upto = '-infinity' THEN '0001-01-01Z'
                     ELSE upto - interval '1 hour' END
         FROM contacts.activity_read FOR UPDATE",
    )
    .fetch_one(tx.conn())
    .await?;
    // Their e-mails, their phones, their accounts, and whatever leads to them. A rule of the
    // company that notices that nothing happens is not something that happens.
    sqlx::query(
        "INSERT INTO contacts.activity (contact_id, last_at)
         SELECT c.id, max(e.occurred_at) FROM (
             SELECT entity_id AS id, occurred_at FROM kernel.events
             WHERE occurred_at >= $1 AND object_type = 'contact'
             UNION ALL
             SELECT told.id, e.occurred_at
             FROM kernel.events e, LATERAL (
                 SELECT e.entity_id AS id
                 UNION SELECT (one ->> 'id')::uuid FROM jsonb_array_elements(e.related) one
                 UNION SELECT known.id FROM jsonb_each_text(
                           CASE WHEN e.object_type = 'event' THEN e.payload -> 'values' END) said
                       JOIN contacts.contacts known ON known.id::text = said.value) told
             WHERE e.occurred_at >= $1 AND e.object_type <> 'contact'
                 AND COALESCE(e.root_actor, e.actor) !~ '^system(:|$)') e
         JOIN contacts.contacts c ON c.id = e.id
         GROUP BY c.id
         ON CONFLICT (contact_id) DO UPDATE
             SET last_at = greatest(activity.last_at, excluded.last_at)",
    )
    .bind(since)
    .execute(tx.conn())
    .await?;
    // The names of the tables and of the columns were checked when the fields were made.
    for (table, column) in crm_schemas::leading_to(tx, TABLE.target).await? {
        sqlx::query(AssertSqlSafe(format!(
            "INSERT INTO contacts.activity (contact_id, last_at)
             SELECT c.id, max(k.occurred_at)
             FROM kernel.tracking k
             JOIN {table}_history h ON h.tracking_id = k.id
             CROSS JOIN LATERAL jsonb_array_elements_text(
                 CASE jsonb_typeof(h.data -> $2) WHEN 'array' THEN h.data -> $2
                      ELSE jsonb_build_array(h.data -> $2) END) told (id)
             JOIN contacts.contacts c ON c.id::text = told.id
             WHERE k.occurred_at >= $1 AND k.table_name = $3 AND k.action <> 'delete'
             GROUP BY c.id
             ON CONFLICT (contact_id) DO UPDATE
                 SET last_at = greatest(activity.last_at, excluded.last_at)"
        )))
        .bind(since)
        .bind(&column)
        .bind(table)
        .execute(tx.conn())
        .await?;
    }
    read_messages(tx, since).await?;
    sqlx::query("UPDATE contacts.activity_read SET upto = now()")
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Those received with one of the e-mails or of the phones of someone.
async fn read_messages(tx: &mut TenantTx, since: DateTime<Utc>) -> Result<()> {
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
        for (known, table, of) in [
            (emails, "contacts.emails", "value"),
            (phones, "contacts.phones", "kernel.phone_mark(value)"),
        ] {
            let (said, times): (Vec<_>, Vec<_>) = known.into_iter().unzip();
            sqlx::query(AssertSqlSafe(format!(
                "INSERT INTO contacts.activity (contact_id, last_at)
                 SELECT t.contact_id, max(m.at)
                 FROM unnest($1::text[], $2::timestamptz[]) m (said, at)
                 JOIN {table} t ON {of} = m.said
                 GROUP BY t.contact_id
                 ON CONFLICT (contact_id) DO UPDATE
                     SET last_at = greatest(activity.last_at, excluded.last_at)"
            )))
            .bind(said)
            .bind(times)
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_last_message_about_someone_counts() {
        let day = |day: u32| chrono::NaiveDate::from_ymd_opt(2027, 1, day).unwrap();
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
        assert_eq!(KEEP[&1].fr, "Garder 1 an de plus");
        assert_eq!(KEEP[&3].fr, "Garder 3 ans de plus");
        assert_eq!(KEEP.len(), 10);
    }
}

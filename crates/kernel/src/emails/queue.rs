//! The e-mails that wait for their turn. They are kept with what they tell, in the same
//! transaction: an invitation that exists has its e-mail, and one that fails has none.
//!
//! Each is tried during an hour, then given up until someone asks again.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use serde::Serialize;
use sqlx::PgConnection;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use super::letter::{Letter, Message};
use super::mailer::{Content, Mailer};
use crate::auth::Oidc;
use crate::culture::Language;
use crate::services::{Caller, ServiceFailure};
use crate::{Db, Result};

/// Between two looks at what waits.
const PAUSE: Duration = Duration::from_secs(2);
/// One that is being sent belongs to this program for as long: another one takes it over if
/// this one stops. Longer than what Listmonk has to answer.
const LEASE: TimeDelta = TimeDelta::minutes(2);
const TRIED_FOR: TimeDelta = TimeDelta::hours(1);
/// Of those that ended.
const KEPT_DAYS: i32 = 30;

/// An e-mail to send as soon as possible.
pub(crate) struct Outgoing<'a> {
    /// For whom, unless it is for the CRM itself.
    pub tenant_id: Option<Uuid>,
    /// The invitation that it carries.
    pub about: Option<Uuid>,
    pub message: Message,
    pub language: Language,
    pub to: &'a str,
    pub letter: &'a Letter,
    pub link: &'a str,
    pub useful_until: DateTime<Utc>,
}

impl Outgoing<'_> {
    /// Nothing leaves before the transaction is over.
    pub async fn queue(self, db: &Db, conn: &mut PgConnection) -> Result<()> {
        let id = Uuid::now_v7();
        let content = serde_json::to_string(&Content {
            subject: self.letter.subject.clone(),
            html: self.letter.html(self.language, self.link),
        })?;
        sqlx::query(
            "INSERT INTO system.emails
                 (id, tenant_id, about, message, recipient, content, useful_until)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(id)
        .bind(self.tenant_id)
        .bind(self.about)
        .bind(self.message)
        .bind(self.to)
        .bind(db.secret_key()?.encrypt(id, &content)?)
        .bind(self.useful_until)
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// The link of this invitation opens nothing any more: neither do its e-mails.
pub(crate) async fn forget(conn: &mut PgConnection, about: Uuid) -> Result<()> {
    sqlx::query("DELETE FROM system.emails WHERE about = $1")
        .bind(about)
        .execute(conn)
        .await?;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub(crate) enum EmailState {
    Waiting,
    Sent,
    /// Given up, until someone asks again.
    Failed,
}

/// What became of the e-mail of an invitation.
#[derive(Clone, Debug, Serialize, serde::Deserialize, TS)]
#[ts(export)]
pub(crate) struct Sending {
    state: EmailState,
    /// Why the last try failed.
    failure: Option<ServiceFailure>,
}

/// Column `sending` of an invitation `i`: a [`Sending`], or nothing if none was sent.
pub(crate) const SENDING: &str = "(SELECT jsonb_build_object(
         'state', e.state, 'failure', CASE WHEN e.state <> 'sent' THEN e.failure END)
     FROM system.emails e WHERE e.about = i.id ORDER BY e.id DESC LIMIT 1) AS sending";

/// An e-mail that did not leave, or not yet.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "UnsentEmail")]
pub(super) struct Unsent {
    id: Uuid,
    message: Message,
    recipient: String,
    /// The one that it is sent for.
    company: Option<String>,
    created_at: DateTime<Utc>,
    #[sqlx(json)]
    failure: ServiceFailure,
    /// It is tried again without anyone asking.
    waiting: bool,
    /// Its link still opens something.
    useful: bool,
}

pub(super) async fn unsent(db: &Db) -> Result<Vec<Unsent>> {
    Ok(sqlx::query_as(
        "SELECT e.id, e.message, e.recipient, t.name AS company, e.created_at, e.failure,
                e.state = 'waiting' AS waiting,
                e.content IS NOT NULL AND e.useful_until > now() AS useful
         FROM system.emails e LEFT JOIN system.tenants t ON t.id = e.tenant_id
         WHERE e.state <> 'sent' AND e.failure IS NOT NULL
         ORDER BY e.id DESC LIMIT 100",
    )
    .fetch_all(db.system())
    .await?)
}

pub(super) async fn send_again(db: &Db) -> Result<()> {
    sqlx::query(
        "UPDATE system.emails SET state = 'waiting', ended_at = NULL, attempts = 0,
                                  tried_since = now(), next_at = now()
         WHERE state <> 'sent' AND failure IS NOT NULL AND content IS NOT NULL
           AND useful_until > now()",
    )
    .execute(db.system())
    .await?;
    Ok(())
}

/// Sends what waits, for as long as the program runs.
pub async fn keep_sending_emails(db: Db, oidc: Arc<Oidc>) {
    loop {
        if let Err(error) = send_emails(&db, &oidc).await {
            tracing::error!(?error, "the e-mails cannot be sent");
        }
        tokio::time::sleep(PAUSE).await;
    }
}

#[derive(sqlx::FromRow)]
struct Taken {
    id: Uuid,
    recipient: String,
    content: Vec<u8>,
    attempts: i32,
    tried_since: DateTime<Utc>,
    useful_until: DateTime<Utc>,
}

/// Sends all those whose turn has come.
pub async fn send_emails(db: &Db, oidc: &Oidc) -> Result<()> {
    sweep(db).await?;
    let caller = oidc.caller();
    while let Some(email) = take(db).await? {
        let id = email.id;
        match send(db, &caller, &email).await? {
            Ok(()) => {
                sqlx::query(
                    "UPDATE system.emails
                     SET state = 'sent', ended_at = now(), content = NULL, failure = NULL
                     WHERE id = $1",
                )
                .bind(id)
                .execute(db.system())
                .await?;
            }
            Err(failure) => {
                // Neither whom it is for, nor what it says.
                tracing::warn!(%id, ?failure, attempts = email.attempts, "e-mail not sent");
                let next = next_try(&email, Utc::now());
                sqlx::query(
                    "UPDATE system.emails
                     SET failure = $2, next_at = COALESCE($3, next_at),
                         state = CASE WHEN $3 IS NULL THEN 'failed' ELSE 'waiting' END,
                         ended_at = CASE WHEN $3::timestamptz IS NULL THEN now() END
                     WHERE id = $1",
                )
                .bind(id)
                .bind(Json(failure))
                .bind(next)
                .execute(db.system())
                .await?;
            }
        }
    }
    Ok(())
}

/// What is of no use any more goes, its link first.
async fn sweep(db: &Db) -> Result<()> {
    sqlx::query(
        "UPDATE system.emails
         SET content = NULL, state = 'failed', ended_at = COALESCE(ended_at, now()),
             failure = COALESCE(failure, '{\"reason\": \"service_silent\"}')
         WHERE content IS NOT NULL AND useful_until <= now()",
    )
    .execute(db.system())
    .await?;
    sqlx::query("DELETE FROM system.emails WHERE ended_at < now() - make_interval(days => $1)")
        .bind(KEPT_DAYS)
        .execute(db.system())
        .await?;
    Ok(())
}

async fn take(db: &Db) -> Result<Option<Taken>> {
    Ok(sqlx::query_as(
        "UPDATE system.emails SET attempts = attempts + 1, next_at = $1
         WHERE id = (SELECT id FROM system.emails
                     WHERE state = 'waiting' AND next_at <= now() AND useful_until > now()
                     ORDER BY next_at LIMIT 1 FOR UPDATE SKIP LOCKED)
         RETURNING id, recipient, content, attempts, tried_since, useful_until",
    )
    .bind(Utc::now() + LEASE)
    .fetch_optional(db.system())
    .await?)
}

async fn send(
    db: &Db,
    caller: &Caller,
    email: &Taken,
) -> Result<std::result::Result<(), ServiceFailure>> {
    // Read each time: the key may have changed since the last one.
    let Some(mailer) = Mailer::find(db).await? else {
        return Ok(Err(ServiceFailure::ServiceKeyMissing));
    };
    let content = db.secret_key()?.decrypt(email.id, &email.content)?;
    let content: Content = serde_json::from_str(&content)?;
    Ok(mailer.send(caller, &email.recipient, &content).await)
}

/// Later and later, and `None` once it is given up.
fn next_try(email: &Taken, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let doublings = email.attempts.clamp(1, 6) - 1;
    let pause = TimeDelta::seconds(15 << doublings);
    let next = now + pause;
    (next < email.tried_since + TRIED_FOR && next < email.useful_until).then_some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_e_mail_is_tried_for_an_hour() {
        let start = Utc::now();
        let mut email = Taken {
            id: Uuid::nil(),
            recipient: String::new(),
            content: Vec::new(),
            attempts: 1,
            tried_since: start,
            useful_until: start + TimeDelta::days(7),
        };
        let mut now = start;
        while let Some(next) = next_try(&email, now) {
            assert!(next > now);
            now = next;
            email.attempts += 1;
        }
        assert!(now - start > TimeDelta::minutes(50), "{}", now - start);
        assert!(now - start < TRIED_FOR);
        assert!((8..20).contains(&email.attempts), "{}", email.attempts);
        // No longer than its link.
        email.useful_until = start + TimeDelta::seconds(5);
        assert_eq!(next_try(&email, start), None);
    }
}

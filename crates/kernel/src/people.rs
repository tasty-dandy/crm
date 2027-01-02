//! Someone asks not to be recognised any more. Their record stays, without anything that
//! tells who they are, and so does all that speaks of them: see [`forget`].
//!
//! The module that has the record empties it, its past included, then calls this. It is
//! done at once or not at all, and the history only changes by the functions of the
//! database made for that: `kernel.empty_past`, `kernel.empty_event`.
//!
//! A backup still has the person. Which records were anonymised is kept away from it, in
//! the system database, and it is done again when a backup is put back: see [`redo`].

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::types::Json;
use uuid::Uuid;

use crate::events::{self, FIELDS, Personal};
use crate::retention::leaving;
use crate::{Context, Db, Permission, Result, TenantTx, files};

/// What tells who a member is: the table, and the field. Their e-mail is in the system
/// database, and is known here with the rest.
pub const MEMBER: [(&str, &str); 2] = [("kernel.members", "name"), ("kernel.members", "email")];

/// Someone who is being anonymised, as all that speaks of them is found.
#[derive(Clone, Debug)]
pub struct Person {
    /// Type of their record, and its id.
    pub object: &'static str,
    pub id: Uuid,
    /// All those that they ever had here, in small letters.
    pub emails: Vec<String>,
    /// The same for the phones, each as [`phone_mark`] tells it.
    pub phones: Vec<String>,
    /// All their first and last names. Others have the same: nothing is found by them, but
    /// they go from what is known to be about this person.
    pub names: Vec<String>,
}

impl Person {
    pub fn new(
        object: &'static str,
        id: Uuid,
        emails: &[String],
        phones: &[String],
        names: &[String],
    ) -> Self {
        let mut emails: Vec<_> = emails.iter().map(|one| one.trim().to_lowercase()).collect();
        emails.retain(|one| !one.is_empty());
        let mut phones: Vec<_> = phones.iter().filter_map(|one| phone_mark(one)).collect();
        let mut names: Vec<_> = names.iter().map(|one| one.trim().to_owned()).collect();
        // A letter alone is everywhere.
        names.retain(|one| one.chars().count() > 1);
        for all in [&mut emails, &mut phones, &mut names] {
            all.sort();
            all.dedup();
        }
        Self {
            object,
            id,
            emails,
            phones,
            names,
        }
    }
}

/// The last figures of a number, that stay the same however it is written. `None` if it has
/// too few to tell someone. The same as `kernel.phone_mark`.
pub fn phone_mark(phone: &str) -> Option<String> {
    let digits: Vec<char> = phone.chars().filter(char::is_ascii_digit).collect();
    let start = digits.len().saturating_sub(9);
    (digits.len() >= 6).then(|| digits[start..].iter().collect())
}

/// Each value of some JSON, as a text.
pub fn texts(content: &Value, found: &mut Vec<String>) {
    match content {
        Value::String(text) => found.push(text.clone()),
        Value::Number(number) => found.push(number.to_string()),
        Value::Array(values) => values.iter().for_each(|value| texts(value, found)),
        Value::Object(fields) => fields.values().for_each(|value| texts(value, found)),
        Value::Null | Value::Bool(_) => {}
    }
}

/// The e-mails of a text, in small letters.
pub fn emails_in(text: &str) -> Vec<String> {
    let apart = |c: char| !(c.is_alphanumeric() || "._%+-@".contains(c));
    let words = text.split(apart).filter(|word| word.contains('@'));
    words
        .map(|word| word.trim_matches('.').to_lowercase())
        .collect()
}

/// Has every module empty what it keeps of someone.
pub async fn forget(tx: &mut TenantTx, person: &Person) -> Result<()> {
    let settings = tx.settings();
    for module in settings.modules() {
        module.forget(tx, person).await?;
    }
    files::forget(tx, person.id).await?;
    Ok(())
}

/// A message received that speaks of someone.
#[derive(Debug, sqlx::FromRow)]
pub struct Found {
    /// Id of its event.
    pub id: Uuid,
    pub service_id: Uuid,
    pub sender: String,
    /// The version of the contract that it follows, if it is known.
    pub contract_version: Option<String>,
    pub method: Option<String>,
    pub received_at: DateTime<Utc>,
    pub content: Json<Value>,
    /// It made or changed another record of the same type.
    pub changed_others: bool,
}

/// Those that made or changed their record, and those with one of their e-mails or phones.
/// A name alone is not enough: others have the same.
pub async fn messages(tx: &mut TenantTx, person: &Person) -> Result<Vec<Found>> {
    Ok(sqlx::query_as(
        r"SELECT event_id AS id, service_id, sender, contract_version, method,
                 received_at, content,
                 EXISTS (SELECT FROM kernel.events e WHERE (e.cause_id = event_id OR e.root_id = event_id)
                             AND e.object_type = $5 AND e.entity_id <> $1) AS changed_others
          FROM kernel.incoming WHERE content IS NOT NULL AND (
              event_id IN (SELECT e.cause_id FROM kernel.events e
                           WHERE e.entity_id = $1 AND e.cause_id IS NOT NULL
                           UNION SELECT e.root_id FROM kernel.events e
                           WHERE e.entity_id = $1 AND e.root_id IS NOT NULL)
              -- Reading each value is long: only where there may be something.
              OR (EXISTS (SELECT FROM unnest($2) one WHERE strpos(lower(content::text), one) > 0)
                  OR EXISTS (SELECT FROM unnest($3) one
                             WHERE strpos(regexp_replace(content::text, '\D', '', 'g'), one) > 0))
                 AND kernel.speaks_of(content - $4, $2, $3))
          ORDER BY received_at DESC, event_id",
    )
    .bind(person.id)
    .bind(&person.emails)
    .bind(&person.phones)
    .bind(FIELDS.map(str::to_owned).to_vec())
    .bind(person.object)
    .fetch_all(tx.conn())
    .await?)
}

/// Empties what a message says of people, and all that speaks of this one. It is then like
/// those whose date has passed: see [`crate::events::Personal`]. Nothing more will be done
/// with it.
pub async fn empty_message(
    tx: &mut TenantTx,
    person: &Person,
    message: Uuid,
    personal: Personal,
) -> Result<()> {
    events::forget(tx, person, message, personal).await
}

/// A record that was anonymised, and by whom.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Anonymised {
    pub object: String,
    pub record_id: Uuid,
    pub anonymised_at: DateTime<Utc>,
    /// An actor, as the journal has it.
    pub anonymised_by: String,
}

impl Anonymised {
    /// Done now, by whoever asks.
    pub fn now(tx: &TenantTx, object: &str, record_id: Uuid) -> Self {
        Self {
            object: object.to_owned(),
            record_id,
            anonymised_at: Utc::now(),
            anonymised_by: tx.context().actor.clone(),
        }
    }
}

/// Has an anonymisation done again after a backup is put back: see
/// [`TenantTx::note_anonymised`].
pub(crate) async fn remember(db: &Db, ctx: &Context, done: &Anonymised) -> Result<()> {
    let mut system = db.begin_system(ctx, Permission::Admin).await?;
    sqlx::query(
        "INSERT INTO system.anonymised (tenant_id, object, record_id, anonymised_at, anonymised_by)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (tenant_id, object, record_id) DO UPDATE
             SET anonymised_at = excluded.anonymised_at, anonymised_by = excluded.anonymised_by",
    )
    .bind(ctx.tenant_id())
    .bind(&done.object)
    .bind(done.record_id)
    .bind(done.anonymised_at)
    .bind(&done.anonymised_by)
    .execute(system.conn())
    .await?;
    system.commit().await
}

/// It was not done after all.
pub(crate) async fn unremember(db: &Db, ctx: &Context, done: &Anonymised) -> Result<()> {
    let mut system = db.begin_system(ctx, Permission::Admin).await?;
    sqlx::query("DELETE FROM system.anonymised WHERE object = $1 AND record_id = $2")
        .bind(&done.object)
        .bind(done.record_id)
        .execute(system.conn())
        .await?;
    system.commit().await
}

/// Does again, in a database just filled with a backup, all that was done since.
pub(crate) async fn redo(db: &Db, tx: &mut TenantTx) -> Result<()> {
    let ctx = tx.context().clone();
    let mut system = db.begin_system(&ctx, Permission::Admin).await?;
    let all: Vec<Anonymised> = sqlx::query_as(
        "SELECT object, record_id, anonymised_at, anonymised_by FROM system.anonymised
         ORDER BY anonymised_at, record_id",
    )
    .fetch_all(system.conn())
    .await?;
    drop(system);
    let settings = tx.settings();
    leaving::brought_back(tx).await?;
    for done in &all {
        for module in settings.modules() {
            module.anonymise_again(tx, done).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_is_the_same_however_it_is_written() {
        let written = ["06 12 34 56 78", "+33 6.12.34.56.78", "0033612345678"];
        for one in written {
            assert_eq!(phone_mark(one).as_deref(), Some("612345678"), "{one}");
        }
        assert_eq!(phone_mark("3615"), None);
        assert_eq!(phone_mark("poste 12"), None);
    }

    #[test]
    fn nothing_empty_tells_someone() {
        let [emails, phones] =
            [["Julie@Example.com ", ""], ["12", "0612345678"]].map(|all| all.map(str::to_owned));
        let names = ["Julie", " ", "L"].map(str::to_owned);
        let person = Person::new("contact", Uuid::nil(), &emails, &phones, &names);
        assert_eq!(person.names, ["Julie"]);
        assert_eq!(person.emails, ["julie@example.com"]);
        assert_eq!(person.phones, ["612345678"]);
    }

    #[test]
    fn the_emails_of_a_text_are_found() {
        let text = "Pour Julie <Julie.Lambert@Example.com>, copie à paul@example.com.";
        assert_eq!(
            emails_in(text),
            ["julie.lambert@example.com", "paul@example.com"]
        );
        assert!(emails_in("rien ici").is_empty());
    }
}

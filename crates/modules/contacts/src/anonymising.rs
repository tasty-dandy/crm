//! Someone asks not to be recognised any more. Their record stays, archived for good, with
//! nothing that tells who they are, and so does its past. What the other modules keep of
//! them goes too: see [`crm_kernel::people`].

use std::collections::{HashMap, HashSet};

use axum::extract::State;
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use crm_kernel::culture::{self, Names};
use crm_kernel::deeds::{Asks, Deed, Place};
use crm_kernel::http::{Json, Path};
use crm_kernel::people::{self, Anonymised, Found, Person, phone_mark};
use crm_kernel::{Context, Db, Permission, Result, TenantTx, actor_name, events, merging};
use crm_schemas::Table;
use serde::Serialize;
use serde_json::{Map, Value, json};
use ts_rs::TS;
use uuid::Uuid;

use crate::{EMAIL_TABLE, LINKS, PHONE_TABLE, TABLE, objects, store};

/// Type of the records of this module.
pub const CONTACT: &str = "contact";
/// Their last name from then on.
const NOBODY: Names = Names::new(
    "Personne anonymisée",
    "Anonymised person",
    "Persona anonimizada",
    "Anonymisierte Person",
    "Persona anonimizzata",
);

pub const ANONYMISE: &str = "anonymise";
const ANONYMISES: Names = Names::new(
    "Anonymiser",
    "Anonymise",
    "Anonimizar",
    "Anonymisieren",
    "Anonimizza",
);
const SURE: Names = Names::new(
    "Son nom, ses e-mails, ses téléphones et ses autres données personnelles disparaissent de sa fiche, de l'historique et des messages reçus. C'est définitif.",
    "Their name, emails, phones and other personal data disappear from their record, from the history and from the messages received. This is permanent.",
    "Su nombre, sus correos, sus teléfonos y sus demás datos personales desaparecen de su ficha, del historial y de los mensajes recibidos. Es definitivo.",
    "Name, E-Mails, Telefonnummern und alle anderen personenbezogenen Angaben verschwinden aus dem Eintrag, aus dem Verlauf und aus den empfangenen Nachrichten. Das ist endgültig.",
    "Il nome, le e-mail, i telefoni e gli altri dati personali scompaiono dalla scheda, dalla cronologia e dai messaggi ricevuti. È definitivo.",
);

/// What can be done with this contact, even archived. Nothing once they are anonymised.
pub fn deed(tx: &TenantTx, place: &Place) -> Option<Deed> {
    let waits = place.object() == CONTACT && place.on.is_some_and(|one| !one.closed);
    waits.then(|| place.deed(tx, ANONYMISE, ANONYMISES, Permission::Admin))
}

pub fn asks() -> Asks {
    Asks {
        confirmation: Some(SURE.into()),
        ..Asks::default()
    }
}

/// When it was done, and who did it.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ContactAnonymised")]
pub struct Done {
    at: DateTime<Utc>,
    /// `null`: the CRM itself, or someone who has no name any more.
    by: Option<String>,
}

pub async fn done(tx: &mut TenantTx, id: Uuid) -> Result<Option<Done>> {
    let found: Option<(DateTime<Utc>, Option<String>)> = sqlx::query_as(
        "SELECT anonymised_at, anonymised_by FROM contacts.contacts
         WHERE id = $1 AND anonymised_at IS NOT NULL",
    )
    .bind(id)
    .fetch_optional(tx.conn())
    .await?;
    let Some((at, by)) = found else {
        return Ok(None);
    };
    let by = match by {
        Some(by) => actor_name(tx, &by).await?,
        None => None,
    };
    Ok(Some(Done { at, by }))
}

/// What anonymising someone empties elsewhere, before it is done.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ContactAnonymising")]
pub struct Coming {
    /// Messages received that speak of them.
    messages: usize,
    /// Among them, those that speak of other contacts too: what they say of them goes as
    /// well. The last ones first.
    shared: Vec<Shared>,
}

/// Such a message.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ContactSharedMessage")]
struct Shared {
    /// Id of its event, in the journal.
    id: Uuid,
    sender: String,
    method: Option<String>,
    received_at: DateTime<Utc>,
}

/// Nothing is written.
pub async fn preview(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Coming>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let contact = store::get(&mut tx, id).await?;
    if contact.anonymised_at.is_some() {
        let shared = Vec::new();
        return Ok(Json(Coming {
            messages: 0,
            shared,
        }));
    }
    let person = person(&mut tx, id).await?;
    let found = people::messages(&mut tx, &person).await?;
    let messages = found.len();
    let others = others(&mut tx, id, &found).await?;
    let shared = found.into_iter().filter(|one| others.contains(&one.id));
    let shared = shared.map(|one| Shared {
        id: one.id,
        sender: one.sender,
        method: one.method,
        received_at: one.received_at,
    });
    Ok(Json(Coming {
        messages,
        shared: shared.collect(),
    }))
}

/// Cannot be undone. Does nothing if it is done already.
pub async fn anonymise(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    for_good(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// With those that were merged into them: they are the same person. Does nothing if it is done
/// already.
pub async fn for_good(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    // What was merged is only anonymised with the one that was kept.
    let kept = merging::kept(tx, id).await?;
    store::lock(tx, kept).await?;
    let mut all = merging::merged_into(tx, kept).await?;
    all.push(kept);
    for id in all {
        if store::get(tx, id).await?.anonymised_at.is_none() {
            let done = Anonymised::now(tx, CONTACT, id);
            empty(tx, &done).await?;
            tx.note_anonymised(done);
        }
    }
    Ok(())
}

/// The same after a backup from before was put back.
pub async fn again(tx: &mut TenantTx, done: &Anonymised) -> Result<()> {
    if done.object != CONTACT {
        return Ok(());
    }
    let waits: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM contacts.contacts WHERE id = $1 AND anonymised_at IS NULL FOR UPDATE",
    )
    .bind(done.record_id)
    .fetch_optional(tx.conn())
    .await?;
    match waits {
        Some(_) => empty(tx, done).await,
        None => Ok(()),
    }
}

/// With all the names, the e-mails and the phones that they ever had here.
async fn person(tx: &mut TenantTx, id: Uuid) -> Result<Person> {
    let emails: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT data ->> 'value' FROM contacts.emails_history
         WHERE data ->> 'contact_id' = $1 AND data ->> 'value' IS NOT NULL",
    )
    .bind(id.to_string())
    .fetch_all(tx.conn())
    .await?;
    let phones: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT data ->> 'value' FROM contacts.phones_history
         WHERE data ->> 'contact_id' = $1 AND data ->> 'value' IS NOT NULL",
    )
    .bind(id.to_string())
    .fetch_all(tx.conn())
    .await?;
    let names: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT name FROM contacts.contacts_history,
             unnest(ARRAY[data ->> 'first_name', data ->> 'last_name']) name
         WHERE row_id = $1 AND name IS NOT NULL",
    )
    .bind(id)
    .fetch_all(tx.conn())
    .await?;
    Ok(Person::new(CONTACT, id, &emails, &phones, &names))
}

/// Whoever calls locked the contact.
pub async fn empty(tx: &mut TenantTx, done: &Anonymised) -> Result<()> {
    let id = done.record_id;
    let person = person(tx, id).await?;
    for delete in [
        "DELETE FROM contacts.emails WHERE contact_id = $1",
        "DELETE FROM contacts.phones WHERE contact_id = $1",
        "DELETE FROM contacts.activity WHERE contact_id = $1",
        "DELETE FROM contacts.announced WHERE contact_id = $1",
    ] {
        sqlx::query(delete).bind(id).execute(tx.conn()).await?;
    }
    LINKS.empty(tx, id, &["job_title"]).await?;
    let linked = crm_schemas::ever_linked_to(tx, &TABLE).await?;
    for table in &linked {
        table.empty(tx, id, &[]).await?;
    }
    TABLE.empty(tx, id, &[]).await?;
    let nobody = NOBODY.get(culture::reference(tx).await?.language());
    // The last one: nothing of them changes after that.
    sqlx::query(
        "UPDATE contacts.contacts
         SET first_name = NULL, last_name = $2, archived_at = COALESCE(archived_at, $3),
             anonymised_at = $3, anonymised_by = $4, version = version + 1, updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(nobody)
    .bind(done.anonymised_at)
    .bind(&done.anonymised_by)
    .execute(tx.conn())
    .await?;
    events::record(tx, objects::CONTACT_ANONYMISED, id).await?;

    let value = Map::from_iter([("value".to_owned(), json!(""))]);
    let name = Map::from_iter([("last_name".to_owned(), json!(nobody))]);
    let none = Map::new();
    let own: [(&Table, &[&str], &Map<String, Value>); 4] = [
        (
            &TABLE,
            &[
                "id",
                "assigned_user_id",
                "version",
                "created_at",
                "updated_at",
                "archived_at",
                "anonymised_at",
                "anonymised_by",
            ],
            &name,
        ),
        (&LINKS, &["id", "contact_id", "account_id"], &none),
        (
            &EMAIL_TABLE,
            &["id", "contact_id", "kind", "kind_list"],
            &value,
        ),
        (
            &PHONE_TABLE,
            &["id", "contact_id", "kind", "kind_list"],
            &value,
        ),
    ];
    for (table, kept, instead) in own {
        table.empty_past(tx, id, kept, instead).await?;
    }
    for table in &linked {
        let kept = ["id", crm_schemas::LINKED_OWNER, crm_schemas::LINKED_ROW];
        table.empty_past(tx, id, &kept, &none).await?;
    }
    people::forget(tx, &person).await
}

/// Those of these messages that speak of another contact: they changed it, or have one of
/// its e-mails or phones.
async fn others(tx: &mut TenantTx, id: Uuid, found: &[Found]) -> Result<HashSet<Uuid>> {
    let mut emails: HashMap<String, Vec<Uuid>> = HashMap::new();
    let mut phones: HashMap<String, Vec<Uuid>> = HashMap::new();
    for message in found {
        let mut said = Vec::new();
        texts(&message.content, &mut said);
        for text in said {
            for email in emails_in(&text) {
                emails.entry(email).or_default().push(message.id);
            }
            if let Some(mark) = phone_mark(&text) {
                phones.entry(mark).or_default().push(message.id);
            }
        }
    }
    let theirs: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT value FROM contacts.emails WHERE contact_id <> $1 AND value = ANY ($2)",
    )
    .bind(id)
    .bind(emails.keys().cloned().collect::<Vec<_>>())
    .fetch_all(tx.conn())
    .await?;
    let marks: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT mark FROM contacts.phones, kernel.phone_mark(value) mark
         WHERE contact_id <> $1 AND mark = ANY ($2)",
    )
    .bind(id)
    .bind(phones.keys().cloned().collect::<Vec<_>>())
    .fetch_all(tx.conn())
    .await?;
    let theirs = theirs.iter().filter_map(|email| emails.get(email));
    let marks = marks.iter().filter_map(|mark| phones.get(mark));
    let said = theirs.chain(marks).flatten().copied();
    let changed = found.iter().filter(|one| one.changed_others);
    Ok(said.chain(changed.map(|one| one.id)).collect())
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

#[cfg(test)]
mod tests {
    use super::*;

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

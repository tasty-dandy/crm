//! The Listmonk that sends the e-mails of the CRM. Whoever administers the CRM links it, once
//! for all the tenants. Without it, nothing is sent: people hand over the links themselves.
//!
//! The CRM keeps its texts. Listmonk only has one template, which shows the subject and the
//! page that come with each e-mail.

use axum::extract::State;
use axum::http::{Request, StatusCode, header};
use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;
use uuid::Uuid;

use super::letter::{Letter, Look, Message, Values};
use super::queue::{self, Unsent};
use crate::auth::{Oidc, Services, SignedIn, check_right, count_attempt};
use crate::culture::Language;
use crate::http::Json;
use crate::services::{Caller, Secret, ServiceFailure, Url};
use crate::text::{normalized_email, required};
use crate::{Db, Error, Reason, Result};

/// The name of the template in Listmonk. It tells whoever sees it there not to touch it.
const TEMPLATE: &str = "CRM (do not edit)";
/// Neither is a text that the CRM writes in the template itself: what a tenant types there
/// cannot be run by Listmonk.
const SUBJECT: &str = "{{ .Tx.Data.subject }}";
const PAGE: &str = "{{ Safe .Tx.Data.html }}";
/// Trials that someone may ask for in a quarter of an hour.
const MAX_TRIALS: i32 = 10;

type Answer<T> = std::result::Result<T, ServiceFailure>;

/// What is ready to leave.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Content {
    pub subject: String,
    pub html: String,
}

pub(super) struct Mailer {
    address: Url,
    api_user: String,
    key: Secret,
    sender_name: String,
    sender_email: String,
    template_id: i64,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    address: String,
    api_user: String,
    access_key: Vec<u8>,
    sender_name: String,
    sender_email: String,
    template_id: i64,
    tried_at: Option<DateTime<Utc>>,
}

async fn row(db: &Db) -> Result<Option<Row>> {
    let query = "SELECT id, address, api_user, access_key, sender_name, sender_email,
                        template_id, tried_at
                 FROM system.mailer";
    Ok(sqlx::query_as(query).fetch_optional(db.system()).await?)
}

/// Whether the e-mails of the CRM leave by themselves. Their links need its address.
pub(crate) async fn is_ready(db: &Db, oidc: &Oidc) -> Result<bool> {
    if oidc.general_origin().is_none() {
        return Ok(false);
    }
    let linked = sqlx::query_scalar("SELECT EXISTS (SELECT FROM system.mailer)");
    Ok(linked.fetch_one(db.system()).await?)
}

/// Who the e-mails come from.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "EmailSender")]
pub(super) struct Sender {
    name: String,
    email: String,
}

pub(super) async fn sender(db: &Db) -> Result<Option<Sender>> {
    Ok(row(db).await?.map(|row| Sender {
        name: row.sender_name,
        email: row.sender_email,
    }))
}

impl Mailer {
    pub async fn find(db: &Db) -> Result<Option<Self>> {
        row(db).await?.map(|row| Self::read(db, row)).transpose()
    }

    fn read(db: &Db, row: Row) -> Result<Self> {
        let key = db.secret_key()?.decrypt(row.id, &row.access_key)?;
        Ok(Self {
            address: Url::parse(&row.address)
                .map_err(|_| Error::Internal("unreadable address of Listmonk".to_owned()))?,
            api_user: row.api_user,
            key: Secret::stored(key),
            sender_name: row.sender_name,
            sender_email: row.sender_email,
            template_id: row.template_id,
        })
    }

    async fn ask(
        &self,
        caller: &Caller,
        method: &str,
        path: &str,
        body: Option<serde_json::Value>,
    ) -> Answer<Vec<u8>> {
        let address = self.address.as_str().trim_end_matches('/');
        let body = body.map_or_else(Vec::new, |body| body.to_string().into_bytes());
        let request = Request::builder()
            .method(method)
            .uri(format!("{address}/api/{path}"))
            .header(
                header::AUTHORIZATION,
                format!("token {}:{}", self.api_user, self.key.reveal()),
            )
            .header(header::CONTENT_TYPE, "application/json")
            .body(body)
            // Only signs that no key has can prevent it.
            .map_err(|_| ServiceFailure::ServiceKeyRefused)?;
        Ok(caller.ask(request).await?.into_body())
    }

    /// Makes the template, or puts it back as it must be. It proves the key too.
    async fn prepare(&mut self, caller: &Caller) -> Answer<()> {
        let wanted = json!({
            "name": TEMPLATE, "type": "tx", "subject": SUBJECT, "body": PAGE,
        });
        if let Some(id) = self.template(caller).await? {
            self.template_id = id;
            let path = format!("templates/{id}");
            self.ask(caller, "PUT", &path, Some(wanted)).await?;
            return Ok(());
        }
        self.ask(caller, "POST", "templates", Some(wanted)).await?;
        let made = self.template(caller).await?;
        self.template_id = made.ok_or(ServiceFailure::ServiceUnreadable)?;
        Ok(())
    }

    async fn template(&self, caller: &Caller) -> Answer<Option<i64>> {
        #[derive(Deserialize)]
        struct Template {
            id: i64,
            name: String,
            #[serde(rename = "type")]
            kind: String,
        }
        let all = self.ask(caller, "GET", "templates?no_body=true", None);
        let all: Vec<Template> = read(&all.await?)?;
        let own = |template: &&Template| template.name == TEMPLATE && template.kind == "tx";
        Ok(all.iter().find(own).map(|template| template.id))
    }

    pub async fn send(&self, caller: &Caller, to: &str, content: &Content) -> Answer<()> {
        let sender = format!("{} <{}>", quoted(&self.sender_name), self.sender_email);
        let body = json!({
            // Whoever receives it is not a subscriber of Listmonk.
            "subscriber_mode": "external",
            "subscriber_emails": [to],
            "template_id": self.template_id,
            "from_email": sender,
            "content_type": "html",
            "data": content,
        });
        self.ask(caller, "POST", "tx", Some(body)).await.map(drop)
    }
}

/// A name in the address of a sender.
fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Listmonk puts what it gives in `data`.
fn read<T: DeserializeOwned>(body: &[u8]) -> Answer<T> {
    #[derive(Deserialize)]
    struct Wrapped<T> {
        data: T,
    }
    let read: Wrapped<T> =
        serde_json::from_slice(body).map_err(|_| ServiceFailure::ServiceUnreadable)?;
    Ok(read.data)
}

/// The link with Listmonk. Its key is never shown again.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct MailerSettings {
    /// Nothing as long as Listmonk is not linked.
    mailer: Option<LinkedMailer>,
    /// Without a general address, links would lead nowhere: nothing can be linked.
    has_address: bool,
    /// The last e-mails that did not leave, or not yet, and why.
    unsent: Vec<Unsent>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct LinkedMailer {
    address: String,
    api_user: String,
    sender_name: String,
    sender_email: String,
    /// The last trial that left.
    tried_at: Option<DateTime<Utc>>,
}

async fn content(db: &Db, oidc: &Oidc) -> Result<Json<MailerSettings>> {
    Ok(Json(MailerSettings {
        mailer: row(db).await?.map(|row| LinkedMailer {
            address: row.address,
            api_user: row.api_user,
            sender_name: row.sender_name,
            sender_email: row.sender_email,
            tried_at: row.tried_at,
        }),
        has_address: oidc.general_origin().is_some(),
        unsent: queue::unsent(db).await?,
    }))
}

pub(super) async fn settings(
    State(Services { db, oidc }): State<Services>,
    signed_in: SignedIn,
) -> Result<Json<MailerSettings>> {
    check_right(&signed_in)?;
    content(&db, &oidc).await
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub(super) struct MailerInput {
    address: String,
    api_user: String,
    /// The one that is known stays, if this is empty and it goes to the same place.
    key: Option<String>,
    sender_name: String,
    sender_email: String,
}

fn address(typed: String, caller: &Caller) -> Result<Url> {
    let typed = required("address", typed)?;
    let refused = || Error::invalid(Reason::InvalidAddress).on("address");
    let url = Url::parse(&typed).map_err(|_| refused())?;
    let plain = url.query().is_none() && url.fragment().is_none() && url.username().is_empty();
    if plain && url.password().is_none() && caller.allows(&url) {
        Ok(url)
    } else {
        Err(refused())
    }
}

/// Nothing is kept unless Listmonk answers, with this key.
pub(super) async fn link(
    State(Services { db, oidc }): State<Services>,
    signed_in: SignedIn,
    Json(input): Json<MailerInput>,
) -> Result<Json<MailerSettings>> {
    check_right(&signed_in)?;
    let secret_key = db.secret_key()?;
    if oidc.general_origin().is_none() {
        return Err(Error::conflict(Reason::NoGeneralAddress));
    }
    let caller = oidc.caller();
    let address = address(input.address, &caller)?;
    let api_user = required("api_user", input.api_user)?;
    if api_user.contains(':') {
        return Err(Error::invalid(Reason::ForbiddenCharacter).on("api_user"));
    }
    let sender_name = required("sender_name", input.sender_name)?;
    let sender_email =
        normalized_email(&input.sender_email).map_err(|error| error.on("sender_email"))?;
    if sender_email.contains(['<', '>', '"', ',']) {
        return Err(Error::invalid(Reason::InvalidEmail).on("sender_email"));
    }
    let typed = input.key.filter(|key| !key.trim().is_empty());
    let key = match typed {
        Some(key) => Secret::new("key", &key)?,
        None => {
            // It would go to someone else otherwise.
            let known = Mailer::find(&db).await?;
            let same = known.filter(|known| known.address == address && known.api_user == api_user);
            same.ok_or_else(|| Error::invalid(Reason::Required).on("key"))?
                .key
        }
    };
    let mut mailer = Mailer {
        address,
        api_user,
        key,
        sender_name,
        sender_email,
        template_id: 0,
    };
    if let Err(failure) = mailer.prepare(&caller).await {
        let field = match failure {
            ServiceFailure::ServiceKeyRefused => "key",
            _ => "address",
        };
        return Err(Error::from(failure).on(field));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO system.mailer AS m
             (id, address, api_user, access_key, sender_name, sender_email, template_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (single) DO UPDATE SET
             id = excluded.id, address = excluded.address, api_user = excluded.api_user,
             access_key = excluded.access_key, sender_name = excluded.sender_name,
             sender_email = excluded.sender_email, template_id = excluded.template_id,
             tried_at = NULL",
    )
    .bind(id)
    .bind(mailer.address.as_str())
    .bind(&mailer.api_user)
    .bind(secret_key.encrypt(id, mailer.key.reveal())?)
    .bind(&mailer.sender_name)
    .bind(&mailer.sender_email)
    .bind(mailer.template_id)
    .execute(db.system())
    .await?;
    content(&db, &oidc).await
}

pub(super) async fn unlink(
    State(Services { db, .. }): State<Services>,
    signed_in: SignedIn,
) -> Result<StatusCode> {
    check_right(&signed_in)?;
    sqlx::query("DELETE FROM system.mailer")
        .execute(db.system())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Sends at once, to tell what becomes of it. Only ever to whoever asks.
pub(super) async fn send_trial(
    db: &Db,
    oidc: &Oidc,
    person: (Uuid, &str),
    language: Language,
    letter: &Letter,
) -> Result<()> {
    let origin = (oidc.general_origin()).ok_or(Error::conflict(Reason::NoGeneralAddress))?;
    let mailer = Mailer::find(db).await?;
    let mailer = mailer.ok_or(Error::conflict(Reason::NoMailer))?;
    let (id, email) = person;
    count_attempt(db.system(), &format!("email-trial:{id}"), MAX_TRIALS).await?;
    let content = Content {
        subject: letter.subject.clone(),
        html: letter.html(language, &origin),
    };
    Ok(mailer.send(&oidc.caller(), email, &content).await?)
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub(super) struct TrialInput {
    language: Language,
}

pub(super) async fn try_it(
    State(Services { db, oidc }): State<Services>,
    signed_in: SignedIn,
    Json(TrialInput { language }): Json<TrialInput>,
) -> Result<Json<MailerSettings>> {
    check_right(&signed_in)?;
    let (values, look) = (Values::default(), Look::default());
    let letter = Letter::new(Message::Trial, language, None, &values, &look);
    let person = (signed_in.user.id, signed_in.user.email.as_str());
    send_trial(&db, &oidc, person, language, &letter).await?;
    sqlx::query("UPDATE system.mailer SET tried_at = now()")
        .execute(db.system())
        .await?;
    content(&db, &oidc).await
}

/// Tries again all those that were given up and are still of use.
pub(super) async fn send_again(
    State(Services { db, oidc }): State<Services>,
    signed_in: SignedIn,
) -> Result<Json<MailerSettings>> {
    check_right(&signed_in)?;
    queue::send_again(&db).await?;
    content(&db, &oidc).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_the_sender_cannot_add_an_address() {
        assert_eq!(quoted("CRM"), "\"CRM\"");
        assert_eq!(quoted("a\" <x@y.z>, \\"), "\"a\\\" <x@y.z>, \\\\\"");
    }
}

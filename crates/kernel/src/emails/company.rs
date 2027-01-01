//! What a tenant changes in its e-mails: their texts, in each of its languages, its logo and
//! its color. Never who sends them, their link, nor the sentences around it.

use std::sync::Arc;

use axum::extract::State;
use axum::http::header::{CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE};
use axum::http::header::{HeaderName, X_CONTENT_TYPE_OPTIONS};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use chrono::{TimeDelta, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use ts_rs::TS;
use uuid::Uuid;

use super::letter::{self, COLOR, Draft, Letter, Look, Message, Values, Variable, day};
use super::mailer::{Sender, send_trial, sender};
use super::standard;
use crate::auth::{
    EMAIL_LOOK_UPDATED, EMAIL_TEXT_CREATED, EMAIL_TEXT_DELETED, EMAIL_TEXT_UPDATED, Oidc, Services,
    actor_name,
};
use crate::culture::{self, Language};
use crate::db::SystemTx;
use crate::environments::check_production;
use crate::http::{Json, Path};
use crate::{Context, Db, Error, Permission, Reason, Result, events, timezone};

/// Of a logo, in bytes: it goes with each e-mail that is read.
const MAX_LOGO: usize = 200_000;
/// Before its name, in the address of a logo.
const LOGOS: &str = "/api/auth/email-logo";

pub(crate) fn routes(oidc: Arc<Oidc>) -> Router<Db> {
    Router::new()
        .route("/emails", get(settings))
        .route("/emails/look", put(change_look))
        .route("/emails/preview", post(preview))
        .route("/emails/trial", post(try_it))
        .route("/emails/{message}/{language}", put(write).delete(back))
        .layer(Extension(oidc))
}

/// The e-mails of a tenant.
#[derive(Serialize, TS)]
#[ts(export)]
struct TenantEmails {
    /// Nothing as long as the CRM sends no e-mail.
    sender: Option<Sender>,
    /// Those of the tenant, its own one first.
    languages: Vec<Language>,
    messages: Vec<TenantEmail>,
    look: EmailLook,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct TenantEmail {
    message: Message,
    variables: &'static [Variable],
    texts: Vec<EmailText>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct EmailText {
    language: Language,
    /// That of the CRM.
    standard: Draft,
    /// That of the tenant, if it changed it.
    own: Option<Draft>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct EmailLook {
    color: String,
    /// That of the CRM.
    standard_color: &'static str,
    /// Address of the picture, at this site.
    logo: Option<String>,
}

#[derive(sqlx::FromRow)]
struct OwnText {
    message: Message,
    language: String,
    #[sqlx(flatten)]
    draft: Draft,
}

/// For the administrators of a tenant, never of a copy: it sends nothing.
async fn begin(db: &Db, ctx: &Context) -> Result<SystemTx> {
    let tx = db.begin_system(ctx, Permission::Admin).await?;
    check_production(db, ctx.tenant_id).await?;
    Ok(tx)
}

async fn languages(db: &Db, ctx: &Context) -> Result<Vec<Language>> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    culture::languages(&mut tx).await
}

async fn known_look(conn: &mut PgConnection) -> Result<(Option<String>, Option<Uuid>)> {
    let found = sqlx::query_as("SELECT color, logo_id FROM system.email_looks")
        .fetch_optional(conn)
        .await?;
    Ok(found.unwrap_or_default())
}

async fn content(db: &Db, ctx: &Context) -> Result<Json<TenantEmails>> {
    let mut tx = begin(db, ctx).await?;
    let own: Vec<OwnText> =
        sqlx::query_as("SELECT message, language, subject, body, button FROM system.email_texts")
            .fetch_all(tx.conn())
            .await?;
    let (color, logo) = known_look(tx.conn()).await?;
    drop(tx);
    let languages = languages(db, ctx).await?;
    let texts = |message: Message| {
        let text = |language: &Language| EmailText {
            language: *language,
            standard: standard::draft(message, *language),
            own: own
                .iter()
                .find(|own| own.message == message && own.language == language.code())
                .map(|own| own.draft.clone()),
        };
        languages.iter().map(text).collect()
    };
    let messages = Message::OF_TENANTS.map(|message| TenantEmail {
        message,
        variables: message.variables(),
        texts: texts(message),
    });
    Ok(Json(TenantEmails {
        sender: sender(db).await?,
        messages: messages.into(),
        languages,
        look: EmailLook {
            color: color.unwrap_or_else(|| COLOR.to_owned()),
            standard_color: COLOR,
            logo: logo.map(|id| format!("{LOGOS}/{id}")),
        },
    }))
}

async fn settings(State(db): State<Db>, ctx: Context) -> Result<Json<TenantEmails>> {
    content(&db, &ctx).await
}

/// One that the tenant writes, in one of its languages.
async fn check(db: &Db, ctx: &Context, message: Message, language: Language) -> Result<()> {
    if !Message::OF_TENANTS.contains(&message) {
        return Err(Error::NotFound);
    }
    if languages(db, ctx).await?.contains(&language) {
        Ok(())
    } else {
        Err(Error::invalid(Reason::ClosedCulture).on("language"))
    }
}

async fn write(
    State(db): State<Db>,
    ctx: Context,
    Path((message, language)): Path<(Message, Language)>,
    Json(draft): Json<Draft>,
) -> Result<Json<TenantEmails>> {
    let mut tx = begin(&db, &ctx).await?;
    check(&db, &ctx, message, language).await?;
    let draft = draft.validated()?;
    // The text of the CRM is not a change: it follows that of the next versions.
    if draft == standard::draft(message, language) {
        drop(tx);
        return back(State(db), ctx, Path((message, language))).await;
    }
    let (id, created): (Uuid, bool) = sqlx::query_as(
        "INSERT INTO system.email_texts AS e (id, message, language, subject, body, button)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (tenant_id, message, language) DO UPDATE
             SET subject = excluded.subject, body = excluded.body, button = excluded.button
         RETURNING id, id = $1",
    )
    .bind(Uuid::now_v7())
    .bind(message)
    .bind(language.code())
    .bind(&draft.subject)
    .bind(&draft.body)
    .bind(&draft.button)
    .fetch_one(tx.conn())
    .await?;
    let event = if created {
        EMAIL_TEXT_CREATED
    } else {
        EMAIL_TEXT_UPDATED
    };
    events::record_system(&mut tx, event, id).await?;
    tx.commit().await?;
    content(&db, &ctx).await
}

/// Back to the text of the CRM.
async fn back(
    State(db): State<Db>,
    ctx: Context,
    Path((message, language)): Path<(Message, Language)>,
) -> Result<Json<TenantEmails>> {
    let mut tx = begin(&db, &ctx).await?;
    let gone: Option<Uuid> = sqlx::query_scalar(
        "DELETE FROM system.email_texts WHERE message = $1 AND language = $2 RETURNING id",
    )
    .bind(message)
    .bind(language.code())
    .fetch_optional(tx.conn())
    .await?;
    if let Some(id) = gone {
        events::record_system(&mut tx, EMAIL_TEXT_DELETED, id).await?;
    }
    tx.commit().await?;
    content(&db, &ctx).await
}

#[derive(Deserialize, TS)]
#[serde(tag = "logo", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
enum EmailLookInput {
    /// As it is, or none.
    Keep {
        color: String,
    },
    Remove {
        color: String,
    },
    /// Its content is in Base64: a PNG or a JPEG.
    Replace {
        color: String,
        content: String,
    },
}

/// Only pictures that every mail program shows, and that hold no program.
fn picture(content: &str) -> Result<(&'static str, Vec<u8>)> {
    let refused = |reason| Error::invalid(reason).on("logo");
    // Before it is decoded.
    if content.len() / 4 * 3 > MAX_LOGO + 3 {
        return Err(refused(Reason::FileTooLarge { max: MAX_LOGO }));
    }
    let bytes = BASE64_STANDARD.decode(content);
    let bytes = bytes.map_err(|_| refused(Reason::NotAPicture))?;
    if bytes.len() > MAX_LOGO {
        return Err(refused(Reason::FileTooLarge { max: MAX_LOGO }));
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok(("image/png", bytes))
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Ok(("image/jpeg", bytes))
    } else {
        Err(refused(Reason::NotAPicture))
    }
}

async fn change_look(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<EmailLookInput>,
) -> Result<Json<TenantEmails>> {
    let mut tx = begin(&db, &ctx).await?;
    // One at a time: the picture kept must be the one that is shown.
    sqlx::query("SELECT FROM system.tenants WHERE id = $1 FOR NO KEY UPDATE")
        .bind(ctx.tenant_id)
        .execute(tx.conn())
        .await?;
    let (_, known) = known_look(tx.conn()).await?;
    let (color, logo) = match input {
        EmailLookInput::Keep { color } => (color, known),
        EmailLookInput::Remove { color } => (color, None),
        EmailLookInput::Replace { color, content } => {
            let (kind, content) = picture(&content)?;
            // Another address each time: mail programs keep pictures for long.
            let id = Uuid::new_v4();
            sqlx::query("DELETE FROM system.email_logos")
                .execute(tx.conn())
                .await?;
            sqlx::query("INSERT INTO system.email_logos (id, kind, content) VALUES ($1, $2, $3)")
                .bind(id)
                .bind(kind)
                .bind(content)
                .execute(tx.conn())
                .await?;
            (color, Some(id))
        }
    };
    if logo.is_none() {
        sqlx::query("DELETE FROM system.email_logos")
            .execute(tx.conn())
            .await?;
    }
    let color = letter::color(&color)?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO system.email_looks (id, color, logo_id) VALUES ($1, $2, $3)
         ON CONFLICT (tenant_id) DO UPDATE
             SET color = excluded.color, logo_id = excluded.logo_id
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind((color != COLOR).then_some(color))
    .bind(logo)
    .fetch_one(tx.conn())
    .await?;
    events::record_system(&mut tx, EMAIL_LOOK_UPDATED, id).await?;
    tx.commit().await?;
    content(&db, &ctx).await
}

/// A picture, for whoever reads an e-mail.
pub(super) async fn logo(
    State(Services { db, .. }): State<Services>,
    Path(id): Path<Uuid>,
) -> Result<Response> {
    let mut tx = db.system().begin().await?;
    sqlx::query("SELECT set_config('app.presented_secret', $1, true)")
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;
    let found: Option<(String, Vec<u8>)> =
        sqlx::query_as("SELECT kind, content FROM system.email_logos WHERE id = $1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let (kind, content) = found.ok_or(Error::NotFound)?;
    let headers: [(HeaderName, &str); 4] = [
        (CONTENT_TYPE, kind.as_str()),
        (CACHE_CONTROL, "public, max-age=31536000, immutable"),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
        // Opened alone, it is a picture and nothing else.
        (CONTENT_SECURITY_POLICY, "default-src 'none'; sandbox"),
    ];
    Ok((headers, content).into_response())
}

/// What makes an e-mail that of a tenant.
pub(crate) struct Company {
    pub name: String,
    pub look: Look,
    own: Option<Draft>,
}

impl Company {
    /// `origin` is the general address: that of a tenant may change.
    pub async fn find(
        tx: &mut SystemTx,
        origin: &str,
        message: Message,
        language: Language,
    ) -> Result<Self> {
        let id = tx.tenant_id();
        let name = sqlx::query_scalar("SELECT name FROM system.tenants WHERE id = $1")
            .bind(id)
            .fetch_one(tx.conn())
            .await?;
        let own = sqlx::query_as(
            "SELECT subject, body, button FROM system.email_texts
             WHERE message = $1 AND language = $2",
        )
        .bind(message)
        .bind(language.code())
        .fetch_optional(tx.conn())
        .await?;
        let (color, logo) = known_look(tx.conn()).await?;
        Ok(Self {
            name,
            look: Look {
                color: color.unwrap_or_else(|| COLOR.to_owned()),
                logo: logo.map(|id| format!("{origin}{LOGOS}/{id}")),
            },
            own,
        })
    }

    pub fn letter(
        self,
        message: Message,
        language: Language,
        inviter: String,
        link_end: String,
    ) -> Letter {
        let values = Values {
            company: Some(self.name),
            inviter,
            link_end,
        };
        Letter::new(message, language, self.own, &values, &self.look)
    }
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct EmailTrial {
    message: Message,
    language: Language,
    /// As it is typed, not saved yet.
    draft: Draft,
}

/// The e-mail as it would be for whoever asks.
async fn composed(
    db: &Db,
    ctx: &Context,
    origin: &str,
    input: EmailTrial,
) -> Result<(Language, Letter)> {
    let EmailTrial {
        message,
        language,
        draft,
    } = input;
    let mut tx = begin(db, ctx).await?;
    check(db, ctx, message, language).await?;
    let draft = draft.validated()?;
    let mut company = Company::find(&mut tx, origin, message, language).await?;
    drop(tx);
    company.own = Some(draft);
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let zone: Tz = timezone::of_company(&mut tx).await?;
    let inviter = actor_name(&mut tx, &ctx.actor).await?;
    let link_end = day(Utc::now() + TimeDelta::days(7), zone, language);
    let letter = company.letter(message, language, inviter.unwrap_or_default(), link_end);
    Ok((language, letter))
}

async fn preview(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<EmailTrial>,
) -> Result<Json<Letter>> {
    // From the page where it is shown.
    let (_, letter) = composed(&db, &ctx, "", input).await?;
    Ok(Json(letter))
}

/// Sends it to whoever asks. Its button leads to the first page: it opens nothing.
async fn try_it(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
    Json(input): Json<EmailTrial>,
) -> Result<Json<EmailTrialSent>> {
    let origin = oidc.general_origin().unwrap_or_default();
    let (language, letter) = composed(&db, &ctx, &origin, input).await?;
    let person = ctx.user_id().ok_or(Error::NotFound)?;
    let to: String = sqlx::query_scalar("SELECT email FROM system.users WHERE id = $1")
        .bind(person)
        .fetch_one(db.system())
        .await?;
    send_trial(&db, &oidc, (person, &to), language, &letter).await?;
    Ok(Json(EmailTrialSent { to }))
}

#[derive(Serialize, TS)]
#[ts(export)]
struct EmailTrialSent {
    to: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_logo_is_a_picture() {
        let png = BASE64_STANDARD.encode(b"\x89PNG\r\n\x1a\nrest");
        assert_eq!(picture(&png).unwrap().0, "image/png");
        let jpeg = BASE64_STANDARD.encode(b"\xff\xd8\xff\xe0rest");
        assert_eq!(picture(&jpeg).unwrap().0, "image/jpeg");
        let svg = BASE64_STANDARD.encode(b"<svg onload=alert(1)>");
        let large = BASE64_STANDARD.encode(vec![0; MAX_LOGO + 1]);
        for wrong in ["", "***", &svg, &large] {
            assert_eq!(picture(wrong).unwrap_err().field(), Some("logo"));
        }
    }
}

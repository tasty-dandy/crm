//! A new password for someone who lost theirs, with a link sent to their address.
//!
//! The answer is always the same, and comes as fast: it does not tell whether an account
//! exists. The message itself only goes to the address of the account.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Extension, Router};
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use ts_rs::TS;
use uuid::Uuid;

use super::access::has_access;
use super::client_address::ClientAddress;
use super::codes::{self, Proof};
use super::sign_in::{NewSession, Services, User, Way, find_by_email, open_session};
use super::sign_up::count;
use super::{hash_secret, new_secret, password};
use crate::culture::Language;
use crate::emails::{self, Company, Letter, Look, Message, Outgoing, Values};
use crate::http::Json;
use crate::text::normalized_email;
use crate::{Context, Db, Error, Permission, Reason, Result};

/// How long a link works.
const GOOD_FOR: TimeDelta = TimeDelta::hours(1);
/// In a quarter of an hour, for the same address, and from the same place.
const MAX_FOR_SOMEONE: i32 = 3;
const MAX_FROM_A_PLACE: i32 = 20;

pub fn routes() -> Router<Services> {
    Router::new()
        .route("/password/forgotten", post(ask))
        .route("/password/reset/preview", post(preview))
        .route("/password/reset", post(reset))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct ForgottenPassword {
    email: String,
    /// That of the page where it is asked.
    language: Language,
    /// The company whose page it is, if it is one.
    slug: Option<String>,
}

async fn ask(
    State(services): State<Services>,
    address: Option<Extension<ClientAddress>>,
    Json(input): Json<ForgottenPassword>,
) -> Result<StatusCode> {
    let email = normalized_email(&input.email)?;
    let Services { db, oidc } = &services;
    if !emails::is_ready(db, oidc).await? {
        return Err(Error::conflict(Reason::NoMailer));
    }
    let address = address.map_or(ClientAddress::UNKNOWN, |Extension(address)| address);
    let place = format!("password-from:{}", address.place());
    count(db.system(), &place, MAX_FROM_A_PLACE).await?;
    count(
        db.system(),
        &format!("password-for:{email}"),
        MAX_FOR_SOMEONE,
    )
    .await?;
    // Apart: the time that the answer takes tells nothing.
    tokio::spawn(async move {
        if let Err(error) = send(&services, email, input.language, input.slug).await {
            tracing::error!(?error, "the link to a new password cannot be sent");
        }
    });
    Ok(StatusCode::NO_CONTENT)
}

/// Nothing for an address that nobody has.
async fn send(
    Services { db, oidc }: &Services,
    email: String,
    language: Language,
    slug: Option<String>,
) -> Result<()> {
    let Some(found) = find_by_email(db, &email).await? else {
        return Ok(());
    };
    let Some(origin) = oidc.general_origin() else {
        return Ok(());
    };
    let message = match found.password_hash {
        Some(_) => Message::ForgottenPassword,
        None => Message::NoPassword,
    };
    let company = match slug {
        Some(slug) => company_of(db, &origin, &slug, found.user.id, message, language).await?,
        None => None,
    };
    let (tenant_id, letter) = match company {
        Some((id, company)) => {
            let letter = company.letter(message, language, String::new(), String::new());
            (Some(id), letter)
        }
        None => {
            let (values, look) = (Values::default(), Look::default());
            (None, Letter::new(message, language, None, &values, &look))
        }
    };
    let useful_until = Utc::now() + GOOD_FOR;
    let mut tx = db.system().begin().await?;
    let link = match message {
        Message::ForgottenPassword => {
            let token = new_secret("pwd");
            sqlx::query("DELETE FROM system.password_resets WHERE expires_at <= now()")
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "INSERT INTO system.password_resets (id, user_id, token_hash, expires_at)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(Uuid::now_v7())
            .bind(found.user.id)
            .bind(hash_secret(&token))
            .bind(useful_until)
            .execute(&mut *tx)
            .await?;
            format!("{origin}/mot-de-passe#{token}")
        }
        _ => origin,
    };
    let outgoing = Outgoing {
        tenant_id,
        about: None,
        message,
        language,
        to: &found.user.email,
        letter: &letter,
        link: &link,
        useful_until,
    };
    outgoing.queue(db, &mut tx).await?;
    tx.commit().await?;
    Ok(())
}

/// The company whose page it is, only if the person may enter it: another one could write
/// what it likes to anyone.
async fn company_of(
    db: &Db,
    origin: &str,
    slug: &str,
    user_id: Uuid,
    message: Message,
    language: Language,
) -> Result<Option<(Uuid, Company)>> {
    let id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM system.tenants
         WHERE slug = $1 AND state = 'open' AND production_id IS NULL",
    )
    .bind(slug)
    .fetch_optional(db.system())
    .await?;
    let Some(id) = id else { return Ok(None) };
    let ctx = Context::unrestricted(id, "system:password");
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    if !has_access(&mut tx, user_id).await? {
        return Ok(None);
    }
    let company = Company::find(&mut tx, origin, message, language).await?;
    Ok(Some((id, company)))
}

fn invalid_link() -> Error {
    Error::invalid(Reason::InvalidPasswordLink).on("token")
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct PresentedPasswordLink {
    token: String,
}

/// Whose password it is.
#[derive(Serialize, TS)]
#[ts(export)]
struct PasswordLinkPreview {
    email: String,
    expires_at: DateTime<Utc>,
}

async fn preview(
    State(Services { db, .. }): State<Services>,
    Json(input): Json<PresentedPasswordLink>,
) -> Result<Json<PasswordLinkPreview>> {
    let (email, expires_at) = sqlx::query_as(
        "SELECT u.email, r.expires_at
         FROM system.password_resets r JOIN system.users u ON u.id = r.user_id
         WHERE r.token_hash = $1 AND r.expires_at > now()",
    )
    .bind(hash_secret(&input.token))
    .fetch_optional(db.system())
    .await?
    .ok_or_else(invalid_link)?;
    Ok(Json(PasswordLinkPreview { email, expires_at }))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct PasswordReset {
    token: String,
    password: String,
}

/// Uses the link, and signs in. Nothing is opened to those who have a code: they give it with
/// their new password, on the sign-in page.
async fn reset(
    State(Services { db, .. }): State<Services>,
    Json(input): Json<PasswordReset>,
) -> Result<Json<Option<NewSession>>> {
    password::check_strength(&input.password)?;
    let token_hash = hash_secret(&input.token);
    // Before the slow part, which anyone could ask for otherwise.
    let works: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.password_resets
                        WHERE token_hash = $1 AND expires_at > now())",
    )
    .bind(&token_hash)
    .fetch_one(db.system())
    .await?;
    if !works {
        return Err(invalid_link());
    }
    let hash = password::hash(&input.password).await?;
    let mut tx = db.system().begin().await?;
    // Checked again here: the same link may be used twice at once.
    let user: User = sqlx::query_as(
        "WITH used AS (DELETE FROM system.password_resets
                       WHERE token_hash = $1 AND expires_at > now() RETURNING user_id)
         UPDATE system.users u SET password_hash = $2 FROM used WHERE u.id = used.user_id
         RETURNING u.id, u.email, u.name",
    )
    .bind(&token_hash)
    .bind(hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(invalid_link)?;
    close_everything(&mut tx, user.id).await?;
    // Whoever lost it may have tried too often.
    sqlx::query("DELETE FROM system.login_failures WHERE email = $1")
        .bind(&user.email)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    let has_code = match codes::check(&db, user.id, None).await {
        Err(Error::Forbidden(_)) => true,
        checked => checked.map(|_| false)?,
    };
    if has_code {
        return Ok(Json(None));
    }
    let way = Way::Password(Proof::default());
    Ok(Json(Some(open_session(&db, user, way).await?)))
}

/// Whatever was open with the former password.
pub(super) async fn close_everything(conn: &mut PgConnection, user_id: Uuid) -> Result<()> {
    for query in [
        "DELETE FROM system.sessions WHERE user_id = $1",
        "DELETE FROM system.oidc_flows WHERE link_user_id = $1",
        "DELETE FROM system.password_resets WHERE user_id = $1",
    ] {
        sqlx::query(query).bind(user_id).execute(&mut *conn).await?;
    }
    Ok(())
}

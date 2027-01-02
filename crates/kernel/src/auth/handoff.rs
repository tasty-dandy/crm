//! Going from one address of the CRM to another without signing in again.
//!
//! A browser keeps the session of each address apart. The page arriving makes
//! a secret and asks, with its hash, a page where the person is signed in. It
//! gets back a code that opens a session only with that secret: a link made by
//! someone else can neither steal a session nor impose one.

use axum::extract::State;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::sign_in::{BeforeTerms, NewSession, Services, User, copy_session};
use super::{hash_secret, new_secret, site};
use crate::http::Json;
use crate::{Error, Reason, Result};

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct HandoffInput {
    /// Tenant whose address asks, or nothing for the general address.
    slug: Option<String>,
    /// SHA-256 of the secret, in hexadecimal.
    challenge: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct Handoff {
    /// The only address where the code may go.
    origin: String,
    code: String,
}

pub async fn give(
    State(Services { db, oidc }): State<Services>,
    BeforeTerms(signed_in): BeforeTerms,
    Json(input): Json<HandoffInput>,
) -> Result<Json<Handoff>> {
    if input.challenge.len() != 64 {
        return Err(Error::invalid(Reason::InvalidChallenge).on("challenge"));
    }
    let origin = match &input.slug {
        None => oidc
            .general_address()
            .map(|general| general.url.origin().ascii_serialization()),
        // Other sites live under the same host: only tenants get a code.
        Some(slug) => {
            let known: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT FROM system.tenants WHERE slug = $1)
                     OR EXISTS (SELECT FROM system.former_slugs WHERE slug = $1)",
            )
            .bind(slug)
            .fetch_one(db.system())
            .await?;
            if !known {
                return Err(Error::NotFound);
            }
            site::tenant_origin(&db, &oidc, slug).await?
        }
    }
    .ok_or(Error::NotFound)?;
    let code = new_secret("rel");
    sqlx::query("DELETE FROM system.handoffs WHERE expires_at <= now()")
        .execute(db.system())
        .await?;
    sqlx::query(
        "INSERT INTO system.handoffs (code_hash, session_id, challenge, expires_at)
         VALUES ($1, $2, $3, now() + interval '1 minute')",
    )
    .bind(hash_secret(&code))
    .bind(signed_in.session_id)
    .bind(input.challenge)
    .execute(db.system())
    .await?;
    Ok(Json(Handoff { origin, code }))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct ReceivedHandoff {
    code: String,
    /// The secret whose hash was given.
    verifier: String,
}

pub async fn receive(
    State(Services { db, .. }): State<Services>,
    Json(input): Json<ReceivedHandoff>,
) -> Result<Json<NewSession>> {
    // Deleted at once: a code is only good once.
    let session_id: Uuid = sqlx::query_scalar(
        "DELETE FROM system.handoffs
         WHERE code_hash = $1 AND challenge = $2 AND expires_at > now() RETURNING session_id",
    )
    .bind(hash_secret(&input.code))
    .bind(hash_secret(&input.verifier))
    .fetch_optional(db.system())
    .await?
    .ok_or(Error::Unauthorized)?;
    let user: User = sqlx::query_as(
        "SELECT u.id, u.email, u.name
         FROM system.sessions s JOIN system.users u ON u.id = s.user_id
         WHERE s.id = $1 AND s.expires_at > now()",
    )
    .bind(session_id)
    .fetch_optional(db.system())
    .await?
    .ok_or(Error::Unauthorized)?;
    Ok(Json(copy_session(&db, user, session_id).await?))
}

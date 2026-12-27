//! Who is calling, and for which tenant.
//!
//! For now a caller is identified by an API token. A future "users" module
//! will add sign-in; modules only know [`Context`] and will not change.

use axum::extract::{FromRequestParts, Request, State};
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::middleware::Next;
use axum::response::Response;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{Db, Error, Result};

#[derive(Clone, Debug)]
pub struct Context {
    pub tenant_id: Uuid,
    /// Recorded in the history of every change.
    pub actor: String,
}

impl<S: Send + Sync> FromRequestParts<S> for Context {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self> {
        parts
            .extensions
            .get::<Context>()
            .cloned()
            .ok_or(Error::Unauthorized)
    }
}

pub(crate) async fn authenticate(
    State(db): State<Db>,
    mut request: Request,
    next: Next,
) -> Result<Response> {
    let token = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
        .map(|(_, token)| token.trim())
        .ok_or(Error::Unauthorized)?;

    let (tenant_id, label): (Uuid, String) = sqlx::query_as(
        "SELECT tenant_id, label FROM kernel.api_tokens
         WHERE token_hash = $1 AND revoked_at IS NULL",
    )
    .bind(hash(token))
    .fetch_optional(db.pool())
    .await?
    .ok_or(Error::Unauthorized)?;

    request.extensions_mut().insert(Context {
        tenant_id,
        actor: format!("token:{label}"),
    });
    Ok(next.run(request).await)
}

pub async fn create_tenant(pool: &PgPool, name: &str) -> Result<Uuid> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::invalid("le nom de l'entreprise est obligatoire"));
    }
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO kernel.tenants (id, name) VALUES ($1, $2)")
        .bind(id)
        .bind(name)
        .execute(pool)
        .await?;
    Ok(id)
}

pub struct NewToken {
    pub id: Uuid,
    /// Shown once: only its hash is stored.
    pub secret: String,
}

pub async fn create_token(pool: &PgPool, tenant_id: Uuid, label: &str) -> Result<NewToken> {
    let secret = format!("crm_{}", hex::encode(rand::random::<[u8; 32]>()));
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        "INSERT INTO kernel.api_tokens (id, tenant_id, label, token_hash)
         SELECT $1, id, $3, $4 FROM kernel.tenants WHERE id = $2",
    )
    .bind(id)
    .bind(tenant_id)
    .bind(label)
    .bind(hash(&secret))
    .execute(pool)
    .await?
    .rows_affected();
    if inserted == 0 {
        return Err(Error::NotFound);
    }
    Ok(NewToken { id, secret })
}

pub async fn revoke_token(pool: &PgPool, id: Uuid) -> Result<()> {
    let revoked = sqlx::query(
        "UPDATE kernel.api_tokens SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL",
    )
    .bind(id)
    .execute(pool)
    .await?
    .rows_affected();
    if revoked == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

/// A plain hash is enough here: tokens are 256 random bits, not passwords.
fn hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

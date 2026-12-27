//! Operations reserved to whoever runs the server, from the command line.

use sqlx::PgPool;
use uuid::Uuid;

use super::{Context, Permission, hash_secret, members, new_secret, normalized_email, password};
use crate::{Db, Error, Result, TenantTx, events};

async fn begin(pool: &PgPool, tenant_id: Uuid) -> Result<TenantTx> {
    let context = Context::unrestricted(tenant_id, "operator");
    Db::new(pool.clone())
        .begin(&context, Permission::Admin)
        .await
}

/// Creates a tenant and its administrator role.
pub async fn create_tenant(pool: &PgPool, name: &str) -> Result<Uuid> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::invalid("le nom de l'entreprise est obligatoire"));
    }
    let id = Uuid::now_v7();
    let mut tx = begin(pool, id).await?;
    sqlx::query("INSERT INTO kernel.tenants (id, name) VALUES ($1, $2)")
        .bind(id)
        .bind(name)
        .execute(tx.conn())
        .await?;
    sqlx::query(
        "INSERT INTO kernel.roles (id, name, is_admin) VALUES ($1, 'Administrateur', true)",
    )
    .bind(Uuid::now_v7())
    .execute(tx.conn())
    .await?;
    events::record(&mut tx, "tenant.created", id).await?;
    tx.commit().await?;
    Ok(id)
}

/// Returns the secret to give to the person.
pub async fn invite_administrator(pool: &PgPool, tenant_id: Uuid, email: &str) -> Result<String> {
    let mut tx = begin(pool, tenant_id).await?;
    let role_id: Uuid = sqlx::query_scalar("SELECT id FROM kernel.roles WHERE is_admin")
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)?;
    let invitation = members::invite(&mut tx, email, role_id).await?;
    tx.commit().await?;
    Ok(invitation.token)
}

pub struct NewToken {
    pub id: Uuid,
    /// Shown once: only its hash is stored.
    pub secret: String,
}

/// Creates an API token, with full access to the tenant.
pub async fn create_token(pool: &PgPool, tenant_id: Uuid, label: &str) -> Result<NewToken> {
    let secret = new_secret("crm");
    let id = Uuid::now_v7();
    let mut tx = begin(pool, tenant_id).await?;
    let inserted = sqlx::query(
        "INSERT INTO kernel.api_tokens (id, tenant_id, label, token_hash)
         SELECT $1, id, $3, $4 FROM kernel.tenants WHERE id = $2",
    )
    .bind(id)
    .bind(tenant_id)
    .bind(label)
    .bind(hash_secret(&secret))
    .execute(tx.conn())
    .await?
    .rows_affected();
    if inserted == 0 {
        return Err(Error::NotFound);
    }
    events::record(&mut tx, "token.created", id).await?;
    tx.commit().await?;
    Ok(NewToken { id, secret })
}

pub async fn revoke_token(pool: &PgPool, tenant_id: Uuid, id: Uuid) -> Result<()> {
    let mut tx = begin(pool, tenant_id).await?;
    let revoked = sqlx::query(
        "UPDATE kernel.api_tokens SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL",
    )
    .bind(id)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if revoked == 0 {
        return Err(Error::NotFound);
    }
    events::record(&mut tx, "token.revoked", id).await?;
    tx.commit().await
}

/// Gives a new random password to someone who lost theirs, and signs them out
/// everywhere. Administrators of a tenant cannot do it: the account may also
/// open other tenants.
pub async fn reset_password(pool: &PgPool, email: &str) -> Result<String> {
    let email = normalized_email(email)?;
    let new_password = new_secret("tmp");
    let hash = password::hash(&new_password).await?;
    let mut tx = pool.begin().await?;
    let user_id: Uuid = sqlx::query_scalar(
        "UPDATE kernel.users SET password_hash = $2 WHERE email = $1 RETURNING id",
    )
    .bind(&email)
    .bind(hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    for query in [
        "DELETE FROM kernel.sessions WHERE user_id = $1",
        "DELETE FROM kernel.oidc_flows WHERE link_user_id = $1",
    ] {
        sqlx::query(query).bind(user_id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(new_password)
}

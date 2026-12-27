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

pub struct NewTenant {
    pub id: Uuid,
    /// Its short name in addresses.
    pub slug: String,
}

/// Creates a tenant and its administrator role. Without a slug, one is made
/// from the name.
pub async fn create_tenant(pool: &PgPool, name: &str, slug: Option<&str>) -> Result<NewTenant> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::invalid("le nom de l'entreprise est obligatoire"));
    }
    let id = Uuid::now_v7();
    let mut tx = begin(pool, id).await?;
    let slug = insert_tenant(&mut tx, name, slug).await?.slug;
    tx.commit().await?;
    Ok(NewTenant { id, slug })
}

pub(super) struct InsertedTenant {
    pub slug: String,
    pub admin_role_id: Uuid,
}

/// Adds the tenant that the transaction is bound to.
pub(super) async fn insert_tenant(
    tx: &mut TenantTx,
    name: &str,
    slug: Option<&str>,
) -> Result<InsertedTenant> {
    let id = tx.tenant_id();
    let slug = sqlx::query_scalar(
        "INSERT INTO kernel.tenants (id, name, slug)
         VALUES ($1, $2, COALESCE($3, kernel.free_slug($2))) RETURNING slug",
    )
    .bind(id)
    .bind(name)
    .bind(slug)
    .fetch_one(tx.conn())
    .await
    .map_err(slug_error)?;
    let admin_role_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO kernel.roles (id, name, is_admin) VALUES ($1, 'Administrateur', true)",
    )
    .bind(admin_role_id)
    .execute(tx.conn())
    .await?;
    events::record(tx, "tenant.created", id).await?;
    Ok(InsertedTenant {
        slug,
        admin_role_id,
    })
}

/// Changes the address of a tenant. Links to the former one stop working.
pub async fn set_slug(pool: &PgPool, tenant_id: Uuid, slug: &str) -> Result<()> {
    let mut tx = begin(pool, tenant_id).await?;
    let updated = sqlx::query("UPDATE kernel.tenants SET slug = $2 WHERE id = $1")
        .bind(tenant_id)
        .bind(slug)
        .execute(tx.conn())
        .await
        .map_err(slug_error)?
        .rows_affected();
    if updated == 0 {
        return Err(Error::NotFound);
    }
    events::record(&mut tx, "tenant.slug_changed", tenant_id).await?;
    tx.commit().await
}

/// The database holds the rules on slugs; this explains which one was broken.
fn slug_error(error: sqlx::Error) -> Error {
    match error.as_database_error().and_then(|e| e.constraint()) {
        Some("tenants_slug_key") => {
            Error::Conflict("ce nom court est déjà pris par une autre entreprise".to_owned())
        }
        Some("tenants_slug_reserved") => {
            Error::invalid("ce nom court est réservé au fonctionnement du CRM")
        }
        Some("tenants_slug_format") => Error::invalid(
            "nom court : 2 à 40 caractères, minuscules sans accent, chiffres et tirets",
        ),
        _ => error.into(),
    }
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

/// Lets a person create tenants from the screens, or not any more.
pub async fn set_tenant_creator(pool: &PgPool, email: &str, allowed: bool) -> Result<()> {
    let updated = sqlx::query("UPDATE kernel.users SET can_create_tenants = $2 WHERE email = $1")
        .bind(normalized_email(email)?)
        .bind(allowed)
        .execute(pool)
        .await?
        .rows_affected();
    if updated == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

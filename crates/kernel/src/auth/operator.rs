//! Operations reserved to whoever runs the server, from the command line.

use uuid::Uuid;

use super::new_tenant::{Creation, NewTenant};
use super::profiles::{self, BuiltinProfile};
use super::{
    Context, Permission, codes, forgotten, hash_secret, members, new_secret, objects, password,
};
use crate::culture::Culture;
use crate::db::SystemTx;
use crate::text::{normalized_email, required};
use crate::{Db, Error, Reason, Result, events};

async fn begin(db: &Db, tenant_id: Uuid) -> Result<SystemTx> {
    db.begin_system(&operator(tenant_id), Permission::Admin)
        .await
}

fn operator(tenant_id: Uuid) -> Context {
    Context::unrestricted(tenant_id, "operator")
}

/// Creates a tenant, with its database and its administrator role. Without a
/// slug, one is made from the name.
pub async fn create_tenant(
    db: &Db,
    name: &str,
    slug: Option<&str>,
    culture: Culture,
) -> Result<NewTenant> {
    let creation = Creation {
        name: required("name", name.to_owned())?,
        slug: slug.map(str::to_owned),
        culture,
        founder: None,
        customer: None,
        copy: None,
    };
    creation.run(db).await
}

/// Changes the address of a tenant. The former one leads to it.
pub async fn set_slug(db: &Db, tenant_id: Uuid, slug: &str) -> Result<()> {
    let mut tx = begin(db, tenant_id).await?;
    let updated = sqlx::query("UPDATE system.tenants SET slug = $2 WHERE id = $1")
        .bind(tenant_id)
        .bind(slug)
        .execute(tx.conn())
        .await
        .map_err(slug_error)?
        .rows_affected();
    if updated == 0 {
        return Err(Error::NotFound);
    }
    events::record_system(&mut tx, objects::TENANT_SLUG_CHANGED, tenant_id).await?;
    tx.commit().await
}

/// The database holds the rules on slugs; this explains which one was broken.
pub(super) fn slug_error(error: sqlx::Error) -> Error {
    match error.as_database_error().and_then(|e| e.constraint()) {
        Some("tenants_slug_key") => Error::conflict(Reason::SlugTaken { free: None }).on("slug"),
        Some("tenants_copy_name_key") => Error::invalid(Reason::CopyNameTaken).on("name"),
        Some("tenants_slug_reserved") => Error::invalid(Reason::SlugReserved).on("slug"),
        Some("tenants_slug_format") => Error::invalid(Reason::SlugFormat).on("slug"),
        _ => error.into(),
    }
}

/// Returns the secret to give to the person.
pub async fn invite_administrator(db: &Db, tenant_id: Uuid, email: &str) -> Result<String> {
    let context = operator(tenant_id);
    let mut tx = db.begin(&context, Permission::Admin).await?;
    let profile_id = profiles::builtin(&mut tx, BuiltinProfile::Admin).await?;
    drop(tx);
    let invitation = members::invite(db, &context, email, profile_id, None).await?;
    Ok(invitation.token)
}

pub struct NewToken {
    pub id: Uuid,
    /// Shown once: only its hash is stored.
    pub secret: String,
}

/// Creates an API token, with full access to the tenant.
pub async fn create_token(db: &Db, tenant_id: Uuid, label: &str) -> Result<NewToken> {
    let secret = new_secret("crm");
    let id = Uuid::now_v7();
    let mut tx = begin(db, tenant_id).await?;
    let inserted = sqlx::query(
        "INSERT INTO system.api_tokens (id, tenant_id, label, token_hash)
         SELECT $1, id, $3, $4 FROM system.tenants WHERE id = $2",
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
    events::record_system(&mut tx, objects::TOKEN_CREATED, id).await?;
    tx.commit().await?;
    Ok(NewToken { id, secret })
}

pub async fn revoke_token(db: &Db, tenant_id: Uuid, id: Uuid) -> Result<()> {
    let mut tx = begin(db, tenant_id).await?;
    let revoked = sqlx::query(
        "UPDATE system.api_tokens SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL",
    )
    .bind(id)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if revoked == 0 {
        return Err(Error::NotFound);
    }
    events::record_system(&mut tx, objects::TOKEN_REVOKED, id).await?;
    tx.commit().await
}

/// Gives a new random password to someone who lost theirs, and signs them out
/// everywhere. Administrators of a tenant cannot do it: the account may also
/// open other tenants.
pub async fn reset_password(db: &Db, email: &str) -> Result<String> {
    let email = normalized_email(email)?;
    let new_password = new_secret("tmp");
    let hash = password::hash(&new_password).await?;
    let mut tx = db.system().begin().await?;
    let user_id: Uuid = sqlx::query_scalar(
        "UPDATE system.users SET password_hash = $2 WHERE email = $1 RETURNING id",
    )
    .bind(&email)
    .bind(hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    forgotten::close_everything(&mut tx, user_id).await?;
    tx.commit().await?;
    Ok(new_password)
}

/// Removes the code of someone who lost their phone and their backup codes, and signs them
/// out everywhere. For the last administrator of the CRM: they do it for the others.
pub async fn remove_code(db: &Db, email: &str) -> Result<()> {
    let mut tx = db.system().begin().await?;
    codes::remove_from(&mut tx, email).await?;
    tx.commit().await?;
    Ok(())
}

/// Lets a person administer the CRM, or not any more.
pub async fn set_crm_administrator(db: &Db, email: &str, allowed: bool) -> Result<()> {
    let updated = sqlx::query("UPDATE system.users SET administers_crm = $2 WHERE email = $1")
        .bind(normalized_email(email)?)
        .bind(allowed)
        .execute(db.system())
        .await?
        .rows_affected();
    if updated == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

use std::collections::HashSet;
use std::sync::Arc;

use axum::extract::{FromRequestParts, Request, State};
use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::middleware::Next;
use axum::response::Response;
use sqlx::types::Json;
use uuid::Uuid;

use super::sight::{Scopes, Sight};
use super::sign_in::check_session_tenant;
use super::space::check_entry;
use super::{hash_secret, objects};
use crate::db::SystemTx;
use crate::{Db, Error, Reason, Result, TenantTx, events};

/// Header naming the tenant a signed-in person works on.
const TENANT_HEADER: &str = "x-tenant";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    /// Granted to every member of the tenant.
    Member,
    /// Only granted to administrators.
    Admin,
    /// Granted by roles, and to administrators.
    Grantable {
        name: &'static str,
        /// Another one, without which it is of no use. Roles have both.
        needs: Option<&'static str>,
    },
}

impl Permission {
    /// `name` is `<module>.<action>`. Screens have a text for each.
    pub const fn new(name: &'static str) -> Self {
        Self::Grantable { name, needs: None }
    }

    /// The same, for what makes no sense without `needed`: nobody changes
    /// records that they do not see.
    pub const fn needing(name: &'static str, needed: Self) -> Self {
        Self::Grantable {
            name,
            needs: Some(needed.name()),
        }
    }

    pub const fn name(&self) -> &'static str {
        match self {
            Self::Member => "member",
            Self::Admin => "admin",
            Self::Grantable { name, .. } => name,
        }
    }

    pub const fn needs(&self) -> Option<&'static str> {
        match self {
            Self::Member | Self::Admin => None,
            Self::Grantable { needs, .. } => *needs,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Context {
    pub(crate) tenant_id: Uuid,
    /// Recorded in the history of every change.
    pub(crate) actor: String,
    pub(crate) rights: Rights,
    /// That of the profile of the person. None for whoever has every right.
    pub(crate) role: Option<Uuid>,
    pub(crate) sight: Sight,
}

#[derive(Clone, Debug)]
pub(crate) enum Rights {
    Everything,
    Granted(Arc<HashSet<String>>),
}

impl Rights {
    pub fn allows(&self, permission: Permission) -> bool {
        match (self, permission) {
            (Self::Everything, _) | (_, Permission::Member) => true,
            (Self::Granted(_), Permission::Admin) => false,
            (Self::Granted(names), Permission::Grantable { name, .. }) => names.contains(name),
        }
    }
}

impl Context {
    /// Unrestricted access, for the kernel's own operations.
    pub(crate) fn unrestricted(tenant_id: Uuid, actor: impl Into<String>) -> Self {
        Self {
            tenant_id,
            actor: actor.into(),
            rights: Rights::Everything,
            role: None,
            sight: Sight::default(),
        }
    }

    /// The same person or program, with every right in another tenant.
    pub(crate) fn of(&self, tenant_id: Uuid) -> Self {
        Self::unrestricted(tenant_id, self.actor.clone())
    }

    /// `None` for an access token.
    pub fn user_id(&self) -> Option<Uuid> {
        self.actor.strip_prefix("user:")?.parse().ok()
    }

    pub fn allows(&self, permission: Permission) -> bool {
        self.rights.allows(permission)
    }

    /// Whether this is one of theirs. Whoever has every right has every role.
    pub fn has_role(&self, among: &[Uuid]) -> bool {
        match self.rights {
            Rights::Everything => true,
            Rights::Granted(_) => self.role.is_some_and(|role| among.contains(&role)),
        }
    }

    /// [`Db::begin`] already does it for one permission.
    pub fn require(&self, permission: Permission) -> Result<()> {
        if self.allows(permission) {
            Ok(())
        } else {
            Err(Error::forbidden(Reason::MissingPermission {
                permission: permission.name(),
            }))
        }
    }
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

pub(super) fn bearer(headers: &HeaderMap) -> Result<&str> {
    headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
        .map(|(_, token)| token.trim())
        .ok_or(Error::Unauthorized)
}

pub(crate) async fn authenticate(
    State(db): State<Db>,
    mut request: Request,
    next: Next,
) -> Result<Response> {
    let token = bearer(request.headers())?;
    let tenant_id = match request.headers().get(TENANT_HEADER) {
        None => None,
        Some(value) => Some(
            value
                .to_str()
                .ok()
                .and_then(|value| Uuid::parse_str(value).ok())
                .ok_or_else(|| Error::invalid(Reason::InvalidTenant).on("X-Tenant"))?,
        ),
    };
    let context = if token.starts_with("crm_") {
        api_token(&db, token, tenant_id).await?
    } else {
        session(&db, token, tenant_id).await?
    };
    check_entry(&db, context.tenant_id, request.method()).await?;
    request.extensions_mut().insert(context);
    Ok(next.run(request).await)
}

async fn api_token(db: &Db, token: &str, requested: Option<Uuid>) -> Result<Context> {
    let hash = hash_secret(token);
    let mut tx = db.system().begin().await?;
    sqlx::query("SELECT set_config('app.presented_secret', $1, true)")
        .bind(&hash)
        .execute(&mut *tx)
        .await?;
    let (tenant_id, label): (Uuid, String) = sqlx::query_as(
        "SELECT tenant_id, label FROM system.api_tokens
         WHERE token_hash = $1 AND revoked_at IS NULL",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::Unauthorized)?;
    if requested.is_some_and(|requested| requested != tenant_id) {
        return Err(Error::forbidden(Reason::OtherTenantToken));
    }
    Ok(Context::unrestricted(tenant_id, format!("token:{label}")))
}

async fn session(db: &Db, token: &str, tenant_id: Option<Uuid>) -> Result<Context> {
    let mut tx = db.system().begin().await?;
    let (user_id, only): (Uuid, Option<Uuid>) = sqlx::query_as(
        "SELECT user_id, tenant_id FROM system.sessions WHERE token_hash = $1 AND expires_at > now()",
    )
    .bind(hash_secret(token))
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::Unauthorized)?;
    let tenant_id =
        tenant_id.ok_or_else(|| Error::invalid(Reason::MissingTenant).on("X-Tenant"))?;
    drop(tx);
    check_session_tenant(db, only, tenant_id).await?;
    check_access(db, tenant_id, user_id).await?;

    let mut tx = begin_reading(db, tenant_id).await?;
    // Read at each request: a change of profile or a removal applies at once.
    type Role = (Uuid, bool, Vec<String>, Json<Scopes>);
    let (role, is_admin, permissions, Json(scopes)): Role = sqlx::query_as(
        "SELECT r.id, r.is_admin, r.permissions, r.scopes
         FROM kernel.members m JOIN kernel.profiles p ON p.id = m.profile_id
              JOIN kernel.roles r ON r.id = p.role_id
         WHERE m.user_id = $1 AND m.active",
    )
    .bind(user_id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or_else(no_access)?;
    let sight = if is_admin {
        Sight::default()
    } else {
        Sight::read(&mut tx, user_id, scopes).await?
    };
    Ok(Context {
        sight,
        tenant_id,
        actor: format!("user:{user_id}"),
        role: (!is_admin).then_some(role),
        rights: if is_admin {
            Rights::Everything
        } else {
            Rights::Granted(Arc::new(permissions.into_iter().collect()))
        },
    })
}

/// To read what is needed to let someone in.
pub(super) async fn begin_reading(db: &Db, tenant_id: Uuid) -> Result<TenantTx> {
    let context = Context::unrestricted(tenant_id, "sign-in");
    db.begin(&context, Permission::Member).await
}

pub(super) fn no_access() -> Error {
    Error::forbidden(Reason::NoAccess)
}

/// Whether a person may enter a tenant. Their role there is in its database.
pub(super) async fn check_access(db: &Db, tenant_id: Uuid, user_id: Uuid) -> Result<()> {
    let context = Context::unrestricted(tenant_id, "sign-in");
    let mut tx = db.begin_system(&context, Permission::Member).await?;
    if has_access(&mut tx, user_id).await? {
        Ok(())
    } else {
        Err(no_access())
    }
}

pub(super) async fn has_access(tx: &mut SystemTx, user_id: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.accesses
                        WHERE tenant_id = system.current_tenant() AND user_id = $1)",
    )
    .bind(user_id)
    .fetch_one(tx.conn())
    .await?)
}

/// Lets a person in. They must already be a member in the database of the
/// tenant: stopped in between, nobody enters without a role.
pub(super) async fn grant(tx: &mut SystemTx, user_id: Uuid) -> Result<()> {
    sqlx::query("INSERT INTO system.accesses (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(user_id)
        .execute(tx.conn())
        .await?;
    events::record_system(tx, objects::ACCESS_GRANTED, user_id).await
}

/// To do before anything in the database of the tenant.
pub(super) async fn withdraw(tx: &mut SystemTx, user_id: Uuid) -> Result<()> {
    sqlx::query(
        "DELETE FROM system.accesses WHERE tenant_id = system.current_tenant() AND user_id = $1",
    )
    .bind(user_id)
    .execute(tx.conn())
    .await?;
    events::record_system(tx, objects::ACCESS_WITHDRAWN, user_id).await
}

use std::collections::HashSet;
use std::sync::Arc;

use axum::extract::{FromRequestParts, Request, State};
use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::middleware::Next;
use axum::response::Response;
use uuid::Uuid;

use super::hash_secret;
use super::sign_in::check_session_tenant;
use crate::{Db, Error, Result};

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
        label: &'static str,
    },
}

impl Permission {
    /// `name` is `<module>.<action>`; `label` is shown to people.
    pub const fn new(name: &'static str, label: &'static str) -> Self {
        Self::Grantable { name, label }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Member => "member",
            Self::Admin => "admin",
            Self::Grantable { name, .. } => name,
        }
    }

    pub(super) fn label(&self) -> &'static str {
        match self {
            Self::Member => "Être membre",
            Self::Admin => "Administrer",
            Self::Grantable { label, .. } => label,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Context {
    pub(crate) tenant_id: Uuid,
    /// Recorded in the history of every change.
    pub(crate) actor: String,
    access: Access,
}

#[derive(Clone, Debug)]
enum Access {
    Everything,
    Granted(Arc<HashSet<String>>),
}

impl Context {
    /// Unrestricted access, for the kernel's own operations.
    pub(super) fn unrestricted(tenant_id: Uuid, actor: impl Into<String>) -> Self {
        Self {
            tenant_id,
            actor: actor.into(),
            access: Access::Everything,
        }
    }

    pub fn allows(&self, permission: Permission) -> bool {
        match (&self.access, permission) {
            (Access::Everything, _) | (_, Permission::Member) => true,
            (Access::Granted(_), Permission::Admin) => false,
            (Access::Granted(names), Permission::Grantable { name, .. }) => names.contains(name),
        }
    }

    /// [`Db::begin`] already does it for one permission.
    pub fn require(&self, permission: Permission) -> Result<()> {
        if self.allows(permission) {
            Ok(())
        } else {
            Err(Error::forbidden(format!(
                "droit manquant : {}",
                permission.label()
            )))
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
                .ok_or_else(|| Error::invalid("X-Tenant : identifiant invalide"))?,
        ),
    };
    let context = if token.starts_with("crm_") {
        api_token(&db, token, tenant_id).await?
    } else {
        session(&db, token, tenant_id).await?
    };
    request.extensions_mut().insert(context);
    Ok(next.run(request).await)
}

async fn api_token(db: &Db, token: &str, requested: Option<Uuid>) -> Result<Context> {
    let hash = hash_secret(token);
    let mut tx = db.pool().begin().await?;
    sqlx::query("SELECT set_config('app.presented_secret', $1, true)")
        .bind(&hash)
        .execute(&mut *tx)
        .await?;
    let (tenant_id, label): (Uuid, String) = sqlx::query_as(
        "SELECT tenant_id, label FROM kernel.api_tokens
         WHERE token_hash = $1 AND revoked_at IS NULL",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::Unauthorized)?;
    if requested.is_some_and(|requested| requested != tenant_id) {
        return Err(Error::forbidden(
            "ce jeton appartient à une autre entreprise",
        ));
    }
    Ok(Context::unrestricted(tenant_id, format!("token:{label}")))
}

async fn session(db: &Db, token: &str, tenant_id: Option<Uuid>) -> Result<Context> {
    let mut tx = db.pool().begin().await?;
    let (user_id, only): (Uuid, Option<Uuid>) = sqlx::query_as(
        "SELECT user_id, tenant_id FROM kernel.sessions WHERE token_hash = $1 AND expires_at > now()",
    )
    .bind(hash_secret(token))
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::Unauthorized)?;
    let tenant_id =
        tenant_id.ok_or_else(|| Error::invalid("X-Tenant : indiquez l'entreprise concernée"))?;
    check_session_tenant(only, tenant_id)?;

    sqlx::query("SELECT set_config('app.tenant_id', $1, true)")
        .bind(tenant_id.to_string())
        .execute(&mut *tx)
        .await?;
    // Read at each request: a change of role or a removal applies at once.
    let (is_admin, permissions): (bool, Vec<String>) = sqlx::query_as(
        "SELECT r.is_admin, r.permissions
         FROM kernel.memberships m JOIN kernel.roles r ON r.id = m.role_id
         WHERE m.user_id = $1 AND m.active",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| Error::forbidden("vous n'avez pas accès à cette entreprise"))?;
    Ok(Context {
        tenant_id,
        actor: format!("user:{user_id}"),
        access: if is_admin {
            Access::Everything
        } else {
            Access::Granted(Arc::new(permissions.into_iter().collect()))
        },
    })
}

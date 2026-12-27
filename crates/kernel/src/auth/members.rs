//! Members, invitations and roles of a tenant.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{delete, get, put};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::{Context, Permission, hash_secret, new_secret, tenant};
use crate::http::{Json, Path};
use crate::text::normalized_email;
use crate::text::required;
use crate::{Db, Error, Result, TenantTx, events};

type Permissions = Extension<Arc<[Permission]>>;

pub fn routes(permissions: Vec<Permission>) -> Router<Db> {
    Router::new()
        .route("/users", get(list_members))
        .route("/users/{id}", put(update_member))
        .route(
            "/users/invitations",
            get(list_invitations).post(create_invitation),
        )
        .route("/users/invitations/{id}", delete(revoke_invitation))
        .route("/roles", get(list_roles).post(create_role))
        .route("/roles/{id}", put(update_role))
        .route("/permissions", get(list_permissions))
        .route("/tenant", put(tenant::update))
        .layer(Extension(Arc::<[Permission]>::from(permissions)))
}

/// Whether a person currently has access to the tenant.
pub async fn is_active_member(tx: &mut TenantTx, user_id: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel.memberships WHERE user_id = $1 AND active)",
    )
    .bind(user_id)
    .fetch_one(tx.conn())
    .await?)
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct Member {
    /// Id of the person.
    id: Uuid,
    name: String,
    email: String,
    role_id: Uuid,
    role_name: String,
    active: bool,
}

const MEMBERS: &str = "SELECT u.id, u.name, u.email, r.id AS role_id, r.name AS role_name, m.active
     FROM kernel.memberships m
     JOIN kernel.users u ON u.id = m.user_id
     JOIN kernel.roles r ON r.id = m.role_id";

async fn list_members(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Member>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let members = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{MEMBERS} ORDER BY lower(u.name), u.id"
    )))
    .fetch_all(tx.conn())
    .await?;
    Ok(Json(members))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MemberUpdate {
    role_id: Uuid,
    active: bool,
}

async fn update_member(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<MemberUpdate>,
) -> Result<Json<Member>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    check_role(&mut tx, input.role_id).await?;
    // One change at a time, or two administrators could remove each other.
    let tenant_id = tx.tenant_id();
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('kernel.members:' || $1, 0))")
        .bind(tenant_id.to_string())
        .execute(tx.conn())
        .await?;
    let had_admin = has_admin(&mut tx).await?;
    let updated =
        sqlx::query("UPDATE kernel.memberships SET role_id = $2, active = $3 WHERE user_id = $1")
            .bind(id)
            .bind(input.role_id)
            .bind(input.active)
            .execute(tx.conn())
            .await?
            .rows_affected();
    if updated == 0 {
        return Err(Error::NotFound);
    }
    if had_admin && !has_admin(&mut tx).await? {
        return Err(Error::Conflict(
            "il faut garder au moins un administrateur actif".to_owned(),
        ));
    }
    events::record(&mut tx, "user.updated", id).await?;
    let member = sqlx::query_as(sqlx::AssertSqlSafe(format!("{MEMBERS} WHERE u.id = $1")))
        .bind(id)
        .fetch_one(tx.conn())
        .await?;
    tx.commit().await?;
    Ok(Json(member))
}

async fn has_admin(tx: &mut TenantTx) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel.memberships m JOIN kernel.roles r ON r.id = m.role_id
                        WHERE m.active AND r.is_admin)",
    )
    .fetch_one(tx.conn())
    .await?)
}

async fn check_role(tx: &mut TenantTx, role_id: Uuid) -> Result<()> {
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT FROM kernel.roles WHERE id = $1)")
        .bind(role_id)
        .fetch_one(tx.conn())
        .await?;
    if exists {
        Ok(())
    } else {
        Err(Error::invalid("role_id : rôle introuvable"))
    }
}

#[derive(Serialize)]
pub struct NewInvitation {
    pub id: Uuid,
    /// To give to the person. Shown once: only its hash is stored.
    pub token: String,
    pub expires_at: DateTime<Utc>,
}

pub async fn invite(tx: &mut TenantTx, email: &str, role_id: Uuid) -> Result<NewInvitation> {
    let email = normalized_email(email)?;
    check_role(tx, role_id).await?;
    let member: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel.memberships m JOIN kernel.users u ON u.id = m.user_id
                        WHERE u.email = $1 AND m.active)",
    )
    .bind(&email)
    .fetch_one(tx.conn())
    .await?;
    if member {
        return Err(Error::Conflict(
            "cette personne a déjà accès à l'entreprise".to_owned(),
        ));
    }
    let id = Uuid::now_v7();
    let token = new_secret("inv");
    let expires_at = sqlx::query_scalar(
        "INSERT INTO kernel.invitations (id, email, role_id, token_hash, expires_at)
         VALUES ($1, $2, $3, $4, now() + interval '7 days') RETURNING expires_at",
    )
    .bind(id)
    .bind(email)
    .bind(role_id)
    .bind(hash_secret(&token))
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, "invitation.created", id).await?;
    Ok(NewInvitation {
        id,
        token,
        expires_at,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InvitationInput {
    email: String,
    role_id: Uuid,
}

async fn create_invitation(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<InvitationInput>,
) -> Result<(StatusCode, Json<NewInvitation>)> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let invitation = invite(&mut tx, &input.email, input.role_id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(invitation)))
}

#[derive(Serialize, sqlx::FromRow)]
struct PendingInvitation {
    id: Uuid,
    email: String,
    role_id: Uuid,
    created_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
}

async fn list_invitations(
    State(db): State<Db>,
    ctx: Context,
) -> Result<Json<Vec<PendingInvitation>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let invitations = sqlx::query_as(
        "SELECT id, email, role_id, created_at, expires_at FROM kernel.invitations
         WHERE accepted_at IS NULL AND revoked_at IS NULL AND expires_at > now() ORDER BY id",
    )
    .fetch_all(tx.conn())
    .await?;
    Ok(Json(invitations))
}

async fn revoke_invitation(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let revoked = sqlx::query(
        "UPDATE kernel.invitations SET revoked_at = now()
         WHERE id = $1 AND accepted_at IS NULL AND revoked_at IS NULL",
    )
    .bind(id)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if revoked == 0 {
        return Err(Error::NotFound);
    }
    events::record(&mut tx, "invitation.revoked", id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, sqlx::FromRow)]
struct Role {
    id: Uuid,
    name: String,
    is_admin: bool,
    permissions: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoleInput {
    name: String,
    permissions: Vec<String>,
}

impl RoleInput {
    fn validated(mut self, known: &[Permission]) -> Result<Self> {
        self.name = required("name", self.name)?;
        self.permissions.sort();
        self.permissions.dedup();
        for name in &self.permissions {
            if !known.iter().any(|permission| permission.name() == name) {
                return Err(Error::invalid(format!("permissions : « {name} » inconnue")));
            }
        }
        Ok(self)
    }
}

async fn list_roles(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Role>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let roles = sqlx::query_as(
        "SELECT id, name, is_admin, permissions FROM kernel.roles
         ORDER BY is_admin DESC, lower(name), id",
    )
    .fetch_all(tx.conn())
    .await?;
    Ok(Json(roles))
}

async fn create_role(
    State(db): State<Db>,
    ctx: Context,
    Extension(known): Permissions,
    Json(input): Json<RoleInput>,
) -> Result<(StatusCode, Json<Role>)> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let input = input.validated(&known)?;
    let role: Role = sqlx::query_as(
        "INSERT INTO kernel.roles (id, name, permissions) VALUES ($1, $2, $3)
         RETURNING id, name, is_admin, permissions",
    )
    .bind(Uuid::now_v7())
    .bind(input.name)
    .bind(input.permissions)
    .fetch_one(tx.conn())
    .await
    .map_err(name_taken)?;
    events::record(&mut tx, "role.created", role.id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(role)))
}

async fn update_role(
    State(db): State<Db>,
    ctx: Context,
    Extension(known): Permissions,
    Path(id): Path<Uuid>,
    Json(input): Json<RoleInput>,
) -> Result<Json<Role>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let input = input.validated(&known)?;
    let role: Role = sqlx::query_as(
        "UPDATE kernel.roles SET name = $2, permissions = $3 WHERE id = $1 AND NOT is_admin
         RETURNING id, name, is_admin, permissions",
    )
    .bind(id)
    .bind(input.name)
    .bind(input.permissions)
    .fetch_optional(tx.conn())
    .await
    .map_err(name_taken)?
    .ok_or(Error::NotFound)?;
    events::record(&mut tx, "role.updated", id).await?;
    tx.commit().await?;
    Ok(Json(role))
}

fn name_taken(error: sqlx::Error) -> Error {
    match error.as_database_error() {
        Some(database) if database.is_unique_violation() => {
            Error::Conflict("un rôle porte déjà ce nom".to_owned())
        }
        _ => error.into(),
    }
}

#[derive(Serialize)]
struct PermissionView {
    name: &'static str,
    label: &'static str,
}

async fn list_permissions(Extension(known): Permissions) -> Json<Vec<PermissionView>> {
    let view = |permission: &Permission| PermissionView {
        name: permission.name(),
        label: permission.label(),
    };
    Json(known.iter().map(view).collect())
}

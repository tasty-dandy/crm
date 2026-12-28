//! Members, invitations and roles of a tenant.

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{delete, get, put};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::access::{grant, has_access, withdraw};
use super::{Context, Permission, hash_secret, new_secret, objects, tenant};
use crate::http::{Json, Path};
use crate::text::normalized_email;
use crate::text::required;
use crate::{Db, Error, Reason, Result, TenantTx, events};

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
        .route("/tenant/cultures", put(tenant::update_cultures))
        .layer(Extension(Arc::<[Permission]>::from(permissions)))
}

/// Whether a person currently has access to the tenant.
pub async fn is_active_member(tx: &mut TenantTx, user_id: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel.members WHERE user_id = $1 AND active)",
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

/// Members, sorted by name. One of them if `only` is given.
async fn members(db: &Db, tx: &mut TenantTx, only: Option<Uuid>) -> Result<Vec<Member>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        id: Uuid,
        name: String,
        role_id: Uuid,
        role_name: String,
        active: bool,
    }
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT m.user_id AS id, m.name, r.id AS role_id, r.name AS role_name, m.active
         FROM kernel.members m JOIN kernel.roles r ON r.id = m.role_id
         WHERE $1::uuid IS NULL OR m.user_id = $1
         ORDER BY lower(m.name), m.user_id",
    )
    .bind(only)
    .fetch_all(tx.conn())
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
    let emails: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, email FROM system.users WHERE id = ANY ($1)")
            .bind(ids)
            .fetch_all(db.system())
            .await?;
    let mut emails: HashMap<Uuid, String> = emails.into_iter().collect();
    // Someone whose account is still being created has none yet.
    let members = rows.into_iter().filter_map(|row| {
        Some(Member {
            email: emails.remove(&row.id)?,
            id: row.id,
            name: row.name,
            role_id: row.role_id,
            role_name: row.role_name,
            active: row.active,
        })
    });
    Ok(members.collect())
}

async fn list_members(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Member>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(members(&db, &mut tx, None).await?))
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
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('kernel.members', 0))")
        .execute(tx.conn())
        .await?;
    let had_admin = has_admin(&mut tx).await?;
    let updated =
        sqlx::query("UPDATE kernel.members SET role_id = $2, active = $3 WHERE user_id = $1")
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
        return Err(Error::conflict(Reason::LastAdministrator));
    }
    events::record(&mut tx, objects::USER_UPDATED, id).await?;
    let member = members(&db, &mut tx, Some(id)).await?.pop();
    let member = member.ok_or(Error::NotFound)?;
    // Whatever fails in between, nobody enters without a role, and asking
    // again finishes the job.
    let mut system = db.begin_system(&ctx, Permission::Admin).await?;
    if input.active {
        tx.commit().await?;
        grant(&mut system, id).await?;
        system.commit().await?;
    } else {
        withdraw(&mut system, id).await?;
        system.commit().await?;
        tx.commit().await?;
    }
    Ok(Json(member))
}

async fn has_admin(tx: &mut TenantTx) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel.members m JOIN kernel.roles r ON r.id = m.role_id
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
        Err(Error::invalid(Reason::UnknownRole).on("role_id"))
    }
}

#[derive(Serialize)]
pub struct NewInvitation {
    pub id: Uuid,
    /// To give to the person. Shown once: only its hash is stored.
    pub token: String,
    pub expires_at: DateTime<Utc>,
}

pub async fn invite(db: &Db, ctx: &Context, email: &str, role_id: Uuid) -> Result<NewInvitation> {
    let email = normalized_email(email)?;
    let mut tenant = db.begin(ctx, Permission::Admin).await?;
    check_role(&mut tenant, role_id).await?;
    drop(tenant);
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    let known: Option<Uuid> = sqlx::query_scalar("SELECT id FROM system.users WHERE email = $1")
        .bind(&email)
        .fetch_optional(tx.conn())
        .await?;
    if let Some(user_id) = known
        && has_access(&mut tx, user_id).await?
    {
        return Err(Error::conflict(Reason::AlreadyMember));
    }
    let id = Uuid::now_v7();
    let token = new_secret("inv");
    let expires_at = sqlx::query_scalar(
        "INSERT INTO system.invitations (id, email, role_id, token_hash, expires_at)
         VALUES ($1, $2, $3, $4, now() + interval '7 days') RETURNING expires_at",
    )
    .bind(id)
    .bind(email)
    .bind(role_id)
    .bind(hash_secret(&token))
    .fetch_one(tx.conn())
    .await?;
    events::record_system(&mut tx, objects::INVITATION_CREATED, id).await?;
    tx.commit().await?;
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
    let invitation = invite(&db, &ctx, &input.email, input.role_id).await?;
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
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let invitations = sqlx::query_as(
        "SELECT id, email, role_id, created_at, expires_at FROM system.invitations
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
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let revoked = sqlx::query(
        "UPDATE system.invitations SET revoked_at = now()
         WHERE id = $1 AND accepted_at IS NULL AND revoked_at IS NULL",
    )
    .bind(id)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if revoked == 0 {
        return Err(Error::NotFound);
    }
    events::record_system(&mut tx, objects::INVITATION_REVOKED, id).await?;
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
                return Err(
                    Error::invalid(Reason::UnknownPermission { name: name.clone() })
                        .on("permissions"),
                );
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
    events::record(&mut tx, objects::ROLE_CREATED, role.id).await?;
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
    events::record(&mut tx, objects::ROLE_UPDATED, id).await?;
    tx.commit().await?;
    Ok(Json(role))
}

fn name_taken(error: sqlx::Error) -> Error {
    match error.as_database_error() {
        Some(database) if database.is_unique_violation() => {
            Error::conflict(Reason::RoleNameTaken).on("name")
        }
        _ => error.into(),
    }
}

async fn list_permissions(Extension(known): Permissions) -> Json<Vec<&'static str>> {
    Json(known.iter().map(Permission::name).collect())
}

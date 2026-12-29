//! Members, invitations and roles of a tenant.

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{delete, get, post, put};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::access::{grant, has_access, withdraw};
use super::{Context, Permission, hash_secret, new_secret, objects, tenant};
use crate::assignment::{self, Assigned, Assignment};
use crate::db::SystemTx;
use crate::http::{Json, Path, Query};
use crate::text::normalized_email;
use crate::text::required;
use crate::{Db, Error, Reason, Result, TenantTx, events};

type Permissions = Extension<Arc<[Permission]>>;
type Assignments = Extension<Arc<[&'static Assignment]>>;

pub fn routes(permissions: Vec<Permission>, assignments: Vec<&'static Assignment>) -> Router<Db> {
    Router::new()
        .route("/users", get(list_members))
        .route("/users/{id}", put(update_member).delete(remove_member))
        .route("/users/{id}/assigned", get(list_assigned))
        .route("/users/{id}/restore", post(restore_member))
        .route(
            "/users/invitations",
            get(list_invitations).post(create_invitation),
        )
        .route("/users/invitations/{id}", delete(revoke_invitation))
        .route("/roles", get(list_roles).post(create_role))
        .route("/roles/{id}", put(update_role).delete(delete_role))
        .route("/permissions", get(list_permissions))
        .route("/tenant", put(tenant::update))
        .route("/tenant/cultures", put(tenant::update_cultures))
        .layer(Extension(Arc::<[Permission]>::from(permissions)))
        .layer(Extension(Arc::<[&'static Assignment]>::from(assignments)))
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
    is_admin: bool,
    is_default: bool,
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
        is_admin: bool,
        is_default: bool,
        active: bool,
    }
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT m.user_id AS id, m.name, r.id AS role_id, r.name AS role_name, r.is_admin,
                r.is_default, m.active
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
            is_admin: row.is_admin,
            is_default: row.is_default,
            active: row.active,
        })
    });
    Ok(members.collect())
}

async fn list_members(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Member>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(members(&db, &mut tx, None).await?))
}

/// Who has access changes one at a time, or two administrators could remove each
/// other.
async fn lock_members(tx: &mut TenantTx) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('kernel.members', 0))")
        .execute(tx.conn())
        .await?;
    Ok(())
}

async fn check_admin_left(tx: &mut TenantTx, had_admin: bool) -> Result<()> {
    if had_admin && !has_admin(tx).await? {
        return Err(Error::conflict(Reason::LastAdministrator));
    }
    Ok(())
}

async fn one_member(db: &Db, tx: &mut TenantTx, id: Uuid) -> Result<Json<Member>> {
    let member = members(db, tx, Some(id)).await?.pop();
    Ok(Json(member.ok_or(Error::NotFound)?))
}

#[derive(Deserialize, TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
struct MemberUpdate {
    role_id: Uuid,
}

async fn update_member(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<MemberUpdate>,
) -> Result<Json<Member>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    lock_members(&mut tx).await?;
    check_role(&mut tx, input.role_id, "role_id").await?;
    let had_admin = has_admin(&mut tx).await?;
    sqlx::query("UPDATE kernel.members SET role_id = $2 WHERE user_id = $1")
        .bind(id)
        .bind(input.role_id)
        .execute(tx.conn())
        .await?;
    check_admin_left(&mut tx, had_admin).await?;
    events::record(&mut tx, objects::USER_UPDATED, id).await?;
    let member = one_member(&db, &mut tx, id).await?;
    tx.commit().await?;
    Ok(member)
}

/// What the person is in charge of, to be given to someone else before they leave.
async fn list_assigned(
    State(db): State<Db>,
    ctx: Context,
    Extension(assignments): Assignments,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Assigned>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    Ok(Json(assignment::count(&mut tx, &assignments, id).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Departure {
    /// Who takes over what the person is in charge of. Nobody if missing.
    successor: Option<Uuid>,
}

/// Withdraws the access of someone. Their name stays in the history. Unlike the
/// other changes, it works when the space is full.
async fn remove_member(
    State(db): State<Db>,
    ctx: Context,
    Extension(assignments): Assignments,
    Path(id): Path<Uuid>,
    Query(Departure { successor }): Query<Departure>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    lock_members(&mut tx).await?;
    let had_admin = has_admin(&mut tx).await?;
    let removed = sqlx::query("UPDATE kernel.members SET active = false WHERE user_id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?
        .rows_affected();
    if removed == 0 {
        return Err(Error::NotFound);
    }
    check_admin_left(&mut tx, had_admin).await?;
    events::record(&mut tx, objects::USER_UPDATED, id).await?;
    if let Some(successor) = successor
        && !is_active_member(&mut tx, successor).await?
    {
        return Err(Error::invalid(Reason::UnknownMember).on("successor"));
    }
    assignment::hand_over(&mut tx, &assignments, id, successor).await?;
    // Whatever fails in between, nobody enters any more, and asking again
    // finishes the job.
    let mut system = db.begin_system(&ctx, Permission::Admin).await?;
    withdraw(&mut system, id).await?;
    system.commit().await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Gives someone their access back, with the role they had.
async fn restore_member(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Member>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    lock_members(&mut tx).await?;
    sqlx::query("UPDATE kernel.members SET active = true WHERE user_id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, objects::USER_UPDATED, id).await?;
    let member = one_member(&db, &mut tx, id).await?;
    // Nobody enters without a role: it comes first.
    let mut system = db.begin_system(&ctx, Permission::Admin).await?;
    tx.commit().await?;
    grant(&mut system, id).await?;
    system.commit().await?;
    Ok(member)
}

async fn has_admin(tx: &mut TenantTx) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel.members m JOIN kernel.roles r ON r.id = m.role_id
                        WHERE m.active AND r.is_admin)",
    )
    .fetch_one(tx.conn())
    .await?)
}

/// Waits for the end of its deletion, if someone is deleting it.
async fn check_role(tx: &mut TenantTx, role_id: Uuid, field: &'static str) -> Result<()> {
    let found: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM kernel.roles WHERE id = $1 FOR KEY SHARE")
            .bind(role_id)
            .fetch_optional(tx.conn())
            .await?;
    match found {
        Some(_) => Ok(()),
        None => Err(Error::invalid(Reason::UnknownRole).on(field)),
    }
}

/// An invitation names a role that is in another database. They are created and
/// accepted, and roles deleted, one at a time: none is left with a role that is
/// gone. Taken before anything in the database of the tenant.
pub async fn lock_invitations(tx: &mut SystemTx) -> Result<()> {
    sqlx::query(
        "SELECT pg_advisory_xact_lock(
             hashtextextended('system.invitations:' || system.current_tenant(), 0))",
    )
    .execute(tx.conn())
    .await?;
    Ok(())
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct NewInvitation {
    pub id: Uuid,
    /// To give to the person. Shown once: only its hash is stored.
    pub token: String,
    pub expires_at: DateTime<Utc>,
}

pub async fn invite(db: &Db, ctx: &Context, email: &str, role_id: Uuid) -> Result<NewInvitation> {
    let email = normalized_email(email)?;
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    lock_invitations(&mut tx).await?;
    let mut tenant = db.begin(ctx, Permission::Admin).await?;
    check_role(&mut tenant, role_id, "role_id").await?;
    drop(tenant);
    let known: Option<Uuid> = sqlx::query_scalar("SELECT id FROM system.users WHERE email = $1")
        .bind(&email)
        .fetch_optional(tx.conn())
        .await?;
    if let Some(user_id) = known
        && has_access(&mut tx, user_id).await?
    {
        return Err(Error::conflict(Reason::AlreadyMember).on("email"));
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

#[derive(Deserialize, TS)]
#[ts(export)]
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
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let invited: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.invitations
                        WHERE email = $1 AND accepted_at IS NULL AND revoked_at IS NULL
                          AND expires_at > now())",
    )
    .bind(normalized_email(&input.email)?)
    .fetch_one(tx.conn())
    .await?;
    drop(tx);
    if invited {
        return Err(Error::conflict(Reason::AlreadyInvited).on("email"));
    }
    let invitation = invite(&db, &ctx, &input.email, input.role_id).await?;
    Ok((StatusCode::CREATED, Json(invitation)))
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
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

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct Role {
    id: Uuid,
    name: String,
    /// Everything is allowed.
    is_admin: bool,
    /// The one that every tenant has for its other members.
    is_default: bool,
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
        let mut needed = Vec::new();
        for name in &self.permissions {
            let Some(permission) = known.iter().find(|one| one.name() == name) else {
                return Err(
                    Error::invalid(Reason::UnknownPermission { name: name.clone() })
                        .on("permissions"),
                );
            };
            needed.extend(permission.needs().map(str::to_owned));
        }
        self.permissions.extend(needed);
        self.permissions.sort();
        self.permissions.dedup();
        Ok(self)
    }
}

async fn list_roles(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Role>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let roles = sqlx::query_as(
        "SELECT id, name, is_admin, is_default, permissions FROM kernel.roles
         ORDER BY is_admin DESC, is_default DESC, lower(name), id",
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
         RETURNING id, name, is_admin, is_default, permissions",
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
               AND NOT is_default
         RETURNING id, name, is_admin, is_default, permissions",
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replacement {
    /// Role given to those who have the one deleted.
    successor: Option<Uuid>,
}

/// Deletes a role. Those who have it get another one, along with those whose
/// access is withdrawn and the invitations that wait.
async fn delete_role(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(Replacement { successor }): Query<Replacement>,
) -> Result<StatusCode> {
    let mut system = db.begin_system(&ctx, Permission::Admin).await?;
    lock_invitations(&mut system).await?;
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    lock_members(&mut tx).await?;
    // Before the members, whose new role must not be this one.
    let own: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM kernel.roles WHERE id = $1 AND NOT is_admin AND NOT is_default FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(tx.conn())
    .await?;
    own.ok_or(Error::NotFound)?;
    if let Some(successor) = successor {
        if successor == id {
            return Err(Error::invalid(Reason::UnknownRole).on("successor"));
        }
        check_role(&mut tx, successor, "successor").await?;
    }
    let invitations: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM system.invitations
         WHERE role_id = $1 AND accepted_at IS NULL AND revoked_at IS NULL AND expires_at > now()",
    )
    .bind(id)
    .fetch_all(system.conn())
    .await?;
    let members: Vec<Uuid> =
        sqlx::query_scalar("SELECT user_id FROM kernel.members WHERE role_id = $1")
            .bind(id)
            .fetch_all(tx.conn())
            .await?;
    if !(invitations.is_empty() && members.is_empty()) {
        let successor =
            successor.ok_or_else(|| Error::invalid(Reason::Required).on("successor"))?;
        sqlx::query("UPDATE kernel.members SET role_id = $2 WHERE role_id = $1")
            .bind(id)
            .bind(successor)
            .execute(tx.conn())
            .await?;
        events::record_all(&mut tx, objects::USER_UPDATED, &members).await?;
        sqlx::query("UPDATE system.invitations SET role_id = $2 WHERE id = ANY ($1)")
            .bind(&invitations)
            .bind(successor)
            .execute(system.conn())
            .await?;
        for invitation in invitations {
            events::record_system(&mut system, objects::INVITATION_UPDATED, invitation).await?;
        }
    }
    sqlx::query("DELETE FROM kernel.roles WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, objects::ROLE_DELETED, id).await?;
    // If it stops in between, the invitations already have a role that exists,
    // and asking again finishes the job.
    system.commit().await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// How many invitations wait with a role.
pub(crate) async fn waiting_invitations(tx: &mut SystemTx, role: &str) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM system.invitations
         WHERE role_id = $1::uuid AND accepted_at IS NULL AND revoked_at IS NULL
             AND expires_at > now()",
    )
    .bind(role)
    .fetch_one(tx.conn())
    .await?)
}

/// Gives another role to the invitations that wait with one of those.
pub(crate) async fn move_invitations(
    tx: &mut SystemTx,
    roles: &[Uuid],
    successor: Uuid,
) -> Result<()> {
    lock_invitations(tx).await?;
    let moved: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE system.invitations SET role_id = $2
         WHERE role_id = ANY ($1) AND accepted_at IS NULL AND revoked_at IS NULL
             AND expires_at > now()
         RETURNING id",
    )
    .bind(roles)
    .bind(successor)
    .fetch_all(tx.conn())
    .await?;
    for invitation in moved {
        events::record_system(tx, objects::INVITATION_UPDATED, invitation).await?;
    }
    Ok(())
}

fn name_taken(error: sqlx::Error) -> Error {
    match error.as_database_error() {
        Some(database) if database.is_unique_violation() => {
            Error::conflict(Reason::RoleNameTaken).on("name")
        }
        _ => error.into(),
    }
}

/// What a role can grant.
#[derive(Serialize, TS)]
#[ts(export)]
struct Grant {
    /// `<module>.<action>`.
    name: &'static str,
    /// Another one that it goes with, added to the roles that lack it.
    needs: Option<&'static str>,
}

async fn list_permissions(Extension(known): Permissions) -> Json<Vec<Grant>> {
    let grants = known.iter().map(|permission| Grant {
        name: permission.name(),
        needs: permission.needs(),
    });
    Json(grants.collect())
}

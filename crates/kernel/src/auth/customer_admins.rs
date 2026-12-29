//! Those who administer a customer account together. They do not enter its
//! tenants for that reason only, but may let themselves in: its history tells
//! it.
//!
//! Whoever invites hands over the link themselves, so it proves nothing about
//! the e-mail address: it never opens an existing account without its password.

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use ts_rs::TS;
use uuid::Uuid;

use super::access::{grant, has_access};
use super::sign_in::{
    Acceptance, Account, NewSession, PresentedInvitation, Profile, Services, SignedIn, User,
    find_by_email, identify, insert_user, invalid_invitation, member_joins, open_session, profile,
};
use super::space::administers;
use super::{Context, Permission, hash_secret, new_secret, objects};
use crate::http::{Json, Path};
use crate::text::normalized_email;
use crate::{Db, Error, Reason, Result};

pub fn routes() -> Router<Services> {
    Router::new()
        .route("/customers/{id}/admins", get(list))
        .route("/customers/{id}/admins/{user_id}", delete(remove))
        .route("/customers/{id}/invitations", post(invite))
        .route(
            "/customers/{id}/invitations/{invitation_id}",
            delete(revoke),
        )
        .route("/customers/{id}/tenants/{tenant_id}/access", post(let_in))
        .route("/customer-invitation", post(accept))
        .route("/customer-invitation/preview", post(preview))
}

#[derive(Serialize, TS)]
#[ts(export)]
struct CustomerAdmins {
    admins: Vec<User>,
    /// Those that can still be accepted.
    invitations: Vec<CustomerInvitation>,
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct CustomerInvitation {
    id: Uuid,
    email: String,
    expires_at: DateTime<Utc>,
}

async fn content(pool: &PgPool, customer: Uuid) -> Result<Json<CustomerAdmins>> {
    Ok(Json(CustomerAdmins {
        admins: sqlx::query_as(
            "SELECT u.id, u.email, u.name
             FROM system.customer_admins a JOIN system.users u ON u.id = a.user_id
             WHERE a.customer_id = $1 ORDER BY lower(u.name), u.id",
        )
        .bind(customer)
        .fetch_all(pool)
        .await?,
        invitations: sqlx::query_as(
            "SELECT id, email, expires_at FROM system.customer_invitations
             WHERE customer_id = $1 AND accepted_at IS NULL AND revoked_at IS NULL
               AND expires_at > now()
             ORDER BY id",
        )
        .bind(customer)
        .fetch_all(pool)
        .await?,
    }))
}

/// Others know nothing of the customer account, not even that it exists.
async fn check(conn: &mut PgConnection, customer: Uuid, person: &SignedIn) -> Result<()> {
    person.check_whole()?;
    if administers(conn, customer, person.user.id).await? {
        Ok(())
    } else {
        Err(Error::NotFound)
    }
}

/// One change at a time: two administrators could remove each other, or one
/// could invite someone while being removed.
async fn lock(conn: &mut PgConnection, customer: Uuid, person: &SignedIn) -> Result<()> {
    sqlx::query("SELECT FROM system.customers WHERE id = $1 FOR UPDATE")
        .bind(customer)
        .execute(&mut *conn)
        .await?;
    check(conn, customer, person).await
}

async fn list(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Json<CustomerAdmins>> {
    check(&mut *db.system().acquire().await?, id, &signed_in).await?;
    content(db.system(), id).await
}

/// What they are in the tenants does not change.
async fn remove(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path((id, user_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode> {
    let mut tx = db.system().begin().await?;
    lock(&mut tx, id, &signed_in).await?;
    let removed =
        sqlx::query("DELETE FROM system.customer_admins WHERE customer_id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&mut *tx)
            .await?
            .rows_affected();
    if removed == 0 {
        return Err(Error::NotFound);
    }
    let someone_left: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.customer_admins WHERE customer_id = $1)",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if !someone_left {
        return Err(Error::conflict(Reason::LastAdministrator));
    }
    // They could have kept a link to come back.
    sqlx::query(
        "UPDATE system.customer_invitations SET revoked_at = now()
         WHERE customer_id = $1 AND invited_by = $2 AND accepted_at IS NULL
           AND revoked_at IS NULL",
    )
    .bind(id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let by = signed_in.user.id;
    tracing::info!(customer_id = %id, %user_id, %by, "customer administrator removed");
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct CustomerInvitationInput {
    email: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct NewCustomerInvitation {
    #[serde(flatten)]
    invitation: CustomerInvitation,
    /// To give to the person. Shown once: only its hash is stored.
    token: String,
}

async fn invite(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path(id): Path<Uuid>,
    Json(input): Json<CustomerInvitationInput>,
) -> Result<(StatusCode, Json<NewCustomerInvitation>)> {
    let email = normalized_email(&input.email)?;
    let mut tx = db.system().begin().await?;
    lock(&mut tx, id, &signed_in).await?;
    let (administers, invited): (bool, bool) = sqlx::query_as(
        "SELECT EXISTS (SELECT FROM system.customer_admins a
                            JOIN system.users u ON u.id = a.user_id
                        WHERE a.customer_id = $1 AND u.email = $2),
                EXISTS (SELECT FROM system.customer_invitations
                        WHERE customer_id = $1 AND email = $2 AND accepted_at IS NULL
                          AND revoked_at IS NULL AND expires_at > now())",
    )
    .bind(id)
    .bind(&email)
    .fetch_one(&mut *tx)
    .await?;
    if administers {
        return Err(Error::conflict(Reason::AlreadyAdministrator).on("email"));
    }
    if invited {
        return Err(Error::conflict(Reason::AlreadyInvited).on("email"));
    }
    let token = new_secret("adm");
    let invitation: CustomerInvitation = sqlx::query_as(
        "INSERT INTO system.customer_invitations
             (id, customer_id, email, token_hash, invited_by, expires_at)
         VALUES ($1, $2, $3, $4, $5, now() + interval '7 days')
         RETURNING id, email, expires_at",
    )
    .bind(Uuid::now_v7())
    .bind(id)
    .bind(&email)
    .bind(hash_secret(&token))
    .bind(signed_in.user.id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(NewCustomerInvitation { invitation, token }),
    ))
}

async fn revoke(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path((id, invitation_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode> {
    let mut tx = db.system().begin().await?;
    lock(&mut tx, id, &signed_in).await?;
    let revoked = sqlx::query(
        "UPDATE system.customer_invitations SET revoked_at = now()
         WHERE id = $1 AND customer_id = $2 AND accepted_at IS NULL AND revoked_at IS NULL",
    )
    .bind(invitation_id)
    .bind(id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if revoked == 0 {
        return Err(Error::NotFound);
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Makes the person asking an administrator of one of the tenants.
async fn let_in(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path((id, tenant_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Profile>> {
    let user = signed_in.user.clone();
    let context = Context::unrestricted(tenant_id, format!("user:{}", user.id));
    let mut system = db.begin_system(&context, Permission::Admin).await?;
    check(system.conn(), id, &signed_in).await?;
    let open: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.tenants
                        WHERE id = $1 AND customer_id = $2 AND state = 'open')",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_one(system.conn())
    .await?;
    if !open {
        return Err(Error::NotFound);
    }
    // Someone who may already enter keeps their role.
    if !has_access(&mut system, user.id).await? {
        let mut tx = db.begin(&context, Permission::Admin).await?;
        let role_id = sqlx::query_scalar("SELECT id FROM kernel.roles WHERE is_admin ORDER BY id")
            .fetch_one(tx.conn())
            .await?;
        member_joins(&mut tx, &user, role_id, objects::USER_LET_IN).await?;
        tx.commit().await?;
        grant(&mut system, user.id).await?;
    }
    system.commit().await?;
    Ok(Json(profile(&db, user, None).await?))
}

#[derive(sqlx::FromRow)]
struct Presented {
    id: Uuid,
    customer_id: Uuid,
    customer: String,
    inviter: String,
    email: String,
}

async fn find(db: &Db, token: &str) -> Result<Presented> {
    let found: Presented = sqlx::query_as(
        "SELECT i.id, i.customer_id, c.name AS customer, u.name AS inviter, i.email
         FROM system.customer_invitations i
             JOIN system.customers c ON c.id = i.customer_id
             JOIN system.users u ON u.id = i.invited_by
         WHERE i.token_hash = $1 AND i.accepted_at IS NULL AND i.revoked_at IS NULL
           AND i.expires_at > now()",
    )
    .bind(hash_secret(token))
    .fetch_optional(db.system())
    .await?
    .ok_or_else(invalid_invitation)?;
    Ok(found)
}

/// What the person sees before accepting.
#[derive(Serialize, TS)]
#[ts(export)]
struct CustomerInvitationPreview {
    customer_id: Uuid,
    customer: String,
    inviter: String,
    email: String,
    /// The password asked is that of their account, or a new one.
    has_account: bool,
}

/// Those who only sign in with a provider have nothing to prove who they are:
/// what a provider asserts is only worth something for its tenant.
fn no_password() -> Error {
    Error::conflict(Reason::NoPassword)
}

/// The token is in the body, never in the address: addresses end up in logs.
async fn preview(
    State(db): State<Db>,
    Json(input): Json<PresentedInvitation>,
) -> Result<Json<CustomerInvitationPreview>> {
    let found = find(&db, &input.token).await?;
    let account = find_by_email(&db, &found.email).await?;
    if account.as_ref().is_some_and(|a| a.password_hash.is_none()) {
        return Err(no_password());
    }
    Ok(Json(CustomerInvitationPreview {
        customer_id: found.customer_id,
        customer: found.customer,
        inviter: found.inviter,
        email: found.email,
        has_account: account.is_some(),
    }))
}

async fn accept(State(db): State<Db>, Json(input): Json<Acceptance>) -> Result<Json<NewSession>> {
    let found = find(&db, &input.token).await?;
    let account = find_by_email(&db, &found.email).await?;
    if account.is_some_and(|a| a.password_hash.is_none()) {
        return Err(no_password());
    }
    let (user, account) = identify(&db, found.email, found.id, input).await?;
    let mut tx = db.system().begin().await?;
    if let Account::New { password_hash } = account {
        insert_user(&mut tx, &user, password_hash).await?;
    }
    // Checked again here: the same link may be used twice at once.
    let used = sqlx::query(
        "UPDATE system.customer_invitations SET accepted_at = now()
         WHERE id = $1 AND accepted_at IS NULL AND revoked_at IS NULL AND expires_at > now()",
    )
    .bind(found.id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if used == 0 {
        return Err(invalid_invitation());
    }
    sqlx::query(
        "INSERT INTO system.customer_admins (customer_id, user_id) VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
    )
    .bind(found.customer_id)
    .bind(user.id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let (customer_id, user_id) = (found.customer_id, user.id);
    tracing::info!(%customer_id, %user_id, "customer administrator added");
    Ok(Json(open_session(&db, user, None).await?))
}

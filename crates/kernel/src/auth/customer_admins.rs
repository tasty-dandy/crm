//! Those who administer a customer account together. They do not enter its
//! tenants for that reason only, but may let themselves in: its history tells
//! it.
//!
//! Whoever invites may hand over the link themselves, so it proves nothing about
//! the e-mail address: it never opens an existing account without its password.

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, PgConnection, PgPool};
use ts_rs::TS;
use uuid::Uuid;

use super::access::{grant, has_access};
use super::members::{InvitationRenewal, count_invitation};
use super::profiles::{self, BuiltinProfile};
use super::sign_in::{
    Acceptance, Account, NewSession, PresentedInvitation, Profile, Services, SignedIn, User, Way,
    find_by_email, identify, insert_user, invalid_invitation, member_joins, open_session, profile,
};
use super::space::administers;
use super::{Context, Permission, hash_secret, new_secret, objects};
use crate::culture::{Culture, Language};
use crate::emails::{self, Letter, Look, Message, Outgoing, SENDING, Sending, Values, day};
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
        .route(
            "/customers/{id}/invitations/{invitation_id}/renew",
            post(renew),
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
    /// What became of its e-mail. Nothing if its link was handed over.
    #[sqlx(json(nullable))]
    sending: Option<Sending>,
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
        invitations: sqlx::query_as(AssertSqlSafe(format!(
            "SELECT i.id, i.email, i.expires_at, {SENDING} FROM system.customer_invitations i
             WHERE i.customer_id = $1 AND i.accepted_at IS NULL AND i.revoked_at IS NULL
               AND i.expires_at > now()
             ORDER BY i.id",
        )))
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
    let revoked: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE system.customer_invitations SET revoked_at = now()
         WHERE customer_id = $1 AND invited_by = $2 AND accepted_at IS NULL
           AND revoked_at IS NULL
         RETURNING id",
    )
    .bind(id)
    .bind(user_id)
    .fetch_all(&mut *tx)
    .await?;
    for invitation in revoked {
        emails::forget(&mut tx, invitation).await?;
    }
    tx.commit().await?;
    let by = signed_in.user.id;
    tracing::info!(customer_id = %id, %user_id, %by, "customer administrator removed");
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct CustomerInvitationInput {
    email: String,
    /// Of the e-mail.
    #[serde(default)]
    language: Option<Language>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct NewCustomerInvitation {
    id: Uuid,
    email: String,
    expires_at: DateTime<Utc>,
    /// To give to the person, when no e-mail does it. Shown once: only its hash is stored.
    token: Option<String>,
}

/// Queues the e-mail of an invitation. `false` if nothing sends it.
async fn send(
    Services { db, oidc }: &Services,
    conn: &mut PgConnection,
    by: &User,
    customer: Uuid,
    invitation: &NewCustomerInvitation,
    language: Language,
) -> Result<bool> {
    let origin = oidc.general_origin();
    let Some(origin) = origin.filter(|_| invitation.token.is_some()) else {
        return Ok(false);
    };
    if !emails::is_ready(db, oidc).await? {
        return Ok(false);
    }
    count_invitation(db, &format!("user:{}", by.id), &invitation.email).await?;
    let name = sqlx::query_scalar("SELECT name FROM system.customers WHERE id = $1")
        .bind(customer)
        .fetch_one(&mut *conn)
        .await?;
    let values = Values {
        company: Some(name),
        inviter: by.name.clone(),
        link_end: day(invitation.expires_at, Tz::UTC, language),
    };
    let message = Message::CustomerInvitation;
    let token = invitation.token.as_deref().unwrap_or_default();
    let outgoing = Outgoing {
        tenant_id: None,
        about: Some(invitation.id),
        message,
        language,
        to: &invitation.email,
        letter: &Letter::new(message, language, None, &values, &Look::default()),
        link: &format!("{origin}/invitation#{token}"),
        useful_until: invitation.expires_at,
    };
    outgoing.queue(db, conn).await?;
    Ok(true)
}

async fn invite(
    State(services): State<Services>,
    signed_in: SignedIn,
    Path(id): Path<Uuid>,
    Json(input): Json<CustomerInvitationInput>,
) -> Result<(StatusCode, Json<NewCustomerInvitation>)> {
    let email = normalized_email(&input.email)?;
    let mut tx = services.db.system().begin().await?;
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
    let invitation_id = Uuid::now_v7();
    let language = input.language.unwrap_or(Culture::DEFAULT.language());
    let expires_at = sqlx::query_scalar(
        "INSERT INTO system.customer_invitations
             (id, customer_id, email, token_hash, invited_by, language, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, now() + interval '7 days')
         RETURNING expires_at",
    )
    .bind(invitation_id)
    .bind(id)
    .bind(&email)
    .bind(hash_secret(&token))
    .bind(signed_in.user.id)
    .bind(language.code())
    .fetch_one(&mut *tx)
    .await?;
    let mut invitation = NewCustomerInvitation {
        id: invitation_id,
        email,
        expires_at,
        token: Some(token),
    };
    if send(
        &services,
        &mut tx,
        &signed_in.user,
        id,
        &invitation,
        language,
    )
    .await?
    {
        invitation.token = None;
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(invitation)))
}

/// Makes another link, good for 7 days again. The former one opens nothing any more.
async fn renew(
    State(services): State<Services>,
    signed_in: SignedIn,
    Path((id, invitation_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<InvitationRenewal>,
) -> Result<Json<NewCustomerInvitation>> {
    let mut tx = services.db.system().begin().await?;
    lock(&mut tx, id, &signed_in).await?;
    let token = new_secret("adm");
    // Whoever sends it again answers for it: it goes if they stop administering.
    let renewed: Option<(String, Option<String>, DateTime<Utc>)> = sqlx::query_as(
        "UPDATE system.customer_invitations
         SET token_hash = $3, invited_by = $4, expires_at = now() + interval '7 days'
         WHERE id = $1 AND customer_id = $2 AND accepted_at IS NULL AND revoked_at IS NULL
           AND expires_at > now()
         RETURNING email, language, expires_at",
    )
    .bind(invitation_id)
    .bind(id)
    .bind(hash_secret(&token))
    .bind(signed_in.user.id)
    .fetch_optional(&mut *tx)
    .await?;
    let (email, language, expires_at) = renewed.ok_or(Error::NotFound)?;
    emails::forget(&mut tx, invitation_id).await?;
    let mut invitation = NewCustomerInvitation {
        id: invitation_id,
        email,
        expires_at,
        token: Some(token),
    };
    if input.by_email {
        let language = language.and_then(|code| Language::coded(&code));
        let language = language.unwrap_or(Culture::DEFAULT.language());
        let by = &signed_in.user;
        if !send(&services, &mut tx, by, id, &invitation, language).await? {
            return Err(Error::conflict(Reason::NoMailer));
        }
        invitation.token = None;
    }
    tx.commit().await?;
    Ok(Json(invitation))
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
    emails::forget(&mut tx, invitation_id).await?;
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
    // Someone who may already enter keeps their profile.
    if !has_access(&mut system, user.id).await? {
        let mut tx = db.begin(&context, Permission::Admin).await?;
        let profile_id = profiles::builtin(&mut tx, BuiltinProfile::Admin).await?;
        member_joins(&mut tx, &user, profile_id, objects::USER_LET_IN).await?;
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
    let (user, account, proof) = identify(&db, found.email, found.id, input).await?;
    let mut tx = db.system().begin().await?;
    if let Account::New {
        password_hash,
        terms,
    } = account
    {
        insert_user(&mut tx, &user, password_hash, terms).await?;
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
    emails::forget(&mut tx, found.id).await?;
    tx.commit().await?;
    let (customer_id, user_id) = (found.customer_id, user.id);
    tracing::info!(%customer_id, %user_id, "customer administrator added");
    Ok(Json(open_session(&db, user, Way::Password(proof)).await?))
}

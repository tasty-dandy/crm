//! Signing in and out, accepting an invitation, managing one's own account.

use std::sync::Arc;

use axum::Router;
use axum::extract::{FromRef, FromRequestParts, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::routing::{get, post, put};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use ts_rs::TS;
use uuid::Uuid;

use super::access::bearer;
use super::external::SignInPage;
use super::oidc::Oidc;
use super::{
    Context, Permission, external, handoff, hash_secret, new_secret, new_tenant, objects, password,
    site,
};
use crate::culture::Culture;
use crate::http::Json;
use crate::text::normalized_email;
use crate::text::required;
use crate::{Db, Error, Reason, Result, TenantTx, events};

#[derive(Clone, FromRef)]
pub struct Services {
    pub db: Db,
    pub oidc: Arc<Oidc>,
}

pub fn routes(db: Db, oidc: Arc<Oidc>) -> Router {
    Router::new()
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/me", get(me))
        .route("/password", put(change_password))
        .route("/culture", put(choose_culture))
        .route("/invitation", post(accept_invitation))
        .route("/invitation/preview", post(preview_invitation))
        .route("/tenants", post(new_tenant::create))
        .route("/tenants/{slug}", get(external::sign_in_page))
        .route("/oidc/start", post(external::start))
        .route("/oidc/link", post(external::link))
        .route("/oidc/return", post(external::return_address))
        .route("/oidc/finish", post(external::finish))
        .route("/site", get(site::site))
        .route(
            "/site/settings",
            get(site::settings).put(site::update_settings),
        )
        .route("/handoff", post(handoff::give))
        .route("/handoff/open", post(handoff::receive))
        .with_state(Services { db, oidc })
}

#[derive(Clone, Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub name: String,
}

#[derive(sqlx::FromRow)]
pub struct Credentials {
    #[sqlx(flatten)]
    pub user: User,
    pub password_hash: Option<String>,
}

pub async fn find_by_email(db: &Db, email: &str) -> Result<Option<Credentials>> {
    Ok(
        sqlx::query_as("SELECT id, email, name, password_hash FROM kernel.users WHERE email = $1")
            .bind(email)
            .fetch_optional(db.pool())
            .await?,
    )
}

/// The person behind a session, whatever the tenant.
pub struct SignedIn {
    pub user: User,
    /// Also allows to set the address of the CRM. Never when a provider opened
    /// the session: it only vouches for its tenant.
    pub can_create_tenants: bool,
    pub session_id: Uuid,
    /// Sessions of the same browser at the other addresses of the CRM.
    group_id: Uuid,
    /// The only tenant reachable, if a provider opened the session.
    tenant_id: Option<Uuid>,
}

impl SignedIn {
    pub fn check_tenant(&self, tenant_id: Uuid) -> Result<()> {
        check_session_tenant(self.tenant_id, tenant_id)
    }
}

pub fn check_session_tenant(session: Option<Uuid>, requested: Uuid) -> Result<()> {
    if session.is_some_and(|tenant_id| tenant_id != requested) {
        return Err(Error::forbidden(Reason::SingleTenantSession));
    }
    Ok(())
}

impl FromRequestParts<Services> for SignedIn {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, services: &Services) -> Result<Self> {
        let (session_id, group_id, tenant_id, can_create_tenants, id, email, name) = sqlx::query_as(
            "SELECT s.id, s.group_id, s.tenant_id, u.can_create_tenants AND s.tenant_id IS NULL,
                    u.id, u.email, u.name
             FROM kernel.sessions s JOIN kernel.users u ON u.id = s.user_id
             WHERE s.token_hash = $1 AND s.expires_at > now()",
        )
        .bind(hash_secret(bearer(&parts.headers)?))
        .fetch_optional(services.db.pool())
        .await?
        .ok_or(Error::Unauthorized)?;
        Ok(Self {
            user: User { id, email, name },
            can_create_tenants,
            session_id,
            group_id,
            tenant_id,
        })
    }
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct Profile {
    user: User,
    tenants: Vec<Tenant>,
    can_create_tenants: bool,
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "TenantAccess")]
struct Tenant {
    id: Uuid,
    name: String,
    slug: String,
    role_name: String,
    /// Everything is allowed.
    is_admin: bool,
    permissions: Vec<String>,
    /// Those opened by the tenant.
    cultures: Vec<Culture>,
    /// Its reference: the names it gives always exist in that language.
    culture: Culture,
    /// Chosen by the person, and maybe closed since.
    own_culture: Option<Culture>,
}

/// `only` limits the tenants to that of the session.
pub async fn profile(db: &Db, user: User, only: Option<Uuid>) -> Result<Profile> {
    let mut tx = db.pool().begin().await?;
    sqlx::query("SELECT set_config('app.signed_in_user', $1, true)")
        .bind(user.id.to_string())
        .execute(&mut *tx)
        .await?;
    let tenants = sqlx::query_as(
        "SELECT t.id, t.name, t.slug, r.name AS role_name, r.is_admin, r.permissions,
                t.cultures, t.culture, m.culture AS own_culture
         FROM kernel.memberships m
         JOIN kernel.tenants t ON t.id = m.tenant_id
         JOIN kernel.roles r ON r.id = m.role_id
         WHERE m.user_id = $1 AND m.active AND ($2::uuid IS NULL OR t.id = $2)
         ORDER BY lower(t.name), t.id",
    )
    .bind(user.id)
    .bind(only)
    .fetch_all(&mut *tx)
    .await?;
    let can_create_tenants = sqlx::query_scalar(
        "SELECT can_create_tenants AND $2::uuid IS NULL FROM kernel.users WHERE id = $1",
    )
    .bind(user.id)
    .bind(only)
    .fetch_one(&mut *tx)
    .await?;
    Ok(Profile {
        user,
        tenants,
        can_create_tenants,
    })
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct NewSession {
    token: String,
    expires_at: DateTime<Utc>,
    #[serde(flatten)]
    profile: Profile,
}

/// `opened_by` is the tenant and provider, unless a password was used.
pub async fn open_session(
    db: &Db,
    user: User,
    opened_by: Option<(Uuid, Uuid)>,
) -> Result<NewSession> {
    let token = new_secret("ses");
    let (tenant_id, provider_id) = opened_by.unzip();
    sqlx::query("DELETE FROM kernel.sessions WHERE user_id = $1 AND expires_at <= now()")
        .bind(user.id)
        .execute(db.pool())
        .await?;
    let expires_at = sqlx::query_scalar(
        "INSERT INTO kernel.sessions (id, user_id, token_hash, tenant_id, provider_id, expires_at)
         VALUES ($1, $2, $3, $4, $5, now() + interval '7 days') RETURNING expires_at",
    )
    .bind(Uuid::now_v7())
    .bind(user.id)
    .bind(hash_secret(&token))
    .bind(tenant_id)
    .bind(provider_id)
    .fetch_one(db.pool())
    .await?;
    Ok(NewSession {
        token,
        expires_at,
        profile: profile(db, user, tenant_id).await?,
    })
}

/// Opens the same session at another address of the CRM. Both end together.
pub async fn copy_session(db: &Db, user: User, source: Uuid) -> Result<NewSession> {
    let token = new_secret("ses");
    let (expires_at, tenant_id) = sqlx::query_as(
        "INSERT INTO kernel.sessions
             (id, user_id, token_hash, tenant_id, provider_id, expires_at, group_id)
         SELECT $1, user_id, $2, tenant_id, provider_id, expires_at, group_id
         FROM kernel.sessions WHERE id = $3 RETURNING expires_at, tenant_id",
    )
    .bind(Uuid::now_v7())
    .bind(hash_secret(&token))
    .bind(source)
    .fetch_optional(db.pool())
    .await?
    .ok_or(Error::Unauthorized)?;
    Ok(NewSession {
        token,
        expires_at,
        profile: profile(db, user, tenant_id).await?,
    })
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct Login {
    email: String,
    password: String,
}

async fn login(State(db): State<Db>, Json(input): Json<Login>) -> Result<Json<NewSession>> {
    let email = normalized_email(&input.email)?;
    let found = find_by_email(&db, &email).await?;
    let stored = found.as_ref().and_then(|c| c.password_hash.clone());
    password::verify(db.pool(), &email, &input.password, stored).await?;
    let user = found.ok_or(Error::Unauthorized)?.user;
    Ok(Json(open_session(&db, user, None).await?))
}

async fn logout(State(db): State<Db>, signed_in: SignedIn) -> Result<StatusCode> {
    sqlx::query("DELETE FROM kernel.sessions WHERE group_id = $1")
        .bind(signed_in.group_id)
        .execute(db.pool())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn me(State(db): State<Db>, signed_in: SignedIn) -> Result<Json<Profile>> {
    Ok(Json(
        profile(&db, signed_in.user, signed_in.tenant_id).await?,
    ))
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct CultureChoice {
    tenant_id: Uuid,
    /// Nothing to follow the browser again.
    culture: Option<Culture>,
}

/// Changes the language in which someone sees one of their tenants.
async fn choose_culture(
    State(db): State<Db>,
    signed_in: SignedIn,
    Json(input): Json<CultureChoice>,
) -> Result<Json<Profile>> {
    signed_in.check_tenant(input.tenant_id)?;
    let user = signed_in.user;
    let context = Context::unrestricted(input.tenant_id, format!("user:{}", user.id));
    let mut tx = db.begin(&context, Permission::Member).await?;
    let open: Vec<Culture> = sqlx::query_scalar(
        "SELECT t.cultures FROM kernel.memberships m JOIN kernel.tenants t ON t.id = m.tenant_id
         WHERE m.user_id = $1 AND m.active FOR SHARE",
    )
    .bind(user.id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or_else(|| Error::forbidden(Reason::NoAccess))?;
    if input
        .culture
        .is_some_and(|culture| !open.contains(&culture))
    {
        return Err(Error::invalid(Reason::ClosedCulture).on("culture"));
    }
    sqlx::query("UPDATE kernel.memberships SET culture = $2 WHERE user_id = $1")
        .bind(user.id)
        .bind(input.culture)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, objects::USER_CULTURE_CHOSEN, user.id).await?;
    tx.commit().await?;
    Ok(Json(profile(&db, user, signed_in.tenant_id).await?))
}

#[derive(Deserialize)]
struct PasswordChange {
    current: String,
    new: String,
}

/// Changes the password and closes all the other sessions.
async fn change_password(
    State(db): State<Db>,
    signed_in: SignedIn,
    Json(input): Json<PasswordChange>,
) -> Result<StatusCode> {
    password::check_strength(&input.new)?;
    let user = signed_in.user;
    let stored = find_by_email(&db, &user.email)
        .await?
        .and_then(|c| c.password_hash);
    password::verify(db.pool(), &user.email, &input.current, stored).await?;
    let hash = password::hash(&input.new).await?;
    let mut tx = db.pool().begin().await?;
    sqlx::query("UPDATE kernel.users SET password_hash = $2 WHERE id = $1")
        .bind(user.id)
        .bind(hash)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM kernel.sessions WHERE user_id = $1 AND group_id <> $2")
        .bind(user.id)
        .bind(signed_in.group_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM kernel.oidc_flows WHERE link_user_id = $1")
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(sqlx::FromRow)]
pub struct Invitation {
    id: Uuid,
    pub tenant_id: Uuid,
    pub email: String,
    role_id: Uuid,
}

fn invalid_invitation() -> Error {
    Error::invalid(Reason::InvalidInvitation).on("invitation")
}

pub async fn find_invitation(db: &Db, token_hash: &str) -> Result<Invitation> {
    let mut tx = db.pool().begin().await?;
    sqlx::query("SELECT set_config('app.presented_secret', $1, true)")
        .bind(token_hash)
        .execute(&mut *tx)
        .await?;
    sqlx::query_as(
        "SELECT id, tenant_id, email, role_id FROM kernel.invitations
         WHERE token_hash = $1 AND accepted_at IS NULL AND revoked_at IS NULL
           AND expires_at > now()",
    )
    .bind(token_hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(invalid_invitation)
}

/// Someone joining a tenant.
pub struct Joining {
    pub user: User,
    pub account: Account,
    /// To link with their account, if a provider was used for the first time.
    pub identity: Option<NewIdentity>,
}

pub enum Account {
    Existing,
    New { password_hash: Option<String> },
}

pub struct NewIdentity {
    pub provider_id: Uuid,
    pub subject: String,
}

/// Uses the invitation, and creates the account if needed, as one operation.
pub async fn join(db: &Db, invitation: Invitation, joining: Joining) -> Result<User> {
    let user = joining.user;
    let context = Context::unrestricted(invitation.tenant_id, format!("user:{}", user.id));
    let mut tx = db.begin(&context, Permission::Admin).await?;
    if let Account::New { password_hash } = joining.account {
        insert_user(tx.conn(), &user, password_hash).await?;
    }
    if let Some(identity) = &joining.identity {
        insert_identity(&mut tx, user.id, identity).await?;
    }
    // Checked again here: the same link may be used twice at once.
    let used = sqlx::query(
        "UPDATE kernel.invitations SET accepted_at = now()
         WHERE id = $1 AND accepted_at IS NULL AND revoked_at IS NULL AND expires_at > now()",
    )
    .bind(invitation.id)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if used == 0 {
        return Err(invalid_invitation());
    }
    // Someone who had left comes back; an active member keeps their role.
    let joined = sqlx::query(
        "INSERT INTO kernel.memberships AS m (id, user_id, role_id) VALUES ($1, $2, $3)
         ON CONFLICT (tenant_id, user_id)
         DO UPDATE SET role_id = EXCLUDED.role_id, active = true WHERE NOT m.active",
    )
    .bind(Uuid::now_v7())
    .bind(user.id)
    .bind(invitation.role_id)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if joined == 0 {
        return Err(Error::conflict(Reason::AlreadyJoined));
    }
    events::record(&mut tx, objects::USER_JOINED, user.id).await?;
    tx.commit().await?;
    Ok(user)
}

pub async fn insert_user(conn: &mut PgConnection, user: &User, hash: Option<String>) -> Result<()> {
    let inserted = sqlx::query(
        "INSERT INTO kernel.users (id, email, name, password_hash) VALUES ($1, $2, $3, $4)
         ON CONFLICT (email) DO NOTHING",
    )
    .bind(user.id)
    .bind(&user.email)
    .bind(&user.name)
    .bind(hash)
    .execute(conn)
    .await?
    .rows_affected();
    if inserted == 0 {
        return Err(account_exists());
    }
    Ok(())
}

pub fn account_exists() -> Error {
    Error::conflict(Reason::AccountExists)
}

pub async fn insert_identity(
    tx: &mut TenantTx,
    user_id: Uuid,
    identity: &NewIdentity,
) -> Result<()> {
    let inserted = sqlx::query(
        "INSERT INTO kernel.user_identities (id, user_id, provider_id, subject)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (provider_id, subject) DO NOTHING",
    )
    .bind(Uuid::now_v7())
    .bind(user_id)
    .bind(identity.provider_id)
    .bind(&identity.subject)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if inserted == 0 {
        return Err(Error::conflict(Reason::IdentityTaken));
    }
    Ok(())
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct PresentedInvitation {
    token: String,
}

/// What the person sees before accepting. The token proves that the
/// invitation was meant for them.
#[derive(Serialize, TS)]
#[ts(export)]
struct InvitationPreview {
    tenant: SignInPage,
    email: String,
    role_name: String,
    is_admin: bool,
    /// The password asked is that of their account, or a new one.
    has_account: bool,
}

/// The token is in the body, never in the address: addresses end up in logs.
async fn preview_invitation(
    State(Services { db, oidc }): State<Services>,
    Json(input): Json<PresentedInvitation>,
) -> Result<Json<InvitationPreview>> {
    let invitation = find_invitation(&db, &hash_secret(&input.token)).await?;
    let slug: String = sqlx::query_scalar("SELECT slug FROM kernel.tenants WHERE id = $1")
        .bind(invitation.tenant_id)
        .fetch_one(db.pool())
        .await?;
    let mut tx = external::begin(&db, invitation.tenant_id).await?;
    let (role_name, is_admin) =
        sqlx::query_as("SELECT name, is_admin FROM kernel.roles WHERE id = $1")
            .bind(invitation.role_id)
            .fetch_one(tx.conn())
            .await?;
    drop(tx);
    Ok(Json(InvitationPreview {
        tenant: external::find_sign_in_page(&db, &oidc, &slug).await?,
        has_account: find_by_email(&db, &invitation.email)
            .await?
            .is_some_and(|found| found.password_hash.is_some()),
        email: invitation.email,
        role_name,
        is_admin,
    }))
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct Acceptance {
    token: String,
    /// Existing password if the person already has an account, or a new one.
    password: String,
    /// Only used for a new account.
    name: Option<String>,
}

async fn accept_invitation(
    State(db): State<Db>,
    Json(input): Json<Acceptance>,
) -> Result<Json<NewSession>> {
    let invitation = find_invitation(&db, &hash_secret(&input.token)).await?;
    let email = invitation.email.clone();
    let joining = match find_by_email(&db, &email).await? {
        Some(found) => {
            password::verify(db.pool(), &email, &input.password, found.password_hash).await?;
            Joining {
                user: found.user,
                account: Account::Existing,
                identity: None,
            }
        }
        None => {
            let name = required("name", input.name.unwrap_or_default())?;
            password::check_strength(&input.password)?;
            Joining {
                user: User {
                    id: Uuid::now_v7(),
                    email,
                    name,
                },
                account: Account::New {
                    password_hash: Some(password::hash(&input.password).await?),
                },
                identity: None,
            }
        }
    };
    let user = join(&db, invitation, joining).await?;
    Ok(Json(open_session(&db, user, None).await?))
}

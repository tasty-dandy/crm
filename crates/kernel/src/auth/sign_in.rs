//! Signing in and out, accepting an invitation, managing one's own account.

use std::collections::HashMap;
use std::sync::Arc;

use axum::Router;
use axum::extract::{FromRef, FromRequestParts, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::routing::{delete, get, post, put};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, PgConnection};
use ts_rs::TS;
use uuid::Uuid;

use super::access::{bearer, begin_reading, grant, has_access, no_access};
use super::codes::{self, Proof};
use super::entrance::{Opening, check_entrance};
use super::external::SignInPage;
use super::members::lock_invitations;
use super::new_tenant::{UnfinishedTenant, unfinished};
use super::oidc::Oidc;
use super::profiles::BuiltinProfile;
use super::sight::{Scopes, Sight};
use super::sign_up::Customer;
use super::space::{self, TenantSpace};
use super::tenant::{Identity, identity};
use super::{
    Context, Permission, agents, connections, customer_admins, customers, external, forgotten,
    handoff, hash_secret, new_secret, new_tenant, objects, password, report_tool, servers, sign_up,
    site,
};
use crate::culture::Culture;
use crate::db::SystemTx;
use crate::environments::SettingsCopy;
use crate::events::EventType;
use crate::http::{Json, Path};
use crate::legal::{self, AcceptedTerms, Terms, TermsToAccept};
use crate::text::normalized_email;
use crate::text::required;
use crate::{
    Db, Error, Reason, Result, TenantTx, backups, emails, environments, events, translation,
};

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
        .route("/access/{tenant_id}", get(enter))
        .route("/culture", put(choose_culture))
        .route("/invitation", post(accept_invitation))
        .route("/invitation/preview", post(preview_invitation))
        .route("/tenants", post(new_tenant::from_screens))
        .route("/creations/{tenant_id}", delete(new_tenant::give_up))
        .route("/creations/{tenant_id}/retry", post(new_tenant::try_again))
        .route("/tenants/{slug}", get(external::sign_in_page))
        .route("/oidc/find", post(external::find))
        .route("/oidc/start", post(external::start))
        .route("/oidc/link", post(external::link))
        .route("/oidc/claim", post(external::claim))
        .route("/oidc/return", post(external::return_address))
        .route("/oidc/finish", post(external::finish))
        .route("/site", get(site::site))
        .route(
            "/site/settings",
            get(site::settings).put(site::update_settings),
        )
        .route("/report-tool", post(report_tool::open))
        .route("/handoff", post(handoff::give))
        .route("/handoff/open", post(handoff::receive))
        .merge(servers::routes())
        .merge(customers::routes())
        .merge(customer_admins::routes())
        .merge(sign_up::routes())
        .merge(translation::routes())
        .merge(crate::registries::routes())
        .merge(forgotten::routes())
        .merge(codes::routes())
        .merge(emails::routes())
        .merge(backups::routes())
        .merge(legal::routes())
        .merge(agents::screen_routes())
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
        sqlx::query_as("SELECT id, email, name, password_hash FROM system.users WHERE email = $1")
            .bind(email)
            .fetch_optional(db.system())
            .await?,
    )
}

/// The person behind a session, whatever the tenant. Refused as long as they have terms of use
/// to accept: see [`BeforeTerms`].
pub struct SignedIn {
    pub user: User,
    /// What concerns the whole CRM. Never when a provider opened the session: it
    /// only vouches for its tenant.
    pub administers_crm: bool,
    pub session_id: Uuid,
    opening: Opening,
}

impl SignedIn {
    pub async fn check_tenant(&self, db: &Db, tenant_id: Uuid) -> Result<()> {
        check_session_tenant(db, self.opening.tenant_id, tenant_id).await
    }

    /// The only one reachable, with the copies of it, if a provider opened the session.
    pub fn only_tenant(&self) -> Option<Uuid> {
        self.opening.tenant_id
    }

    pub fn opening(&self) -> &Opening {
        &self.opening
    }

    pub fn group_id(&self) -> Uuid {
        self.opening.group_id
    }

    /// Refuses a session opened by a provider: it only vouches for its tenant.
    pub fn check_whole(&self) -> Result<()> {
        match self.opening.tenant_id {
            Some(_) => Err(Error::forbidden(Reason::SingleTenantSession)),
            None => Ok(()),
        }
    }
}

/// A provider vouches for its tenant, and for the copies of it, which have no
/// provider of their own.
pub async fn check_session_tenant(db: &Db, session: Option<Uuid>, requested: Uuid) -> Result<()> {
    let Some(tenant_id) = session else {
        return Ok(());
    };
    if tenant_id == requested
        || environments::production_of(db, requested).await? == Some(tenant_id)
    {
        return Ok(());
    }
    Err(Error::forbidden(Reason::SingleTenantSession))
}

impl FromRequestParts<Services> for SignedIn {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, services: &Services) -> Result<Self> {
        let (signed_in, owes_terms) = from_session(parts, services).await?;
        if owes_terms {
            return Err(Error::forbidden(Reason::TermsToAccept));
        }
        Ok(signed_in)
    }
}

/// The same, even with terms of use to accept: only for what is needed to read them, to accept
/// them or to leave, and to correct them.
pub struct BeforeTerms(pub SignedIn);

impl FromRequestParts<Services> for BeforeTerms {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, services: &Services) -> Result<Self> {
        Ok(Self(from_session(parts, services).await?.0))
    }
}

/// Who it is, and whether they have terms of use to accept.
async fn from_session(parts: &Parts, services: &Services) -> Result<(SignedIn, bool)> {
    #[derive(sqlx::FromRow)]
    struct Row {
        session_id: Uuid,
        administers_crm: bool,
        owes_terms: bool,
        #[sqlx(flatten)]
        user: User,
        #[sqlx(flatten)]
        opening: Opening,
    }
    let row: Row = sqlx::query_as(
        "SELECT s.id AS session_id, s.group_id, s.tenant_id, s.provider_id, s.code_given,
                    u.administers_crm AND s.tenant_id IS NULL AS administers_crm,
                    system.owes_terms(u.id) AS owes_terms, u.id, u.email, u.name
             FROM system.sessions s JOIN system.users u ON u.id = s.user_id
             WHERE s.token_hash = $1 AND s.expires_at > now()",
    )
    .bind(hash_secret(bearer(&parts.headers)?))
    .fetch_optional(services.db.system())
    .await?
    .ok_or(Error::Unauthorized)?;
    let signed_in = SignedIn {
        user: row.user,
        administers_crm: row.administers_crm,
        session_id: row.session_id,
        opening: row.opening,
    };
    Ok((signed_in, row.owes_terms))
}

/// Read in the system database only: a tenant in trouble does not prevent from
/// entering the others.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct Profile {
    user: User,
    pub tenants: Vec<Tenant>,
    /// Those that the person is creating.
    creations: Vec<UnfinishedTenant>,
    /// Those that the person administers. Nothing in a session opened by a
    /// provider, which only concerns its tenant.
    customers: Option<Vec<Customer>>,
    /// Sets what concerns the whole CRM.
    administers_crm: bool,
    /// Nothing else is possible until then.
    terms_to_accept: Option<Box<TermsToAccept>>,
}

/// A tenant that someone may enter.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Tenant {
    pub id: Uuid,
    name: String,
    slug: String,
    /// The one that it is a copy of, if it is one.
    #[sqlx(json(nullable))]
    production: Option<Production>,
}

/// The tenant where people work for good, told in one of its copies.
#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Production {
    id: Uuid,
    name: String,
    slug: String,
}

/// Column `production` of a tenant `t`.
pub const PRODUCTION: &str =
    "(SELECT jsonb_build_object('id', p.id, 'name', p.name, 'slug', p.slug)
      FROM system.tenants p WHERE p.id = t.production_id) AS production";

/// `only` limits the tenants to that of the session.
pub async fn profile(db: &Db, user: User, only: Option<Uuid>) -> Result<Profile> {
    // Before the others: one that opens meanwhile must not be missed.
    let mut creations = match only {
        Some(_) => Vec::new(),
        None => unfinished(db, user.id).await?,
    };
    let mut tx = db.system().begin().await?;
    sqlx::query("SELECT set_config('app.signed_in_user', $1, true)")
        .bind(user.id.to_string())
        .execute(&mut *tx)
        .await?;
    let tenants = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT t.id, t.name, t.slug, {PRODUCTION}
         FROM system.accesses a JOIN system.tenants t ON t.id = a.tenant_id
         WHERE a.user_id = $1 AND t.state = 'open'
           AND ($2::uuid IS NULL OR t.id = $2 OR t.production_id = $2)
         ORDER BY lower(t.name), t.id",
    )))
    .bind(user.id)
    .bind(only)
    .fetch_all(&mut *tx)
    .await?;
    let administers_crm = sqlx::query_scalar(
        "SELECT administers_crm AND $2::uuid IS NULL FROM system.users WHERE id = $1",
    )
    .bind(user.id)
    .bind(only)
    .fetch_one(&mut *tx)
    .await?;
    drop(tx);
    let customers = match only {
        Some(_) => None,
        None => Some(sign_up::customers(db, user.id).await?),
    };
    creations.retain(|creation| !tenants.iter().any(|open: &Tenant| open.id == creation.id));
    Ok(Profile {
        terms_to_accept: legal::terms_due(db.system(), user.id).await?.map(Box::new),
        user,
        tenants,
        creations,
        customers,
        administers_crm,
    })
}

/// What someone is in a tenant.
#[derive(Serialize, TS)]
#[ts(export)]
struct TenantAccess {
    #[serde(flatten)]
    tenant: Tenant,
    #[serde(flatten)]
    membership: Membership,
    /// Nobody can change the settings here for now: they are those of a production, that only
    /// change in a copy, or something is in the way in this one.
    settings_locked: bool,
    /// The person may start and end changing them in a copy, administrator or
    /// not.
    changes_settings: bool,
    /// `None` in a production.
    copy: Option<SettingsCopy>,
    /// Someone is changing the settings of this copy: a version is still to be made.
    changing_settings: bool,
    /// A version of the settings is being applied: the records wait a moment.
    updating: bool,
    /// Nothing as long as there is room.
    space: Option<TenantSpace>,
    /// Its ISO2 code: the one chosen, or that of the culture of reference.
    country: String,
    /// The people whose records are seen, by permission. Those of everyone for
    /// one that is missing.
    owners_seen: HashMap<String, Vec<Uuid>>,
    /// Programs work for the person, or did.
    has_connections: bool,
}

#[derive(Serialize, sqlx::FromRow, TS)]
struct Membership {
    profile_name: String,
    /// Whether it is one of those that every tenant has.
    profile_builtin: Option<BuiltinProfile>,
    /// Everything is allowed.
    is_admin: bool,
    permissions: Vec<String>,
    #[serde(skip)]
    #[sqlx(json)]
    scopes: Scopes,
    /// Those opened by the tenant.
    cultures: Vec<Culture>,
    /// Its reference: the names it gives always exist in that language.
    culture: Culture,
    /// IANA name of that of the tenant.
    timezone: String,
    /// Chosen by the person, and maybe closed since.
    own_culture: Option<Culture>,
}

/// Asked when someone enters a tenant.
async fn enter(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path(tenant_id): Path<Uuid>,
) -> Result<Json<TenantAccess>> {
    check_entrance(&db, &signed_in.opening, tenant_id, signed_in.user.id).await?;
    Ok(Json(tenant_access(&db, tenant_id, &signed_in).await?))
}

async fn tenant_access(db: &Db, tenant_id: Uuid, signed_in: &SignedIn) -> Result<TenantAccess> {
    let user = &signed_in.user;
    let context = Context::unrestricted(tenant_id, format!("user:{}", user.id));
    let mut tx = db.begin(&context, Permission::Member).await?;
    let mut membership: Membership = sqlx::query_as(
        "SELECT p.name AS profile_name, p.builtin AS profile_builtin, r.is_admin, r.permissions,
                r.scopes, s.cultures, s.culture, s.timezone, m.culture AS own_culture
         FROM kernel.settings s, kernel.members m
              JOIN kernel.profiles p ON p.id = m.profile_id
              JOIN kernel.roles r ON r.id = p.role_id
         WHERE m.user_id = $1 AND m.active",
    )
    .bind(user.id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or_else(no_access)?;
    let scopes = std::mem::take(&mut membership.scopes);
    let sight = if membership.is_admin {
        Sight::default()
    } else {
        Sight::read(&mut tx, user.id, scopes).await?
    };
    // The database may have been out of reach when the person changed name.
    sqlx::query("UPDATE kernel.members SET name = $2 WHERE user_id = $1 AND name <> $2")
        .bind(user.id)
        .bind(&user.name)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, objects::USER_UPDATED, user.id).await?;
    let locks = environments::locks(&mut tx).await?;
    let has_connections = connections::has_some(&mut tx, user.id).await?;
    let Identity { country, .. } = identity(&mut tx).await?;
    tx.commit().await?;
    let tenant: Tenant = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT t.id, t.name, t.slug, {PRODUCTION} FROM system.tenants t WHERE t.id = $1"
    )))
    .bind(tenant_id)
    .fetch_one(db.system())
    .await?;
    let changes_settings = environments::may_change(db, |permission| {
        let given = &membership.permissions;
        membership.is_admin || given.iter().any(|name| name == permission.name())
    });
    let copy = environments::standing(db, &context, changes_settings).await?;
    let can_start = copy.as_ref().is_some_and(|copy| copy.obstacle.is_none());
    Ok(TenantAccess {
        country,
        copy,
        tenant,
        owners_seen: sight.into_owners(),
        has_connections,
        changes_settings,
        membership,
        settings_locked: locks.settings && (locks.updating || !can_start),
        changing_settings: locks.changing,
        updating: locks.updating,
        space: space::told_to(db, tenant_id, signed_in).await?,
    })
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct NewSession {
    token: String,
    expires_at: DateTime<Utc>,
    /// How many backup codes are left, if one was just used.
    codes_left: Option<i64>,
    #[serde(flatten)]
    profile: Profile,
}

/// How someone proved who they are.
pub enum Way {
    /// With a code besides, for those who have one.
    Password(Proof),
    Provider {
        tenant_id: Uuid,
        provider_id: Uuid,
    },
}

impl Way {
    /// A new account, which has no code yet.
    pub fn new_password() -> Self {
        Self::Password(Proof::default())
    }
}

pub async fn open_session(db: &Db, user: User, way: Way) -> Result<NewSession> {
    let token = new_secret("ses");
    let (proof, tenant_id, provider_id) = match way {
        Way::Password(proof) => (proof, None, None),
        Way::Provider {
            tenant_id,
            provider_id,
        } => (Proof::default(), Some(tenant_id), Some(provider_id)),
    };
    sqlx::query("DELETE FROM system.sessions WHERE user_id = $1 AND expires_at <= now()")
        .bind(user.id)
        .execute(db.system())
        .await?;
    let expires_at = sqlx::query_scalar(
        "INSERT INTO system.sessions 
             (id, user_id, token_hash, tenant_id, provider_id, code_given, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, now() + interval '7 days') RETURNING expires_at",
    )
    .bind(Uuid::now_v7())
    .bind(user.id)
    .bind(hash_secret(&token))
    .bind(tenant_id)
    .bind(provider_id)
    .bind(proof.given)
    .fetch_one(db.system())
    .await?;
    Ok(NewSession {
        token,
        expires_at,
        codes_left: proof.codes_left,
        profile: profile(db, user, tenant_id).await?,
    })
}

/// Opens the same session at another address of the CRM. Both end together.
pub async fn copy_session(db: &Db, user: User, source: Uuid) -> Result<NewSession> {
    let token = new_secret("ses");
    let (expires_at, tenant_id) = sqlx::query_as(
        "INSERT INTO system.sessions
             (id, user_id, token_hash, tenant_id, provider_id, code_given, expires_at, group_id)
         SELECT $1, user_id, $2, tenant_id, provider_id, code_given, expires_at, group_id
         FROM system.sessions WHERE id = $3 RETURNING expires_at, tenant_id",
    )
    .bind(Uuid::now_v7())
    .bind(hash_secret(&token))
    .bind(source)
    .fetch_optional(db.system())
    .await?
    .ok_or(Error::Unauthorized)?;
    Ok(NewSession {
        token,
        expires_at,
        codes_left: None,
        profile: profile(db, user, tenant_id).await?,
    })
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct Login {
    email: String,
    password: String,
    /// From the phone, or one of those kept for when it is lost. Asked by the answer.
    code: Option<String>,
}

async fn login(State(db): State<Db>, Json(input): Json<Login>) -> Result<Json<NewSession>> {
    let Login {
        email,
        password,
        code,
    } = input;
    let (user, proof) = sign_in_with_password(&db, &email, &password, code.as_deref()).await?;
    Ok(Json(open_session(&db, user, Way::Password(proof)).await?))
}

pub async fn sign_in_with_password(
    db: &Db,
    email: &str,
    password: &str,
    code: Option<&str>,
) -> Result<(User, Proof)> {
    let email = normalized_email(email)?;
    let found = find_by_email(db, &email).await?;
    let stored = found.as_ref().and_then(|c| c.password_hash.clone());
    password::verify(db.system(), &email, password, stored).await?;
    let user = found.ok_or(Error::Unauthorized)?.user;
    let proof = codes::check(db, user.id, code).await?;
    Ok((user, proof))
}

async fn logout(State(db): State<Db>, BeforeTerms(signed_in): BeforeTerms) -> Result<StatusCode> {
    sqlx::query("DELETE FROM system.sessions WHERE group_id = $1")
        .bind(signed_in.group_id())
        .execute(db.system())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn me(State(db): State<Db>, BeforeTerms(signed_in): BeforeTerms) -> Result<Json<Profile>> {
    Ok(Json(
        profile(&db, signed_in.user, signed_in.opening.tenant_id).await?,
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
) -> Result<Json<TenantAccess>> {
    let user = &signed_in.user;
    check_entrance(&db, &signed_in.opening, input.tenant_id, user.id).await?;
    let context = Context::unrestricted(input.tenant_id, format!("user:{}", user.id));
    let mut tx = db.begin(&context, Permission::Member).await?;
    let open: Vec<Culture> = sqlx::query_scalar("SELECT cultures FROM kernel.settings FOR SHARE")
        .fetch_one(tx.conn())
        .await?;
    if input
        .culture
        .is_some_and(|culture| !open.contains(&culture))
    {
        return Err(Error::invalid(Reason::ClosedCulture).on("culture"));
    }
    sqlx::query("UPDATE kernel.members SET culture = $2 WHERE user_id = $1 AND active")
        .bind(user.id)
        .bind(input.culture)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, objects::USER_CULTURE_CHOSEN, user.id).await?;
    tx.commit().await?;
    Ok(Json(tenant_access(&db, input.tenant_id, &signed_in).await?))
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
    let group_id = signed_in.group_id();
    let user = signed_in.user;
    let stored = find_by_email(&db, &user.email)
        .await?
        .and_then(|c| c.password_hash);
    password::verify(db.system(), &user.email, &input.current, stored).await?;
    let hash = password::hash(&input.new).await?;
    let mut tx = db.system().begin().await?;
    sqlx::query("UPDATE system.users SET password_hash = $2 WHERE id = $1")
        .bind(user.id)
        .bind(hash)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM system.sessions WHERE user_id = $1 AND group_id <> $2")
        .bind(user.id)
        .bind(group_id)
        .execute(&mut *tx)
        .await?;
    for query in [
        "DELETE FROM system.oidc_flows WHERE link_user_id = $1",
        "DELETE FROM system.password_resets WHERE user_id = $1",
    ] {
        sqlx::query(query).bind(user.id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(sqlx::FromRow)]
pub struct Invitation {
    id: Uuid,
    pub tenant_id: Uuid,
    pub email: String,
    profile_id: Uuid,
}

impl Invitation {
    /// Id of the account to create for someone who has none: always the same
    /// one, so that accepting again after a failure finishes the job.
    pub fn new_user_id(&self) -> Uuid {
        self.id
    }
}

pub fn invalid_invitation() -> Error {
    Error::invalid(Reason::InvalidInvitation).on("invitation")
}

pub async fn find_invitation(db: &Db, token_hash: &str) -> Result<Invitation> {
    let mut tx = db.system().begin().await?;
    sqlx::query("SELECT set_config('app.presented_secret', $1, true)")
        .bind(token_hash)
        .execute(&mut *tx)
        .await?;
    sqlx::query_as(
        "SELECT id, tenant_id, email, profile_id FROM system.invitations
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
    New {
        password_hash: Option<String>,
        terms: Terms,
    },
}

pub struct NewIdentity {
    pub provider_id: Uuid,
    pub subject: String,
}

/// Uses the invitation, and creates the account if needed. If it stops half
/// way, the invitation is still good and accepting it again finishes the job.
pub async fn join(db: &Db, invitation: Invitation, joining: Joining) -> Result<User> {
    let user = joining.user;
    let context = Context::unrestricted(invitation.tenant_id, format!("user:{}", user.id));
    let mut system = db.begin_system(&context, Permission::Admin).await?;
    lock_invitations(&mut system).await?;
    if let Account::New {
        password_hash,
        terms,
    } = joining.account
    {
        insert_user(system.conn(), &user, password_hash, terms).await?;
    }
    if let Some(identity) = &joining.identity {
        insert_identity(&mut system, user.id, identity).await?;
    }
    // Read again here: the same link may be used twice at once, and its
    // profile may have been deleted meanwhile, for another one.
    let profile_id: Uuid = sqlx::query_scalar(
        "UPDATE system.invitations SET accepted_at = now()
         WHERE id = $1 AND accepted_at IS NULL AND revoked_at IS NULL AND expires_at > now()
         RETURNING profile_id",
    )
    .bind(invitation.id)
    .fetch_optional(system.conn())
    .await?
    .ok_or_else(invalid_invitation)?;
    // An active member keeps their profile.
    if has_access(&mut system, user.id).await? {
        return Err(Error::conflict(Reason::AlreadyJoined));
    }
    let mut tx = db.begin(&context, Permission::Admin).await?;
    insert_member(&mut tx, &user, profile_id).await?;
    tx.commit().await?;
    grant(&mut system, user.id).await?;
    emails::forget(system.conn(), invitation.id).await?;
    system.commit().await?;
    Ok(user)
}

pub async fn insert_member(tx: &mut TenantTx, user: &User, profile_id: Uuid) -> Result<()> {
    member_joins(tx, user, profile_id, objects::USER_JOINED).await
}

/// Adds a member, or takes back one who had left. The event tells how.
pub async fn member_joins(
    tx: &mut TenantTx,
    user: &User,
    profile_id: Uuid,
    event: EventType,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO kernel.members (user_id, name, profile_id) VALUES ($1, $2, $3)
         ON CONFLICT (user_id)
         DO UPDATE SET name = EXCLUDED.name, profile_id = EXCLUDED.profile_id, active = true",
    )
    .bind(user.id)
    .bind(&user.name)
    .bind(profile_id)
    .execute(tx.conn())
    .await?;
    events::record(tx, event, user.id).await
}

/// In a transaction: an account is not created without what it says about the terms of use.
pub async fn insert_user(
    conn: &mut PgConnection,
    user: &User,
    hash: Option<String>,
    terms: Terms,
) -> Result<()> {
    let inserted = sqlx::query(
        "INSERT INTO system.users (id, email, name, password_hash) VALUES ($1, $2, $3, $4)
         ON CONFLICT (email) DO NOTHING",
    )
    .bind(user.id)
    .bind(&user.email)
    .bind(&user.name)
    .bind(hash)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    if inserted == 0 {
        return Err(account_exists());
    }
    match terms {
        Terms::Now(accepted) => legal::write_acceptance(conn, user.id, accepted).await,
        Terms::AtOpening => Ok(()),
    }
}

pub fn account_exists() -> Error {
    Error::conflict(Reason::AccountExists)
}

pub async fn insert_identity(
    tx: &mut SystemTx,
    user_id: Uuid,
    identity: &NewIdentity,
) -> Result<()> {
    let inserted = sqlx::query(
        "INSERT INTO system.user_identities (id, user_id, provider_id, subject)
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
pub struct PresentedInvitation {
    pub token: String,
}

/// What the person sees before accepting. The token proves that the
/// invitation was meant for them.
#[derive(Serialize, TS)]
#[ts(export)]
struct InvitationPreview {
    tenant: SignInPage,
    email: String,
    profile_name: String,
    profile_builtin: Option<BuiltinProfile>,
    /// The password asked is that of their account, or a new one.
    has_account: bool,
}

/// The token is in the body, never in the address: addresses end up in logs.
async fn preview_invitation(
    State(Services { db, oidc }): State<Services>,
    Json(input): Json<PresentedInvitation>,
) -> Result<Json<InvitationPreview>> {
    let invitation = find_invitation(&db, &hash_secret(&input.token)).await?;
    let slug: String = sqlx::query_scalar("SELECT slug FROM system.tenants WHERE id = $1")
        .bind(invitation.tenant_id)
        .fetch_one(db.system())
        .await?;
    let mut tx = begin_reading(&db, invitation.tenant_id).await?;
    let (profile_name, profile_builtin) =
        sqlx::query_as("SELECT name, builtin FROM kernel.profiles WHERE id = $1")
            .bind(invitation.profile_id)
            .fetch_one(tx.conn())
            .await?;
    drop(tx);
    Ok(Json(InvitationPreview {
        tenant: external::find_sign_in_page(&db, &oidc, &slug).await?,
        has_account: find_by_email(&db, &invitation.email)
            .await?
            .is_some_and(|found| found.password_hash.is_some()),
        email: invitation.email,
        profile_name,
        profile_builtin,
    }))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct Acceptance {
    pub token: String,
    /// Existing password if the person already has an account, or a new one.
    password: String,
    /// Only used for a new account.
    name: Option<String>,
    /// Only asked to those who have one.
    code: Option<String>,
    /// Asked with a new account, once terms of use are published.
    terms: Option<AcceptedTerms>,
}

/// Who accepts an invitation sent to this address: whoever knows the password of
/// the account that has it, or someone new.
pub async fn identify(
    db: &Db,
    email: String,
    new_id: Uuid,
    input: Acceptance,
) -> Result<(User, Account, Proof)> {
    if let Some(found) = find_by_email(db, &email).await? {
        password::verify(db.system(), &email, &input.password, found.password_hash).await?;
        let proof = codes::check(db, found.user.id, input.code.as_deref()).await?;
        return Ok((found.user, Account::Existing, proof));
    }
    let name = required("name", input.name.unwrap_or_default())?;
    password::check_strength(&input.password)?;
    let user = User {
        id: new_id,
        email,
        name,
    };
    let password_hash = Some(password::hash(&input.password).await?);
    let account = Account::New {
        password_hash,
        terms: Terms::Now(input.terms),
    };
    Ok((user, account, Proof::default()))
}

async fn accept_invitation(
    State(db): State<Db>,
    Json(input): Json<Acceptance>,
) -> Result<Json<NewSession>> {
    let invitation = find_invitation(&db, &hash_secret(&input.token)).await?;
    let email = invitation.email.clone();
    let (user, account, proof) = identify(&db, email, invitation.new_user_id(), input).await?;
    let joining = Joining {
        user,
        account,
        identity: None,
    };
    let user = join(&db, invitation, joining).await?;
    Ok(Json(open_session(&db, user, Way::Password(proof)).await?))
}

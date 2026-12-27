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
use uuid::Uuid;

use super::access::bearer;
use super::oidc::{Identity, Oidc, Provider};
use super::{Context, Permission, hash_secret, new_secret, normalized_email, password};
use crate::http::Json;
use crate::text::required;
use crate::{Db, Error, Result, events};

#[derive(Clone, FromRef)]
struct Services {
    db: Db,
    oidc: Arc<Oidc>,
}

pub fn routes(db: Db, oidc: Oidc) -> Router {
    Router::new()
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/me", get(me))
        .route("/password", put(change_password))
        .route("/invitation", post(accept_invitation))
        .route("/providers", get(providers))
        .route("/oidc/start", post(start_oidc))
        .route("/oidc/link", post(link_oidc))
        .route("/oidc/finish", post(finish_oidc))
        .with_state(Services {
            db,
            oidc: Arc::new(oidc),
        })
}

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
struct User {
    id: Uuid,
    email: String,
    name: String,
}

#[derive(sqlx::FromRow)]
struct Credentials {
    #[sqlx(flatten)]
    user: User,
    password_hash: Option<String>,
}

async fn find_by_email(db: &Db, email: &str) -> Result<Option<Credentials>> {
    Ok(
        sqlx::query_as("SELECT id, email, name, password_hash FROM kernel.users WHERE email = $1")
            .bind(email)
            .fetch_optional(db.pool())
            .await?,
    )
}

/// The person behind a session, whatever the tenant.
struct SignedIn {
    user: User,
    session_id: Uuid,
}

impl FromRequestParts<Services> for SignedIn {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, services: &Services) -> Result<Self> {
        let (session_id, id, email, name) = sqlx::query_as(
            "SELECT s.id, u.id, u.email, u.name
             FROM kernel.sessions s JOIN kernel.users u ON u.id = s.user_id
             WHERE s.token_hash = $1 AND s.expires_at > now()",
        )
        .bind(hash_secret(bearer(&parts.headers)?))
        .fetch_optional(services.db.pool())
        .await?
        .ok_or(Error::Unauthorized)?;
        Ok(Self {
            user: User { id, email, name },
            session_id,
        })
    }
}

#[derive(Serialize)]
struct Profile {
    user: User,
    tenants: Vec<Tenant>,
}

#[derive(Serialize, sqlx::FromRow)]
struct Tenant {
    id: Uuid,
    name: String,
}

async fn profile(db: &Db, user: User) -> Result<Profile> {
    let mut tx = db.pool().begin().await?;
    sqlx::query("SELECT set_config('app.signed_in_user', $1, true)")
        .bind(user.id.to_string())
        .execute(&mut *tx)
        .await?;
    let tenants = sqlx::query_as(
        "SELECT t.id, t.name FROM kernel.memberships m JOIN kernel.tenants t ON t.id = m.tenant_id
         WHERE m.user_id = $1 AND m.active ORDER BY lower(t.name), t.id",
    )
    .bind(user.id)
    .fetch_all(&mut *tx)
    .await?;
    Ok(Profile { user, tenants })
}

#[derive(Serialize)]
struct NewSession {
    token: String,
    expires_at: DateTime<Utc>,
    #[serde(flatten)]
    profile: Profile,
}

async fn open_session(db: &Db, user: User) -> Result<Json<NewSession>> {
    let token = new_secret("ses");
    sqlx::query("DELETE FROM kernel.sessions WHERE user_id = $1 AND expires_at <= now()")
        .bind(user.id)
        .execute(db.pool())
        .await?;
    let expires_at = sqlx::query_scalar(
        "INSERT INTO kernel.sessions (id, user_id, token_hash, expires_at)
         VALUES ($1, $2, $3, now() + interval '7 days') RETURNING expires_at",
    )
    .bind(Uuid::now_v7())
    .bind(user.id)
    .bind(hash_secret(&token))
    .fetch_one(db.pool())
    .await?;
    Ok(Json(NewSession {
        token,
        expires_at,
        profile: profile(db, user).await?,
    }))
}

#[derive(Deserialize)]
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
    open_session(&db, user).await
}

async fn logout(State(db): State<Db>, signed_in: SignedIn) -> Result<StatusCode> {
    sqlx::query("DELETE FROM kernel.sessions WHERE id = $1")
        .bind(signed_in.session_id)
        .execute(db.pool())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn me(State(db): State<Db>, signed_in: SignedIn) -> Result<Json<Profile>> {
    Ok(Json(profile(&db, signed_in.user).await?))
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
    sqlx::query("DELETE FROM kernel.sessions WHERE user_id = $1 AND id <> $2")
        .bind(user.id)
        .bind(signed_in.session_id)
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
struct Invitation {
    id: Uuid,
    tenant_id: Uuid,
    email: String,
    role_id: Uuid,
}

fn invalid_invitation() -> Error {
    Error::invalid("invitation : lien invalide, expiré ou déjà utilisé")
}

async fn find_invitation(db: &Db, token_hash: &str) -> Result<Invitation> {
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

/// How the account joining a tenant comes to exist.
enum Joining {
    Existing(User),
    WithPassword {
        user: User,
        hash: String,
    },
    WithIdentity {
        user: User,
        issuer: String,
        subject: String,
    },
}

/// Uses the invitation, and creates the account if needed, as one operation.
async fn join(db: &Db, invitation: Invitation, joining: Joining) -> Result<User> {
    let (Joining::Existing(user)
    | Joining::WithPassword { user, .. }
    | Joining::WithIdentity { user, .. }) = &joining;
    let user = user.clone();
    let context = Context::unrestricted(invitation.tenant_id, format!("user:{}", user.id));
    let mut tx = db.begin(&context, Permission::Admin).await?;
    match joining {
        Joining::Existing(_) => {}
        Joining::WithPassword { user, hash } => insert_user(tx.conn(), &user, Some(hash)).await?,
        Joining::WithIdentity {
            user,
            issuer,
            subject,
        } => {
            insert_user(tx.conn(), &user, None).await?;
            insert_identity(tx.conn(), user.id, &issuer, &subject).await?;
        }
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
        return Err(Error::Conflict(
            "vous avez déjà accès à cette entreprise".to_owned(),
        ));
    }
    events::record(&mut tx, "user.joined", user.id).await?;
    tx.commit().await?;
    Ok(user)
}

async fn insert_user(conn: &mut PgConnection, user: &User, hash: Option<String>) -> Result<()> {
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

fn account_exists() -> Error {
    Error::Conflict(
        "un compte existe déjà pour cet e-mail : acceptez l'invitation avec son mot de passe"
            .to_owned(),
    )
}

async fn insert_identity(
    conn: &mut PgConnection,
    user_id: Uuid,
    issuer: &str,
    subject: &str,
) -> Result<()> {
    let inserted = sqlx::query(
        "INSERT INTO kernel.user_identities (id, user_id, issuer, subject) VALUES ($1, $2, $3, $4)
         ON CONFLICT (issuer, subject) DO NOTHING",
    )
    .bind(Uuid::now_v7())
    .bind(user_id)
    .bind(issuer)
    .bind(subject)
    .execute(conn)
    .await?
    .rows_affected();
    if inserted == 0 {
        return Err(Error::Conflict(
            "cette identité est déjà liée à un compte".to_owned(),
        ));
    }
    Ok(())
}

#[derive(Deserialize)]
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
            Joining::Existing(found.user)
        }
        None => {
            let name = required("name", input.name.unwrap_or_default())?;
            password::check_strength(&input.password)?;
            Joining::WithPassword {
                user: User {
                    id: Uuid::now_v7(),
                    email,
                    name,
                },
                hash: password::hash(&input.password).await?,
            }
        }
    };
    let user = join(&db, invitation, joining).await?;
    open_session(&db, user).await
}

#[derive(Serialize)]
struct ProviderView {
    id: String,
    name: String,
}

async fn providers(State(oidc): State<Arc<Oidc>>) -> Json<Vec<ProviderView>> {
    let view = |provider: &Provider| ProviderView {
        id: provider.id.clone(),
        name: provider.name.clone(),
    };
    Json(oidc.providers().iter().map(view).collect())
}

#[derive(Serialize)]
struct StartedFlow {
    /// Where to send the person.
    authorization_url: String,
    /// To keep in the browser, and give back to finish.
    flow_token: String,
}

#[derive(Deserialize)]
struct StartInput {
    provider: String,
    /// Secret of the invitation being accepted, if any.
    invitation: Option<String>,
}

async fn start_oidc(
    State(services): State<Services>,
    Json(input): Json<StartInput>,
) -> Result<Json<StartedFlow>> {
    let invitation_hash = input.invitation.as_deref().map(hash_secret);
    if let Some(hash) = &invitation_hash {
        find_invitation(&services.db, hash).await?;
    }
    start_flow(&services, &input.provider, invitation_hash, None).await
}

#[derive(Deserialize)]
struct LinkInput {
    provider: String,
}

/// Lets a signed-in person also use an external provider from now on.
async fn link_oidc(
    State(services): State<Services>,
    signed_in: SignedIn,
    Json(input): Json<LinkInput>,
) -> Result<Json<StartedFlow>> {
    start_flow(&services, &input.provider, None, Some(signed_in.user.id)).await
}

async fn start_flow(
    Services { db, oidc }: &Services,
    provider: &str,
    invitation_hash: Option<String>,
    link_user_id: Option<Uuid>,
) -> Result<Json<StartedFlow>> {
    let started = oidc.start(oidc.provider(provider)?).await?;
    let flow_token = new_secret("flw");
    sqlx::query("DELETE FROM kernel.oidc_flows WHERE expires_at <= now()")
        .execute(db.pool())
        .await?;
    sqlx::query(
        "INSERT INTO kernel.oidc_flows
             (state_hash, flow_hash, provider, nonce, pkce_verifier, invitation_hash,
              link_user_id, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, now() + interval '10 minutes')",
    )
    .bind(hash_secret(&started.state))
    .bind(hash_secret(&flow_token))
    .bind(provider)
    .bind(started.nonce)
    .bind(started.pkce_verifier)
    .bind(invitation_hash)
    .bind(link_user_id)
    .execute(db.pool())
    .await?;
    Ok(Json(StartedFlow {
        authorization_url: started.authorization_url,
        flow_token,
    }))
}

#[derive(sqlx::FromRow)]
struct Flow {
    provider: String,
    nonce: String,
    pkce_verifier: String,
    invitation_hash: Option<String>,
    link_user_id: Option<Uuid>,
}

#[derive(Deserialize)]
struct FinishInput {
    /// Both given by the provider in the address of the return page.
    state: String,
    code: String,
    flow_token: String,
}

async fn finish_oidc(
    State(Services { db, oidc }): State<Services>,
    Json(input): Json<FinishInput>,
) -> Result<Json<NewSession>> {
    // Deleted at once: a flow can only be finished once.
    let flow: Flow = sqlx::query_as(
        "DELETE FROM kernel.oidc_flows
         WHERE state_hash = $1 AND flow_hash = $2 AND expires_at > now()
         RETURNING provider, nonce, pkce_verifier, invitation_hash, link_user_id",
    )
    .bind(hash_secret(&input.state))
    .bind(hash_secret(&input.flow_token))
    .fetch_optional(db.pool())
    .await?
    .ok_or_else(|| Error::invalid("connexion expirée, recommencez"))?;
    let provider = oidc.provider(&flow.provider)?;
    let identity = oidc
        .finish(provider, input.code, flow.nonce, flow.pkce_verifier)
        .await?;
    let issuer = provider.issuer.as_str();
    let known = find_by_identity(&db, issuer, &identity.subject).await?;

    let user = if let Some(user_id) = flow.link_user_id {
        link(&db, user_id, known, issuer, &identity.subject).await?
    } else if let Some(hash) = flow.invitation_hash {
        let invitation = find_invitation(&db, &hash).await?;
        let joining = match known {
            Some(user) => Joining::Existing(user),
            None => new_account(&invitation, issuer, identity),
        };
        join(&db, invitation, joining).await?
    } else {
        // Never matched by e-mail address: whoever controls an address at the
        // provider would otherwise take over the account.
        known.ok_or_else(|| {
            Error::forbidden(
                "aucun compte n'est lié à cette identité : utilisez une invitation, \
                 ou connectez-vous par mot de passe puis liez-la",
            )
        })?
    };
    open_session(&db, user).await
}

async fn find_by_identity(db: &Db, issuer: &str, subject: &str) -> Result<Option<User>> {
    Ok(sqlx::query_as(
        "SELECT u.id, u.email, u.name
         FROM kernel.user_identities i JOIN kernel.users u ON u.id = i.user_id
         WHERE i.issuer = $1 AND i.subject = $2",
    )
    .bind(issuer)
    .bind(subject)
    .fetch_optional(db.pool())
    .await?)
}

/// The account takes the invited address. If it is already used by another
/// account, [`insert_user`] refuses.
fn new_account(invitation: &Invitation, issuer: &str, identity: Identity) -> Joining {
    let email = invitation.email.clone();
    let name = identity
        .name
        .and_then(|name| required("name", name).ok())
        .unwrap_or_else(|| email.clone());
    Joining::WithIdentity {
        user: User {
            id: Uuid::now_v7(),
            email,
            name,
        },
        issuer: issuer.to_owned(),
        subject: identity.subject,
    }
}

async fn link(
    db: &Db,
    user_id: Uuid,
    known: Option<User>,
    issuer: &str,
    subject: &str,
) -> Result<User> {
    if !known.is_some_and(|known| known.id == user_id) {
        let mut conn = db.pool().acquire().await?;
        insert_identity(&mut conn, user_id, issuer, subject).await?;
    }
    Ok(
        sqlx::query_as("SELECT id, email, name FROM kernel.users WHERE id = $1")
            .bind(user_id)
            .fetch_one(db.pool())
            .await?,
    )
}

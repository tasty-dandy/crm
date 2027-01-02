//! Signing in with an external provider of a tenant.
//!
//! The tenant chooses its providers, and could run a dishonest one. So what a
//! provider says only ever opens a session limited to that tenant.

use std::sync::Arc;

use axum::Extension;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use super::access::check_access;
use super::client_address::ClientAddress;
use super::entrance::is_imposed;
use super::oidc::{Failure, Identity, Oidc, Provider};
use super::sign_in::{
    Account, Invitation, Joining, NewIdentity, NewSession, PRODUCTION, Production, Services,
    SignedIn, User, Way, account_exists, find_by_email, find_invitation, insert_identity, join,
    open_session, sign_in_with_password,
};
use super::sign_up::count;
use super::{Context, Permission, hash_secret, new_secret, objects, providers, site};
use crate::db::SystemTx;
use crate::http::{Json, Path};
use crate::legal::Terms;
use crate::text::{normalized_email, required};
use crate::{Db, Error, Reason, Result, events};

async fn begin(db: &Db, tenant_id: Uuid) -> Result<SystemTx> {
    let context = Context::unrestricted(tenant_id, "sign-in");
    db.begin_system(&context, Permission::Member).await
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "SignInProvider")]
struct ProviderView {
    id: Uuid,
    name: String,
}

/// What anyone can see of a tenant, to sign in.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct SignInPage {
    id: Uuid,
    name: String,
    slug: String,
    /// The one that it is a copy of, if it is one. Those who only use a
    /// provider sign in there.
    production: Option<Production>,
    providers: Vec<ProviderView>,
    /// An e-mail address may be enough to tell which one someone uses.
    by_email: bool,
    /// The only way in, except for administrators when it is down.
    only_provider: Option<Uuid>,
}

pub async fn sign_in_page(
    State(db): State<Db>,
    State(oidc): State<Arc<Oidc>>,
    Path(slug): Path<String>,
) -> Result<Json<SignInPage>> {
    Ok(Json(find_sign_in_page(&db, &oidc, &slug).await?))
}

/// A former slug also finds the tenant: the answer bears the current one.
pub async fn find_sign_in_page(db: &Db, oidc: &Oidc, slug: &str) -> Result<SignInPage> {
    let query = format!(
        "SELECT t.id, t.name, t.slug, {PRODUCTION}, t.only_provider_id FROM system.tenants t
         WHERE t.state = 'open' AND t.id IN (
             SELECT id FROM system.tenants WHERE slug = lower($1)
             UNION ALL
             SELECT tenant_id FROM system.former_slugs WHERE slug = lower($1))"
    );
    let (id, name, slug, production, only_provider): (
        Uuid,
        String,
        String,
        Option<sqlx::types::Json<Production>>,
        Option<Uuid>,
    ) = sqlx::query_as(AssertSqlSafe(query))
        .bind(slug)
        .fetch_optional(db.system())
        .await?
        .ok_or(Error::NotFound)?;
    let mut providers = Vec::new();
    let mut by_email = false;
    if oidc.service().is_ok() {
        let mut tx = begin(db, id).await?;
        providers = sqlx::query_as(
            "SELECT id, name FROM system.oidc_providers WHERE active ORDER BY lower(name), id",
        )
        .fetch_all(tx.conn())
        .await?;
        by_email = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM system.oidc_providers WHERE active AND domains <> '{}')",
        )
        .fetch_one(tx.conn())
        .await?;
    }
    Ok(SignInPage {
        id,
        name,
        slug,
        production: production.map(|production| production.0),
        providers,
        by_email,
        only_provider,
    })
}

/// Addresses that may be tried from the same place in a quarter of an hour. A
/// whole office may come from the same.
const MAX_FINDS: i32 = 300;

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct FindInput {
    email: String,
    /// The one whose sign-in page the person is on, if any.
    tenant_id: Option<Uuid>,
}

/// Where someone signs in, told by their e-mail address.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct FoundProvider {
    tenant_id: Uuid,
    tenant: String,
    provider_id: Uuid,
    provider: String,
}

/// At the page of a tenant, its own providers count for anyone. Elsewhere, only
/// those of the tenants of the person do: any other tenant could declare their
/// domain, and have them sent to a page of its own that asks for a password.
pub async fn find(
    State(Services { db, oidc }): State<Services>,
    address: Option<Extension<ClientAddress>>,
    Json(input): Json<FindInput>,
) -> Result<Json<Vec<FoundProvider>>> {
    let email = normalized_email(&input.email)?;
    if oidc.service().is_err() {
        return Ok(Json(Vec::new()));
    }
    let address = address.map_or(ClientAddress::UNKNOWN, |Extension(address)| address);
    count(db.system(), &format!("find {}", address.place()), MAX_FINDS).await?;
    let tenants = match input.tenant_id {
        Some(tenant_id) => vec![tenant_id],
        None => tenants_of(&db, &email).await?,
    };
    let domain = email.rsplit('@').next().unwrap_or_default();
    let mut found = Vec::new();
    for tenant_id in tenants {
        let mut tx = begin(&db, tenant_id).await?;
        found.extend(
            sqlx::query_as::<_, FoundProvider>(
                "SELECT t.id AS tenant_id, t.name AS tenant, p.id AS provider_id,
                        p.name AS provider
                 FROM system.oidc_providers p JOIN system.tenants t ON t.id = p.tenant_id
                 WHERE p.active AND $1 = ANY(p.domains) AND t.state = 'open'",
            )
            .bind(domain)
            .fetch_all(tx.conn())
            .await?,
        );
    }
    Ok(Json(found))
}

/// Those that whoever has this address may enter.
async fn tenants_of(db: &Db, email: &str) -> Result<Vec<Uuid>> {
    let Some(found) = find_by_email(db, email).await? else {
        return Ok(Vec::new());
    };
    let mut tx = db.system().begin().await?;
    sqlx::query("SELECT set_config('app.signed_in_user', $1, true)")
        .bind(found.user.id.to_string())
        .execute(&mut *tx)
        .await?;
    Ok(sqlx::query_scalar(
        "SELECT t.id FROM system.accesses a JOIN system.tenants t ON t.id = a.tenant_id
         WHERE a.user_id = $1 ORDER BY lower(t.name), t.id",
    )
    .bind(found.user.id)
    .fetch_all(&mut *tx)
    .await?)
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct StartedFlow {
    /// Where to send the person.
    authorization_url: String,
    /// To keep in the browser, and give back to finish.
    flow_token: String,
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct StartInput {
    tenant_id: Uuid,
    provider_id: Uuid,
    /// Secret of the invitation being accepted, if any.
    invitation: Option<String>,
    /// Told to the provider, so that the person does not type it again.
    email: Option<String>,
}

pub async fn start(
    State(services): State<Services>,
    Json(input): Json<StartInput>,
) -> Result<Json<StartedFlow>> {
    let invitation_hash = input.invitation.as_deref().map(hash_secret);
    if let Some(hash) = &invitation_hash {
        let invitation = find_invitation(&services.db, hash).await?;
        check_same_tenant(invitation.tenant_id, input.tenant_id)?;
    }
    let provider = (input.tenant_id, input.provider_id);
    let purpose = match invitation_hash {
        Some(hash) => Purpose::Join(hash),
        None => Purpose::Enter,
    };
    start_flow(&services, provider, purpose, input.email).await
}

fn check_same_tenant(invitation: Uuid, provider: Uuid) -> Result<()> {
    if invitation == provider {
        Ok(())
    } else {
        Err(Error::invalid(Reason::OtherTenantInvitation).on("invitation"))
    }
}

#[derive(Deserialize)]
pub struct LinkInput {
    tenant_id: Uuid,
    provider_id: Uuid,
}

/// Lets a signed-in person also use a provider of one of their tenants.
pub async fn link(
    State(services): State<Services>,
    signed_in: SignedIn,
    Json(input): Json<LinkInput>,
) -> Result<Json<StartedFlow>> {
    signed_in
        .check_tenant(&services.db, input.tenant_id)
        .await?;
    let user_id = signed_in.user.id;
    check_access(&services.db, input.tenant_id, user_id).await?;
    let provider = (input.tenant_id, input.provider_id);
    start_flow(&services, provider, Purpose::Link(user_id), None).await
}

/// What someone goes to a provider for.
pub enum Purpose {
    Enter,
    /// Accepts the invitation whose secret has this hash.
    Join(String),
    /// Adds the provider to the account of this person.
    Link(Uuid),
    /// Tries the provider, for this actor.
    Test(String),
}

pub async fn start_flow(
    Services { db, oidc }: &Services,
    (tenant_id, provider_id): (Uuid, Uuid),
    purpose: Purpose,
    email: Option<String>,
) -> Result<Json<StartedFlow>> {
    let service = oidc.service()?;
    let mut tx = begin(db, tenant_id).await?;
    let testing = matches!(purpose, Purpose::Test(_));
    let provider = providers::find(&mut tx, service, provider_id, testing).await?;
    drop(tx);
    let started = service.start(&provider, email).await?;
    let (mut invitation_hash, mut link_user_id, mut tested_by) = (None, None, None);
    match purpose {
        Purpose::Enter => {}
        Purpose::Join(hash) => invitation_hash = Some(hash),
        Purpose::Link(user_id) => link_user_id = Some(user_id),
        Purpose::Test(actor) => tested_by = Some(actor),
    }
    let flow_token = new_secret("flw");
    sqlx::query("DELETE FROM system.oidc_flows WHERE expires_at <= now()")
        .execute(db.system())
        .await?;
    sqlx::query(
        "INSERT INTO system.oidc_flows
             (state_hash, flow_hash, tenant_id, provider_id, nonce, pkce_verifier,
              invitation_hash, link_user_id, tested_by, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, now() + interval '10 minutes')",
    )
    .bind(hash_secret(&started.state))
    .bind(hash_secret(&flow_token))
    .bind(tenant_id)
    .bind(provider_id)
    .bind(started.nonce)
    .bind(started.pkce_verifier)
    .bind(invitation_hash)
    .bind(link_user_id)
    .bind(tested_by)
    .execute(db.system())
    .await?;
    Ok(Json(StartedFlow {
        authorization_url: started.authorization_url,
        flow_token,
    }))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct ReturnInput {
    state: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct ReturnAddress {
    origin: Option<String>,
}

/// Providers send people back to the general address. This tells at which one
/// they started: the rest of the secrets are there.
pub async fn return_address(
    State(Services { db, oidc }): State<Services>,
    Json(input): Json<ReturnInput>,
) -> Result<Json<ReturnAddress>> {
    let slug: String = sqlx::query_scalar(
        "SELECT t.slug FROM system.oidc_flows f JOIN system.tenants t ON t.id = f.tenant_id
         WHERE f.state_hash = $1 AND f.expires_at > now()",
    )
    .bind(hash_secret(&input.state))
    .fetch_optional(db.system())
    .await?
    .ok_or_else(expired)?;
    let origin = site::tenant_origin(&db, &oidc, &slug).await?;
    Ok(Json(ReturnAddress { origin }))
}

fn expired() -> Error {
    Error::invalid(Reason::SignInExpired)
}

#[derive(sqlx::FromRow)]
struct Flow {
    tenant_id: Uuid,
    nonce: String,
    pkce_verifier: String,
    invitation_hash: Option<String>,
    link_user_id: Option<Uuid>,
    tested_by: Option<String>,
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct FinishInput {
    /// Taken from the path of the return page.
    provider_id: Uuid,
    /// Both given by the provider in the address of the return page.
    state: String,
    code: String,
    flow_token: String,
}

#[derive(Serialize, TS)]
#[serde(untagged)]
#[ts(export)]
pub enum Finished {
    SignedIn(NewSession),
    /// The person keeps the session they already had.
    Linked {
        linked: bool,
    },
    /// Nothing else than what the provider said: no session, no link.
    Tested {
        tested: TestedIdentity,
    },
    /// Nobody has this identity yet.
    Unclaimed {
        unclaimed: Unclaimed,
    },
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct TestedIdentity {
    name: Option<String>,
    email: Option<String>,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct Unclaimed {
    /// Proves the identity to [`claim`], for a while.
    token: String,
    provider: String,
    email: Option<String>,
}

pub async fn finish(
    State(Services { db, oidc }): State<Services>,
    Json(input): Json<FinishInput>,
) -> Result<Json<Finished>> {
    let service = oidc.service()?;
    // Deleted at once: a flow can only be finished once.
    let flow: Flow = sqlx::query_as(
        "DELETE FROM system.oidc_flows
         WHERE state_hash = $1 AND flow_hash = $2 AND provider_id = $3 AND expires_at > now()
         RETURNING tenant_id, nonce, pkce_verifier, invitation_hash, link_user_id, tested_by",
    )
    .bind(hash_secret(&input.state))
    .bind(hash_secret(&input.flow_token))
    .bind(input.provider_id)
    .fetch_optional(db.system())
    .await?
    .ok_or_else(expired)?;

    let mut tx = begin(&db, flow.tenant_id).await?;
    let testing = flow.tested_by.is_some();
    let provider = providers::find(&mut tx, service, input.provider_id, testing).await?;
    drop(tx);
    let identity = service
        .finish(&provider, input.code, flow.nonce, flow.pkce_verifier)
        .await;
    if let Some(actor) = flow.tested_by {
        let identity = identity.map_err(|failure| match failure {
            Failure::Secret => Error::invalid(Reason::SecretRefused).on("client_secret"),
            Failure::Other(error) => error,
        })?;
        providers::record_test(&db, flow.tenant_id, provider, actor).await?;
        return Ok(Json(Finished::Tested {
            tested: TestedIdentity {
                name: identity.name,
                email: identity.email,
            },
        }));
    }
    let identity = identity?;
    let known = find_by_identity(&db, flow.tenant_id, provider.id, &identity.subject).await?;

    if let Some(user_id) = flow.link_user_id {
        check_access(&db, flow.tenant_id, user_id).await?;
        if known.is_none_or(|known| known.id != user_id) {
            let context = Context::unrestricted(flow.tenant_id, format!("user:{user_id}"));
            let mut tx = db.begin_system(&context, Permission::Member).await?;
            let identity = NewIdentity {
                provider_id: provider.id,
                subject: identity.subject,
            };
            insert_identity(&mut tx, user_id, &identity).await?;
            events::record_system(&mut tx, objects::ACCESS_IDENTITY_LINKED, user_id).await?;
            tx.commit().await?;
        }
        return Ok(Json(Finished::Linked { linked: true }));
    }

    let user = if let Some(hash) = flow.invitation_hash {
        let invitation = find_invitation(&db, &hash).await?;
        check_same_tenant(invitation.tenant_id, flow.tenant_id)?;
        let joining = match known {
            Some(user) => Joining {
                user,
                account: Account::Existing,
                identity: None,
            },
            None => joining(&db, &invitation, provider.id, identity).await?,
        };
        join(&db, invitation, joining).await?
    } else {
        // Never matched by e-mail address: not all providers check them.
        let Some(user) = known else {
            let unclaimed = set_aside(&db, flow.tenant_id, provider, identity).await?;
            return Ok(Json(Finished::Unclaimed { unclaimed }));
        };
        check_access(&db, flow.tenant_id, user.id).await?;
        user
    };
    let session = open_session(
        &db,
        user,
        Way::Provider {
            tenant_id: flow.tenant_id,
            provider_id: provider.id,
        },
    )
    .await?;
    Ok(Json(Finished::SignedIn(session)))
}

/// Remembers an identity until someone proves which account is theirs.
async fn set_aside(
    db: &Db,
    tenant_id: Uuid,
    provider: Provider,
    identity: Identity,
) -> Result<Unclaimed> {
    let token = new_secret("idt");
    sqlx::query("DELETE FROM system.unclaimed_identities WHERE expires_at <= now()")
        .execute(db.system())
        .await?;
    sqlx::query(
        "INSERT INTO system.unclaimed_identities
             (token_hash, tenant_id, provider_id, subject, expires_at)
         VALUES ($1, $2, $3, $4, now() + interval '10 minutes')",
    )
    .bind(hash_secret(&token))
    .bind(tenant_id)
    .bind(provider.id)
    .bind(identity.subject)
    .execute(db.system())
    .await?;
    Ok(Unclaimed {
        token,
        provider: provider.name,
        email: identity.email,
    })
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct Claim {
    token: String,
    email: String,
    password: String,
    /// Only asked to those who have one.
    code: Option<String>,
}

/// Links an identity to the account whose password is given, and enters. The
/// password was used: the session is as wide as after signing in with it, unless the tenant
/// only opens to those who come from the provider.
pub async fn claim(
    State(Services { db, .. }): State<Services>,
    Json(input): Json<Claim>,
) -> Result<Json<NewSession>> {
    let token_hash = hash_secret(&input.token);
    let tenant_id: Uuid = sqlx::query_scalar(
        "SELECT tenant_id FROM system.unclaimed_identities
         WHERE token_hash = $1 AND expires_at > now()",
    )
    .bind(&token_hash)
    .fetch_optional(db.system())
    .await?
    .ok_or_else(expired)?;
    let code = input.code.as_deref();
    let (user, proof) = sign_in_with_password(&db, &input.email, &input.password, code).await?;
    check_access(&db, tenant_id, user.id).await?;

    let context = Context::unrestricted(tenant_id, format!("user:{}", user.id));
    let mut tx = db.begin_system(&context, Permission::Member).await?;
    let (provider_id, subject) = sqlx::query_as(
        "DELETE FROM system.unclaimed_identities i USING system.oidc_providers p
         WHERE i.token_hash = $1 AND i.expires_at > now() AND p.id = i.provider_id AND p.active
         RETURNING i.provider_id, i.subject",
    )
    .bind(&token_hash)
    .fetch_optional(tx.conn())
    .await?
    .ok_or_else(expired)?;
    let identity = NewIdentity {
        provider_id,
        subject,
    };
    insert_identity(&mut tx, user.id, &identity).await?;
    events::record_system(&mut tx, objects::ACCESS_IDENTITY_LINKED, user.id).await?;
    let way = if is_imposed(&mut tx, provider_id).await? {
        Way::Provider {
            tenant_id,
            provider_id,
        }
    } else {
        Way::Password(proof)
    };
    tx.commit().await?;
    Ok(Json(open_session(&db, user, way).await?))
}

async fn find_by_identity(
    db: &Db,
    tenant_id: Uuid,
    provider_id: Uuid,
    subject: &str,
) -> Result<Option<User>> {
    let mut tx = begin(db, tenant_id).await?;
    Ok(sqlx::query_as(
        "SELECT u.id, u.email, u.name
         FROM system.user_identities i JOIN system.users u ON u.id = i.user_id
         WHERE i.provider_id = $1 AND i.subject = $2",
    )
    .bind(provider_id)
    .bind(subject)
    .fetch_optional(tx.conn())
    .await?)
}

/// Accepting an invitation with an identity seen for the first time.
async fn joining(
    db: &Db,
    invitation: &Invitation,
    provider_id: Uuid,
    identity: Identity,
) -> Result<Joining> {
    let email = invitation.email.clone();
    let (user, account) = match find_by_email(db, &email).await? {
        // Someone who only signs in with the providers of other tenants. No
        // password means that nobody can hold a session wider than one tenant,
        // so this gives nothing beyond the tenant that invites.
        Some(found) if found.password_hash.is_none() => {
            let same = identity
                .email
                .is_some_and(|given| given.trim().to_lowercase() == email);
            if !same {
                return Err(Error::forbidden(Reason::InvitedEmailExpected));
            }
            (found.user, Account::Existing)
        }
        // The password proves who they are; the provider can be linked after.
        Some(_) => return Err(account_exists()),
        None => {
            let name = identity
                .name
                .and_then(|name| required("name", name).ok())
                .unwrap_or_else(|| email.clone());
            let user = User {
                id: invitation.new_user_id(),
                email,
                name,
            };
            (
                user,
                Account::New {
                    password_hash: None,
                    terms: Terms::AtOpening,
                },
            )
        }
    };
    Ok(Joining {
        user,
        account,
        identity: Some(NewIdentity {
            provider_id,
            subject: identity.subject,
        }),
    })
}

//! Signing in with an external provider of a tenant.
//!
//! The tenant chooses its providers, and could run a dishonest one. So what a
//! provider says only ever opens a session limited to that tenant.

use std::sync::Arc;

use axum::extract::State;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::oidc::{Identity, Oidc};
use super::sign_in::{
    Account, Joining, NewIdentity, NewSession, Services, SignedIn, User, account_exists,
    find_by_email, find_invitation, insert_identity, join, open_session,
};
use super::{Context, Permission, hash_secret, is_active_member, new_secret, providers, site};
use crate::http::{Json, Path};
use crate::text::required;
use crate::{Db, Error, Result, TenantTx, events};

pub async fn begin(db: &Db, tenant_id: Uuid) -> Result<TenantTx> {
    let context = Context::unrestricted(tenant_id, "sign-in");
    db.begin(&context, Permission::Member).await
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
    providers: Vec<ProviderView>,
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
    let (id, name, slug): (Uuid, String, String) = sqlx::query_as(
        "SELECT id, name, slug FROM kernel.tenants WHERE slug = lower($1)
             UNION ALL
             SELECT t.id, t.name, t.slug
             FROM kernel.former_slugs f JOIN kernel.tenants t ON t.id = f.tenant_id
             WHERE f.slug = lower($1)",
    )
    .bind(slug)
    .fetch_optional(db.pool())
    .await?
    .ok_or(Error::NotFound)?;
    let providers = if oidc.service().is_ok() {
        let mut tx = begin(db, id).await?;
        sqlx::query_as(
            "SELECT id, name FROM kernel.oidc_providers WHERE active ORDER BY lower(name), id",
        )
        .fetch_all(tx.conn())
        .await?
    } else {
        Vec::new()
    };
    Ok(SignInPage {
        id,
        name,
        slug,
        providers,
    })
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
    start_flow(&services, provider, invitation_hash, None).await
}

fn check_same_tenant(invitation: Uuid, provider: Uuid) -> Result<()> {
    if invitation == provider {
        Ok(())
    } else {
        Err(Error::invalid(
            "invitation : elle vient d'une autre entreprise que le service de connexion",
        ))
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
    signed_in.check_tenant(input.tenant_id)?;
    let user_id = signed_in.user.id;
    check_member(&services.db, input.tenant_id, user_id).await?;
    let provider = (input.tenant_id, input.provider_id);
    start_flow(&services, provider, None, Some(user_id)).await
}

async fn check_member(db: &Db, tenant_id: Uuid, user_id: Uuid) -> Result<()> {
    if is_active_member(&mut begin(db, tenant_id).await?, user_id).await? {
        Ok(())
    } else {
        Err(Error::forbidden("vous n'avez pas accès à cette entreprise"))
    }
}

async fn start_flow(
    Services { db, oidc }: &Services,
    (tenant_id, provider_id): (Uuid, Uuid),
    invitation_hash: Option<String>,
    link_user_id: Option<Uuid>,
) -> Result<Json<StartedFlow>> {
    let service = oidc.service()?;
    let mut tx = begin(db, tenant_id).await?;
    let provider = providers::find(&mut tx, service, provider_id).await?;
    drop(tx);
    let started = service.start(&provider).await?;
    let flow_token = new_secret("flw");
    sqlx::query("DELETE FROM kernel.oidc_flows WHERE expires_at <= now()")
        .execute(db.pool())
        .await?;
    sqlx::query(
        "INSERT INTO kernel.oidc_flows
             (state_hash, flow_hash, tenant_id, provider_id, nonce, pkce_verifier,
              invitation_hash, link_user_id, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, now() + interval '10 minutes')",
    )
    .bind(hash_secret(&started.state))
    .bind(hash_secret(&flow_token))
    .bind(tenant_id)
    .bind(provider_id)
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
        "SELECT t.slug FROM kernel.oidc_flows f JOIN kernel.tenants t ON t.id = f.tenant_id
         WHERE f.state_hash = $1 AND f.expires_at > now()",
    )
    .bind(hash_secret(&input.state))
    .fetch_optional(db.pool())
    .await?
    .ok_or_else(expired)?;
    let origin = site::tenant_origin(&db, &oidc, &slug).await?;
    Ok(Json(ReturnAddress { origin }))
}

fn expired() -> Error {
    Error::invalid("connexion expirée, recommencez")
}

#[derive(sqlx::FromRow)]
struct Flow {
    tenant_id: Uuid,
    nonce: String,
    pkce_verifier: String,
    invitation_hash: Option<String>,
    link_user_id: Option<Uuid>,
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
}

pub async fn finish(
    State(Services { db, oidc }): State<Services>,
    Json(input): Json<FinishInput>,
) -> Result<Json<Finished>> {
    let service = oidc.service()?;
    // Deleted at once: a flow can only be finished once.
    let flow: Flow = sqlx::query_as(
        "DELETE FROM kernel.oidc_flows
         WHERE state_hash = $1 AND flow_hash = $2 AND provider_id = $3 AND expires_at > now()
         RETURNING tenant_id, nonce, pkce_verifier, invitation_hash, link_user_id",
    )
    .bind(hash_secret(&input.state))
    .bind(hash_secret(&input.flow_token))
    .bind(input.provider_id)
    .fetch_optional(db.pool())
    .await?
    .ok_or_else(expired)?;

    let mut tx = begin(&db, flow.tenant_id).await?;
    let provider = providers::find(&mut tx, service, input.provider_id).await?;
    drop(tx);
    let identity = service
        .finish(&provider, input.code, flow.nonce, flow.pkce_verifier)
        .await?;
    let known = find_by_identity(&db, flow.tenant_id, provider.id, &identity.subject).await?;

    if let Some(user_id) = flow.link_user_id {
        check_member(&db, flow.tenant_id, user_id).await?;
        if known.is_none_or(|known| known.id != user_id) {
            let context = Context::unrestricted(flow.tenant_id, format!("user:{user_id}"));
            let mut tx = db.begin(&context, Permission::Member).await?;
            let identity = NewIdentity {
                provider_id: provider.id,
                subject: identity.subject,
            };
            insert_identity(&mut tx, user_id, &identity).await?;
            events::record(&mut tx, "user.identity_linked", user_id).await?;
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
            None => joining(&db, &invitation.email, provider.id, identity).await?,
        };
        join(&db, invitation, joining).await?
    } else {
        // Never matched by e-mail address: not all providers check them.
        let user = known.ok_or_else(|| {
            Error::forbidden(
                "aucun compte n'est lié à cette identité : utilisez une invitation, \
                 ou connectez-vous par mot de passe puis liez-la",
            )
        })?;
        check_member(&db, flow.tenant_id, user.id).await?;
        user
    };
    let session = open_session(&db, user, Some((flow.tenant_id, provider.id))).await?;
    Ok(Json(Finished::SignedIn(session)))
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
         FROM kernel.user_identities i JOIN kernel.users u ON u.id = i.user_id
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
    invited_email: &str,
    provider_id: Uuid,
    identity: Identity,
) -> Result<Joining> {
    let email = invited_email.to_owned();
    let (user, account) = match find_by_email(db, invited_email).await? {
        // Someone who only signs in with the providers of other tenants. No
        // password means that nobody can hold a session wider than one tenant,
        // so this gives nothing beyond the tenant that invites.
        Some(found) if found.password_hash.is_none() => {
            let same = identity
                .email
                .is_some_and(|email| email.trim().to_lowercase() == invited_email);
            if !same {
                return Err(Error::forbidden(
                    "connectez-vous avec l'adresse e-mail qui a reçu l'invitation",
                ));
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
                id: Uuid::now_v7(),
                email,
                name,
            };
            (
                user,
                Account::New {
                    password_hash: None,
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

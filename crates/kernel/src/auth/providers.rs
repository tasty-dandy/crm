//! External sign-in providers declared by a tenant.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::entrance::is_imposed;
use super::external::{Purpose, StartedFlow, start_flow};
use super::members::admins;
use super::oidc::{Oidc, Provider, Service};
use super::sign_in::Services;
use super::{Context, Permission, objects, site};
use crate::db::SystemTx;
use crate::environments::check_production;
use crate::http::{Json, Path};
use crate::text::required;
use crate::{Db, Error, Reason, Result, events};

pub fn routes(oidc: Arc<Oidc>) -> Router<Db> {
    Router::new()
        .route("/oidc-providers", get(list).post(create))
        .route("/oidc-providers/new", get(prepare))
        .route("/oidc-providers/{id}", put(update))
        .route("/oidc-providers/{id}/test", post(test))
        .layer(Extension(oidc))
}

/// A provider, ready to be used. Those that are not active only serve for tests.
pub async fn find(
    tx: &mut SystemTx,
    service: &Service,
    id: Uuid,
    testing: bool,
) -> Result<Provider> {
    let (name, issuer, client_id, secret): (String, String, String, Vec<u8>) = sqlx::query_as(
        "SELECT p.name, p.issuer, p.client_id, s.client_secret
         FROM system.oidc_providers p JOIN system.oidc_provider_secrets s ON s.provider_id = p.id
         WHERE p.id = $1 AND (p.active OR $2)",
    )
    .bind(id)
    .bind(testing)
    .fetch_optional(tx.conn())
    .await?
    .ok_or_else(|| Error::invalid(Reason::UnknownProvider).on("provider_id"))?;
    Ok(Provider {
        id,
        name,
        issuer,
        client_id,
        client_secret: service.secret_key.decrypt(id, &secret)?,
    })
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    name: String,
    issuer: String,
    client_id: String,
    active: bool,
    tested_at: Option<DateTime<Utc>>,
    domains: Vec<String>,
}

/// The client secret is never shown again.
#[derive(Serialize, TS)]
#[ts(export, rename = "OidcProvider")]
struct View {
    id: Uuid,
    name: String,
    issuer: String,
    client_id: String,
    /// Offered to everyone on the sign-in page.
    active: bool,
    /// Last successful test, with these settings.
    tested_at: Option<DateTime<Utc>>,
    /// Whoever types an e-mail address there is sent to the provider.
    domains: Vec<String>,
    /// To declare at the provider.
    redirect_url: String,
    /// Members who sign in with it, or did before it was withdrawn.
    people: Vec<ProviderUser>,
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct ProviderUser {
    #[serde(skip)]
    provider_id: Uuid,
    id: Uuid,
    name: String,
    email: String,
    /// Neither a password nor another provider lets them in.
    only_way: bool,
}

impl Row {
    fn view(self, service: &Service, people: Vec<ProviderUser>) -> View {
        View {
            redirect_url: service.redirect_url(self.id),
            id: self.id,
            name: self.name,
            issuer: self.issuer,
            client_id: self.client_id,
            active: self.active,
            tested_at: self.tested_at,
            domains: self.domains,
            people,
        }
    }
}

async fn list(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
) -> Result<Json<Vec<View>>> {
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let service = oidc.service()?;
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, name, issuer, client_id, active, tested_at, domains FROM system.oidc_providers
         ORDER BY lower(name), id",
    )
    .fetch_all(tx.conn())
    .await?;
    let mut people = people(&mut tx, None).await?;
    Ok(Json(
        rows.into_iter()
            .map(|row| {
                let own = people.extract_if(.., |user| user.provider_id == row.id);
                let own = own.collect();
                row.view(service, own)
            })
            .collect(),
    ))
}

/// Those of one provider, or of all.
async fn people(tx: &mut SystemTx, provider_id: Option<Uuid>) -> Result<Vec<ProviderUser>> {
    Ok(sqlx::query_as(
        "SELECT i.provider_id, u.id, u.name, u.email,
                u.password_hash IS NULL AND NOT EXISTS (
                    SELECT FROM system.user_identities o
                    JOIN system.oidc_providers p ON p.id = o.provider_id
                    WHERE o.user_id = u.id AND p.active AND p.id <> i.provider_id
                ) AS only_way
         FROM (SELECT DISTINCT tenant_id, provider_id, user_id FROM system.user_identities) i
         JOIN system.accesses a ON a.tenant_id = i.tenant_id AND a.user_id = i.user_id
         JOIN system.users u ON u.id = i.user_id
         WHERE $1::uuid IS NULL OR i.provider_id = $1
         ORDER BY lower(u.name), u.id",
    )
    .bind(provider_id)
    .fetch_all(tx.conn())
    .await?)
}

/// The next provider, before it exists: the provider asks for the return address
/// first, and only then gives what declares it here.
#[derive(Serialize, TS)]
#[ts(export)]
struct NextProvider {
    id: Uuid,
    redirect_url: String,
}

async fn prepare(
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
) -> Result<Json<NextProvider>> {
    ctx.require(Permission::Admin)?;
    let id = Uuid::now_v7();
    let redirect_url = oidc.service()?.redirect_url(id);
    Ok(Json(NextProvider { id, redirect_url }))
}

/// Sends whoever asks to the provider, to see whether signing in works.
async fn test(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<StartedFlow>> {
    ctx.require(Permission::Admin)?;
    let provider = (ctx.tenant_id, id);
    start_flow(
        &Services { db, oidc },
        provider,
        Purpose::Test(ctx.actor),
        None,
    )
    .await
}

/// Someone came back from the provider, recognised.
pub async fn record_test(
    db: &Db,
    tenant_id: Uuid,
    provider: Provider,
    actor: String,
) -> Result<()> {
    let context = Context::unrestricted(tenant_id, actor);
    let mut tx = db.begin_system(&context, Permission::Admin).await?;
    let updated = sqlx::query(
        "UPDATE system.oidc_providers SET tested_at = now() WHERE id = $1 AND client_id = $2",
    )
    .bind(provider.id)
    .bind(provider.client_id)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(Error::conflict(Reason::RecordChanged));
    }
    events::record_system(&mut tx, objects::PROVIDER_TESTED, provider.id).await?;
    tx.commit().await
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "NewOidcProvider")]
struct Creation {
    /// The one whose return address was given to the provider, if any.
    id: Option<Uuid>,
    name: String,
    issuer: String,
    client_id: String,
    client_secret: String,
    #[serde(default)]
    domains: Vec<String>,
}

async fn create(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
    Json(input): Json<Creation>,
) -> Result<(StatusCode, Json<View>)> {
    ctx.require(Permission::Admin)?;
    // A copy has nothing to do with the outside.
    check_production(&db, ctx.tenant_id).await?;
    let service = oidc.service()?;
    let name = required("name", input.name)?;
    let issuer = required("issuer", input.issuer)?;
    let client_id = required("client_id", input.client_id)?;
    let client_secret = required("client_secret", input.client_secret)?;
    let domains = normalized_domains(input.domains)?;
    // Before the transaction, which must not wait for another server.
    service.check_issuer(&issuer).await?;

    let id = input.id.unwrap_or_else(Uuid::now_v7);
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let row: Row = sqlx::query_as(
        "INSERT INTO system.oidc_providers (id, name, issuer, client_id, domains)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id, name, issuer, client_id, active, tested_at, domains",
    )
    .bind(id)
    .bind(name)
    .bind(issuer)
    .bind(client_id)
    .bind(domains)
    .fetch_one(tx.conn())
    .await
    .map_err(taken)?;
    check_domains(&mut tx, &row).await?;
    store_secret(&mut tx, service, id, &client_secret).await?;
    events::record_system(&mut tx, objects::PROVIDER_CREATED, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(row.view(service, Vec::new()))))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "OidcProviderUpdate")]
struct Update {
    name: String,
    client_id: String,
    /// Unchanged if absent.
    client_secret: Option<String>,
    active: bool,
    /// Unchanged if absent.
    domains: Option<Vec<String>>,
}

async fn update(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<Update>,
) -> Result<Json<View>> {
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let service = oidc.service()?;
    // All of them: two withdrawn at once could leave nobody a way in.
    let before: Vec<(Uuid, bool)> =
        sqlx::query_as("SELECT id, active FROM system.oidc_providers ORDER BY id FOR UPDATE")
            .fetch_all(tx.conn())
            .await?;
    let was_active = before
        .into_iter()
        .find_map(|(one, active)| (one == id).then_some(active))
        .ok_or(Error::NotFound)?;
    let new_secret = input.client_secret.is_some();
    let row: Row = sqlx::query_as(
        "UPDATE system.oidc_providers
         SET name = $2, client_id = $3, active = $4, domains = COALESCE($6, domains),
             tested_at = CASE WHEN client_id = $3 AND NOT $5 THEN tested_at END
         WHERE id = $1
         RETURNING id, name, issuer, client_id, active, tested_at, domains",
    )
    .bind(id)
    .bind(required("name", input.name)?)
    .bind(required("client_id", input.client_id)?)
    .bind(input.active)
    .bind(new_secret)
    .bind(input.domains.map(normalized_domains).transpose()?)
    .fetch_one(tx.conn())
    .await
    .map_err(taken)?;
    check_domains(&mut tx, &row).await?;
    // One already offered stays so: its new secret replaces an expired one.
    if row.active && !was_active && row.tested_at.is_none() {
        return Err(Error::conflict(Reason::ProviderNotTested).on("active"));
    }
    if let Some(secret) = input.client_secret {
        let secret = required("client_secret", secret)?;
        store_secret(&mut tx, service, id, &secret).await?;
    }
    if was_active && !row.active {
        if is_imposed(&mut tx, id).await? {
            return Err(Error::conflict(Reason::ProviderImposed).on("active"));
        }
        check_way_in(&db, &ctx, &mut tx, id).await?;
        // People signed in with it lose access at once.
        for query in [
            "DELETE FROM system.sessions WHERE provider_id = $1",
            "DELETE FROM system.oidc_flows WHERE provider_id = $1",
            "DELETE FROM system.unclaimed_identities WHERE provider_id = $1",
        ] {
            sqlx::query(query).bind(id).execute(tx.conn()).await?;
        }
    }
    if new_secret {
        // No tracked table shows it.
        events::record_system_untracked(&mut tx, objects::PROVIDER_UPDATED, id).await?;
    } else {
        events::record_system(&mut tx, objects::PROVIDER_UPDATED, id).await?;
    }
    let people = people(&mut tx, Some(id)).await?;
    tx.commit().await?;
    Ok(Json(row.view(service, people)))
}

const MAX_DOMAINS: usize = 50;

/// `@Norelia.fr` is the same as `norelia.fr`.
fn normalized_domains(domains: Vec<String>) -> Result<Vec<String>> {
    let mut domains: Vec<String> = domains
        .iter()
        .map(|name| name.trim().trim_start_matches('@').to_lowercase())
        .filter(|name| !name.is_empty())
        .collect();
    domains.sort();
    domains.dedup();
    if domains.len() > MAX_DOMAINS {
        return Err(Error::invalid(Reason::TooManyNames { max: MAX_DOMAINS }).on("domains"));
    }
    match domains.iter().find(|name| !site::is_domain(name)) {
        Some(name) => {
            Err(Error::invalid(Reason::EmailDomainFormat { name: name.clone() }).on("domains"))
        }
        None => Ok(domains),
    }
}

/// People of a domain can only be sent to one place.
async fn check_domains(tx: &mut SystemTx, row: &Row) -> Result<()> {
    let other: Option<(String, String)> = sqlx::query_as(
        "SELECT d.name, p.name FROM system.oidc_providers p, unnest(p.domains) AS d (name)
         WHERE p.id <> $1 AND d.name = ANY($2) ORDER BY 1 LIMIT 1",
    )
    .bind(row.id)
    .bind(&row.domains)
    .fetch_optional(tx.conn())
    .await?;
    match other {
        Some((name, provider)) => {
            Err(Error::conflict(Reason::EmailDomainTaken { name, provider }).on("domains"))
        }
        None => Ok(()),
    }
}

/// Refuses to withdraw a provider when no administrator could enter after that.
async fn check_way_in(db: &Db, ctx: &Context, tx: &mut SystemTx, id: Uuid) -> Result<()> {
    let mut tenant = db.begin(ctx, Permission::Admin).await?;
    let admins = admins(&mut tenant).await?;
    drop(tenant);
    let (concerned, left): (bool, bool) = sqlx::query_as(
        "SELECT EXISTS (SELECT FROM system.user_identities
                        WHERE provider_id = $2 AND user_id = ANY($1)),
                EXISTS (SELECT FROM system.users u
                        WHERE u.id = ANY($1) AND (u.password_hash IS NOT NULL OR EXISTS (
                            SELECT FROM system.user_identities i
                            JOIN system.oidc_providers p ON p.id = i.provider_id
                            WHERE i.user_id = u.id AND p.active)))",
    )
    .bind(admins)
    .bind(id)
    .fetch_one(tx.conn())
    .await?;
    if concerned && !left {
        return Err(Error::conflict(Reason::OnlyEntrance));
    }
    Ok(())
}

async fn store_secret(
    tx: &mut SystemTx,
    service: &Service,
    provider_id: Uuid,
    secret: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO system.oidc_provider_secrets (provider_id, client_secret) VALUES ($1, $2)
         ON CONFLICT (provider_id) DO UPDATE SET client_secret = EXCLUDED.client_secret",
    )
    .bind(provider_id)
    .bind(service.secret_key.encrypt(provider_id, secret)?)
    .execute(tx.conn())
    .await?;
    Ok(())
}

fn taken(error: sqlx::Error) -> Error {
    match error.as_database_error() {
        // Declared already: the first answer was lost.
        Some(database) if database.constraint() == Some("oidc_providers_pkey") => {
            Error::conflict(Reason::RecordChanged)
        }
        Some(database) if database.is_unique_violation() => {
            Error::conflict(Reason::ProviderNameTaken).on("name")
        }
        _ => error.into(),
    }
}

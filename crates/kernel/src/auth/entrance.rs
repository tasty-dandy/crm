//! How people enter a tenant: with a code besides their password, or only with the provider
//! that it chose. Checked at each request, so that a session opened before the choice follows
//! it too. The copies of a tenant follow their production.

use axum::Router;
use axum::extract::State;
use axum::routing::get;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::access::{begin_reading, check_access, role_of};
use super::sign_in::check_session_tenant;
use super::{Context, Permission, Rights, objects};
use crate::db::SystemTx;
use crate::environments::check_production;
use crate::http::Json;
use crate::{Db, Error, Reason, Result, events};

pub fn routes() -> Router<Db> {
    Router::new().route("/entrance", get(show).put(update))
}

/// How a session was opened.
#[derive(Clone, Copy, sqlx::FromRow)]
pub struct Opening {
    /// Sessions of the same browser at the other addresses of the CRM.
    pub group_id: Uuid,
    /// The only tenant reachable, if a provider opened the session.
    pub tenant_id: Option<Uuid>,
    pub provider_id: Option<Uuid>,
    /// Besides the password.
    pub code_given: bool,
}

/// Whether someone may enter a tenant, and this way.
pub async fn check_entrance(
    db: &Db,
    opening: &Opening,
    tenant_id: Uuid,
    user_id: Uuid,
) -> Result<()> {
    check_session_tenant(db, opening.tenant_id, tenant_id).await?;
    check_access(db, tenant_id, user_id).await?;
    let (ruling, requires_code, only_provider): (Uuid, bool, Option<Uuid>) = sqlx::query_as(
        "SELECT r.id, r.requires_code, r.only_provider_id
         FROM system.tenants t JOIN system.tenants r ON r.id = COALESCE(t.production_id, t.id)
         WHERE t.id = $1",
    )
    .bind(tenant_id)
    .fetch_one(db.system())
    .await?;
    if let Some(provider_id) = only_provider {
        if opening.provider_id == Some(provider_id) {
            return Ok(());
        }
        if opening.code_given && is_administrator(db, tenant_id, user_id).await? {
            return note_rescue(db, opening.group_id, tenant_id, user_id).await;
        }
        let context = Context::unrestricted(ruling, "sign-in");
        let mut tx = db.begin_system(&context, Permission::Member).await?;
        let provider = sqlx::query_scalar("SELECT name FROM system.oidc_providers WHERE id = $1")
            .bind(provider_id)
            .fetch_one(tx.conn())
            .await?;
        return Err(Error::forbidden(Reason::ProviderRequired { provider }));
    }
    if requires_code && opening.provider_id.is_none() && !opening.code_given {
        return Err(Error::forbidden(Reason::CodeRequired));
    }
    Ok(())
}

async fn is_administrator(db: &Db, tenant_id: Uuid, user_id: Uuid) -> Result<bool> {
    let mut tx = begin_reading(db, tenant_id).await?;
    let role = role_of(&mut tx, user_id).await?;
    Ok(matches!(role, Some((_, Rights::Everything, _))))
}

/// The journal of the tenant tells it, once for each time that the person signed in.
async fn note_rescue(db: &Db, group_id: Uuid, tenant_id: Uuid, user_id: Uuid) -> Result<()> {
    let noted: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.rescue_entries WHERE group_id = $1 AND tenant_id = $2)",
    )
    .bind(group_id)
    .bind(tenant_id)
    .fetch_one(db.system())
    .await?;
    if noted {
        return Ok(());
    }
    let context = Context::unrestricted(tenant_id, format!("user:{user_id}"));
    let mut tx = db.begin_system(&context, Permission::Member).await?;
    // No session lasts as long.
    sqlx::query("DELETE FROM system.rescue_entries WHERE created_at < now() - interval '8 days'")
        .execute(tx.conn())
        .await?;
    let new = sqlx::query(
        "INSERT INTO system.rescue_entries (group_id, tenant_id) VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
    )
    .bind(group_id)
    .bind(tenant_id)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if new > 0 {
        events::record_system_untracked(&mut tx, objects::ACCESS_RESCUED, user_id).await?;
    }
    tx.commit().await
}

/// Whether this provider is the only way into its tenant.
pub async fn is_imposed(tx: &mut SystemTx, provider_id: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.tenants
                        WHERE id = system.current_tenant() AND only_provider_id = $1)",
    )
    .bind(provider_id)
    .fetch_one(tx.conn())
    .await?)
}

#[derive(Serialize, TS)]
#[ts(export)]
struct EntranceRules {
    requires_code: bool,
    only_provider: Option<Uuid>,
    members: i64,
    /// Those who enter with a password alone: they will have to create a code.
    without_code: i64,
    /// Those offered on the sign-in page.
    providers: Vec<ImposableProvider>,
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct ImposableProvider {
    id: Uuid,
    name: String,
    /// Names of the members who never entered with it: their password will open nothing here.
    never_used: Vec<String>,
    /// The person asking has entered with it, and has a code for the day it is down.
    ready: bool,
}

async fn rules(tx: &mut SystemTx, asking: Option<Uuid>) -> Result<EntranceRules> {
    let (requires_code, only_provider) = sqlx::query_as(
        "SELECT requires_code, only_provider_id FROM system.tenants
         WHERE id = system.current_tenant()",
    )
    .fetch_one(tx.conn())
    .await?;
    let (members, without_code) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE u.password_hash IS NOT NULL
             AND NOT EXISTS (SELECT FROM system.second_factors f WHERE f.user_id = u.id)
             AND NOT EXISTS (SELECT FROM system.user_identities i
                             JOIN system.oidc_providers p ON p.id = i.provider_id
                             WHERE i.user_id = u.id AND p.active))
         FROM system.accesses a JOIN system.users u ON u.id = a.user_id
         WHERE a.tenant_id = system.current_tenant()",
    )
    .fetch_one(tx.conn())
    .await?;
    let providers = sqlx::query_as(
        "SELECT p.id, p.name,
                ARRAY(SELECT u.name FROM system.accesses a JOIN system.users u ON u.id = a.user_id
                      WHERE a.tenant_id = p.tenant_id AND NOT EXISTS (
                          SELECT FROM system.user_identities i
                          WHERE i.provider_id = p.id AND i.user_id = u.id)
                      ORDER BY lower(u.name), u.id) AS never_used,
                EXISTS (SELECT FROM system.user_identities i
                        JOIN system.second_factors f ON f.user_id = i.user_id
                        WHERE i.provider_id = p.id AND i.user_id = $1) AS ready
         FROM system.oidc_providers p WHERE p.active ORDER BY lower(p.name), p.id",
    )
    .bind(asking)
    .fetch_all(tx.conn())
    .await?;
    Ok(EntranceRules {
        requires_code,
        only_provider,
        members,
        without_code,
        providers,
    })
}

async fn show(State(db): State<Db>, ctx: Context) -> Result<Json<EntranceRules>> {
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    Ok(Json(rules(&mut tx, ctx.user_id()).await?))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct EntranceInput {
    requires_code: bool,
    only_provider: Option<Uuid>,
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<EntranceInput>,
) -> Result<Json<EntranceRules>> {
    ctx.require(Permission::Admin)?;
    check_production(&db, ctx.tenant_id).await?;
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    // Nobody withdraws the provider meanwhile.
    sqlx::query("SELECT FROM system.oidc_providers ORDER BY id FOR UPDATE")
        .execute(tx.conn())
        .await?;
    let before = rules(&mut tx, ctx.user_id()).await?;
    if let Some(wanted) = input.only_provider
        && before.only_provider != Some(wanted)
    {
        let provider = before.providers.iter().find(|one| one.id == wanted);
        let provider =
            provider.ok_or_else(|| Error::invalid(Reason::UnknownProvider).on("only_provider"))?;
        if !provider.ready {
            return Err(Error::conflict(Reason::OwnEntranceFirst).on("only_provider"));
        }
    }
    if (before.requires_code, before.only_provider) != (input.requires_code, input.only_provider) {
        let id = tx.tenant_id();
        sqlx::query(
            "UPDATE system.tenants SET requires_code = $2, only_provider_id = $3 WHERE id = $1",
        )
        .bind(id)
        .bind(input.requires_code)
        .bind(input.only_provider)
        .execute(tx.conn())
        .await?;
        events::record_system(&mut tx, objects::TENANT_ENTRANCE_CHANGED, id).await?;
    }
    let after = rules(&mut tx, ctx.user_id()).await?;
    tx.commit().await?;
    Ok(Json(after))
}

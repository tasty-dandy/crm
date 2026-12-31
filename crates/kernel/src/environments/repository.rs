//! The git repository of a tenant: its address, and the key to write there.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Extension;
use axum::extract::State;
use chrono::{DateTime, NaiveDate, Utc};
use openidconnect::url::Url;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::git::{self, Remote, Update};
use super::{branches, check_production, objects, versions};
use crate::auth::Oidc;
use crate::db::SystemTx;
use crate::http::Json;
use crate::outside::Http;
use crate::text::{optional, required};
use crate::{Context, Db, Error, Permission, Reason, Result, events};

/// The key is never shown again.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "GitRepository")]
pub struct View {
    url: String,
    username: Option<String>,
    /// As the administrator typed it: a git service does not tell.
    key_expires_on: Option<NaiveDate>,
    checked_at: DateTime<Utc>,
    /// Reason why the CRM could not write there the last time it was checked.
    #[ts(as = "Option<Reason>")]
    problem: Option<Problem>,
}

/// As in the answer to a request that fails.
#[derive(Serialize, sqlx::Type)]
#[sqlx(transparent)]
struct Problem {
    reason: String,
}

const COLUMNS: &str = "url, username, key_expires_on, checked_at, problem";

pub async fn find(tx: &mut SystemTx) -> Result<Option<View>> {
    let query = format!("SELECT {COLUMNS} FROM system.git_repositories");
    let row = sqlx::query_as(sqlx::AssertSqlSafe(query));
    Ok(row.fetch_optional(tx.conn()).await?)
}

/// Whether there is one, where the CRM could write the last time.
pub async fn works(tx: &mut SystemTx) -> Result<bool> {
    let query = "SELECT EXISTS (SELECT FROM system.git_repositories WHERE problem IS NULL)";
    Ok(sqlx::query_scalar(query).fetch_one(tx.conn()).await?)
}

/// With its key, which must not leave the server.
async fn stored(db: &Db, tx: &mut SystemTx) -> Result<Option<(Uuid, Remote)>> {
    let row: Option<(Uuid, String, Option<String>, Vec<u8>)> = sqlx::query_as(
        "SELECT r.id, r.url, r.username, k.access_key
         FROM system.git_repositories r
         JOIN system.git_repository_keys k ON k.repository_id = r.id",
    )
    .fetch_optional(tx.conn())
    .await?;
    let Some((id, url, username, key)) = row else {
        return Ok(None);
    };
    let url = Url::parse(&url).map_err(|error| Error::Internal(error.to_string()))?;
    let key = db.secret_key()?.decrypt(id, &key)?;
    Ok(Some((id, Remote { url, username, key })))
}

/// How to reach a repository.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "GitRepositoryWay")]
pub struct Way {
    url: String,
    username: Option<String>,
    /// Unchanged if absent, which is only possible for the same address.
    key: Option<String>,
}

/// The repository that someone describes, and the id of the one before.
async fn reach(db: &Db, ctx: &Context, http: &Http, way: Way) -> Result<(Remote, Option<Uuid>)> {
    let typed = required("url", way.url)?;
    let url = git::address(http, &typed)
        .ok_or_else(|| Error::invalid(Reason::RepositoryAddress).on("url"))?;
    let username = optional("username", way.username)?;
    let key = optional("key", way.key)?;
    // Another server is waited for without any transaction open.
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    let before = stored(db, &mut tx).await?;
    drop(tx);
    let id = before.as_ref().map(|(id, _)| *id);
    let key = match (key, before) {
        (Some(key), _) => key,
        (None, None) => return Err(Error::invalid(Reason::Required).on("key")),
        (None, Some((_, before))) if before.url == url => before.key,
        (None, Some(_)) => return Err(Error::invalid(Reason::RepositoryKeyNeeded).on("key")),
    };
    Ok((Remote { url, username, key }, id))
}

/// A branch of a repository.
#[derive(Serialize, TS)]
#[ts(export, rename = "GitBranch")]
pub struct Branch {
    name: String,
    /// Whether it can be that of the production: it holds nothing else, and is
    /// not that of a copy.
    free: bool,
}

/// The branches of a repository, before it is linked. Nothing is kept.
pub async fn list_branches(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
    Json(way): Json<Way>,
) -> Result<Json<Vec<Branch>>> {
    ctx.require(Permission::Admin)?;
    check_production(&db, ctx.tenant_id).await?;
    let http = oidc.outside()?;
    let (mut remote, _) = reach(&db, &ctx, &http, way).await?;
    let refs = remote.check(&http).await.map_err(refused)?;
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let ours = versions::commits(&mut tx).await?;
    let ours: BTreeMap<_, _> = ours.iter().map(|(n, id)| (*n, id.as_str())).collect();
    let mut all = Vec::new();
    for name in git::branches(&refs) {
        let free = git::is_branch(name)
            && !git::is_foreign(&refs, &ours, name)
            && !branches::is_of_a_copy(tx.conn(), ctx.tenant_id, name).await?;
        let name = name.to_owned();
        all.push(Branch { name, free });
    }
    Ok(Json(all))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "GitRepositoryInput")]
pub struct Input {
    url: String,
    username: Option<String>,
    /// Unchanged if absent, which is only possible for the same address.
    key: Option<String>,
    key_expires_on: Option<NaiveDate>,
    /// The one that follows the production. Unchanged if absent.
    #[serde(default)]
    branch: Option<String>,
}

/// Links a repository, or changes the way to it. Nothing is kept unless the CRM
/// can write there.
pub async fn save(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
    Json(input): Json<Input>,
) -> Result<Json<View>> {
    ctx.require(Permission::Admin)?;
    check_production(&db, ctx.tenant_id).await?;
    let secret_key = db.secret_key()?;
    let http = oidc.outside()?;
    let branch = optional("branch", input.branch)?;
    if branch.as_deref().is_some_and(|name| !git::is_branch(name)) {
        return Err(Error::invalid(Reason::RepositoryBranch).on("branch"));
    }

    let key = optional("key", input.key)?;
    let has_key = key.is_some();
    let way = Way {
        url: input.url,
        username: input.username,
        key,
    };
    let (mut remote, before) = reach(&db, &ctx, &http, way).await?;
    let refs = remote.check(&http).await.map_err(refused)?;
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let ours = versions::commits(&mut tx).await?;
    let ours: BTreeMap<_, _> = ours.iter().map(|(n, id)| (*n, id.as_str())).collect();
    let branch = match branch {
        Some(name) => name,
        None => (branches::of_production(tx.conn(), ctx.tenant_id).await?)
            .unwrap_or_else(|| branches::DEFAULT.to_owned()),
    };
    let targets = branches::targets(tx.conn(), ctx.tenant_id).await?;
    let copies: Vec<_> = targets
        .iter()
        .filter(|target| target.environment_id != ctx.tenant_id)
        .map(|target| (target.name.as_str(), target.number))
        .collect();
    if Update::new(&refs, &ours, &copies).is_err() {
        return Err(Error::conflict(Reason::RepositoryUsed).on("url"));
    }
    if git::is_foreign(&refs, &ours, &branch)
        || branches::is_of_a_copy(tx.conn(), ctx.tenant_id, &branch).await?
    {
        return Err(Error::conflict(Reason::RepositoryBranchUsed).on("branch"));
    }
    let id = before.unwrap_or_else(Uuid::now_v7);
    let query = format!(
        "INSERT INTO system.git_repositories (id, url, username, key_expires_on)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (id) DO UPDATE SET url = EXCLUDED.url, username = EXCLUDED.username,
                                        key_expires_on = EXCLUDED.key_expires_on,
                                        checked_at = now(), problem = NULL
         RETURNING {COLUMNS}"
    );
    let view: View = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(id)
        .bind(remote.url.as_str())
        .bind(&remote.username)
        .bind(input.key_expires_on)
        .fetch_one(tx.conn())
        .await
        .map_err(taken)?;
    if has_key {
        sqlx::query(
            "INSERT INTO system.git_repository_keys (repository_id, access_key) VALUES ($1, $2)
             ON CONFLICT (repository_id) DO UPDATE SET access_key = EXCLUDED.access_key",
        )
        .bind(id)
        .bind(secret_key.encrypt(id, &remote.key)?)
        .execute(tx.conn())
        .await?;
    }
    branches::choose(tx.conn(), ctx.tenant_id, &branch).await?;
    let event = match before {
        Some(_) => objects::REPOSITORY_UPDATED,
        None => objects::REPOSITORY_LINKED,
    };
    events::record_system(&mut tx, event, id).await?;
    tx.commit().await?;
    versions::start(&db, &ctx).await?;
    // The repository is linked, whatever happens to the versions.
    match versions::send(&db, &ctx, &http, &mut remote).await? {
        Ok(()) => Ok(Json(view)),
        Err(reason) => note(&db, &ctx, id, remote.url.as_str(), Some(reason)).await,
    }
}

/// Asks again whether the CRM can write there: a key expires. Then sends the
/// versions that wait.
pub async fn check(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
) -> Result<Json<View>> {
    send(&db, &oidc, &ctx).await
}

/// Sends the versions that wait, and keeps how it went.
pub async fn send(db: &Db, oidc: &Oidc, ctx: &Context) -> Result<Json<View>> {
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    let (id, mut remote) = stored(db, &mut tx).await?.ok_or(Error::NotFound)?;
    drop(tx);
    let asked = remote.url.to_string();
    versions::start(db, ctx).await?;
    let problem = versions::send(db, ctx, &oidc.outside()?, &mut remote).await?;
    note(db, ctx, id, &asked, problem.err()).await
}

/// The same, without anyone waiting for it.
pub fn send_soon(db: &Db, oidc: &Arc<Oidc>, ctx: &Context) {
    let (db, oidc, ctx) = (db.clone(), oidc.clone(), ctx.clone());
    tokio::spawn(async move {
        if let Err(error) = send(&db, &oidc, &ctx).await {
            tracing::error!(?error, "a version was not sent to its git repository");
        }
    });
}

/// Keeps the result of a check, unless the address changed meanwhile.
async fn note(
    db: &Db,
    ctx: &Context,
    id: Uuid,
    asked: &str,
    problem: Option<Reason>,
) -> Result<Json<View>> {
    let problem = problem.as_ref().map(name_of).transpose()?;
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    let query = format!(
        "UPDATE system.git_repositories SET checked_at = now(), problem = $3
         WHERE id = $1 AND url = $2 RETURNING {COLUMNS}"
    );
    let view: Option<View> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(id)
        .bind(asked)
        .bind(problem)
        .fetch_optional(tx.conn())
        .await?;
    let view = view.ok_or_else(|| Error::conflict(Reason::RecordChanged))?;
    events::record_system(&mut tx, objects::REPOSITORY_CHECKED, id).await?;
    tx.commit().await?;
    Ok(Json(view))
}

fn name_of(reason: &Reason) -> Result<String> {
    let value = serde_json::to_value(reason)?;
    let name = value["reason"].as_str().unwrap_or_default();
    Ok(name.to_owned())
}

fn refused(reason: Reason) -> Error {
    let field = match reason {
        Reason::RepositoryKeyRefused | Reason::RepositoryReadOnly => "key",
        _ => "url",
    };
    Error::invalid(reason).on(field)
}

fn taken(error: sqlx::Error) -> Error {
    let constraint = error.as_database_error().and_then(|e| e.constraint());
    match constraint {
        Some("git_repositories_url_key") => Error::conflict(Reason::RepositoryUsed).on("url"),
        // Someone else linked one meanwhile.
        Some("git_repositories_tenant_id_key") => Error::conflict(Reason::RecordChanged),
        _ => error.into(),
    }
}

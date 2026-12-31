//! The branch that each environment has in the git repository: it is at the
//! version of the environment, and moves with it.

use std::time::Duration;

use sqlx::PgConnection;
use uuid::Uuid;

use super::repository;
use crate::auth::Oidc;
use crate::{Context, Db, Permission, Result};

/// That of the production, unless the administrator chooses another one.
pub const DEFAULT: &str = "crm";
/// Between two looks at the branches that are late.
const PAUSE: Duration = Duration::from_secs(10);

/// Where a branch must be.
#[derive(sqlx::FromRow)]
pub struct Target {
    pub environment_id: Uuid,
    pub name: String,
    pub version_id: Uuid,
    pub number: i32,
}

/// Those of the environments that are open.
pub async fn targets(tx: &mut PgConnection, production: Uuid) -> Result<Vec<Target>> {
    Ok(sqlx::query_as(
        "SELECT b.environment_id, b.name, v.id AS version_id, v.number
         FROM system.git_branches b
             JOIN system.tenants t ON t.id = b.environment_id
             JOIN system.settings_versions v ON v.id = t.version_id
         WHERE b.production_id = $1 AND t.state = 'open'
         ORDER BY v.number, b.name",
    )
    .bind(production)
    .fetch_all(tx)
    .await?)
}

/// Keeps where the branches were put.
pub async fn reached(tx: &mut PgConnection, targets: &[Target]) -> Result<()> {
    for target in targets {
        sqlx::query(
            "UPDATE system.git_branches SET version_id = $3
             WHERE environment_id = $1 AND name = $2",
        )
        .bind(target.environment_id)
        .bind(&target.name)
        .bind(target.version_id)
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

/// Gives its branch to a new copy, named after its address.
pub(crate) async fn start(
    tx: &mut PgConnection,
    production: Uuid,
    copy: Uuid,
    slug: &str,
) -> Result<()> {
    sqlx::query(
        // Git has no branch `a` beside a branch `a/b`.
        "INSERT INTO system.git_branches (environment_id, production_id, name)
         SELECT $1, $2, CASE WHEN EXISTS (
             SELECT FROM system.git_branches
             WHERE production_id = $2
                 AND (lower(name) = $3 OR starts_with(lower(name), $3 || '/'))
         ) THEN $3 || '-copy' ELSE $3 END",
    )
    .bind(copy)
    .bind(production)
    .bind(slug)
    .execute(tx)
    .await?;
    Ok(())
}

pub async fn of_production(tx: &mut PgConnection, production: Uuid) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar("SELECT name FROM system.git_branches WHERE environment_id = $1")
            .bind(production)
            .fetch_optional(tx)
            .await?,
    )
}

/// Whether a copy has this branch, or one that git cannot have beside it.
pub async fn is_of_a_copy(tx: &mut PgConnection, production: Uuid, name: &str) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.git_branches
                        WHERE production_id = $1 AND environment_id <> $1
                            AND (lower(name) = lower($2)
                                 OR starts_with(lower($2), lower(name) || '/')))",
    )
    .bind(production)
    .bind(name)
    .fetch_one(tx)
    .await?)
}

/// Names the branch of the production. The former one stays as it is.
pub async fn choose(tx: &mut PgConnection, production: Uuid, name: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO system.git_branches (environment_id, production_id, name)
         VALUES ($1, $1, $2)
         ON CONFLICT (environment_id) DO UPDATE SET name = EXCLUDED.name, version_id = NULL
             WHERE git_branches.name <> EXCLUDED.name",
    )
    .bind(production)
    .bind(name)
    .execute(tx)
    .await?;
    Ok(())
}

/// Puts the branches at their versions for as long as it runs: environments
/// also get one when nobody is waiting any more.
pub async fn keep_sending(db: Db, oidc: std::sync::Arc<Oidc>) {
    loop {
        if let Err(error) = send_late(&db, &oidc).await {
            tracing::error!(?error, "late git branches cannot be looked for");
        }
        tokio::time::sleep(PAUSE).await;
    }
}

/// Leaves alone the repositories where something is wrong: an administrator
/// sees to it, then checks them again.
pub async fn send_late(db: &Db, oidc: &Oidc) -> Result<()> {
    let late: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT b.production_id
         FROM system.git_branches b JOIN system.tenants t ON t.id = b.environment_id
         WHERE t.state = 'open' AND t.version_id IS DISTINCT FROM b.version_id",
    )
    .fetch_all(db.system())
    .await?;
    for production in late {
        let ctx = Context::unrestricted(production, "system:settings");
        let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
        let works = repository::works(&mut tx).await?;
        drop(tx);
        if works && let Err(error) = repository::send(db, oidc, &ctx).await {
            tracing::error!(?error, %production, "git branches are not up to date");
        }
    }
    Ok(())
}

//! Copies that go away, with their database. The versions tried there stay.

use std::time::Duration;

use sqlx::PgConnection;
use uuid::Uuid;

use super::{batches, branches, copies, updates, versions};
use crate::auth;
use crate::db::SystemTx;
use crate::{Context, Db, Error, Permission, Reason, Result, events};

/// Between two looks at the copies to delete.
const PAUSE: Duration = Duration::from_secs(60);
/// Nobody waits longer for the answer: the rest is done without them.
const PATIENCE: Duration = Duration::from_secs(5);

/// Deletes a copy that is open. Nobody enters it from then on, even if its
/// server is silent for now.
pub(super) async fn delete(db: &Db, ctx: &Context, copy: Uuid) -> Result<()> {
    copies::check_copy(db, ctx, copy).await?;
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    // Nothing starts from it meanwhile, neither a change nor another copy.
    versions::lock(&mut tx).await?;
    auth::lock_names(&mut tx).await?;
    let state: Option<String> =
        sqlx::query_scalar("SELECT state FROM system.tenants WHERE id = $1 FOR UPDATE")
            .bind(copy)
            .fetch_optional(tx.conn())
            .await?;
    match state.as_deref() {
        // Asked twice.
        Some("deleting") => {}
        Some("open") => {
            check_not_copied(tx.conn(), copy).await?;
            if updates::is_running(&mut tx, copy).await? {
                return Err(Error::conflict(Reason::UpdateInProgress));
            }
            close(&mut tx, copy).await?;
            tx.commit().await?;
        }
        _ => return Err(Error::NotFound),
    }
    db.forget(copy);
    let work = tokio::spawn({
        let db = db.clone();
        async move { finish(&db, copy).await }
    });
    let _ = tokio::time::timeout(PATIENCE, work).await;
    Ok(())
}

/// From then on, nobody enters it, and what remains of it goes away.
pub async fn close(tx: &mut SystemTx, copy: Uuid) -> Result<()> {
    batches::drop_open(tx, copy).await?;
    branches::abandon(tx.conn(), copy).await?;
    tx.turn_to(copy).await?;
    sqlx::query("UPDATE system.tenants SET state = 'deleting' WHERE id = $1")
        .bind(copy)
        .execute(tx.conn())
        .await?;
    events::record_system(tx, auth::TENANT_CLOSED, copy).await
}

async fn check_not_copied(tx: &mut PgConnection, copy: Uuid) -> Result<()> {
    let copied: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.tenants WHERE source_id = $1 AND state = 'creating')",
    )
    .bind(copy)
    .fetch_one(tx)
    .await?;
    if copied {
        return Err(Error::conflict(Reason::CopyInProgress));
    }
    Ok(())
}

/// Finishes, for as long as it runs, the deletions that a program stopped
/// half-way, or that a silent server held up.
pub async fn keep_finishing(db: Db) {
    loop {
        if let Err(error) = finish_all(&db).await {
            tracing::error!(?error, "copies to delete cannot be looked for");
        }
        tokio::time::sleep(PAUSE).await;
    }
}

pub async fn finish_all(db: &Db) -> Result<()> {
    let waiting: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM system.tenants WHERE state = 'deleting'")
            .fetch_all(db.system())
            .await?;
    for id in waiting {
        finish(db, id).await;
    }
    auth::drop_spares(db, None).await
}

/// Can be done again, or twice at once.
async fn finish(db: &Db, copy: Uuid) {
    if let Err(error) = auth::erase(db, copy).await {
        tracing::error!(?error, tenant_id = %copy, "a copy is not deleted yet");
    }
}

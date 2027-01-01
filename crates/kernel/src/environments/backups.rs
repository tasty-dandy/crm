//! The backups made before each update of a production, and going back to one.

use std::collections::HashMap;
use std::path::PathBuf;

use axum::extract::State;
use chrono::{DateTime, Utc};
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

use super::copies::{self, Environments, check_production};
use super::{tools, updates, versions};
use crate::db::SystemTx;
use crate::http::{Json, Path};
use crate::{Context, Db, Error, Permission, Result, TenantTx, events};

/// Backups kept for each tenant.
const KEPT: usize = 5;

/// Folder of the backups of a tenant.
pub(super) fn folder(db: &Db, tenant: Uuid) -> PathBuf {
    db.backups().join(tenant.to_string())
}

/// Removes those that are too old, but not the one that is being put back.
pub(super) async fn tidy(db: &Db, tenant: Uuid) {
    // One too many does not prevent anything.
    if let Err(error) = remove_old(db, tenant).await {
        tracing::error!(?error, "old backups remain");
    }
}

async fn remove_old(db: &Db, tenant: Uuid) -> Result<()> {
    // First, so that a return that made one of them is seen below.
    let old = tools::old_backups(&folder(db, tenant), KEPT)?;
    if old.is_empty() {
        return Ok(());
    }
    let ctx = Context::unrestricted(tenant, "system:settings");
    let mut system = db.begin_system(&ctx, Permission::Admin).await?;
    let used: Option<Uuid> = sqlx::query_scalar(
        "SELECT u.restored_id FROM system.running_updates r
         JOIN system.settings_updates u ON u.id = r.update_id WHERE r.tenant_id = $1",
    )
    .bind(tenant)
    .fetch_optional(system.conn())
    .await?
    .flatten();
    drop(system);
    let used = used.map(|id| folder(db, tenant).join(id.to_string()));
    for backup in old.iter().filter(|&backup| Some(backup) != used.as_ref()) {
        tools::remove(backup)?;
    }
    Ok(())
}

/// How the database of a production was before an update.
#[derive(Serialize, TS)]
#[ts(export, rename = "Backup")]
pub(super) struct View {
    id: Uuid,
    made_at: DateTime<Utc>,
    /// The version that was about to replace the one it holds. `None` if it was
    /// made before going back to another backup.
    before: Option<versions::View>,
    /// When that other one was made.
    before_backup: Option<DateTime<Utc>>,
    #[ts(type = "number")]
    bytes: u64,
}

/// An update that saved the database, whether the backup is still there or not.
#[derive(sqlx::FromRow)]
struct Saved {
    id: Uuid,
    backed_up_at: DateTime<Utc>,
    from_id: Uuid,
    version_id: Uuid,
    restored_id: Option<Uuid>,
    last_event: Option<Uuid>,
    /// Over, and not in vain.
    done: bool,
}

/// The oldest first.
async fn saved(tx: &mut SystemTx) -> Result<Vec<Saved>> {
    Ok(sqlx::query_as(
        "SELECT id, backed_up_at, from_id, version_id, restored_id, last_event,
                ended_at IS NOT NULL AND failure IS NULL AS done
         FROM system.settings_updates
         WHERE backed_up_at IS NOT NULL AND NOT in_copy ORDER BY id",
    )
    .fetch_all(tx.conn())
    .await?)
}

/// The latest one first.
pub(super) async fn list(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<View>>> {
    ctx.require(Permission::Admin)?;
    check_production(&db, ctx.tenant_id).await?;
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let saved = saved(&mut tx).await?;
    let versions = versions::all(&mut tx).await?;
    drop(tx);
    let moments: HashMap<Uuid, DateTime<Utc>> =
        saved.iter().map(|one| (one.id, one.backed_up_at)).collect();
    let folder = folder(&db, ctx.tenant_id);
    let backups = saved.iter().rev().filter_map(|one| {
        let restored = one.restored_id.and_then(|id| moments.get(&id).copied());
        Some(View {
            id: one.id,
            made_at: one.backed_up_at,
            before: match restored {
                None => versions.get(&one.version_id).cloned(),
                Some(_) => None,
            },
            before_backup: restored,
            bytes: tools::size_of(&folder.join(one.id.to_string()))?,
        })
    });
    Ok(Json(backups.take(KEPT).collect()))
}

/// What going back to a backup would do.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct BackupPreview {
    made_at: DateTime<Utc>,
    /// The version of now, and that of then.
    from: Option<versions::View>,
    to: versions::View,
    /// Records added or changed since, by type of object. They go back to what
    /// they were.
    lost: Vec<LostRecords>,
    /// How many people did it.
    #[ts(type = "number")]
    people: i64,
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct LostRecords {
    object_type: String,
    #[ts(type = "number")]
    count: i64,
}

pub(super) async fn preview(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<BackupPreview>> {
    ctx.require(Permission::Admin)?;
    check_production(&db, ctx.tenant_id).await?;
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let saved = saved(&mut tx).await?;
    let backup = present(&db, &ctx, &saved, id)?;
    let mut versions = versions::all(&mut tx).await?;
    let current: Option<Uuid> =
        sqlx::query_scalar("SELECT version_id FROM system.tenants WHERE id = $1")
            .bind(ctx.tenant_id)
            .fetch_one(tx.conn())
            .await?;
    drop(tx);
    let to = versions.get(&backup.from_id).cloned();
    let mut company = db.begin(&ctx, Permission::Admin).await?;
    let since = last_common_event(&mut company, &saved, backup).await?;
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT n.nspname || '.' || c.relname
         FROM pg_trigger t JOIN pg_class c ON c.oid = t.tgrelid
             JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE t.tgfoid = 'kernel.refuse_locked_records'::regproc",
    )
    .fetch_all(company.conn())
    .await?;
    let records: Vec<&str> = db
        .settings()
        .objects()
        .filter(|object| tables.iter().any(|table| table == object.table))
        .map(|object| object.name)
        .collect();
    let lost = sqlx::query_as(
        "SELECT object_type, count(DISTINCT entity_id) AS count FROM kernel.events
         WHERE id > $1 AND object_type = ANY ($2) GROUP BY object_type
         UNION ALL
         -- The messages received are about no record.
         SELECT object_type, count(*) FROM kernel.events
         WHERE id > $1 AND object_type = $3 GROUP BY object_type
         ORDER BY object_type",
    )
    .bind(since)
    .bind(&records)
    .bind(events::INCOMING)
    .fetch_all(company.conn())
    .await?;
    let people = sqlx::query_scalar(
        "SELECT count(DISTINCT actor) FROM kernel.events
         WHERE id > $1 AND object_type = ANY ($2) AND actor LIKE 'user:%'",
    )
    .bind(since)
    .bind(&records)
    .fetch_one(company.conn())
    .await?;
    Ok(Json(BackupPreview {
        made_at: backup.backed_up_at,
        from: current.and_then(|id| versions.remove(&id)),
        to: to.ok_or(Error::NotFound)?,
        lost,
        people,
    }))
}

fn present<'a>(db: &Db, ctx: &Context, saved: &'a [Saved], id: Uuid) -> Result<&'a Saved> {
    let backup = saved.iter().find(|one| one.id == id);
    let there = folder(db, ctx.tenant_id).join(id.to_string()).is_dir();
    backup.filter(|_| there).ok_or(Error::NotFound)
}

/// The last event that the database shares with a backup. After going back to
/// an older one, those in between no longer lead to what there is now: then it
/// is the last one before they parted.
async fn last_common_event(company: &mut TenantTx, saved: &[Saved], backup: &Saved) -> Result<i64> {
    let origins = origins(saved.iter().map(|one| {
        let restored = one.restored_id.filter(|_| one.done);
        (one.id, restored)
    }));
    let mut next = Some(backup.id);
    while let Some(one) = next.and_then(|id| saved.iter().find(|one| one.id == id)) {
        let known: Option<i64> = sqlx::query_scalar("SELECT id FROM kernel.events WHERE uid = $1")
            .bind(one.last_event)
            .fetch_optional(company.conn())
            .await?;
        if let Some(known) = known {
            return Ok(known);
        }
        next = origins.get(&one.id).copied().flatten();
    }
    // Made before this was kept.
    Ok(
        sqlx::query_scalar(
            "SELECT COALESCE(max(id), 0) FROM kernel.events WHERE occurred_at <= $1",
        )
        .bind(backup.backed_up_at)
        .fetch_one(company.conn())
        .await?,
    )
}

/// The backup that each one follows, given all of them in order, with the one
/// that was put back just after, if any.
fn origins(saved: impl Iterator<Item = (Uuid, Option<Uuid>)>) -> HashMap<Uuid, Option<Uuid>> {
    let mut current = None;
    saved
        .map(|(id, restored)| {
            let origin = current;
            current = Some(restored.unwrap_or(id));
            (id, origin)
        })
        .collect()
}

/// Starts going back to a backup. How it ended is in the environments, then or
/// later.
pub(super) async fn restore(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Environments>> {
    ctx.require(Permission::Admin)?;
    check_production(&db, ctx.tenant_id).await?;
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    versions::lock(&mut tx).await?;
    let saved = saved(&mut tx).await?;
    let backup = present(&db, &ctx, &saved, id)?;
    let update = updates::go_back(&mut tx, &ctx, id, backup.from_id).await?;
    tx.commit().await?;
    updates::see_to_it(&db, update).await;
    Ok(Json(copies::find(&db, &ctx).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backup_follows_what_was_there() {
        let [first, second, third, fourth] = std::array::from_fn(|_| Uuid::now_v7());
        // The third was made before going back to the first.
        let made = [
            (first, None),
            (second, None),
            (third, Some(first)),
            (fourth, None),
        ];
        let origins = origins(made.into_iter());
        assert_eq!(origins[&first], None);
        assert_eq!(origins[&third], Some(second));
        assert_eq!(origins[&fourth], Some(first));
    }
}

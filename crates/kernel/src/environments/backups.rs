//! The backups of a production, made each night and before each update, and going back to one.

use std::collections::HashMap;

use axum::extract::State;
use chrono::{DateTime, Utc};
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

use super::copies::{self, Environments, check_production};
use super::{tools, updates, versions};
use crate::db::SystemTx;
use crate::http::{Json, Path};
use crate::{Context, Db, Error, Permission, Result, TenantTx, backups, events};

/// How the database of a production was, one night or before an update.
#[derive(Serialize, TS)]
#[ts(export, rename = "Backup")]
pub(super) struct View {
    id: Uuid,
    made_at: DateTime<Utc>,
    nightly: bool,
    /// The version that was about to replace the one it holds, if it was made for that.
    before: Option<versions::View>,
    /// When that other one was made.
    before_backup: Option<DateTime<Utc>>,
    #[ts(type = "number")]
    bytes: u64,
}

/// A backup that was made, whether its files are still there or not.
#[derive(sqlx::FromRow)]
struct Saved {
    id: Uuid,
    made_at: DateTime<Utc>,
    nightly: bool,
    /// The version that it holds.
    version_id: Option<Uuid>,
    last_event: Option<Uuid>,
    bytes: Option<i64>,
    expired: bool,
    /// Of the update that it was made for: its version, or the backup that it went back to.
    next_id: Option<Uuid>,
    restored_id: Option<Uuid>,
    /// Over, and not in vain.
    done: bool,
}

/// The oldest first.
async fn saved(tx: &mut SystemTx) -> Result<Vec<Saved>> {
    Ok(sqlx::query_as(
        "SELECT b.id, b.made_at, b.nightly, b.version_id, b.last_event, b.bytes,
                b.expired_at IS NOT NULL AS expired, u.version_id AS next_id, u.restored_id,
                COALESCE(u.ended_at IS NOT NULL AND u.failure IS NULL, false) AS done
         FROM system.backups b LEFT JOIN system.settings_updates u ON u.id = b.id
         WHERE b.tenant_id = system.current_tenant() ORDER BY b.made_at, b.id",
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
        saved.iter().map(|one| (one.id, one.made_at)).collect();
    let backups = saved.iter().rev().filter(|one| !one.expired);
    let backups = backups.filter_map(|one| {
        let folder = backups::path(&db, Some(ctx.tenant_id), one.id);
        if !folder.is_dir() {
            return None;
        }
        let known = one.bytes.and_then(|bytes| u64::try_from(bytes).ok());
        let restored = one.restored_id.and_then(|id| moments.get(&id).copied());
        Some(View {
            id: one.id,
            made_at: one.made_at,
            nightly: one.nightly,
            before: match restored {
                None => one.next_id.and_then(|id| versions.get(&id).cloned()),
                Some(_) => None,
            },
            before_backup: restored,
            bytes: known.or_else(|| tools::size_of(&folder))?,
        })
    });
    Ok(Json(backups.collect()))
}

/// What going back to a backup would do.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct BackupPreview {
    made_at: DateTime<Utc>,
    /// The version of now, and that of then.
    from: Option<versions::View>,
    /// `None` if no version was known then.
    to: Option<versions::View>,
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
    let to = backup.version_id.and_then(|id| versions.get(&id).cloned());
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
        made_at: backup.made_at,
        from: current.and_then(|id| versions.remove(&id)),
        to,
        lost,
        people,
    }))
}

fn present<'a>(db: &Db, ctx: &Context, saved: &'a [Saved], id: Uuid) -> Result<&'a Saved> {
    let backup = saved.iter().find(|one| one.id == id);
    let there = backups::path(db, Some(ctx.tenant_id), id).is_dir();
    backup
        .filter(|one| there && !one.expired)
        .ok_or(Error::NotFound)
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
        .bind(backup.made_at)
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
    let update = updates::go_back(&mut tx, &ctx, id, backup.version_id).await?;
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

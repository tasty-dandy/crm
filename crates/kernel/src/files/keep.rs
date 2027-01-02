//! What is done with the files while nobody is looking: those that nobody wants any more go
//! from everywhere, the others are among the backups, and what the disk lost comes back.

use std::collections::HashMap;
use std::time::Duration;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::disk::{self, Room};
use crate::backups::{Problem, Storage, files_folder, make_folder};
use crate::outside::Http;
use crate::{Context, Db, Error, Permission, Result};

/// Between two looks.
const PAUSE: Duration = Duration::from_secs(3600);
/// How long one that was taken off a record can be put back.
const KEPT: &str = "30 days";
/// How long one that no record has waits for whoever sent it.
const UNUSED: &str = "1 day";

/// Goes on for as long as the program runs.
pub async fn keep_sweeping(db: Db) {
    loop {
        if let Err(error) = sweep(&db).await {
            tracing::error!(?error, "files cannot be looked after");
        }
        tokio::time::sleep(PAUSE).await;
    }
}

/// Does what is to be done by now in every tenant, unless another program is at it.
pub async fn sweep(db: &Db) -> Result<()> {
    let mut guard = db.system().begin().await?;
    let alone: bool =
        sqlx::query_scalar("SELECT pg_try_advisory_xact_lock(hashtextextended('system.files', 0))")
            .fetch_one(&mut *guard)
            .await?;
    if !alone {
        return Ok(());
    }
    let tenants: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM system.tenants t WHERE state = 'open'
             AND EXISTS (SELECT FROM system.files f
                         WHERE f.tenant_id = t.id AND f.erased_at IS NULL)
             -- Nothing changes there until the version is in place.
             AND NOT EXISTS (SELECT FROM system.running_updates r WHERE r.tenant_id = t.id)
         ORDER BY id",
    )
    .fetch_all(db.system())
    .await?;
    for tenant in tenants {
        // The trouble of a tenant is not that of the others.
        if let Err(error) = sweep_tenant(db, tenant).await {
            tracing::error!(?error, tenant_id = %tenant, "files that should go remain");
        }
    }
    guard.rollback().await?;
    Ok(())
}

async fn sweep_tenant(db: &Db, tenant: Uuid) -> Result<()> {
    let ctx = Context::unrestricted(tenant, "system:files");
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let erased: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE kernel.files SET erased_at = now()
         WHERE erased_at IS NULL AND (removed_at < now() - $1::text::interval
             OR (attached_at IS NULL AND NOT waits AND uploaded_at < now() - $2::text::interval))
         RETURNING id",
    )
    .bind(KEPT)
    .bind(UNUSED)
    .fetch_all(tx.conn())
    .await?;
    tx.erase_files(erased);
    tx.commit().await?;
    settle(db, tenant).await?;
    Room::of(db, Some(tenant)).await?.sweep()
}

/// Puts right what differs between a tenant, the system database and the disk. After the
/// tenant went back to a backup, for instance.
pub(crate) async fn settle(db: &Db, tenant: Uuid) -> Result<()> {
    let there: Vec<(Uuid, bool)> = sqlx::query_as(
        "SELECT id, lost_at IS NOT NULL FROM system.files
         WHERE tenant_id = $1 AND erased_at IS NULL",
    )
    .bind(tenant)
    .fetch_all(db.system())
    .await?;
    let there: HashMap<Uuid, bool> = there.into_iter().collect();
    let room = Room::of(db, Some(tenant)).await?;
    let ctx = Context::unrestricted(tenant, "system:files");
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let told: Vec<(Uuid, Option<DateTime<Utc>>)> =
        sqlx::query_as("SELECT id, erased_at FROM kernel.files")
            .fetch_all(tx.conn())
            .await?;
    let told: HashMap<_, _> = told.into_iter().collect();
    let mut gone: Vec<Uuid> = (told.iter())
        .filter(|(id, erased)| erased.is_none() && !there.contains_key(id))
        .map(|(id, _)| *id)
        .collect();
    // One that was sent meanwhile: the system database always knows it first.
    let sent: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM system.files WHERE id = ANY ($1) AND tenant_id = $2 AND erased_at IS NULL",
    )
    .bind(&gone)
    .bind(tenant)
    .fetch_all(db.system())
    .await?;
    gone.retain(|id| !sent.contains(id));
    sqlx::query("UPDATE kernel.files SET erased_at = now() WHERE id = ANY ($1)")
        .bind(&gone)
        .execute(tx.conn())
        .await?;
    tx.commit().await?;
    let mut erased = Vec::new();
    let (mut lost, mut found) = (Vec::new(), Vec::new());
    for (id, was_lost) in there {
        match told.get(&id) {
            Some(Some(_)) => erased.push(id),
            Some(None) => {
                mend(db, &room, Some(tenant), id)?;
                found.extend(was_lost.then_some(id));
            }
            None => lost.extend((!was_lost).then_some(id)),
        }
    }
    erase_now(db, tenant, &erased).await?;
    sqlx::query(
        "UPDATE system.files SET lost_at = CASE WHEN id = ANY ($2) THEN now() END
         WHERE tenant_id = $1 AND id = ANY ($2 || $3)",
    )
    .bind(tenant)
    .bind(&lost)
    .bind(&found)
    .execute(db.system())
    .await?;
    // As long as a backup could bring it back.
    sqlx::query(
        "UPDATE system.files SET erased_at = now() WHERE tenant_id = $1 AND erased_at IS NULL
             AND lost_at < now() - (SELECT make_interval(days => days + 1)
                                    FROM system.backup_settings)",
    )
    .bind(tenant)
    .execute(db.system())
    .await?;
    remove_erased(db, Some(tenant)).await
}

/// Erases what these hold from the machine, its backups included. The second place follows.
pub(crate) async fn erase_now(db: &Db, tenant: Uuid, ids: &[Uuid]) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "UPDATE system.files SET erased_at = COALESCE(erased_at, now())
         WHERE tenant_id = $1 AND id = ANY ($2)",
    )
    .bind(tenant)
    .bind(ids)
    .execute(db.system())
    .await?;
    remove_erased(db, Some(tenant)).await
}

/// A tenant is no more, and neither is any of its files.
pub(crate) async fn erase_tenant(db: &Db, tenant: Uuid) -> Result<()> {
    let some = sqlx::query(
        "UPDATE system.files SET erased_at = COALESCE(erased_at, now()) WHERE tenant_id = $1",
    )
    .bind(tenant)
    .execute(db.system())
    .await?
    .rows_affected();
    if some > 0 {
        remove_erased(db, Some(tenant)).await?;
    }
    let folder = db.files().join(disk::place(Some(tenant)));
    if folder.is_dir() {
        std::fs::remove_dir_all(folder).map_err(disk::unwritten)?;
    }
    Ok(())
}

async fn remove_erased(db: &Db, tenant: Option<Uuid>) -> Result<()> {
    let old: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM system.files
         WHERE erased_at IS NOT NULL AND tenant_id IS NOT DISTINCT FROM $1",
    )
    .bind(tenant)
    .fetch_all(db.system())
    .await?;
    if old.is_empty() {
        return Ok(());
    }
    let room = Room::of(db, tenant).await?;
    let saved = files_folder(db).join(disk::place(tenant));
    for id in &old {
        room.erase(*id)?;
        for end in ["", ".small"] {
            disk::remove(&saved.join(format!("{id}{end}")))?;
        }
    }
    // The others are still in the second place.
    sqlx::query(
        "DELETE FROM system.files WHERE id = ANY ($1) AND tenant_id IS NOT DISTINCT FROM $2
             AND sent_to IS NULL",
    )
    .bind(&old)
    .bind(tenant)
    .execute(db.system())
    .await?;
    Ok(())
}

/// Takes one back from the backups of the machine if the disk lost it.
pub(super) fn mend(db: &Db, room: &Room, tenant: Option<Uuid>, id: Uuid) -> Result<()> {
    let whole = room.whole(id);
    if whole.is_file() {
        return Ok(());
    }
    let saved = files_folder(db).join(disk::place(tenant));
    let small = saved.join(format!("{id}.small"));
    if small.is_file() {
        disk::copy(&small, &room.small(id))?;
    }
    let saved = saved.join(id.to_string());
    if saved.is_file() {
        disk::copy(&saved, &whole)?;
    }
    Ok(())
}

/// Puts the new files of a tenant among its backups, or those that come with modules.
pub(crate) async fn save_new(db: &Db, tenant: Option<Uuid>) -> Result<()> {
    let new: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM system.files WHERE saved_at IS NULL AND erased_at IS NULL
             AND tenant_id IS NOT DISTINCT FROM $1 ORDER BY id",
    )
    .bind(tenant)
    .fetch_all(db.system())
    .await?;
    if new.is_empty() {
        return Ok(());
    }
    let room = Room::of(db, tenant).await?;
    let saved = files_folder(db).join(disk::place(tenant));
    make_folder(&saved)?;
    for id in new {
        let whole = room.whole(id);
        // It was given up, or it is being sent.
        if !whole.is_file() {
            continue;
        }
        if room.small(id).is_file() {
            disk::copy(&room.small(id), &saved.join(format!("{id}.small")))?;
        }
        disk::copy(&whole, &saved.join(id.to_string()))?;
        sqlx::query(
            "UPDATE system.files SET saved_at = now()
             WHERE id = $1 AND tenant_id IS NOT DISTINCT FROM $2",
        )
        .bind(id)
        .bind(tenant)
        .execute(db.system())
        .await?;
    }
    Ok(())
}

/// A file in the second place.
fn name(tenant: Option<Uuid>, id: &str) -> String {
    format!("files/{}/{id}", disk::place(tenant))
}

type Answer<T> = std::result::Result<T, Problem>;

/// Sends the new ones to the second place, and erases there those that are gone.
pub(crate) async fn exchange(db: &Db, storage: &Storage, http: &Http, place: Uuid) -> Answer<()> {
    let old: Vec<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, tenant_id FROM system.files WHERE erased_at IS NOT NULL AND sent_to = $1",
    )
    .bind(place)
    .fetch_all(db.system())
    .await
    .map_err(Error::from)?;
    for (id, tenant) in old {
        for end in ["", ".small"] {
            let name = name(tenant, &format!("{id}{end}"));
            storage.delete(http, &name).await?;
        }
        super::forget_row(db, tenant, id).await?;
    }
    let new: Vec<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, tenant_id FROM system.files
         WHERE saved_at IS NOT NULL AND erased_at IS NULL AND sent_to IS DISTINCT FROM $1
         ORDER BY id",
    )
    .bind(place)
    .fetch_all(db.system())
    .await
    .map_err(Error::from)?;
    for (id, tenant) in new {
        let saved = files_folder(db).join(disk::place(tenant));
        let small = format!("{id}.small");
        if saved.join(&small).is_file() {
            let to = name(tenant, &small);
            storage.send_file(http, &saved.join(&small), &to).await?;
        }
        let whole = saved.join(id.to_string());
        if !whole.is_file() {
            continue;
        }
        let to = name(tenant, &id.to_string());
        storage.send_file(http, &whole, &to).await?;
        sqlx::query(
            "UPDATE system.files SET sent_to = $3
             WHERE id = $1 AND tenant_id IS NOT DISTINCT FROM $2",
        )
        .bind(id)
        .bind(tenant)
        .bind(place)
        .execute(db.system())
        .await
        .map_err(Error::from)?;
    }
    Ok(())
}

/// Brings those of a tenant back from the second place to a new machine, or those that come
/// with modules. Those that it does not have are lost: the tenant will tell so.
pub(crate) async fn fetch_all(
    db: &Db,
    storage: &Storage,
    http: &Http,
    tenant: Option<Uuid>,
) -> Answer<()> {
    disk::start(db).await?;
    let all: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM system.files
         WHERE erased_at IS NULL AND tenant_id IS NOT DISTINCT FROM $1 ORDER BY id",
    )
    .bind(tenant)
    .fetch_all(db.system())
    .await
    .map_err(Error::from)?;
    if all.is_empty() {
        return Ok(());
    }
    let room = Room::of(db, tenant).await?;
    let saved = files_folder(db).join(disk::place(tenant));
    make_folder(&saved)?;
    for id in all {
        for end in [".small", ""] {
            let file = format!("{id}{end}");
            let to = saved.join(&file);
            if !to.is_file() {
                storage.fetch_file(http, &name(tenant, &file), &to).await?;
            }
        }
        mend(db, &room, tenant, id)?;
        if !room.whole(id).is_file() {
            super::forget_row(db, tenant, id).await?;
        }
    }
    Ok(())
}

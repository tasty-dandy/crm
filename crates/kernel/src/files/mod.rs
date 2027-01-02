//! The files that people put on their records, whatever the type: a photo, a contract.
//!
//! - What they hold is [on the disk](disk), in a folder for each tenant. The database of the
//!   tenant only tells what they are, and the system database which ones are there.
//! - Nobody reads one but through here, with the rights of the record that has it. A file
//!   that no record has yet is only for whoever sent it.
//! - Its name is never a path, and never says what it is: [what it holds](content) does.
//! - It never changes. One that is taken off a record can be put back for thirty days, then
//!   it is [erased](keep) from everywhere.

mod content;
mod disk;
mod keep;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;

use axum::body::{Body, Bytes};
use chrono::{DateTime, Utc};
use futures_util::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Semaphore;
use ts_rs::TS;
use uuid::Uuid;

use crate::auth::check_room;
use crate::environments::tools::file_error;
use crate::text::required;
use crate::{Context, Db, Error, Reason, Result, TenantTx, seen};

pub use content::Accepts;
use content::{Kind, Picture};
use disk::Room;
pub(crate) use keep::{erase_now, erase_tenant, exchange, fetch_all, save_new, settle};
pub use keep::{keep_sweeping, sweep};

/// The largest that a field can accept, in megabytes.
pub const MAX_SIZE: i32 = 100;
/// What it accepts when nothing is said.
pub const USUAL_SIZE: i32 = 10;
const MEGABYTE: u64 = 1_000_000;
/// Read from the disk in one go.
const PIECE: usize = 256 * 1024;

/// Reading an image takes a lot of memory: never more than this many at once.
static CHECKS: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(2));

/// What is known of a file, without what it holds.
#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct File {
    pub id: Uuid,
    pub name: String,
    pub media_type: String,
    pub image: bool,
    pub bytes: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub small: bool,
    pub field_id: Uuid,
    pub object: Option<String>,
    pub record_id: Option<Uuid>,
    pub row_id: Option<Uuid>,
    /// An actor, as the journal has it.
    pub uploaded_by: String,
    pub uploaded_at: DateTime<Utc>,
    pub attached_at: Option<DateTime<Utc>>,
    pub waits: bool,
    pub removed_at: Option<DateTime<Utc>>,
    pub erased_at: Option<DateTime<Utc>>,
}

/// The field that a file is for.
#[derive(Clone, Copy, Debug, Serialize, TS)]
#[ts(export, rename = "WantedFile")]
pub struct Wanted {
    pub field: Uuid,
    pub accepts: Accepts,
    /// In megabytes.
    pub max_size: i32,
}

impl Wanted {
    /// Whether the field accepts this one as it is now.
    fn check(&self, file: &File) -> Result<()> {
        self.accepts.check(file.image)?;
        self.check_size(u64::try_from(file.bytes).unwrap_or_default())
    }

    fn most(&self) -> u64 {
        u64::try_from(self.max_size).unwrap_or_default() * MEGABYTE
    }

    fn check_size(&self, bytes: u64) -> Result<()> {
        let most = self.most();
        if bytes > most {
            let max = usize::try_from(most).unwrap_or(usize::MAX);
            return Err(Error::invalid(Reason::FileTooLarge { max }));
        }
        Ok(())
    }
}

/// Where a file goes: a record, and the row that has the field.
#[derive(Clone, Copy, Debug)]
pub struct Spot<'a> {
    pub object: &'a str,
    pub record: Uuid,
    /// That of the record, or of a linked table.
    pub row: Uuid,
}

fn gone() -> Error {
    Error::missing(Reason::FileGone)
}

/// Receives a file for a field. No record has it yet: see [`give`]. Whoever calls this
/// checked that the person can fill in this field. `length`: what was announced.
pub async fn receive(
    db: &Db,
    ctx: &Context,
    wanted: Wanted,
    name: String,
    length: Option<u64>,
    body: Body,
) -> Result<File> {
    let name = required("name", name)?;
    let kind = Kind::named(&name)?;
    wanted.accepts.check(kind.is_image())?;
    if let Some(length) = length {
        wanted.check_size(length)?;
    }
    check_room(db, ctx.tenant_id, length.unwrap_or_default()).await?;
    let room = Room::of(db, Some(ctx.tenant_id)).await?;
    let id = Uuid::now_v7();
    let received = async {
        let bytes = write(body, &room.partial(id), &wanted).await?;
        if length.is_none() {
            check_room(db, ctx.tenant_id, bytes).await?;
        }
        let picture = look(kind, &room, id).await?;
        note(db, Some(ctx.tenant_id), id, bytes).await?;
        std::fs::rename(room.partial(id), room.whole(id)).map_err(disk::unwritten)?;
        let mut tx = db.begin(ctx, crate::Permission::Member).await?;
        let side = |side: u32| i32::try_from(side).ok();
        let file: File = sqlx::query_as(
            "INSERT INTO kernel.files (id, name, media_type, image, bytes, width, height, small,
                                       field_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING *",
        )
        .bind(id)
        .bind(&name)
        .bind(kind.media_type)
        .bind(kind.is_image())
        .bind(i64::try_from(bytes).unwrap_or(i64::MAX))
        .bind(picture.size.and_then(|(width, _)| side(width)))
        .bind(picture.size.and_then(|(_, height)| side(height)))
        .bind(picture.small)
        .bind(wanted.field)
        .fetch_one(tx.conn())
        .await?;
        tx.commit().await?;
        Ok(file)
    };
    let received = received.await;
    if received.is_err() {
        // What could not be removed now is found later.
        let _ = room.erase(id);
        let _ = forget_row(db, Some(ctx.tenant_id), id).await;
    }
    received
}

/// Writes what comes, as it comes. Returns how much it was.
async fn write(body: Body, to: &Path, wanted: &Wanted) -> Result<u64> {
    let mut file = tokio::fs::File::create(to).await.map_err(disk::unwritten)?;
    let (mut body, mut bytes) = (body.into_data_stream(), 0);
    while let Some(piece) = body.next().await {
        // Whoever sends it gave up.
        let piece = piece.map_err(|error| Error::BadRequest {
            status: axum::http::StatusCode::BAD_REQUEST,
            detail: error.to_string(),
        })?;
        bytes += piece.len() as u64;
        wanted.check_size(bytes)?;
        file.write_all(&piece).await.map_err(disk::unwritten)?;
    }
    if bytes == 0 {
        return Err(Error::invalid(Reason::EmptyFile));
    }
    file.sync_all().await.map_err(disk::unwritten)?;
    Ok(bytes)
}

async fn look(kind: Kind, room: &Room, id: Uuid) -> Result<Picture> {
    let _turn = CHECKS.acquire().await.expect("never closed");
    let (from, small) = (room.partial(id), room.small(id));
    let looked = tokio::task::spawn_blocking(move || content::check(&kind, &from, &small));
    looked
        .await
        .map_err(|error| Error::Internal(error.to_string()))?
}

/// The system database knows that it is there.
async fn note(db: &Db, tenant: Option<Uuid>, id: Uuid, bytes: u64) -> Result<()> {
    let bytes = i64::try_from(bytes).unwrap_or(i64::MAX);
    sqlx::query("INSERT INTO system.files (id, tenant_id, bytes) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(tenant)
        .bind(bytes)
        .execute(db.system())
        .await?;
    // Until it is measured again.
    sqlx::query("UPDATE system.tenant_sizes SET bytes = bytes + $2 WHERE tenant_id = $1")
        .bind(tenant)
        .bind(bytes)
        .execute(db.system())
        .await?;
    Ok(())
}

async fn forget_row(db: &Db, tenant: Option<Uuid>, id: Uuid) -> Result<()> {
    sqlx::query("DELETE FROM system.files WHERE id = $1 AND tenant_id IS NOT DISTINCT FROM $2")
        .bind(id)
        .bind(tenant)
        .execute(db.system())
        .await?;
    Ok(())
}

/// Those of these ids that the tenant knows, whoever asks.
pub async fn known(tx: &mut TenantTx, ids: &[Uuid]) -> Result<Vec<File>> {
    Ok(
        sqlx::query_as("SELECT * FROM kernel.files WHERE id = ANY ($1)")
            .bind(ids)
            .fetch_all(tx.conn())
            .await?,
    )
}

/// Those of these ids that whoever asks can read, erased or not: they see the record that
/// has it, or they have just sent it.
pub async fn readable(tx: &mut TenantTx, ids: &[Uuid]) -> Result<Vec<File>> {
    let mut all = known(tx, ids).await?;
    let mut by_object: HashMap<String, Vec<Uuid>> = HashMap::new();
    for file in &all {
        if let (Some(object), Some(record)) = (&file.object, file.record_id) {
            by_object.entry(object.clone()).or_default().push(record);
        }
    }
    let mut visible: HashSet<(String, Uuid)> = HashSet::new();
    for (object, records) in by_object {
        let seen = visible_records(tx, &object, &records).await?;
        visible.extend(seen.into_iter().map(|id| (object.clone(), id)));
    }
    let actor = tx.context().actor.clone();
    all.retain(|file| match (&file.object, file.record_id) {
        (Some(object), Some(record)) => visible.contains(&(object.clone(), record)),
        _ => file.uploaded_by == actor,
    });
    Ok(all)
}

/// Those of these records that whoever asks sees.
pub async fn visible_records(tx: &mut TenantTx, object: &str, ids: &[Uuid]) -> Result<Vec<Uuid>> {
    let records = tx.records().await?;
    let Some(record) = records.iter().find(|one| one.object.name == object) else {
        return Ok(Vec::new());
    };
    if !tx.allows(record.table.read) {
        return Ok(Vec::new());
    }
    let (owners, column) = match record.in_charge {
        Some(assignment) => (tx.owners_seen(assignment.read), assignment.column),
        None => (None, "id"),
    };
    let table = record.object.table;
    // Names only come from the code, or were checked when they were made.
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT id FROM {table} t WHERE id = ANY ($2) AND {}",
        seen(table, column, "t", 1)
    )))
    .bind(owners)
    .bind(ids)
    .fetch_all(tx.conn())
    .await?)
}

/// Those that were taken off a row, or any row of a record, lately, the last one first. They can
/// be given back.
pub async fn removed(tx: &mut TenantTx, row: Uuid, field: Uuid) -> Result<Vec<File>> {
    let all: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM kernel.files
         WHERE (row_id = $1 OR record_id = $1) AND field_id = $2 AND removed_at IS NOT NULL AND erased_at IS NULL",
    )
    .bind(row)
    .bind(field)
    .fetch_all(tx.conn())
    .await?;
    let mut all = readable(tx, &all).await?;
    all.sort_by_key(|file| std::cmp::Reverse(file.removed_at));
    Ok(all)
}

/// Nobody else gives these files, or erases them, until the end of the transaction.
async fn hold(tx: &mut TenantTx, ids: &[Uuid]) -> Result<()> {
    sqlx::query("SELECT FROM kernel.files WHERE id = ANY ($1) ORDER BY id FOR UPDATE")
        .bind(ids)
        .execute(tx.conn())
        .await?;
    Ok(())
}

impl File {
    /// No record has it, and none waits for it.
    fn is_free(&self) -> bool {
        self.attached_at.is_none() && !self.waits
    }
}

/// Has each of these files be one that this row can have: one of another record is copied,
/// and so is one that comes with a module. Returns the ids that take the place of others.
/// `row`: none for a new one. Each file suits the field as it is now.
pub async fn own(
    tx: &mut TenantTx,
    row: Option<Uuid>,
    wanted: Wanted,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, Uuid>> {
    let mut changed = HashMap::new();
    if ids.is_empty() {
        return Ok(changed);
    }
    hold(tx, ids).await?;
    let known = readable(tx, ids).await?;
    let (db, tenant) = (tx.db().clone(), tx.tenant_id());
    let shared = match known.len() == ids.len() {
        true => Vec::new(),
        false => shared(&db, tenant, ids).await?,
    };
    for id in ids {
        let own = known.iter().find(|file| file.id == *id);
        let file = own.or_else(|| shared.iter().find(|file| file.id == *id));
        let file = file.filter(|file| file.erased_at.is_none());
        // Nobody learns that there is a file that they cannot read.
        let file = file.ok_or_else(|| Error::invalid(Reason::FileGone))?;
        wanted.check(file)?;
        let here = file.row_id.is_some() && file.row_id == row && file.field_id == wanted.field;
        if own.is_none() || !(file.is_free() || here) {
            changed.insert(*id, copy(tx, file, own.is_none(), wanted.field).await?);
        }
    }
    Ok(changed)
}

/// Gives these files to a record, for a field that did not have them: see [`own`].
pub async fn give(tx: &mut TenantTx, spot: Spot<'_>, wanted: Wanted, ids: &[Uuid]) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    hold(tx, ids).await?;
    let known = readable(tx, ids).await?;
    for id in ids {
        let file = known.iter().find(|file| file.id == *id);
        let file = file.filter(|file| {
            let here = file.row_id == Some(spot.row) && file.field_id == wanted.field;
            file.erased_at.is_none() && (file.is_free() || here)
        });
        let Some(file) = file else {
            // One that comes with a module stays where it is.
            let (db, tenant) = (tx.db().clone(), tx.tenant_id());
            match shared(&db, tenant, &[*id]).await?.is_empty() {
                true => return Err(Error::invalid(Reason::FileGone)),
                false => continue,
            }
        };
        wanted.check(file)?;
        sqlx::query(
            "UPDATE kernel.files SET field_id = $2, object = $3, record_id = $4, row_id = $5,
                 attached_at = COALESCE(attached_at, now()), waits = false, removed_at = NULL
             WHERE id = $1",
        )
        .bind(id)
        .bind(wanted.field)
        .bind(spot.object)
        .bind(spot.record)
        .bind(spot.row)
        .execute(tx.conn())
        .await?;
    }
    Ok(())
}

/// The same file, that no record has yet: what happens to one does not touch the other.
async fn copy(tx: &mut TenantTx, file: &File, shared: bool, field: Uuid) -> Result<Uuid> {
    let (db, tenant) = (tx.db().clone(), Some(tx.tenant_id()));
    let bytes = u64::try_from(file.bytes).unwrap_or_default();
    check_room(&db, tx.tenant_id(), bytes).await?;
    let from = Room::of(&db, tenant.filter(|_| !shared)).await?;
    let to = Room::of(&db, tenant).await?;
    let id = Uuid::now_v7();
    // First: if the transaction fails, what is left is found later.
    note(&db, tenant, id, bytes).await?;
    if !from.whole(file.id).is_file() {
        return Err(Error::invalid(Reason::FileGone));
    }
    to.take(&from, file.id, id)?;
    sqlx::query(
        "INSERT INTO kernel.files (id, name, media_type, image, bytes, width, height, small,
                                   field_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(id)
    .bind(&file.name)
    .bind(&file.media_type)
    .bind(file.image)
    .bind(file.bytes)
    .bind(file.width)
    .bind(file.height)
    .bind(file.small)
    .bind(field)
    .execute(tx.conn())
    .await?;
    Ok(id)
}

/// A record no longer has these files. They can be given back to it for thirty days.
pub async fn take_off(tx: &mut TenantTx, row: Uuid, ids: &[Uuid]) -> Result<()> {
    sqlx::query(
        "UPDATE kernel.files SET removed_at = now()
         WHERE id = ANY ($2) AND row_id = $1 AND removed_at IS NULL",
    )
    .bind(row)
    .bind(ids)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// These rows are those of another record from now on, and so are their files.
pub async fn follow(tx: &mut TenantTx, rows: &[Uuid], record: Uuid) -> Result<()> {
    sqlx::query("UPDATE kernel.files SET record_id = $2 WHERE row_id = ANY ($1)")
        .bind(rows)
        .bind(record)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// The same for all those of rows that are no more.
pub async fn rows_removed(tx: &mut TenantTx, rows: &[Uuid]) -> Result<()> {
    sqlx::query(
        "UPDATE kernel.files SET removed_at = now() WHERE row_id = ANY ($1) AND removed_at IS NULL",
    )
    .bind(rows)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Someone has to accept the change that gives these files to a record: they stay until
/// then, and whoever sees the record can look at them.
pub async fn have_wait(tx: &mut TenantTx, spot: Spot<'_>, field: Uuid, ids: &[Uuid]) -> Result<()> {
    sqlx::query(
        "UPDATE kernel.files SET waits = true, object = $2, record_id = $3, row_id = $4, field_id = $5
         WHERE id = ANY ($1) AND attached_at IS NULL",
    )
    .bind(ids)
    .bind(spot.object)
    .bind(spot.record)
    .bind(spot.row)
    .bind(field)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Nothing waits for these any more. Those that no record has are soon erased.
pub async fn stop_waiting(tx: &mut TenantTx, ids: &[Uuid]) -> Result<()> {
    sqlx::query(
        "UPDATE kernel.files SET waits = false
         WHERE id = ANY ($1) AND waits",
    )
    .bind(ids)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Erases one that the person has just sent and that no record has: they gave up.
pub async fn discard(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    let erased: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE kernel.files SET erased_at = now()
         WHERE id = $1 AND attached_at IS NULL AND NOT waits AND erased_at IS NULL
             AND uploaded_by = kernel.current_actor()
         RETURNING id",
    )
    .bind(id)
    .fetch_all(tx.conn())
    .await?;
    tx.erase_files(erased);
    Ok(())
}

/// Erases all those of the record of someone who is anonymised, at once. Their names go too.
pub(crate) async fn forget(tx: &mut TenantTx, record: Uuid) -> Result<()> {
    let erased: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE kernel.files SET name = '', erased_at = COALESCE(erased_at, now())
         WHERE record_id = $1 RETURNING id",
    )
    .bind(record)
    .fetch_all(tx.conn())
    .await?;
    tx.erase_files(erased);
    Ok(())
}

/// Those that come with a module, among these ids. Whoever calls this checks that the person
/// can read them.
pub async fn shared(db: &Db, tenant: Uuid, ids: &[Uuid]) -> Result<Vec<File>> {
    let all: Vec<Json<File>> = sqlx::query_scalar(
        "SELECT told FROM system.files
         WHERE tenant_id IS NULL AND id = ANY ($1) AND erased_at IS NULL
             AND shared_by = (SELECT COALESCE(production_id, id) FROM system.tenants WHERE id = $2)",
    )
    .bind(ids)
    .bind(tenant)
    .fetch_all(db.system())
    .await?;
    Ok(all.into_iter().map(|Json(file)| file).collect())
}

/// Has these files come with a module from now on: every environment reads them there, and
/// the versions of the settings name them for good. Returns the ids that take the place of
/// others: one that a record has already is copied.
pub async fn share(tx: &mut TenantTx, wanted: Wanted, ids: &[Uuid]) -> Result<HashMap<Uuid, Uuid>> {
    let mut changed = HashMap::new();
    let db = tx.db().clone();
    let there = shared(&db, tx.tenant_id(), ids).await?;
    let known = readable(tx, ids).await?;
    for id in ids {
        if there.iter().any(|file| file.id == *id) {
            continue;
        }
        let file = known.iter().find(|file| file.id == *id);
        let file = file.filter(|file| file.erased_at.is_none());
        let file = file.ok_or_else(|| Error::invalid(Reason::FileGone))?;
        wanted.check(file)?;
        let (from, to) = (
            Room::of(&db, Some(tx.tenant_id())).await?,
            Room::of(&db, None).await?,
        );
        let new = Uuid::now_v7();
        to.take(&from, *id, new)?;
        let told = File {
            id: new,
            object: None,
            record_id: None,
            row_id: None,
            ..file.clone()
        };
        sqlx::query(
            "INSERT INTO system.files (id, bytes, told, shared_by)
             SELECT $1, $2, $3, COALESCE(production_id, id) FROM system.tenants WHERE id = $4",
        )
        .bind(new)
        .bind(file.bytes)
        .bind(Json(told))
        .bind(tx.tenant_id())
        .execute(db.system())
        .await?;
        changed.insert(*id, new);
    }
    Ok(changed)
}

/// What a file holds, to be sent to whoever can read it.
pub struct Content {
    pub body: Body,
    pub media_type: String,
    pub bytes: u64,
}

/// Opens one, or its small image. Whoever calls this checked that the person can read it.
pub async fn open(db: &Db, tenant: Uuid, file: &File, small: bool) -> Result<Content> {
    if file.erased_at.is_some() || (small && !file.small) {
        return Err(gone());
    }
    let is_shared = shared(db, tenant, &[file.id]).await?.pop().is_some();
    let tenant = (!is_shared).then_some(tenant);
    let room = Room::of(db, tenant).await?;
    keep::mend(db, &room, tenant, file.id)?;
    if small {
        let content = std::fs::read(room.small(file.id)).map_err(|_| gone())?;
        return Ok(Content {
            media_type: content::small_type(&content).to_owned(),
            bytes: content.len() as u64,
            body: content.into(),
        });
    }
    let handle = tokio::fs::File::open(room.whole(file.id)).await;
    let handle = handle.map_err(|error| {
        tracing::error!(%error, file = %file.id, "a file is not on the disk");
        gone()
    })?;
    let bytes = handle.metadata().await.map_err(file_error)?.len();
    let pieces = stream::try_unfold(handle, async |mut handle| {
        let mut piece = vec![0; PIECE];
        let read = handle.read(&mut piece).await?;
        piece.truncate(read);
        Ok::<_, std::io::Error>((read > 0).then(|| (Bytes::from(piece), handle)))
    });
    Ok(Content {
        body: Body::from_stream(pieces),
        media_type: file.media_type.clone(),
        bytes,
    })
}

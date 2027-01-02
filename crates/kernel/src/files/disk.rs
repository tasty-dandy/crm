//! Where what the files hold is kept: the only place that knows it. Another storage would
//! take the place of this one without changing anything else.
//!
//! A folder for each tenant, and one for those that come with modules. A file has the name of
//! its id there, never the one that people gave it. It never changes once it is there.

use std::fs::{self, File as Handle};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use uuid::Uuid;

use crate::backups::make_folder;
use crate::environments::tools::file_error;
use crate::{Db, Error, Reason, Result};

/// Folder of those that come with a module.
const SHARED: &str = "modules";
/// What tells that the folder is the right one.
const MARK: &str = "crm.json";
/// One that is still being sent after that never ends.
const ABANDONED: Duration = Duration::from_secs(24 * 3600);

/// Whose folder it is: that of a tenant, or the shared one.
pub(super) fn place(tenant: Option<Uuid>) -> String {
    tenant.map_or_else(|| SHARED.to_owned(), |id| id.to_string())
}

/// The disk of the files is not there, or nothing can be written on it.
pub(super) fn missing() -> Error {
    Error::conflict(Reason::FilesUnavailable)
}

/// Why a file could not be written.
pub(super) fn unwritten(error: io::Error) -> Error {
    use io::ErrorKind::{PermissionDenied, QuotaExceeded, ReadOnlyFilesystem, StorageFull};
    match error.kind() {
        StorageFull | QuotaExceeded => Error::conflict(Reason::DiskFull),
        PermissionDenied | ReadOnlyFilesystem => {
            tracing::error!(%error, "files cannot be written");
            missing()
        }
        _ => file_error(error),
    }
}

/// The folder of a tenant, once it is sure that its disk is there.
pub(super) struct Room(PathBuf);

/// Refuses when the folder that served until now is empty: its disk is not plugged in, and
/// what would be written there would be lost.
async fn check_disk(db: &Db) -> Result<&Path> {
    let root = db.files();
    if root.join(MARK).is_file() {
        return Ok(root);
    }
    let served: bool = sqlx::query_scalar("SELECT EXISTS (SELECT FROM system.files_folder)")
        .fetch_one(db.system())
        .await?;
    if served {
        tracing::error!(folder = %root.display(), "the disk of the files is missing");
        return Err(missing());
    }
    start(db).await?;
    Ok(root)
}

/// From now on, this folder is the one.
pub(super) async fn start(db: &Db) -> Result<()> {
    let root = db.files();
    make_folder(root).map_err(|error| {
        tracing::error!(?error, folder = %root.display(), "the folder of the files cannot be made");
        missing()
    })?;
    fs::write(root.join(MARK), b"{}").map_err(unwritten)?;
    sqlx::query("INSERT INTO system.files_folder DEFAULT VALUES ON CONFLICT DO NOTHING")
        .execute(db.system())
        .await?;
    Ok(())
}

impl Room {
    pub async fn of(db: &Db, tenant: Option<Uuid>) -> Result<Self> {
        let folder = check_disk(db).await?.join(place(tenant));
        if !folder.is_dir() {
            make_folder(&folder).map_err(|_| missing())?;
        }
        Ok(Self(folder))
    }

    pub fn whole(&self, id: Uuid) -> PathBuf {
        self.0.join(id.to_string())
    }

    /// The small image of one.
    pub fn small(&self, id: Uuid) -> PathBuf {
        self.0.join(format!("{id}.small"))
    }

    /// One that is being sent.
    pub fn partial(&self, id: Uuid) -> PathBuf {
        self.0.join(format!("{id}.partial"))
    }

    /// The same content for another file, without taking room twice if it can be.
    pub fn take(&self, from: &Self, id: Uuid, new: Uuid) -> Result<()> {
        bring(&from.whole(id), &self.whole(new))?;
        if from.small(id).is_file() {
            bring(&from.small(id), &self.small(new))?;
        }
        Ok(())
    }

    /// Whether it was there or not.
    pub fn erase(&self, id: Uuid) -> Result<()> {
        for path in [self.whole(id), self.small(id), self.partial(id)] {
            remove(&path)?;
        }
        Ok(())
    }

    /// Removes what was never sent whole.
    pub fn sweep(&self) -> Result<()> {
        for entry in fs::read_dir(&self.0).map_err(file_error)? {
            let path = entry.map_err(file_error)?.path();
            if path.extension().is_none_or(|end| end != "partial") {
                continue;
            }
            let since = fs::metadata(&path).and_then(|known| known.modified());
            let since = since.map_or(Duration::ZERO, |at| {
                SystemTime::now().duration_since(at).unwrap_or_default()
            });
            if since > ABANDONED {
                remove(&path)?;
            }
        }
        Ok(())
    }
}

pub(super) fn remove(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(unwritten(error)),
        _ => Ok(()),
    }
}

fn bring(from: &Path, to: &Path) -> Result<()> {
    if fs::hard_link(from, to).is_ok() {
        return Ok(());
    }
    copy(from, to)
}

/// Whole, or not at all.
pub(super) fn copy(from: &Path, to: &Path) -> Result<()> {
    let partial = to.with_extension("partial");
    let copied = fs::copy(from, &partial)
        .and_then(|_| Handle::open(&partial)?.sync_all())
        .and_then(|()| fs::rename(&partial, to));
    copied.map_err(|error| {
        let _ = fs::remove_file(&partial);
        unwritten(error)
    })
}

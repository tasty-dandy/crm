//! The second place of the backups: an online storage that speaks the language of S3, as
//! every European host sells. Whoever administers the CRM links it.
//!
//! The files of a backup are sent first, then the list of them: a backup without its list is
//! not whole, and nobody reads it.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use axum::http::{Request, Response, header};
use rusty_s3::actions::{
    CompleteMultipartUploadResponse, CreateMultipartUpload, ListObjectsV2, S3Action,
};
use rusty_s3::{Bucket, Credentials, UrlStyle};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::environments::tools::file_error;
use crate::outside::{Http, Limits};
use crate::services::{Secret, ServiceFailure, Url, accepted};
use crate::{Db, Error, Reason, Result};

/// Sent, or asked for, in one go.
const PART: u64 = 16 * 1024 * 1024;
/// That is all that S3 accepts for a file.
const MAX_PARTS: u64 = 10_000;
pub(crate) const LIMITS: Limits = Limits {
    time: Duration::from_secs(300),
    size: 20 * 1024 * 1024,
};
/// How long a signature is worth something.
const SIGNED: Duration = Duration::from_secs(3600);
/// What tells which CRM has its backups there.
const OWNER: &str = "crm.json";

/// Why something did not go from one place to the other.
#[derive(Debug)]
pub(crate) enum Problem {
    /// The storage did not do what it was asked.
    Storage(ServiceFailure),
    /// The CRM could not: its own files, for instance.
    Here(Error),
}

impl From<ServiceFailure> for Problem {
    fn from(failure: ServiceFailure) -> Self {
        Self::Storage(failure)
    }
}

impl From<Error> for Problem {
    fn from(error: Error) -> Self {
        Self::Here(error)
    }
}

impl From<std::io::Error> for Problem {
    fn from(error: std::io::Error) -> Self {
        Self::Here(file_error(error))
    }
}

impl From<Problem> for Error {
    fn from(problem: Problem) -> Self {
        match problem {
            Problem::Storage(failure) => failure.into(),
            Problem::Here(error) => error,
        }
    }
}

type Answer<T> = std::result::Result<T, Problem>;

/// Why backups do not go to the second place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export)]
pub(super) enum StorageFailure {
    /// The key of the CRM is not the one that encrypted the secret of the storage.
    StorageSecretUnreadable,
    /// The CRM itself could not do it. The details are in the logs only.
    StorageUnexpected,
    #[serde(untagged)]
    Service(ServiceFailure),
}

/// Where it is, and how to enter it.
pub struct StorageLogin {
    pub address: Url,
    pub bucket: String,
    pub region: String,
    pub key_id: String,
    pub secret: Secret,
}

pub(crate) struct Storage {
    bucket: Bucket,
    credentials: Credentials,
}

/// A file of a backup.
#[derive(Serialize, Deserialize)]
struct Listed {
    path: PathBuf,
    size: u64,
}

#[derive(Serialize, Deserialize)]
struct Owner {
    id: Uuid,
}

impl Storage {
    pub fn new(login: &StorageLogin) -> Result<Self> {
        let bucket = Bucket::new(
            login.address.clone(),
            UrlStyle::Path,
            login.bucket.clone(),
            login.region.clone(),
        );
        Ok(Self {
            bucket: bucket.map_err(|_| Error::invalid(Reason::InvalidAddress).on("address"))?,
            credentials: Credentials::new(login.key_id.clone(), login.secret.reveal()),
        })
    }

    async fn ask(
        &self,
        http: &Http,
        method: &str,
        address: Url,
        range: Option<(u64, u64)>,
        body: Vec<u8>,
    ) -> Answer<Response<Vec<u8>>> {
        let mut request = Request::builder().method(method).uri(address.as_str());
        if let Some((first, last)) = range {
            request = request.header(header::RANGE, format!("bytes={first}-{last}"));
        }
        let request = request
            .body(body)
            .map_err(|_| ServiceFailure::ServiceUnreadable)?;
        let answer = http.ask(request).await.map_err(ServiceFailure::from)?;
        Ok(accepted(answer)?)
    }

    async fn put(&self, http: &Http, name: &str, body: Vec<u8>) -> Answer<()> {
        let action = self.bucket.put_object(Some(&self.credentials), name);
        self.ask(http, "PUT", action.sign(SIGNED), None, body)
            .await
            .map(drop)
    }

    async fn get(
        &self,
        http: &Http,
        name: &str,
        range: Option<(u64, u64)>,
    ) -> Answer<Option<Vec<u8>>> {
        let action = self.bucket.get_object(Some(&self.credentials), name);
        match self
            .ask(http, "GET", action.sign(SIGNED), range, Vec::new())
            .await
        {
            Ok(answer) => Ok(Some(answer.into_body())),
            Err(Problem::Storage(ServiceFailure::ServiceRefuses { status: 404 })) => Ok(None),
            Err(problem) => Err(problem),
        }
    }

    /// Whether it was there or not.
    pub async fn delete(&self, http: &Http, name: &str) -> Answer<()> {
        let action = self.bucket.delete_object(Some(&self.credentials), name);
        match self
            .ask(http, "DELETE", action.sign(SIGNED), None, Vec::new())
            .await
        {
            Ok(_) | Err(Problem::Storage(ServiceFailure::ServiceRefuses { status: 404 })) => Ok(()),
            Err(problem) => Err(problem),
        }
    }

    /// Writes a small file, reads it, then deletes it.
    pub async fn try_it(&self, http: &Http) -> Answer<()> {
        let (name, content) = (format!("test-{}", Uuid::now_v7()), b"CRM".to_vec());
        self.put(http, &name, content.clone()).await?;
        let read = self.get(http, &name, None).await?;
        self.delete(http, &name).await?;
        if read != Some(content) {
            return Err(ServiceFailure::ServiceUnreadable.into());
        }
        Ok(())
    }

    /// The CRM that has its backups there, if one does.
    pub async fn owner(&self, http: &Http) -> Answer<Option<Uuid>> {
        let Some(read) = self.get(http, OWNER, None).await? else {
            return Ok(None);
        };
        let owner: Owner =
            serde_json::from_slice(&read).map_err(|_| ServiceFailure::ServiceUnreadable)?;
        Ok(Some(owner.id))
    }

    /// Two CRMs would delete the backups of each other.
    pub async fn claim(&self, http: &Http, crm: Uuid) -> Answer<()> {
        match self.owner(http).await? {
            None => {
                let owner = serde_json::to_vec(&Owner { id: crm }).map_err(Error::from)?;
                self.put(http, OWNER, owner).await
            }
            Some(id) if id == crm => Ok(()),
            Some(_) => Err(Error::conflict(Reason::StorageTaken).on("bucket").into()),
        }
    }

    /// Sends a whole backup, whose name is `name` there.
    pub async fn send(&self, http: &Http, folder: &Path, name: &str) -> Answer<()> {
        let mut files = Vec::new();
        list(folder, Path::new(""), &mut files)?;
        for file in &files {
            let there = format!("{name}/{}", file.path.display());
            self.send_sized(http, &folder.join(&file.path), &there, file.size)
                .await?;
        }
        let listed = serde_json::to_vec(&files).map_err(Error::from)?;
        self.put(http, &format!("{name}.json"), listed).await
    }

    /// Sends a single file.
    pub async fn send_file(&self, http: &Http, from: &Path, name: &str) -> Answer<()> {
        let size = fs::metadata(from)?.len();
        self.send_sized(http, from, name, size).await
    }

    /// Brings a single file. Returns `false` if it is not there.
    pub async fn fetch_file(&self, http: &Http, name: &str, to: &Path) -> Answer<bool> {
        let partial = to.with_extension("partial");
        let mut file = File::create(&partial)?;
        let mut done = 0;
        loop {
            let range = Some((done, done + PART - 1));
            let part = match self.get(http, name, range).await {
                Ok(part) => part,
                // It ended just there.
                Err(Problem::Storage(ServiceFailure::ServiceRefuses { status: 416 })) => {
                    Some(Vec::new())
                }
                Err(problem) => return Err(problem),
            };
            let Some(part) = part else {
                fs::remove_file(partial)?;
                return Ok(false);
            };
            file.write_all(&part)?;
            done += part.len() as u64;
            if (part.len() as u64) < PART {
                break;
            }
        }
        fs::rename(partial, to)?;
        Ok(true)
    }

    async fn send_sized(&self, http: &Http, from: &Path, name: &str, size: u64) -> Answer<()> {
        if size <= PART {
            return self.put(http, name, fs::read(from)?).await;
        }
        let key = Some(&self.credentials);
        let start = self.bucket.create_multipart_upload(key, name);
        let started = self
            .ask(http, "POST", start.sign(SIGNED), None, Vec::new())
            .await?;
        let started = text(started)?;
        let started = CreateMultipartUpload::parse_response(&started)
            .map_err(|_| ServiceFailure::ServiceUnreadable)?;
        let upload = started.upload_id();
        let sent = self.send_parts(http, from, name, size, upload).await;
        if sent.is_err() {
            // What was sent would be paid for, and never seen.
            let abort = self.bucket.abort_multipart_upload(key, name, upload);
            let _ = self
                .ask(http, "DELETE", abort.sign(SIGNED), None, Vec::new())
                .await;
        }
        sent
    }

    async fn send_parts(
        &self,
        http: &Http,
        from: &Path,
        name: &str,
        size: u64,
        upload: &str,
    ) -> Answer<()> {
        let key = Some(&self.credentials);
        let mut file = File::open(from)?;
        let mut tags = Vec::new();
        let part = PART.max(size.div_ceil(MAX_PARTS));
        for number in 1..=size.div_ceil(part) {
            let mut content = Vec::new();
            Read::by_ref(&mut file)
                .take(part)
                .read_to_end(&mut content)?;
            let number = u16::try_from(number).map_err(|_| ServiceFailure::ServiceTooLarge)?;
            let action = self.bucket.upload_part(key, name, number, upload);
            let answer = self
                .ask(http, "PUT", action.sign(SIGNED), None, content)
                .await?;
            let tag = answer.headers().get(header::ETAG);
            let tag = tag.and_then(|tag| tag.to_str().ok());
            tags.push(tag.ok_or(ServiceFailure::ServiceUnreadable)?.to_owned());
        }
        let tags = tags.iter().map(String::as_str);
        let end = self
            .bucket
            .complete_multipart_upload(key, name, upload, tags);
        let address = end.sign(SIGNED);
        let body = end.body().map_err(|_| ServiceFailure::ServiceUnreadable)?;
        let answer = self
            .ask(http, "POST", address, None, body.into_bytes())
            .await?;
        // It may fail after it said that it was going well.
        CompleteMultipartUploadResponse::parse(&text(answer)?)
            .map_err(|_| ServiceFailure::ServiceUnreadable)?;
        Ok(())
    }

    async fn listed(&self, http: &Http, name: &str) -> Answer<Option<Vec<Listed>>> {
        let Some(read) = self.get(http, &format!("{name}.json"), None).await? else {
            return Ok(None);
        };
        let files: Vec<Listed> =
            serde_json::from_slice(&read).map_err(|_| ServiceFailure::ServiceUnreadable)?;
        // Nothing is written out of the folder of the backup.
        let inside = |file: &Listed| {
            (file.path.components()).all(|part| matches!(part, Component::Normal(_)))
        };
        if !files.iter().all(inside) {
            return Err(ServiceFailure::ServiceUnreadable.into());
        }
        Ok(Some(files))
    }

    /// Brings a whole backup to a folder that does not exist yet. Returns `false` if it is not
    /// there.
    pub async fn fetch(&self, http: &Http, name: &str, folder: &Path) -> Answer<bool> {
        let Some(files) = self.listed(http, name).await? else {
            return Ok(false);
        };
        let partial = folder.with_extension("partial");
        if partial.exists() {
            fs::remove_dir_all(&partial)?;
        }
        super::make_folder(&partial)?;
        for file in files {
            let to = partial.join(&file.path);
            if let Some(parent) = to.parent() {
                super::make_folder(parent)?;
            }
            let there = format!("{name}/{}", file.path.display());
            let mut to = File::create(to)?;
            let mut done = 0;
            while done < file.size {
                let last = (done + PART).min(file.size) - 1;
                let part = self.get(http, &there, Some((done, last))).await?;
                let part = part.ok_or(ServiceFailure::ServiceUnreadable)?;
                if part.len() as u64 != last + 1 - done {
                    return Err(ServiceFailure::ServiceUnreadable.into());
                }
                to.write_all(&part)?;
                done = last + 1;
            }
        }
        fs::rename(partial, folder)?;
        Ok(true)
    }

    /// Deletes a backup there. Can be done again until it is over: the list goes last.
    pub async fn erase(&self, http: &Http, name: &str) -> Answer<()> {
        for file in self.listed(http, name).await?.unwrap_or_default() {
            let there = format!("{name}/{}", file.path.display());
            self.delete(http, &there).await?;
        }
        self.delete(http, &format!("{name}.json")).await
    }

    /// The whole backups whose name starts with this, by their ids.
    pub async fn all(&self, http: &Http, start: &str) -> Answer<Vec<Uuid>> {
        let (mut all, mut next) = (Vec::new(), None);
        loop {
            let mut action = self.bucket.list_objects_v2(Some(&self.credentials));
            action.with_prefix(start);
            action.with_delimiter("/");
            if let Some(next) = next.take() {
                action.with_continuation_token(next);
            }
            let answer = self
                .ask(http, "GET", action.sign(SIGNED), None, Vec::new())
                .await?;
            let found = ListObjectsV2::parse_response(&text(answer)?)
                .map_err(|_| ServiceFailure::ServiceUnreadable)?;
            let ids = found.contents.iter().filter_map(|object| {
                let name = object.key.strip_prefix(start)?.strip_suffix(".json")?;
                name.parse::<Uuid>().ok()
            });
            all.extend(ids);
            next = found.next_continuation_token;
            if next.is_none() {
                return Ok(all);
            }
        }
    }
}

fn text(answer: Response<Vec<u8>>) -> std::result::Result<String, ServiceFailure> {
    String::from_utf8(answer.into_body()).map_err(|_| ServiceFailure::ServiceUnreadable)
}

/// Every file of a folder, by its path from there.
fn list(folder: &Path, under: &Path, files: &mut Vec<Listed>) -> std::io::Result<()> {
    for entry in fs::read_dir(folder.join(under))? {
        let entry = entry?;
        let path = under.join(entry.file_name());
        let known = entry.metadata()?;
        if known.is_dir() {
            list(folder, &path, files)?;
        } else {
            files.push(Listed {
                path,
                size: known.len(),
            });
        }
    }
    Ok(())
}

/// The one that is linked.
#[derive(sqlx::FromRow)]
pub(super) struct Row {
    pub id: Uuid,
    pub place_id: Uuid,
    pub address: String,
    pub bucket: String,
    pub region: String,
    pub key_id: String,
    pub secret: Vec<u8>,
    #[sqlx(json(nullable))]
    pub failure: Option<StorageFailure>,
}

pub(super) async fn row(db: &Db) -> Result<Option<Row>> {
    let query = "SELECT id, place_id, address, bucket, region, key_id, secret, failure
                 FROM system.backup_storage";
    Ok(sqlx::query_as(query).fetch_optional(db.system()).await?)
}

impl Row {
    pub fn login(&self, db: &Db) -> Result<StorageLogin> {
        let secret = db.secret_key()?.decrypt(self.id, &self.secret)?;
        Ok(StorageLogin {
            address: Url::parse(&self.address)
                .map_err(|_| Error::Internal("unreadable address of the storage".to_owned()))?,
            bucket: self.bucket.clone(),
            region: self.region.clone(),
            key_id: self.key_id.clone(),
            secret: Secret::stored(secret),
        })
    }
}

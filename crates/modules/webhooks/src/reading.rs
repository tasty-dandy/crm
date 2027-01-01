//! How a contract comes to the CRM: its file, then those that it leads to.

use std::time::Duration;

use crm_kernel::services::{Caller, ServiceFailure, Url};
use crm_kernel::{Context, Error, Result};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::contract::{self, Source, Stop};
use crate::{Contract, Reason, document};

/// Bytes of a contract, with all its files.
pub const MAX_SIZE: usize = 1024 * 1024;
const MAX_FILES: usize = 20;
/// For all of them together: someone waits.
const MAX_TIME: Duration = Duration::from_secs(20);

/// A file of a contract, as it was read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookFile")]
pub struct File {
    /// `null` for the one that someone gave.
    pub address: Option<String>,
    pub text: String,
}

/// An address that someone types. Any password in it would be told to everyone who sees
/// the service.
pub fn address(caller: &Caller, typed: &str) -> Result<Url> {
    let refused = || Error::invalid(Reason::ContractAddress).on("url");
    let mut url = Url::parse(typed.trim()).map_err(|_| refused())?;
    let hidden = !url.username().is_empty() || url.password().is_some();
    if hidden || url.as_str().len() > 2000 || !caller.allows(&url) {
        return Err(refused());
    }
    url.set_fragment(None);
    Ok(url)
}

/// Reads the contract that is published at this address. Nothing is kept of it.
pub async fn fetch(ctx: &Context, caller: &Caller, address: &Url) -> Result<(Vec<File>, Contract)> {
    let first = async || {
        // What is next to it is next to where it really is.
        let (place, text) = get(ctx, caller, address, MAX_SIZE).await?;
        let file = File {
            address: Some(place.into()),
            text,
        };
        complete(ctx, caller, vec![file]).await
    };
    let read = tokio::time::timeout(MAX_TIME, first());
    let read = read.await.unwrap_or_else(|_| Err(silent()));
    read.map_err(|error| error.on("url"))
}

/// The same for a file that someone gives.
pub async fn given(ctx: &Context, caller: &Caller, text: String) -> Result<(Vec<File>, Contract)> {
    let file = File {
        address: None,
        text,
    };
    let read = tokio::time::timeout(MAX_TIME, complete(ctx, caller, vec![file]));
    let read = read.await.unwrap_or_else(|_| Err(silent()));
    read.map_err(|error| error.on("file"))
}

fn silent() -> Error {
    Error::invalid(Reason::ContractSilent)
}

/// With the files that it leads to, one after the other.
async fn complete(
    ctx: &Context,
    caller: &Caller,
    mut files: Vec<File>,
) -> Result<(Vec<File>, Contract)> {
    loop {
        let (back, told) = told(files).await?;
        files = back;
        let missing = match told {
            Ok(contract) => return Ok((files, contract)),
            Err(Stop::Refused(reason)) => return Err(Error::invalid(reason)),
            Err(Stop::Missing(address)) => address,
        };
        if files.len() >= MAX_FILES {
            return Err(Error::invalid(Reason::ContractTooScattered {
                max: MAX_FILES,
            }));
        }
        let left = MAX_SIZE.saturating_sub(size(&files));
        // Known under the name that leads to it, wherever it really is.
        let (_, text) = get(ctx, caller, &missing, left).await?;
        files.push(File {
            address: Some(missing.into()),
            text,
        });
    }
}

/// What files that were read before say. They are the same, or someone changed them.
pub async fn again(files: Vec<File>) -> Result<(Vec<File>, Contract)> {
    let (files, told) = told(files).await?;
    match told {
        Ok(contract) => Ok((files, contract)),
        Err(Stop::Refused(reason)) => Err(Error::invalid(reason)),
        Err(Stop::Missing(address)) => Err(Error::invalid(Reason::ContractPartMissing {
            part: address.into(),
        })),
    }
}

/// The same files, ready to compare messages with them.
pub async fn sources(files: Vec<File>) -> Result<Vec<Source>> {
    let read = move || files.iter().map(source).collect();
    let read: std::result::Result<Vec<Source>, Stop> = (tokio::task::spawn_blocking(read).await)
        .map_err(|error| Error::Internal(error.to_string()))?;
    read.map_err(|stop| Error::Internal(format!("a contract that was read before: {stop:?}")))
}

/// Apart: a big one takes a while, and everyone else would wait.
async fn told(files: Vec<File>) -> Result<(Vec<File>, std::result::Result<Contract, Stop>)> {
    if size(&files) > MAX_SIZE || files.len() > MAX_FILES {
        return Err(too_large());
    }
    let read = tokio::task::spawn_blocking(move || {
        let sources: std::result::Result<Vec<Source>, Stop> = files.iter().map(source).collect();
        let told = sources.and_then(|sources| contract::read(&sources));
        (files, told)
    });
    read.await
        .map_err(|error| Error::Internal(error.to_string()))
}

fn source(file: &File) -> std::result::Result<Source, Stop> {
    let address = file.address.as_deref().map(Url::parse).transpose();
    Ok(Source {
        address: address.map_err(|_| Reason::ContractAddress)?,
        content: document::read(&file.text)?,
    })
}

fn size(files: &[File]) -> usize {
    files.iter().map(|file| file.text.len()).sum()
}

fn too_large() -> Error {
    Error::invalid(Reason::ContractTooLarge { max: MAX_SIZE })
}

async fn get(ctx: &Context, caller: &Caller, url: &Url, max: usize) -> Result<(Url, String)> {
    let (place, bytes) = (caller.read(ctx, url.clone(), max).await).map_err(refusal)?;
    let unreadable = Reason::ContractUnreadable {
        line: None,
        column: None,
    };
    let text = String::from_utf8(bytes).map_err(|_| Error::invalid(unreadable))?;
    Ok((place, text))
}

fn refusal(failure: ServiceFailure) -> Error {
    Error::invalid(match failure {
        ServiceFailure::ServiceNotPublic => Reason::ContractNotPublic,
        ServiceFailure::ServiceTooLarge => Reason::ContractTooLarge { max: MAX_SIZE },
        ServiceFailure::ServiceKeyRefused => Reason::ContractRefused { status: 403 },
        ServiceFailure::ServiceRefuses { status } => Reason::ContractRefused { status },
        // This one says it well already.
        ServiceFailure::ServiceTooManyCalls => return Error::invalid(failure),
        _ => Reason::ContractSilent,
    })
}

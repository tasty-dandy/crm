//! What another program sends, from the address to the event. Nobody is known here, and
//! everything is hostile until it proves where it comes from.
//!
//! - In order: how much at a time, whose address it is, the proof, on the bytes as they
//!   came, then only what they say. See `gate` and `proof`.
//! - Whoever proves nothing gets the same answer in the same time, whatever is wrong. The
//!   administrators see the reason, without anything of the message.
//! - A message that proves its origin is kept, even if it is not as its contract says: it
//!   is then in error, and its sender does not send it again and again for nothing.
//! - What a message is about is worked out afterwards, by the kernel: it runs a script of
//!   the tenant, and its sender does not wait for it.
//! - Nothing here is logged but failures of the CRM itself: neither an address, nor a
//!   header, nor a body.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Extension, Json, Router};
use chrono::Utc;
use crm_kernel::auth::ClientAddress;
use crm_kernel::events::{
    self, Checked, Former, Identifying, IncomingError, Judged, Known, Message,
};
use crm_kernel::receivers::{self, Receiver};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx};
use crm_openapi::document::{self, Node};
use crm_openapi::reading;
use futures_util::StreamExt;
use serde_json::json;
use uuid::Uuid;

use crate::gate::{Gate, Sender};
use crate::retention::{self, Judging};
use crate::store::{self, MethodSource, Service, Version};
use crate::versions::{self, Found, Policy, Ready, Said, Way};
use crate::{Refusal, proof};

/// Of a message. Scripts read no more either.
pub const MAX_BODY: usize = 1024 * 1024;
/// Longest time that a message takes to come.
const MAX_READING: Duration = Duration::from_secs(10);
/// Those that prove nothing are answered at the end of one of these, whatever it took.
const STEP: Duration = Duration::from_millis(250);
/// When to try again, if the CRM cannot keep anything for now.
const LATER: Duration = Duration::from_secs(30);
/// Of a name of method that the contract does not have, as it is told.
pub const MAX_METHOD: usize = 200;
/// Bytes of the contracts that are kept ready.
const MAX_READY: usize = 8 * 1024 * 1024;

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/{token}", post(receive))
        .layer(Extension(Arc::new(Desk::new())))
}

struct Desk {
    gate: Gate,
    contracts: Mutex<VecDeque<Kept>>,
}

/// A contract that was just read. What one id leads to never changes.
struct Kept {
    tenant: Uuid,
    contract: Uuid,
    size: usize,
    ready: Arc<Ready>,
}

impl Desk {
    fn new() -> Self {
        Self {
            gate: Gate::new(),
            contracts: Mutex::default(),
        }
    }

    async fn contract(&self, tx: &mut TenantTx, id: Uuid) -> Result<Arc<Ready>> {
        let tenant = tx.tenant_id();
        {
            let mut kept = self.contracts.lock().expect("never poisoned");
            let same = |one: &Kept| (one.tenant, one.contract) == (tenant, id);
            if let Some(found) = kept.iter().position(same).and_then(|at| kept.remove(at)) {
                let ready = found.ready.clone();
                // The last one used goes last.
                kept.push_back(found);
                return Ok(ready);
            }
        }
        let files = store::contract(tx, id).await?.files.0;
        let size = files.iter().map(|file| file.text.len()).sum();
        let ready = Arc::new(Ready::new(reading::sources(files).await?));
        let mut kept = self.contracts.lock().expect("never poisoned");
        kept.push_back(Kept {
            tenant,
            contract: id,
            size,
            ready: ready.clone(),
        });
        while kept.iter().map(|one| one.size).sum::<usize>() > MAX_READY {
            kept.pop_front();
        }
        Ok(ready)
    }
}

/// What whoever sends is told.
enum Answer {
    Kept(Uuid),
    /// Nothing is said of what is wrong.
    Unknown,
    /// Said to a sender that proved who it is, or that could tell by itself.
    Refused(Refusal),
    /// Too often, or too many refusals: when to try again.
    Wait(Duration),
    /// The message did not come whole.
    Broken,
    /// The CRM can keep nothing for now.
    Later,
}

impl IntoResponse for Answer {
    fn into_response(self) -> Response {
        let mut wait = None;
        let (status, code, reason) = match self {
            Self::Kept(id) => {
                return (StatusCode::OK, Json(json!({ "event_id": id }))).into_response();
            }
            Self::Unknown => (StatusCode::UNAUTHORIZED, "unauthorized", None),
            Self::Refused(Refusal::TooLarge) => {
                let reason = Some("message_too_large");
                (StatusCode::PAYLOAD_TOO_LARGE, "bad_request", reason)
            }
            Self::Refused(Refusal::NotExposed) => {
                let reason = Some("method_not_exposed");
                (StatusCode::UNPROCESSABLE_ENTITY, "invalid", reason)
            }
            Self::Refused(_) => {
                let reason = Some("message_unreadable");
                (StatusCode::BAD_REQUEST, "bad_request", reason)
            }
            Self::Broken => (StatusCode::REQUEST_TIMEOUT, "bad_request", None),
            Self::Wait(left) => {
                wait = Some(left);
                (StatusCode::TOO_MANY_REQUESTS, "too_many_attempts", None)
            }
            Self::Later => {
                wait = Some(LATER);
                (StatusCode::SERVICE_UNAVAILABLE, "unavailable", None)
            }
        };
        let error = match reason {
            Some(reason) => json!({ "code": code, "reason": reason }),
            None => json!({ "code": code }),
        };
        let mut response = (status, Json(json!({ "error": error }))).into_response();
        if let Some(wait) = wait {
            let seconds = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
            let headers = response.headers_mut();
            headers.insert(header::RETRY_AFTER, HeaderValue::from(seconds.max(1)));
        }
        response
    }
}

async fn receive(
    State(db): State<Db>,
    Extension(desk): Extension<Arc<Desk>>,
    client: Option<Extension<ClientAddress>>,
    axum::extract::Path(token): axum::extract::Path<String>,
    request: Request,
) -> Response {
    let start = Instant::now();
    let client = client.map_or(ClientAddress::UNKNOWN, |Extension(client)| client);
    // A real one is shorter.
    let token: String = token.chars().take(100).collect();
    let sender = (token, client.place());
    let answer = match answer(&db, &desk, &sender, request).await {
        Ok(answer) => answer,
        Err(Error::Unavailable) => Answer::Later,
        Err(error) => {
            // What a database says in detail has the row, and so the message.
            let why = match &error {
                Error::Database(error) => error.to_string(),
                other => other.to_string(),
            };
            tracing::error!(why, "a message received could not be kept");
            Answer::Later
        }
    };
    if matches!(answer, Answer::Unknown) {
        desk.gate.refused(sender, Instant::now());
        // The same time, whether something was looked for or not.
        let steps = start.elapsed().as_millis() / STEP.as_millis() + 1;
        let end = start + STEP * u32::try_from(steps).unwrap_or(u32::MAX);
        tokio::time::sleep_until(end.into()).await;
    }
    answer.into_response()
}

async fn answer(db: &Db, desk: &Desk, sender: &Sender, request: Request) -> Result<Answer> {
    if let Some(left) = desk.gate.closed(sender, Instant::now()) {
        return Ok(Answer::Wait(left));
    }
    let Some(reading) = desk.gate.reading(&sender.1).await else {
        return Ok(Answer::Later);
    };
    let (parts, body) = request.into_parts();
    let body = match read(&parts.headers, body).await {
        Ok(body) => Ok(body),
        Err(Answer::Refused(refusal)) => Err(refusal),
        Err(answer) => return Ok(answer),
    };
    let receiver = {
        let Some(_looking) = desk.gate.looking().await else {
            return Ok(Answer::Later);
        };
        receivers::find(db, &sender.0).await?
    };
    drop(reading);
    let body = match (body, &receiver) {
        (Ok(body), _) => body,
        // Said to anyone: they know how much they sent.
        (Err(refusal), receiver) => {
            if let Some(receiver) = receiver {
                receivers::note_refusal(db, receiver, refusal.key()).await?;
            }
            return Ok(Answer::Refused(refusal));
        }
    };
    let Some(receiver) = receiver else {
        return Ok(Answer::Unknown);
    };
    let place = desk.gate.keeping(receiver.tenant, receiver.service).await;
    let Some(_place) = place else {
        return Ok(Answer::Later);
    };
    let (refusal, answer) = match keep(db, desk, sender, &receiver, &parts.headers, body).await? {
        Done::Kept(id) => return Ok(Answer::Kept(id)),
        // Its settings are gone: nobody looks at it any more.
        Done::Gone => return Ok(Answer::Unknown),
        Done::TooMany(left) => (Refusal::TooMany, Answer::Wait(left)),
        Done::Refused(refusal) => match refusal {
            Refusal::Proof | Refusal::Time | Refusal::NoSecret => (refusal, Answer::Unknown),
            _ => (refusal, Answer::Refused(refusal)),
        },
    };
    receivers::note_refusal(db, &receiver, refusal.key()).await?;
    Ok(answer)
}

/// The bytes of a message, as they come. No more of them than there can be.
async fn read(headers: &HeaderMap, body: Body) -> std::result::Result<Vec<u8>, Answer> {
    let too_large = || Err(Answer::Refused(Refusal::TooLarge));
    let announced = headers.get(header::CONTENT_LENGTH);
    let announced = announced.and_then(|size| size.to_str().ok()?.parse::<u64>().ok());
    if announced.is_some_and(|size| size > MAX_BODY as u64) {
        return too_large();
    }
    let all = async {
        let mut stream = body.into_data_stream();
        let mut bytes = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|_| Answer::Broken)?;
            if bytes.len() + chunk.len() > MAX_BODY {
                return too_large();
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    };
    let read = tokio::time::timeout(MAX_READING, all).await;
    read.unwrap_or(Err(Answer::Broken))
}

enum Done {
    Kept(Uuid),
    Refused(Refusal),
    TooMany(Duration),
    Gone,
}

async fn keep(
    db: &Db,
    desk: &Desk,
    sender: &Sender,
    receiver: &Receiver,
    headers: &HeaderMap,
    body: Vec<u8>,
) -> Result<Done> {
    let mut tx = match receiver.begin(db).await {
        // The tenant is closed.
        Err(Error::NotFound) => return Ok(Done::Gone),
        begun => begun?,
    };
    let service = match store::service(&mut tx, receiver.service).await {
        Err(Error::NotFound) => return Ok(Done::Gone),
        found => found?,
    };
    let proof = &service.proof.0;
    let secret = receiver.proving.as_ref();
    let Some(secret) = secret.filter(|proving| proving.proof == proof.kind()) else {
        return Ok(Done::Refused(Refusal::NoSecret));
    };
    if let Err(refusal) = proof.check(&secret.secret, headers, &body, Utc::now()) {
        return Ok(Done::Refused(refusal));
    }
    if let Err(left) = (desk.gate).accepted(sender, receiver.service, Instant::now()) {
        return Ok(Done::TooMany(left));
    }
    let mut ways = Vec::with_capacity(service.versions.len());
    for version in &service.versions {
        let contract = desk.contract(&mut tx, version.contract_id).await?;
        ways.push(way(version, contract));
    }
    let header = |source, name: &str| match source {
        MethodSource::Header => proof::only(headers, name).map(str::to_owned),
        MethodSource::Field => None,
    };
    let told = Headers {
        method: header(service.method_source, &service.method_name),
        version: (service.version_source.zip(service.version_name.as_deref()))
            .and_then(|(source, name)| header(source, name)),
    };
    let asked = Asked::of(&service);
    let kept = Judging::of(receiver.service, &service);
    // Apart: a big one takes a while, and everyone else would wait.
    let found = tokio::task::spawn_blocking(move || {
        let text = String::from_utf8(body).ok()?;
        let (found, message) = asked.found(&ways, &text, told)?;
        let judged = match &found {
            Found::Kept { known, .. } => Some(judged(&kept, &ways, known.as_ref(), &message)),
            Found::NotExposed(_) => None,
        };
        Some((found, judged, text))
    });
    let found = (found.await).map_err(|error| Error::Internal(error.to_string()))?;
    let Some((found, judged, text)) = found else {
        return Ok(Done::Refused(Refusal::Unreadable));
    };
    let Found::Kept {
        known,
        version_from,
        error,
    } = found
    else {
        return Ok(Done::Refused(Refusal::NotExposed));
    };
    // Even in error: what is wrong in it may not be what identifies it.
    let identifying = known
        .as_ref()
        .and_then(|known| identifying(&service, known));
    let message = Message {
        service: receiver.service,
        sender: &service.sender,
        contract: &service.contract_key,
        known,
        version_from,
        error,
        identifying,
        judged,
        content: &text,
    };
    match events::receive(&mut tx, &message).await {
        Ok(id) => {
            tx.commit().await?;
            Ok(Done::Kept(id))
        }
        Err(error) if events::is_unreadable(&error) => Ok(Done::Refused(Refusal::Unreadable)),
        Err(error) => Err(error),
    }
}

/// What becomes of it later, with what it has about people.
fn judged(kept: &Judging, ways: &[Way], known: Option<&Known>, message: &Node) -> Judged {
    let way = |known: &Known| ways.iter().find(|way| way.name == known.version);
    let found = known.and_then(|known| {
        let (contract, marks) = (way(known)?.contract.told(), kept.marks(&known.version)?);
        retention::found(contract, &known.method, marks, kept.own(), message)
    });
    kept.judged(known.map(|known| known.version.as_str()), found)
}

/// How what it is about is worked out.
fn identifying(service: &Service, known: &Known) -> Option<Identifying> {
    let version = service.taken_one(Some(&known.version)).ok()?;
    version.identifiers.get(&known.method).cloned()
}

fn way(version: &Version, contract: Arc<Ready>) -> Way {
    Way {
        name: version.name.clone(),
        contract,
        exposed: version.exposed.0.clone(),
        removed: version.removed,
    }
}

/// What the headers of a message say of it, where its service says to look there.
struct Headers {
    method: Option<String>,
    version: Option<String>,
}

/// What a service says of its messages.
struct Asked {
    /// The field that says which method they are, unless a header does.
    method: Option<String>,
    /// The same for the version of the contract.
    version: Option<String>,
    policy: Policy,
}

impl Asked {
    fn of(service: &Service) -> Self {
        let field = |source, name: &String| (source == MethodSource::Field).then(|| name.clone());
        let version = service.version_source.zip(service.version_name.as_ref());
        Self {
            method: field(service.method_source, &service.method_name),
            version: version.and_then(|(source, name)| field(source, name)),
            policy: service.unknown_version,
        }
    }

    /// Which message it is, and what is wrong in it, with what it holds. `None` if it is
    /// not an object.
    fn found(&self, ways: &[Way], text: &str, told: Headers) -> Option<(Found, Node)> {
        let message = document::message(text)?;
        let Node::Map(members) = &message else {
            return None;
        };
        let text_of = |field: &String| match members.get(field) {
            Some(Node::Text(text)) => Some(text.clone()),
            _ => None,
        };
        let method = match &self.method {
            None => told.method,
            Some(field) => text_of(field),
        };
        let version = match self
            .version
            .as_ref()
            .map(|field| (field, members.get(field)))
        {
            // `"version": 2`
            Some((_, Some(Node::Number(number)))) => Some(number.to_string()),
            Some((field, _)) => text_of(field).or(told.version),
            None => told.version,
        };
        let own = self.method.iter().chain(&self.version).cloned();
        let said = Said {
            message: &message,
            method,
            version,
            own: own.collect(),
            policy: self.policy,
        };
        let found = versions::find(ways, said);
        Some((found, message))
    }
}

/// A message that someone tries with a version of the contract, with the settings that one
/// from outside would meet.
pub struct Rehearsal {
    id: Uuid,
    service: Service,
    version: Version,
    files: Vec<reading::File>,
}

/// What would become of it before any module has it.
pub enum Rehearsed {
    /// What the module would read, with the fields of the CRM. `None`: too big once
    /// written out.
    Ready(Option<String>),
    /// It would be kept, in error.
    Failed(IncomingError),
    /// It would be refused: neither JSON, nor an object.
    Unreadable,
    /// It is for another method.
    Other(String),
}

impl Rehearsal {
    pub async fn of(tx: &mut TenantTx, service: Uuid, version: &str) -> Result<Self> {
        let found = store::service(tx, service).await?;
        let version = found.taken_one(Some(version))?.clone();
        let files = store::contract(tx, version.contract_id).await?.files.0;
        Ok(Self {
            id: service,
            service: found,
            version,
            files,
        })
    }

    pub fn sender(&self) -> &str {
        &self.service.sender
    }

    /// The checks that a message from outside goes through, but for its proof. Nothing of
    /// it is kept, and nobody is told. No transaction is to be open meanwhile.
    pub async fn check(
        &self,
        db: &Db,
        ctx: &Context,
        method: &str,
        text: String,
    ) -> Result<Rehearsed> {
        let contract = Arc::new(Ready::new(reading::sources(self.files.clone()).await?));
        let service = &self.service;
        let ways = [way(&self.version, contract)];
        // It is tried with this version, whatever it says of it.
        let asked = Asked {
            version: None,
            ..Asked::of(service)
        };
        // Its headers are not typed: they would say so.
        let told = Headers {
            method: Some(method.to_owned()),
            version: None,
        };
        let field = asked.method.clone();
        let read = tokio::task::spawn_blocking(move || {
            let (found, _) = asked.found(&ways, &text, told)?;
            Some((found, text))
        });
        let read = (read.await).map_err(|error| Error::Internal(error.to_string()))?;
        let Some((found, text)) = read else {
            return Ok(Rehearsed::Unreadable);
        };
        let (known, error) = match found {
            Found::NotExposed(known) => return Ok(Rehearsed::Other(known.method)),
            Found::Kept {
                known: Some(known), ..
            } if field.is_some() && known.method != method => {
                return Ok(Rehearsed::Other(known.method));
            }
            Found::Kept { known, error, .. } => (known, error),
        };
        let message = Message {
            service: self.id,
            sender: &service.sender,
            contract: &service.contract_key,
            known,
            version_from: None,
            error,
            identifying: self.version.identifiers.get(method).cloned(),
            judged: None,
            content: &text,
        };
        match events::rehearse(db, ctx, &message).await {
            Ok(Ok(content)) => Ok(Rehearsed::Ready(content)),
            Ok(Err(error)) => Ok(Rehearsed::Failed(error)),
            Err(error) if events::is_unreadable(&error) => Ok(Rehearsed::Unreadable),
            Err(error) => Err(error),
        }
    }
}

/// A message that was in error, compared with the contracts and the settings of now. What
/// its headers said is not kept: the method and the version are then those that were found
/// when it came. It keeps its version too when nothing in it says another one, unless that
/// one was only chosen because nobody knew.
pub async fn check_again(db: &Db, ctx: &Context, message: &Former) -> Result<Option<Checked>> {
    let (service, files) = {
        let mut tx = db.begin(ctx, Permission::Admin).await?;
        let service = match store::service(&mut tx, message.service).await {
            Err(Error::NotFound) => return Ok(None),
            found => found?,
        };
        let mut files = Vec::with_capacity(service.versions.len());
        for version in &service.versions {
            files.push(store::contract(&mut tx, version.contract_id).await?.files.0);
        }
        (service, files)
    };
    let mut ways = Vec::with_capacity(files.len());
    for (version, files) in service.versions.iter().zip(files) {
        let contract = Arc::new(Ready::new(reading::sources(files).await?));
        ways.push(way(version, contract));
    }
    // Where nothing says to look for it any more, one that nobody knows says nothing.
    let is_known = |version: &String| {
        service.version_source.is_some() || ways.iter().any(|way| way.name == *version)
    };
    let told = Headers {
        method: message.method.clone(),
        version: message.version.clone().filter(is_known),
    };
    let (asked, text) = (Asked::of(&service), message.content.clone());
    let found = tokio::task::spawn_blocking(move || asked.found(&ways, &text, told));
    let found = (found.await).map_err(|error| Error::Internal(error.to_string()))?;
    let (found, _) =
        found.ok_or_else(|| Error::Internal("a message that was read before".to_owned()))?;
    let (known, version_from, error) = match found {
        Found::Kept {
            known,
            version_from,
            error,
        } => {
            // What was known of it is not what it says.
            let kept = known.as_ref().map(|known| &known.version) == message.version.as_ref();
            let from = if kept {
                message.version_from
            } else {
                version_from
            };
            (known, from, error)
        }
        // The contract has it, and the service does not take it any more.
        Found::NotExposed(known) => {
            let method = known.method.clone();
            let error = Some(IncomingError::NotExposed { method });
            (Some(known), None, error)
        }
    };
    let identifying = known
        .as_ref()
        .and_then(|known| identifying(&service, known));
    Ok(Some(Checked {
        known,
        version_from,
        error,
        identifying,
    }))
}

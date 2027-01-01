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
use crm_kernel::events::{self, Checked, Former, IncomingError, Known, Message};
use crm_kernel::receivers::{self, Receiver};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx};
use crm_openapi::document::{self, Node};
use crm_openapi::{Source, check, reading};
use futures_util::StreamExt;
use serde_json::json;
use uuid::Uuid;

use crate::gate::{Gate, Sender};
use crate::store::{self, MethodSource, Service, VERSION};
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
    contracts: Mutex<VecDeque<Ready>>,
}

/// A contract that was just read. What one id leads to never changes.
struct Ready {
    tenant: Uuid,
    contract: Uuid,
    size: usize,
    sources: Arc<Vec<Source>>,
}

impl Desk {
    fn new() -> Self {
        Self {
            gate: Gate::new(),
            contracts: Mutex::default(),
        }
    }

    async fn contract(&self, tx: &mut TenantTx, id: Uuid) -> Result<Arc<Vec<Source>>> {
        let tenant = tx.tenant_id();
        {
            let mut ready = self.contracts.lock().expect("never poisoned");
            let same = |one: &Ready| (one.tenant, one.contract) == (tenant, id);
            if let Some(found) = ready.iter().position(same).and_then(|at| ready.remove(at)) {
                let sources = found.sources.clone();
                // The last one used goes last.
                ready.push_back(found);
                return Ok(sources);
            }
        }
        let files = store::contract(tx, id).await?.files.0;
        let size = files.iter().map(|file| file.text.len()).sum();
        let sources = Arc::new(reading::sources(files).await?);
        let mut ready = self.contracts.lock().expect("never poisoned");
        ready.push_back(Ready {
            tenant,
            contract: id,
            size,
            sources: sources.clone(),
        });
        while ready.iter().map(|one| one.size).sum::<usize>() > MAX_READY {
            ready.pop_front();
        }
        Ok(sources)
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
    let contract = desk.contract(&mut tx, service.contract_id).await?;
    let header = match service.method_source {
        MethodSource::Header => proof::only(headers, &service.method_name).map(str::to_owned),
        MethodSource::Field => None,
    };
    let (Service { exposed, .. }, field) = (&service, service.method_name.clone());
    let (exposed, source) = (exposed.0.clone(), service.method_source);
    // Apart: a big one takes a while, and everyone else would wait.
    let compared = tokio::task::spawn_blocking(move || {
        let text = String::from_utf8(body).ok()?;
        let field = (source == MethodSource::Field).then_some(field.as_str());
        let (message, method) = opened(&text, field, header)?;
        Some((compared(&contract, &exposed, method, &message), text))
    });
    let compared = (compared.await).map_err(|error| Error::Internal(error.to_string()))?;
    let Some((compared, text)) = compared else {
        return Ok(Done::Refused(Refusal::Unreadable));
    };
    let Some((known, error)) = compared else {
        return Ok(Done::Refused(Refusal::NotExposed));
    };
    // Even in error: what is wrong in it may not be what identifies it.
    let identifying = (known.as_ref())
        .and_then(|known| service.identifiers.get(&known.method))
        .cloned();
    let message = Message {
        service: receiver.service,
        sender: &service.sender,
        contract: &service.contract_key,
        known,
        error,
        identifying,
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

/// What a message says, with the method that it is for. `field`: the one that tells the
/// method, unless a header does. `None` if it is not an object.
fn opened(
    text: &str,
    field: Option<&str>,
    header: Option<String>,
) -> Option<(Node, Option<String>)> {
    let message = document::message(text)?;
    let Node::Map(members) = &message else {
        return None;
    };
    let method = match field.map(|field| members.get(field)) {
        None => header,
        Some(Some(Node::Text(method))) => Some(method.clone()),
        Some(_) => None,
    };
    Some((message, method))
}

/// A message that someone tries, with the settings that one from outside would meet.
pub struct Rehearsal {
    id: Uuid,
    service: Service,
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
    pub async fn of(tx: &mut TenantTx, service: Uuid) -> Result<Self> {
        let found = store::service(tx, service).await?;
        let files = store::contract(tx, found.contract_id).await?.files.0;
        Ok(Self {
            id: service,
            service: found,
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
        let contract = reading::sources(self.files.clone()).await?;
        let service = &self.service;
        let field =
            (service.method_source == MethodSource::Field).then(|| service.method_name.clone());
        // Its header is not typed: it would say so.
        let (header, exposed) = (Some(method.to_owned()), service.exposed.0.clone());
        let read = tokio::task::spawn_blocking(move || {
            let (message, method) = opened(&text, field.as_deref(), header)?;
            let compared = compared(&contract, &exposed, method.clone(), &message);
            Some((compared, method, text))
        });
        let read = (read.await).map_err(|error| Error::Internal(error.to_string()))?;
        let Some((compared, found, text)) = read else {
            return Ok(Rehearsed::Unreadable);
        };
        let other = || Ok(Rehearsed::Other(found.unwrap_or_default()));
        let (known, error) = match compared {
            None => return other(),
            Some((Some(known), _)) if known.method != method => return other(),
            Some(compared) => compared,
        };
        let message = Message {
            service: self.id,
            sender: &service.sender,
            contract: &service.contract_key,
            known,
            error,
            identifying: service.identifiers.get(method).cloned(),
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

/// A message that was in error, compared with the contract and the settings of now. What its
/// headers said is not kept: the method is then the one that was found when it came.
pub async fn check_again(db: &Db, ctx: &Context, message: &Former) -> Result<Option<Checked>> {
    let Rehearsal { service, files, .. } = {
        let mut tx = db.begin(ctx, Permission::Admin).await?;
        match Rehearsal::of(&mut tx, message.service).await {
            Err(Error::NotFound) => return Ok(None),
            found => found?,
        }
    };
    let contract = reading::sources(files).await?;
    let field = (service.method_source == MethodSource::Field).then(|| service.method_name.clone());
    let (header, exposed) = (message.method.clone(), service.exposed.0.clone());
    let text = message.content.clone();
    let compared = tokio::task::spawn_blocking(move || {
        let (message, method) = opened(&text, field.as_deref(), header)?;
        let found = compared(&contract, &exposed, method.clone(), &message);
        // The contract has it, and the service does not take it any more.
        Some(found.unwrap_or_else(|| {
            let method = method.unwrap_or_default();
            let error = IncomingError::NotExposed {
                method: method.clone(),
            };
            let version = VERSION.to_owned();
            (Some(Known { version, method }), Some(error))
        }))
    });
    let compared = (compared.await).map_err(|error| Error::Internal(error.to_string()))?;
    let (known, error) =
        compared.ok_or_else(|| Error::Internal("a message that was read before".to_owned()))?;
    let identifying = (known.as_ref())
        .and_then(|known| service.identifiers.get(&known.method))
        .cloned();
    Ok(Some(Checked {
        known,
        error,
        identifying,
    }))
}

/// Which message it is, and what is wrong in it. `None` for one that nobody exposed.
fn compared(
    contract: &[Source],
    exposed: &[String],
    method: Option<String>,
    message: &Node,
) -> Option<(Option<Known>, Option<IncomingError>)> {
    let Some(method) = method.filter(|method| !method.is_empty()) else {
        return Some((None, Some(IncomingError::MethodMissing)));
    };
    if !check::has(contract, &method) {
        let method = method.chars().take(MAX_METHOD).collect();
        return Some((None, Some(IncomingError::MethodUnknown { method })));
    }
    if !exposed.contains(&method) {
        return None;
    }
    let error = match check::faults(contract, &method, message) {
        Ok(faults) if faults.is_empty() => None,
        Ok(faults) => Some(IncomingError::OffContract { faults }),
        Err(check::Unchecked) => Some(IncomingError::Unchecked),
    };
    let version = VERSION.to_owned();
    Some((Some(Known { version, method }), error))
}

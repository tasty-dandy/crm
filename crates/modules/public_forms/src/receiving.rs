//! What anyone can do with an address that ends with the token of a form: read its questions,
//! and answer them. Nobody is known here, and everything is hostile.
//!
//! - An answer is kept as a message that comes from outside, then the record is looked for:
//!   see `depositing`. Whoever answers gets the same words whether it was there or not, and
//!   no later: nothing is looked for while they wait.
//! - A page carries a seal with the time that it was given. It is sent once, not too fast,
//!   and for some days. A robot gets the same thanks as a person: it learns nothing. It is
//!   only counted.
//! - Nothing here is logged but failures of the CRM itself: neither an address, nor an
//!   answer.

use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Json, Router};
use chrono::Utc;
use crm_kernel::auth::ClientAddress;
use crm_kernel::culture::{self, Labels, Language};
use crm_kernel::events::{self, Judged, Keeping, Known, Message, MessageEnd, Personal};
use crm_kernel::receivers::{self, Receiver};
use crm_kernel::{Db, Error, Result, TenantTx};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use ts_rs::TS;
use uuid::Uuid;

use crate::answers::{self, Faults};
use crate::asking::{self, Asked, Record};
use crate::depositing::Deposited;
use crate::form::{Consent, Form};
use crate::gate::{Gate, Pace, SLOW};
use crate::store;

/// Of all the answers.
pub const MAX_BODY: usize = 256 * 1024;
/// Longest time that they take to come.
const MAX_READING: Duration = Duration::from_secs(10);
/// Everything is answered at the end of one of these, whatever it took.
const STEP: Duration = Duration::from_millis(250);
/// When to try again, if the CRM cannot keep anything for now.
const LATER: Duration = Duration::from_secs(30);
/// Nobody answers faster. The page waits for it before it sends.
pub const FASTEST: Duration = Duration::from_secs(2);
/// How long a page can be sent, in days. Asked for again, it goes on with its answers.
pub const MAX_AGE: i64 = 7;
/// Of the address of a page, and of the words of a campaign.
const MAX_PAGE: usize = 500;
const MAX_CAMPAIGN: usize = 200;
/// What is noted of those that are not let in.
pub const ROBOT: &str = "robot";
pub const TOO_MANY: &str = "too_many";

/// The version and the method of every deposit: what a form asks changes, not what becomes
/// of its answers.
pub const KNOWN: &str = "1";
pub const METHOD: &str = "submitted";
const CONTRACT: &str = "public-form";

/// One for the whole program: the page that is served counts with the rest.
static GATE: LazyLock<Arc<Gate>> = LazyLock::new(|| Arc::new(Gate::new()));

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/{token}", get(read).post(receive))
        .layer(Extension(GATE.clone()))
}

/// What whoever opens the address of a form gets: nothing else than what it asks.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PublicForm {
    pub labels: Labels,
    /// The first one is that of whoever made it: what is not translated is in this one.
    pub languages: Vec<Language>,
    /// While it is closed, only this is told.
    pub open: bool,
    pub closed: Option<Labels>,
    pub questions: Vec<Asked>,
    pub consent: Option<Consent>,
    pub thanks: Option<Labels>,
    /// Where to go once it is sent.
    pub page: Option<String>,
    /// Whether what says where the visitor comes from is kept.
    pub campaign: bool,
    /// To send back with the answers. `None` for someone who only looks at it.
    pub seal: Option<String>,
    /// How long to wait before sending, in milliseconds.
    #[ts(type = "number")]
    pub wait: u64,
}

impl PublicForm {
    /// Of a form as it is set, for whoever looks at it before it is open.
    pub async fn of(tx: &mut TenantTx, form: &Form, open: bool) -> Result<Self> {
        let reference = culture::reference(tx).await?.language();
        let mut languages = vec![reference];
        languages.extend(form.languages.iter().filter(|one| **one != reference));
        let mut public = Self {
            labels: form.labels.clone(),
            languages,
            open,
            closed: form.closed.clone(),
            questions: Vec::new(),
            consent: None,
            thanks: None,
            page: None,
            campaign: false,
            seal: None,
            wait: 0,
        };
        if open {
            let record = Record::find(tx, &form.object).await?;
            let record = record.ok_or_else(asking::gone)?;
            public.questions = asking::questions(tx, &record, form).await?;
            public.closed = None;
            public.consent.clone_from(&form.consent);
            public.thanks.clone_from(&form.thanks);
            public.page.clone_from(&form.page);
            public.campaign = form.campaign;
        }
        Ok(public)
    }
}

/// What is sent.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct PublicAnswers {
    seal: String,
    /// By the key of each question.
    #[ts(type = "Record<string, unknown>")]
    answers: Map<String, Value>,
    /// The language that it was read in.
    language: Language,
    #[serde(default)]
    consent: bool,
    /// The page where the form is, or that led to it.
    #[serde(default)]
    page: Option<String>,
    /// `source`, `medium` and `campaign`.
    #[serde(default)]
    campaign: Vec<Option<String>>,
    /// Hidden from people: only a robot fills it in.
    #[serde(default)]
    fax: String,
}

/// What a page is sealed with.
#[derive(Debug, Serialize, Deserialize)]
struct Seal {
    id: Uuid,
    /// In milliseconds.
    at: i64,
}

enum Answer {
    Form(Box<PublicForm>),
    /// Kept, or not: nobody is told.
    Thanks,
    /// What is wrong with the answers, each with its question. `consent` is not one.
    Wrong(Faults),
    /// There is no such address.
    Unknown,
    Closed,
    /// The page is too old. Asked for again, it can be sent.
    Expired,
    TooLarge,
    Unreadable,
    Broken,
    Wait(Duration),
    Later,
}

impl IntoResponse for Answer {
    fn into_response(self) -> Response {
        let mut wait = None;
        let (status, code) = match self {
            Self::Form(form) => return Json(form).into_response(),
            Self::Thanks => return Json(json!({ "sent": true })).into_response(),
            Self::Wrong(fields) => {
                let error = json!({ "error": { "code": "invalid", "fields": fields } });
                return (StatusCode::UNPROCESSABLE_ENTITY, Json(error)).into_response();
            }
            Self::Unknown => (StatusCode::NOT_FOUND, "not_found"),
            Self::Closed => (StatusCode::CONFLICT, "closed"),
            Self::Expired => (StatusCode::CONFLICT, "expired"),
            Self::TooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "too_large"),
            Self::Unreadable => (StatusCode::BAD_REQUEST, "bad_request"),
            Self::Broken => (StatusCode::REQUEST_TIMEOUT, "bad_request"),
            Self::Wait(left) => {
                wait = Some(left);
                (StatusCode::TOO_MANY_REQUESTS, "too_many_attempts")
            }
            Self::Later => {
                wait = Some(LATER);
                (StatusCode::SERVICE_UNAVAILABLE, "unavailable")
            }
        };
        let error = Json(json!({ "error": { "code": code } }));
        let mut response = (status, error).into_response();
        if let Some(wait) = wait {
            let seconds = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
            let headers = response.headers_mut();
            headers.insert(header::RETRY_AFTER, HeaderValue::from(seconds.max(1)));
        }
        response
    }
}

fn place(client: Option<Extension<ClientAddress>>) -> String {
    let client = client.map_or(ClientAddress::UNKNOWN, |Extension(client)| client);
    client.place()
}

/// A real one is shorter.
fn bounded(token: &str) -> String {
    token.chars().take(100).collect()
}

/// The same time for everyone, whatever was looked for.
async fn answered(start: Instant, answer: Result<Answer>) -> Response {
    let answer = match answer {
        Ok(answer) => answer,
        Err(Error::Unavailable) => Answer::Later,
        Err(error) => {
            // What a database says in detail has the row, and so the answers.
            let why = match &error {
                Error::Database(error) => error.to_string(),
                other => other.to_string(),
            };
            tracing::error!(why, "a public form could not be answered");
            Answer::Later
        }
    };
    let steps = start.elapsed().as_millis() / STEP.as_millis() + 1;
    let end = start + STEP * u32::try_from(steps).unwrap_or(u32::MAX);
    tokio::time::sleep_until(end.into()).await;
    let mut response = answer.into_response();
    let kept = HeaderValue::from_static("no-store");
    response.headers_mut().insert(header::CACHE_CONTROL, kept);
    response
}

/// A form and the database of its tenant. `None` if the address leads nowhere.
async fn open(db: &Db, token: &str) -> Result<Option<(Receiver, TenantTx, Form)>> {
    let Some(receiver) = receivers::find(db, token).await? else {
        return Ok(None);
    };
    let mut tx = match receiver.begin(db).await {
        // The tenant is closed.
        Err(Error::NotFound) => return Ok(None),
        begun => begun?,
    };
    // The address of something else that receives is not one of a form.
    match store::find(&mut tx, receiver.service).await {
        Err(Error::NotFound) => Ok(None),
        found => Ok(Some((receiver, tx, found?))),
    }
}

async fn read(
    State(db): State<Db>,
    Extension(gate): Extension<Arc<Gate>>,
    client: Option<Extension<ClientAddress>>,
    Path(token): Path<String>,
) -> Response {
    let start = Instant::now();
    let answer = form(&db, &gate, &bounded(&token), &place(client)).await;
    answered(start, answer).await
}

async fn form(db: &Db, gate: &Gate, token: &str, place: &str) -> Result<Answer> {
    if let Err(left) = gate.page(place, Instant::now()) {
        return Ok(Answer::Wait(left));
    }
    let Some(_entered) = gate.enter(place).await else {
        return Ok(Answer::Later);
    };
    let Some((receiver, mut tx, form)) = open(db, token).await? else {
        return Ok(Answer::Unknown);
    };
    let open = store::opening(&mut tx, form.id).await?.open;
    let mut public = PublicForm::of(&mut tx, &form, open).await?;
    if open {
        let seal = Seal {
            id: Uuid::now_v7(),
            at: Utc::now().timestamp_millis(),
        };
        let seal = serde_json::to_string(&seal)?;
        public.seal = Some(db.seal(receiver.service, &seal)?);
        public.wait = u64::try_from(FASTEST.as_millis()).unwrap_or(u64::MAX);
    }
    Ok(Answer::Form(Box::new(public)))
}

/// The sites that can show the page of a form, when its address leads to one that is there.
/// For what serves this page, before anything of it is read.
pub async fn sites(db: &Db, client: ClientAddress, token: &str) -> Vec<String> {
    let found = async {
        let place = client.place();
        GATE.page(&place, Instant::now()).ok()?;
        let _entered = GATE.enter(&place).await?;
        let (_, mut tx, form) = open(db, &bounded(token)).await.ok()??;
        store::opening(&mut tx, form.id).await.ok()
    };
    found.await.map(|opening| opening.sites).unwrap_or_default()
}

async fn receive(
    State(db): State<Db>,
    Extension(gate): Extension<Arc<Gate>>,
    client: Option<Extension<ClientAddress>>,
    Path(token): Path<String>,
    request: Request,
) -> Response {
    let (token, place) = (bounded(&token), place(client));
    let pace = gate.sent(&token, &place, Instant::now());
    if pace == Pace::Slow {
        tokio::time::sleep(SLOW).await;
    }
    let start = Instant::now();
    let answer = answer(&db, &gate, (&token, &place), pace, request).await;
    answered(start, answer).await
}

async fn answer(
    db: &Db,
    gate: &Gate,
    (token, place): (&str, &str),
    pace: Pace,
    request: Request,
) -> Result<Answer> {
    if let Pace::Closed(left) = pace {
        if let Some(_entered) = gate.enter(place).await
            && let Some(receiver) = receivers::find(db, token).await?
        {
            receivers::note_refusal(db, &receiver, TOO_MANY).await?;
        }
        return Ok(Answer::Wait(left));
    }
    let Some(_entered) = gate.enter(place).await else {
        return Ok(Answer::Later);
    };
    let (parts, body) = request.into_parts();
    let body = match whole(&parts.headers, body).await {
        Ok(body) => body,
        Err(answer) => return Ok(answer),
    };
    let Ok(sent) = serde_json::from_slice::<PublicAnswers>(&body) else {
        return Ok(Answer::Unreadable);
    };
    let Some((receiver, mut tx, form)) = open(db, token).await? else {
        return Ok(Answer::Unknown);
    };
    let Some(_turn) = gate.turn(form.id).await else {
        return Ok(Answer::Later);
    };
    if !store::opening(&mut tx, form.id).await?.open {
        return Ok(Answer::Closed);
    }
    let seal =
        (db.unseal(form.id, &sent.seal)?).and_then(|seal| serde_json::from_str::<Seal>(&seal).ok());
    let age = |seal: &Seal| Utc::now().timestamp_millis().saturating_sub(seal.at);
    let fastest = i64::try_from(FASTEST.as_millis()).unwrap_or(i64::MAX);
    let seal = seal.filter(|seal| age(seal) >= fastest && sent.fax.trim().is_empty());
    let Some(seal) = seal else {
        drop(tx);
        receivers::note_refusal(db, &receiver, ROBOT).await?;
        return Ok(Answer::Thanks);
    };
    if age(&seal) > MAX_AGE * 24 * 3600 * 1000 {
        return Ok(Answer::Expired);
    }
    if let Err(left) = gate.form(form.id, Instant::now()) {
        drop(tx);
        receivers::note_refusal(db, &receiver, TOO_MANY).await?;
        return Ok(Answer::Wait(left));
    }
    let answer = keep(&mut tx, &form, seal.id, sent).await?;
    if matches!(answer, Answer::Thanks) {
        tx.commit().await?;
    }
    Ok(answer)
}

async fn keep(tx: &mut TenantTx, form: &Form, page: Uuid, sent: PublicAnswers) -> Result<Answer> {
    let record = Record::find(tx, &form.object).await?;
    let record = record.ok_or_else(asking::gone)?;
    let (answers, mut faults) = match answers::of_form(tx, &record, form, &sent.answers).await? {
        Ok(answers) => (answers, Faults::new()),
        Err(faults) => (Map::new(), faults),
    };
    let reference = culture::reference(tx).await?.language();
    let consent = match &form.consent {
        Some(consent) if sent.consent => {
            let text = consent.text.get(sent.language);
            // As it was read.
            text.or_else(|| consent.text.get(reference))
                .map(str::to_owned)
        }
        Some(consent) if consent.required => {
            let missing = Error::invalid(crm_kernel::Reason::Required).told();
            faults.insert("consent".to_owned(), missing);
            None
        }
        _ => None,
    };
    if !faults.is_empty() {
        return Ok(Answer::Wrong(faults));
    }
    let first =
        sqlx::query("INSERT INTO public_forms.pages (id) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(page)
            .execute(tx.conn())
            .await?;
    // Sent twice, by someone who clicks twice or who was not answered: it is there already.
    if first.rows_affected() == 0 {
        return Ok(Answer::Thanks);
    }
    let campaign = sent
        .campaign
        .into_iter()
        .map(|word| plain(word, MAX_CAMPAIGN));
    let deposited = Deposited {
        answers,
        language: sent.language,
        page: plain(sent.page, MAX_PAGE).and_then(|page| page_told(&page)),
        version: form.version,
        consent,
        campaign: match form.campaign {
            true => campaign.take(asking::CAMPAIGN.len()).collect(),
            false => Vec::new(),
        },
    };
    let keeping = keeping(tx).await?;
    let message = Message {
        service: form.id,
        sender: &sender(&form.labels, reference),
        contract: CONTRACT,
        known: Some(known()),
        version_from: None,
        error: None,
        identifying: None,
        judged: Some(Judged {
            rule: rule(keeping),
            keeping,
            personal: Some(Personal::whole()),
        }),
        content: &serde_json::to_string(&deposited)?,
    };
    match events::receive(tx, &message).await {
        Ok(_) => Ok(Answer::Thanks),
        Err(error) if events::is_unreadable(&error) => Ok(Answer::Unreadable),
        Err(error) => Err(error),
    }
}

pub fn known() -> Known {
    Known {
        version: KNOWN.to_owned(),
        method: METHOD.to_owned(),
    }
}

/// How the journal names a form, in the language of the company.
fn sender(labels: &Labels, language: Language) -> String {
    let name = labels.get(language).unwrap_or_default();
    match language {
        Language::Fr => format!("Formulaire « {name} »"),
        Language::En => format!("Form “{name}”"),
        Language::Es => format!("Formulario «{name}»"),
        Language::De => format!("Formular „{name}“"),
        Language::It => format!("Modulo «{name}»"),
    }
}

/// How long the answers are kept as they came: as the messages that come from elsewhere.
pub async fn keeping(tx: &mut TenantTx) -> Result<Keeping> {
    Ok(Keeping {
        days: crm_webhooks::usual_days(tx).await?,
        action: MessageEnd::Anonymise,
    })
}

pub fn rule(keeping: Keeping) -> String {
    format!("form-{}", keeping.days)
}

/// Some words that nobody checked: on one line, and no more than this.
fn plain(text: Option<String>, max: usize) -> Option<String> {
    let text: String = text?.chars().filter(|one| !one.is_control()).collect();
    let text: String = text.trim().chars().take(max).collect();
    (!text.is_empty()).then_some(text)
}

/// A page without what follows its address, that may say who reads it.
fn page_told(page: &str) -> Option<String> {
    let is_site = page.starts_with("https://") || page.starts_with("http://");
    let page = page.split(['?', '#']).next()?;
    is_site.then(|| page.to_owned())
}

/// The bytes of the answers, as they come. No more of them than there can be.
async fn whole(headers: &HeaderMap, body: Body) -> std::result::Result<Vec<u8>, Answer> {
    let announced = headers.get(header::CONTENT_LENGTH);
    let announced = announced.and_then(|size| size.to_str().ok()?.parse::<u64>().ok());
    if announced.is_some_and(|size| size > MAX_BODY as u64) {
        return Err(Answer::TooLarge);
    }
    let all = async {
        let mut stream = body.into_data_stream();
        let mut bytes = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|_| Answer::Broken)?;
            if bytes.len() + chunk.len() > MAX_BODY {
                return Err(Answer::TooLarge);
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    };
    let read = tokio::time::timeout(MAX_READING, all).await;
    read.unwrap_or(Err(Answer::Broken))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_told_without_what_says_who_reads_it() {
        for (page, told) in [
            (
                "https://example.com/contact?mail=a@b.c#top",
                Some("https://example.com/contact"),
            ),
            ("http://localhost:4000/", Some("http://localhost:4000/")),
            ("javascript:alert(1)", None),
            ("<script>", None),
        ] {
            assert_eq!(page_told(page).as_deref(), told, "{page}");
        }
    }

    #[test]
    fn words_that_nobody_checked_stay_short() {
        let word = Some(" a\nb\u{0} ".to_owned());
        assert_eq!(plain(word, 10).as_deref(), Some("ab"));
        assert_eq!(plain(Some("abcdef".to_owned()), 3).as_deref(), Some("abc"));
        assert_eq!(plain(Some(" ".to_owned()), 3), None);
        let labels: Labels = serde_json::from_value(serde_json::json!({ "fr": "Devis" })).unwrap();
        assert_eq!(sender(&labels, Language::Fr), "Formulaire « Devis »");
    }
}

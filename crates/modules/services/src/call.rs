//! From a service to a request, and from an answer to what is kept of it.
//!
//! Nothing leaves that the contract does not expect: see [`crm_openapi::check::misfits`].

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::http::{HeaderName, HeaderValue, Request, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use crm_kernel::culture::Labels;
use crm_kernel::events::{Fault, Wrong};
use crm_kernel::services::{self, Caller, Opened, Secret, ServiceFailure, ServiceScript, Url};
use crm_kernel::{Context, Db, Error, Permission, Reason as Common, Result, TenantTx, check_code};
use crm_openapi::{KeyPlace, ParameterPlace, Writing, check, document, sample};
use crm_schemas::{Norm, Reason as Values};
use percent_encoding::percent_decode_str;
use serde_json::{Map, Value as Json};
use uuid::Uuid;

use crate::base::{self, Field, Kind};
use crate::model::{
    Definition, Effect, Found, Input, Leaving, Service, ServiceTrial, ServiceTry, Trouble,
};
use crate::native::RECORD;
use crate::records::{self, Giving, Reading};
use crate::way::{Opening, Parameter, Way};
use crate::{Reason, scripts, store};

/// Of what is given to a service, in characters.
pub const MAX_INPUT: usize = 2000;
/// Results that are kept, and the length of each value.
const MAX_ROWS: usize = 20;
const MAX_VALUE: usize = 1000;

/// What a service is given, by the keys of its fields.
pub type Inputs = Map<String, Json>;

/// What goes wrong before or after a call, apart from the errors of whoever asks.
type Tried<T> = std::result::Result<T, Trouble>;

/// What an outside service takes: it always asks the same. One that works on a record is
/// given it first, as the services of the CRM are.
pub async fn fields(tx: &mut TenantTx, definition: &Definition) -> Result<Vec<Field>> {
    let mut fields = Vec::new();
    if let Some(object) = &definition.object {
        let records = tx.records().await?;
        let record = (records.iter()).find(|record| record.object.name == object);
        let record = record.ok_or_else(|| Error::invalid(Reason::UnknownObject))?;
        let record = Field {
            object: Some(object.clone()),
            ..Field::new(RECORD, record.object.names, Kind::Record)
        };
        fields.push(record.required());
    }
    let field = |input: &Input| Field {
        required: input.required,
        norm: input.norm.clone(),
        ..Field::new(
            input.key.clone(),
            input.labels.clone(),
            input.input_type.into(),
        )
    };
    fields.extend(definition.inputs.iter().map(field));
    Ok(fields)
}

/// The values as the scripts have them, or why they are refused. `norms`: those that its
/// texts respect.
pub fn check_inputs(fields: &[Field], norms: &[Norm], inputs: &Inputs) -> Result<Inputs> {
    let checked = base::check(fields, norms, inputs)?;
    for (key, value) in &checked {
        if written(value).chars().count() > MAX_INPUT {
            let error = Error::invalid(Common::TooLong { max: MAX_INPUT });
            return Err(error.on(format!("inputs.{key}")));
        }
    }
    Ok(checked)
}

pub async fn prepared(
    tx: &mut TenantTx,
    definition: &Definition,
    inputs: &Inputs,
) -> Result<Inputs> {
    let fields = fields(tx, definition).await?;
    let norms = crm_schemas::norms(tx, &definition.norms()).await?;
    check_inputs(&fields, &norms, inputs)
}

/// The same for whoever has no transaction open.
async fn checked(
    db: &Db,
    ctx: &Context,
    definition: &Definition,
    inputs: &Inputs,
) -> Result<Inputs> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    prepared(&mut tx, definition, inputs).await
}

/// A value where only a text goes. Nothing is an empty one.
fn written(value: &Json) -> String {
    match value {
        Json::Null => String::new(),
        Json::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// The header that tells a site that a call is the same one as before: a site that knows
/// it does nothing twice.
const SAME_CALL: &str = "Idempotency-Key";

/// What the first scripts gave.
#[derive(Debug, Default)]
struct Given {
    parameters: Map<String, Json>,
    /// As it was written: numbers stay exact.
    body: Option<String>,
}

fn unfit(field: &str, wrong: Wrong) -> Trouble {
    let field = field.to_owned();
    let faults = vec![Fault { field, wrong }];
    ServiceFailure::ServiceUnfit { faults }.into()
}

/// Every value is written the way that its place asks for: none can change where the
/// request goes, nor add anything to it.
fn address(way: &Way, parameters: &Map<String, Json>) -> Tried<(Url, BTreeMap<String, String>)> {
    let gone = || Trouble::from(ServiceFailure::ServiceNotPublic);
    let mut url = Url::parse(&way.site).map_err(|_| gone())?;
    let sent = |place: ParameterPlace| {
        let all = way.parameters.iter().filter(move |one| one.place == place);
        all.filter_map(|one: &Parameter| {
            let value = parameters.get(&one.name)?;
            (!value.is_null()).then_some((&one.name, value))
        })
    };
    let several = |value: &Json| match value {
        Json::Array(items) => items.iter().map(written).collect::<Vec<_>>(),
        value => vec![written(value)],
    };

    let parts = way.path.trim_start_matches('/').split('/');
    let mut parts: Vec<String> = parts
        .map(|part| percent_decode_str(part).decode_utf8_lossy().into_owned())
        .collect();
    for (name, value) in sent(ParameterPlace::Path) {
        let value = several(value).join(",");
        if value.is_empty() {
            return Err(unfit(name, Wrong::Missing));
        }
        let hole = format!("{{{name}}}");
        for part in parts.iter_mut().filter(|part| part.contains(&hole)) {
            *part = part.replace(&hole, &value);
            // They would lead to another part of the site.
            if matches!(part.as_str(), "." | "..") {
                return Err(unfit(name, Wrong::Value));
            }
        }
    }
    (url.path_segments_mut().map_err(|()| gone())?)
        .pop_if_empty()
        .extend(&parts);
    for (name, value) in sent(ParameterPlace::Query) {
        for value in several(value) {
            url.query_pairs_mut().append_pair(name, &value);
        }
    }
    let mut headers = BTreeMap::new();
    for (name, value) in sent(ParameterPlace::Header) {
        let value = several(value).join(",");
        if HeaderValue::from_str(&value).is_err() {
            return Err(unfit(name, Wrong::Value));
        }
        headers.insert(name.clone(), value);
    }
    Ok((url, headers))
}

/// What a request has in it, and how it is written.
fn content(way: &Way, body: &str) -> Result<(String, Vec<u8>)> {
    let Some(told) = way.body().filter(|body| body.writing == Writing::Form) else {
        // Some contracts only say that it is JSON of some kind.
        let media = way.body().map(|body| body.media.as_str());
        let media = media.filter(|media| !media.contains('*'));
        let media = media.unwrap_or("application/json").to_owned();
        return Ok((media, body.as_bytes().to_vec()));
    };
    let pairs: Map<String, Json> = serde_json::from_str(body)?;
    // What a form is written like is what the parameters of an address are.
    let mut form = Url::parse("https://form/").map_err(|_| Error::Unavailable)?;
    for (name, value) in &pairs {
        let values = match value {
            Json::Null => continue,
            Json::Array(items) => items.iter().collect(),
            value => vec![value],
        };
        for value in values {
            form.query_pairs_mut().append_pair(name, &written(value));
        }
    }
    let form = form.query().unwrap_or_default();
    Ok((told.media.clone(), form.into()))
}

/// The whole of it, with the key. `same` tells that two calls are the same one.
fn request(
    way: &Way,
    url: &Url,
    headers: &BTreeMap<String, String>,
    body: Option<&str>,
    key: Option<&Secret>,
    same: Option<Uuid>,
) -> Result<Request<Vec<u8>>> {
    let mut url = url.clone();
    let access = way.key_place().zip(key);
    if let Some((KeyPlace::Query { name }, key)) = access {
        url.query_pairs_mut().append_pair(name, key.reveal());
    }
    let mut request = Request::builder()
        .method(way.verb.as_str())
        .uri(url.as_str())
        .header(header::ACCEPT, "application/json")
        .header(header::USER_AGENT, "crm");
    for (name, value) in headers {
        request = request.header(name, value);
    }
    let written = access.and_then(|(place, key)| {
        let key = key.reveal();
        Some(match place {
            KeyPlace::Bearer => (header::AUTHORIZATION, format!("Bearer {key}")),
            KeyPlace::Basic => {
                let key = STANDARD.encode(key);
                (header::AUTHORIZATION, format!("Basic {key}"))
            }
            KeyPlace::Header { name } => (
                HeaderName::from_bytes(name.as_bytes()).ok()?,
                key.to_owned(),
            ),
            KeyPlace::Query { .. } | KeyPlace::Unknown { .. } => return None,
        })
    });
    if let Some((name, value)) = written {
        let value = HeaderValue::from_bytes(value.as_bytes());
        let mut value = value.map_err(|_| Error::invalid(Common::ForbiddenCharacter))?;
        value.set_sensitive(true);
        request = request.header(name, value);
    }
    if let Some(id) = same
        // Whoever described the service knows better what this site expects.
        && !(request.headers_ref()).is_some_and(|headers| headers.contains_key(SAME_CALL))
    {
        request = request.header(SAME_CALL, id.to_string());
    }
    let body = match body {
        Some(body) => {
            let (media, body) = content(way, body)?;
            request = request.header(header::CONTENT_TYPE, media);
            body
        }
        None => Vec::new(),
    };
    (request.body(body)).map_err(|error| Error::Internal(format!("no request: {error}")))
}

/// A text, whatever it was. `Err` for what has other values inside.
fn told(value: &Json) -> std::result::Result<Option<String>, ServiceFailure> {
    let text = match value {
        Json::Null => return Ok(None),
        Json::String(text) => text.trim().to_owned(),
        Json::Number(number) => number.to_string(),
        Json::Bool(value) => value.to_string(),
        Json::Array(_) | Json::Object(_) => return Err(ServiceFailure::ServiceUnreadable),
    };
    let kept = !text.is_empty() && text.chars().count() <= MAX_VALUE;
    Ok(kept.then_some(text))
}

/// What the last script gave: an object for one result, a list for several.
fn results(given: &str) -> std::result::Result<Vec<Found>, ServiceFailure> {
    let unreadable = ServiceFailure::ServiceUnreadable;
    let rows = match serde_json::from_str(given).map_err(|_| unreadable.clone())? {
        Json::Array(rows) => rows,
        one => vec![one],
    };
    let mut found = Vec::new();
    for row in rows.into_iter().take(MAX_ROWS) {
        let row = match row {
            Json::Null => continue,
            Json::Object(row) => row,
            _ => return Err(unreadable),
        };
        let mut values = Found::new();
        for (name, value) in row {
            values.extend(told(&value)?.map(|text| (name, text)));
        }
        if !values.is_empty() {
            found.push(values);
        }
    }
    Ok(found)
}

/// Whether a script gave something, even without any value in it.
fn has_rows(given: &str) -> bool {
    !matches!(given.trim(), "null" | "[]" | "{}")
}

/// What a site gives back of the key goes nowhere.
fn without_key(answer: &mut Json, key: &Secret) {
    match answer {
        Json::String(text) if text.contains(key.reveal()) => *answer = Json::Null,
        Json::Array(items) => items.iter_mut().for_each(|one| without_key(one, key)),
        Json::Object(fields) => {
            fields.retain(|name, _| !name.contains(key.reveal()));
            fields.values_mut().for_each(|one| without_key(one, key));
        }
        _ => {}
    }
}

/// Whether it is only the example that is given: in a copy, unless someone there said
/// to really call it.
fn stays_here(definition: &Definition, opened: &Opened) -> bool {
    definition.effect == Effect::Changes && opened.copy && !opened.access.live
}

/// A service at work, for someone. No transaction is open.
struct Work<'a> {
    db: &'a Db,
    caller: &'a Caller,
    ctx: &'a Context,
    /// Key of its module.
    module: &'a str,
    definition: &'a Definition,
    opening: &'a Opening,
    /// Its name, when it is called for good: it then has masked values in full.
    gets: Option<&'a Labels>,
}

/// How a site is really called.
struct Real {
    key: Option<Secret>,
    same: Option<Uuid>,
    /// Why it is not called after all.
    refused: Option<ServiceFailure>,
}

/// Who calls, and what for.
#[derive(Clone, Copy, Default)]
struct For<'a> {
    same: Option<Uuid>,
    /// The name of the service if it has masked values in full, and then nobody is told what
    /// left.
    gets: Option<&'a Labels>,
    /// A program tries it: what sends or changes something never leaves, even if someone said
    /// to really call it here.
    program: bool,
}

impl Work<'_> {
    fn giving<'a>(&'a self, script: &'a str) -> Giving<'a> {
        match self.gets {
            Some(service) => Giving::Whole { service, script },
            None => Giving::Masked,
        }
    }

    /// What one of the first scripts has: the record, with what was given next to its fields.
    async fn data(&self, script: &str, inputs: &Inputs) -> Result<String> {
        let mut data = Map::new();
        if let Some(object) = &self.definition.object {
            let id = inputs.get(RECORD).and_then(Json::as_str);
            let id = id.and_then(|id| Uuid::parse_str(id).ok());
            let mut tx = self.db.begin(self.ctx, Permission::Member).await?;
            let records = tx.records().await?;
            let record = (records.iter()).find(|record| record.object.name == object);
            if let (Some(record), Some(id)) = (record, id) {
                let found =
                    records::read(&mut tx, self.ctx, record, id, self.giving(script)).await?;
                data = found.unwrap_or_default();
            }
            tx.commit().await?;
            if data.is_empty() {
                let error = Error::invalid(Values::UnknownRecord);
                return Err(error.on(format!("inputs.{RECORD}")));
            }
        }
        let given = inputs.iter().filter(|(key, _)| *key != RECORD);
        data.extend(given.map(|(key, value)| (key.clone(), value.clone())));
        Ok(Json::Object(data).to_string())
    }

    async fn first(
        &self,
        script: ServiceScript,
        text: &str,
        inputs: &Inputs,
    ) -> Result<Tried<String>> {
        let data = self.data(text, inputs).await?;
        let records = Reading {
            db: self.db,
            ctx: self.ctx,
            module: self.module,
            giving: self.giving(text),
        };
        let scripts = self.db.scripts();
        let run = scripts.run_with(self.ctx.tenant_id(), text, &data, &records);
        match run.await {
            Ok(given) => Ok(Ok(given)),
            Err(failure) => match scripts::trouble(script, failure) {
                Some(trouble) => Ok(Err(trouble)),
                None => Err(Error::Unavailable),
            },
        }
    }

    /// What its scripts give, if the contract expects it.
    async fn given(&self, inputs: &Inputs) -> Result<Tried<Given>> {
        let Definition {
            parameters, body, ..
        } = self.definition;
        let mut asked = "{}".to_owned();
        if !parameters.is_empty() {
            asked = match (self.first(ServiceScript::Parameters, parameters, inputs)).await? {
                Ok(given) => given,
                Err(trouble) => return Ok(Err(trouble)),
            };
        }
        let mut sent = None;
        if !body.is_empty() {
            sent = match self.first(ServiceScript::Body, body, inputs).await? {
                Ok(given) => Some(given).filter(|given| given != "null"),
                Err(trouble) => return Ok(Err(trouble)),
            };
        }
        let failure = self.misfits(asked.clone(), sent.clone()).await?;
        if let Some(failure) = failure {
            return Ok(Err(failure.into()));
        }
        Ok(Ok(Given {
            parameters: serde_json::from_str(&asked)?,
            body: sent,
        }))
    }

    async fn misfits(
        &self,
        parameters: String,
        body: Option<String>,
    ) -> Result<Option<ServiceFailure>> {
        let sources = Arc::clone(&self.opening.sources);
        let method = self.definition.method.clone();
        // A big one takes a while, and everyone else would wait.
        let compared = tokio::task::spawn_blocking(move || {
            // Something that could not be looked at does not leave.
            let unchecked = ServiceFailure::ServiceUnfit { faults: Vec::new() };
            let Some(parameters) = document::message(&parameters) else {
                return Some(unchecked);
            };
            let body = match body.as_deref().map(document::message) {
                Some(None) => return Some(unchecked),
                Some(body) => body,
                None => None,
            };
            match check::misfits(&sources, &method, &parameters, body.as_ref()) {
                Ok(Some(faults)) if faults.is_empty() => None,
                Ok(Some(faults)) => Some(ServiceFailure::ServiceUnfit { faults }),
                Ok(None) => Some(ServiceFailure::ServiceMethodGone { method }),
                Err(check::Unchecked) => Some(unchecked),
            }
        });
        let compared = compared.await;
        compared.map_err(|error| Error::Internal(error.to_string()))
    }

    /// What is kept of an answer.
    async fn kept(&self, answer: &Json) -> Tried<Vec<Found>> {
        let keep = &self.definition.keep;
        if keep.is_empty() {
            return Ok(Vec::new());
        }
        let (scripts, answer) = (self.db.scripts(), answer.to_string());
        let run = scripts.run(self.ctx.tenant_id(), keep, &answer);
        let given = run.await.map_err(|failure| {
            // The site did its part already: nobody tries again.
            let trouble = scripts::trouble(ServiceScript::Keep, failure);
            trouble.unwrap_or_else(|| ServiceFailure::ServiceUnreadable.into())
        })?;
        let found = results(&given)?;
        // Something is there, and nothing of it is what someone looks for. What changes
        // something did it, whatever it says of it.
        let is_empty = found.is_empty() && self.definition.effect == Effect::Reads;
        match is_empty && has_rows(&given) && answer != "null" {
            true => Err(ServiceFailure::ServiceUnreadable.into()),
            false => Ok(found),
        }
    }

    /// The answer that the contract announces.
    async fn announced(&self) -> Result<Json> {
        let sources = Arc::clone(&self.opening.sources);
        let method = self.definition.method.clone();
        let told = tokio::task::spawn_blocking(move || sample::answer(&sources, &method)).await;
        // It is only an example: too much to read is none.
        Ok(told
            .map_err(|error| Error::Internal(error.to_string()))?
            .unwrap_or_default())
    }

    /// What the site answered.
    async fn ask(
        &self,
        url: &Url,
        headers: &BTreeMap<String, String>,
        body: Option<&str>,
        Real { key, same, refused }: &Real,
    ) -> Result<std::result::Result<Json, ServiceFailure>> {
        if let Some(refused) = refused {
            return Ok(Err(refused.clone()));
        }
        let way = &self.opening.way;
        if way.needs_key() && key.is_none() {
            return Ok(Err(ServiceFailure::ServiceKeyMissing));
        }
        let request = request(way, url, headers, body, key.as_ref(), *same)?;
        let answer = match self.caller.call(self.ctx, request).await {
            Ok(answer) => answer.into_body(),
            // It never had one.
            Err(ServiceFailure::ServiceKeyRefused) if key.is_none() => {
                return Ok(Err(ServiceFailure::ServiceRefuses { status: 403 }));
            }
            Err(failure) => return Ok(Err(failure)),
        };
        // Many say nothing once it is done.
        let silent = answer.iter().all(u8::is_ascii_whitespace);
        let mut read = match serde_json::from_slice(&answer) {
            Ok(read) => read,
            Err(_) if silent || self.definition.keep.is_empty() => Json::Null,
            Err(_) => return Ok(Err(ServiceFailure::ServiceUnreadable)),
        };
        if let Some(key) = key {
            without_key(&mut read, key);
        }
        Ok(Ok(read))
    }

    /// All of it. `inputs` are checked: without any, only what is kept is looked at.
    /// Without `real`, nothing leaves, and the answer is `known` or an example.
    async fn run(
        &self,
        inputs: Option<&Inputs>,
        known: Option<Json>,
        real: Option<Real>,
    ) -> Result<ServiceTrial> {
        let mut trial = ServiceTrial::default();
        let mut asked = None;
        if let Some(inputs) = inputs {
            let ready = match self.given(inputs).await? {
                Ok(given) => address(&self.opening.way, &given.parameters)
                    .map(|(url, headers)| (url, headers, given.body)),
                Err(trouble) => Err(trouble),
            };
            match ready {
                Ok((url, headers, body)) => {
                    trial.request = Some(Leaving {
                        verb: self.opening.way.verb.clone(),
                        url: url.to_string(),
                        headers: headers.clone(),
                        body: body.as_deref().map(serde_json::from_str).transpose()?,
                    });
                    asked = Some((url, headers, body));
                }
                Err(trouble) => trial.trouble = Some(trouble),
            }
        }
        let answer = match (real, asked) {
            (Some(real), Some((url, headers, body))) => {
                match self.ask(&url, &headers, body.as_deref(), &real).await? {
                    Ok(answer) => answer,
                    Err(failure) => {
                        trial.trouble = Some(failure.into());
                        return Ok(trial);
                    }
                }
            }
            // Nothing left.
            (Some(_), None) => return Ok(trial),
            (None, _) => {
                trial.example = known.is_none();
                match known {
                    Some(known) => known,
                    None => self.announced().await?,
                }
            }
        };
        match self.kept(&answer).await {
            Ok(results) => trial.results = results,
            Err(trouble) => trial.unread = Some(trouble),
        }
        trial.answer = Some(answer);
        Ok(trial)
    }
}

/// Calls a service that is saved, for a use that the person was found to have. In a
/// production, only one that an administrator accepted. How it went is kept with it.
/// Whoever asks has no transaction open.
pub async fn call(
    db: &Db,
    caller: &Caller,
    ctx: &Context,
    service: &Service,
    inputs: &Inputs,
) -> Result<Vec<Found>> {
    let inputs = checked(db, ctx, &service.definition, inputs).await?;
    let answer = call_checked(db, caller, ctx, service, &inputs, None).await?;
    Ok(answer.found)
}

/// What a service answered.
#[derive(Debug)]
pub struct Answer {
    pub found: Vec<Found>,
    /// Nothing was called: this is the example.
    pub example: bool,
}

/// `inputs` are checked. `same`: see [`crate::Call::send_once`].
pub async fn call_checked(
    db: &Db,
    caller: &Caller,
    ctx: &Context,
    service: &Service,
    inputs: &Inputs,
    same: Option<Uuid>,
) -> Result<Answer> {
    let on = For {
        same,
        gets: Some(&service.labels),
        program: false,
    };
    let trial = sent(db, caller, ctx, service, inputs, on).await?;
    match trial.trouble.or(trial.unread) {
        Some(trouble) => Err(trouble.failure.into()),
        None => Ok(Answer {
            found: trial.results,
            example: trial.example,
        }),
    }
}

fn gone(definition: &Definition) -> ServiceTrial {
    let method = definition.method.clone();
    ServiceTrial {
        trouble: Some(ServiceFailure::ServiceMethodGone { method }.into()),
        ..ServiceTrial::default()
    }
}

/// The same, with all that came for who sets it.
pub async fn tried(
    db: &Db,
    caller: &Caller,
    ctx: &Context,
    service: &Service,
    asked: ServiceTry,
) -> Result<ServiceTrial> {
    let definition = &service.definition.0;
    let inputs = match &asked.inputs {
        Some(inputs) => Some(checked(db, ctx, definition, inputs).await?),
        None => None,
    };
    if let (true, Some(inputs)) = (asked.call, &inputs) {
        let on = For {
            program: ctx.is_program(),
            ..For::default()
        };
        return sent(db, caller, ctx, service, inputs, on).await;
    }
    let Some(opening) = store::opening(db, ctx, definition).await? else {
        return Ok(gone(definition));
    };
    let work = Work {
        db,
        caller,
        ctx,
        module: &service.module,
        definition,
        opening: &opening,
        gets: None,
    };
    work.run(inputs.as_ref(), asked.answer, None).await
}

/// Why this site is not called, if a program added its contract and no person approved it here.
async fn to_approve(db: &Db, ctx: &Context, opening: &Opening) -> Result<Option<ServiceFailure>> {
    let Some(contract) = opening.by_program else {
        return Ok(None);
    };
    let site = opening.way.origin();
    let approved = services::approved_sites(db, ctx, Some(contract)).await?;
    Ok((!approved.allows(contract, &site))
        .then_some(ServiceFailure::ServiceSiteToApprove { site, contract }))
}

/// `inputs` are checked.
async fn sent(
    db: &Db,
    caller: &Caller,
    ctx: &Context,
    service: &Service,
    inputs: &Inputs,
    For {
        same,
        gets,
        program,
    }: For<'_>,
) -> Result<ServiceTrial> {
    let definition = &service.definition.0;
    let mut before = None;
    let trial = match store::opening(db, ctx, definition).await? {
        None => gone(definition),
        Some(opening) => {
            let code = service.code(Some(&opening.way), Default::default(), true)?;
            check_code(db, ctx, &code).await?;
            let opened = services::open(db, ctx, service.id, &opening.way.origin()).await?;
            let refused = to_approve(db, ctx, &opening).await?;
            let never = program && definition.effect == Effect::Changes;
            let stays = refused.is_none() && (never || stays_here(definition, &opened));
            before = opened.access.failure;
            let gets = gets.filter(|_| !stays && refused.is_none());
            let real = Real {
                key: opened.key,
                same,
                refused,
            };
            let work = Work {
                db,
                caller,
                ctx,
                module: &service.module,
                definition,
                opening: &opening,
                gets,
            };
            work.run(Some(inputs), None, (!stays).then_some(real))
                .await?
        }
    };
    let failure = (trial.trouble.as_ref().or(trial.unread.as_ref())).map(|one| &one.failure);
    // Neither is its fault, and what is missing is told already.
    let told = matches!(
        failure,
        Some(
            ServiceFailure::ServiceKeyMissing
                | ServiceFailure::ServiceTooManyCalls
                | ServiceFailure::ServiceSiteToApprove { .. }
        )
    );
    if !told && failure != before.as_ref() {
        services::note_call(db, ctx, service.id, failure).await?;
    }
    Ok(trial)
}

/// The same for one that nobody saved.
pub struct Draft<'a> {
    pub module: &'a str,
    pub definition: &'a Definition,
    pub saved: Option<Uuid>,
    /// A key that nobody saved either.
    pub typed: Option<Secret>,
}

pub async fn drafted(
    db: &Db,
    caller: &Caller,
    ctx: &Context,
    draft: Draft<'_>,
    asked: ServiceTry,
) -> Result<ServiceTrial> {
    let Draft {
        module,
        definition,
        saved,
        typed,
    } = draft;
    let inputs = match &asked.inputs {
        Some(inputs) => Some(checked(db, ctx, definition, inputs).await?),
        None => None,
    };
    let Some(opening) = store::opening(db, ctx, definition).await? else {
        return Ok(gone(definition));
    };
    let mut real = None;
    if asked.call {
        opening.way.check(caller).await?;
        let site = opening.way.origin();
        let opened = services::open(db, ctx, saved.unwrap_or_default(), &site).await?;
        let refused = to_approve(db, ctx, &opening).await?;
        if refused.is_some() || !stays_here(definition, &opened) {
            real = Some(Real {
                key: typed.or(opened.key),
                same: None,
                refused,
            });
        }
    }
    let work = Work {
        db,
        caller,
        ctx,
        module,
        definition,
        opening: &opening,
        gets: None,
    };
    work.run(inputs.as_ref(), asked.answer, real).await
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn way(value: Json) -> Way {
        let mut whole = json!({
            "site": "https://api.example.com/v2", "verb": "POST", "path": "/messages",
            "parameters": [], "body": null, "access": null,
        });
        for (key, value) in value.as_object().unwrap() {
            whole[key] = value.clone();
        }
        let text = |key: &str| whole[key].as_str().unwrap().to_owned();
        let parameters = whole["parameters"].as_array().unwrap().iter();
        let parameters = parameters.map(|one| Parameter {
            place: serde_json::from_value(one[0].clone()).unwrap(),
            name: one[1].as_str().unwrap().to_owned(),
            required: false,
        });
        Way {
            site: text("site"),
            verb: text("verb"),
            path: text("path"),
            parameters: parameters.collect(),
            body: whole["body"].as_str().map(|media| crate::way::Body {
                writing: match media.contains("form") {
                    true => Writing::Form,
                    false => Writing::Json,
                },
                media: media.to_owned(),
                required: false,
            }),
            access: None,
        }
    }

    fn url(way: &Way, parameters: Json) -> Tried<String> {
        let parameters = parameters.as_object().unwrap();
        address(way, parameters).map(|(url, _)| url.to_string())
    }

    #[test]
    fn a_value_never_leaves_its_place() {
        let nasty = "a&key=x#y/../z?é %2F\"}";
        let query = way(json!({ "parameters": [["query", "q"], ["query", "tags"]] }));
        let sent = url(
            &query,
            json!({ "q": nasty, "tags": ["a", 2], "other": null }),
        )
        .unwrap();
        let sent = Url::parse(&sent).unwrap();
        let pairs: Vec<_> = sent.query_pairs().into_owned().collect();
        let expected = [("q", nasty), ("tags", "a"), ("tags", "2")];
        assert_eq!(pairs, expected.map(|(a, b)| (a.to_owned(), b.to_owned())));
        assert_eq!(sent.path(), "/v2/messages");

        let path = way(json!({ "path": "/cities/{q}/streets", "parameters": [["path", "q"]] }));
        assert_eq!(
            url(&path, json!({ "q": nasty })).unwrap(),
            "https://api.example.com/v2/cities/a&key=x%23y%2F..%2Fz%3F%C3%A9%20%252F%22%7D/streets"
        );
        for nowhere in ["", ".", ".."] {
            assert!(url(&path, json!({ "q": nowhere })).is_err(), "{nowhere}");
        }

        let header = way(json!({ "parameters": [["header", "X-Text"]] }));
        assert!(url(&header, json!({ "X-Text": "a\r\nHost: other" })).is_err());

        let form = way(json!({ "body": "application/x-www-form-urlencoded" }));
        let body = json!({ "text": nasty, "none": null }).to_string();
        let (media, form) = content(&form, &body).unwrap();
        assert_eq!(media, "application/x-www-form-urlencoded");
        let form = String::from_utf8(form).unwrap();
        let read = Url::parse(&format!("https://a.com/?{form}")).unwrap();
        let pairs: Vec<_> = read.query_pairs().into_owned().collect();
        assert_eq!(pairs, [("text".to_owned(), nasty.to_owned())]);
    }

    #[test]
    fn a_key_goes_where_the_site_wants_it() {
        let key = Secret::new("key", "s3cret").unwrap();
        let name = || "X-Key".to_owned();
        for (place, header, value) in [
            (KeyPlace::Bearer, "authorization", "Bearer s3cret"),
            (KeyPlace::Basic, "authorization", "Basic czNjcmV0"),
            (KeyPlace::Header { name: name() }, "x-key", "s3cret"),
        ] {
            let mut way = way(json!({}));
            way.access = Some(crm_openapi::Access {
                place,
                optional: false,
            });
            let url = Url::parse(&way.site).unwrap();
            let request = request(&way, &url, &BTreeMap::new(), None, Some(&key), None).unwrap();
            assert_eq!(request.headers()[header], value);
            // Nobody reads it in what is told of the request.
            assert!(!format!("{request:?}").contains(value));
        }
        let mut answer = json!({ "echo": "key=s3cret", "s3cret": 1, "all": ["s3cret", 2] });
        without_key(&mut answer, &key);
        assert_eq!(answer, json!({ "echo": null, "all": [null, 2] }));
    }

    #[test]
    fn the_same_call_tells_it() {
        let id = Uuid::now_v7();
        let of = |headers: BTreeMap<String, String>, same| {
            let way = way(json!({}));
            let url = Url::parse(&way.site).unwrap();
            let request = request(&way, &url, &headers, None, None, same).unwrap();
            let told = request.headers().get_all(SAME_CALL).iter();
            told.map(|value| value.to_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(of(BTreeMap::new(), Some(id)), [id.to_string()]);
        assert_eq!(of(BTreeMap::new(), None), [] as [&str; 0]);
        // The service says what it is itself.
        let own = BTreeMap::from([("idempotency-key".to_owned(), "a".to_owned())]);
        assert_eq!(of(own, Some(id)), ["a"]);
    }

    #[test]
    fn only_what_the_script_gives_is_kept() {
        let one = results(r#"{ "street": " 12 quai ", "lon": 5.3, "none": null }"#).unwrap();
        let values = [("street", "12 quai"), ("lon", "5.3")];
        let values = values.map(|(name, value)| (name.to_owned(), value.to_owned()));
        assert_eq!(one, [Found::from(values)]);
        for (given, count) in [("null", 0), ("[]", 0), (r#"[{ "a": 1 }, null, {}]"#, 1)] {
            assert_eq!(results(given).unwrap().len(), count, "{given}");
        }
        for other in ["3", r#"["a"]"#, r#"{ "a": { "b": 1 } }"#] {
            let failure = ServiceFailure::ServiceUnreadable;
            assert_eq!(results(other).unwrap_err(), failure, "{other}");
        }
    }
}

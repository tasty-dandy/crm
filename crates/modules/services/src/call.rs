//! From a service to a request, and from an answer to what is kept of it.

use std::collections::{BTreeMap, VecDeque};

use axum::http::{HeaderValue, Request, header};
use crm_kernel::services::{self, Caller, Opened, Secret, ServiceFailure, Url};
use crm_kernel::{Context, Db, Error, Permission, Reason as Common, Result, check_code};
use crm_schemas::Norm;
use serde_json::{Map, Value as Json};
use uuid::Uuid;

use crate::Reason;
use crate::base::{self, Field};
use crate::model::{
    Body, Definition, Effect, Found, Input, InputType, KeyPlace, Method, Place, Received, Service,
    ServiceTrial, Value, segments, site,
};

/// Of what is given to a service, in characters.
pub const MAX_INPUT: usize = 2000;
/// Results that are kept, and the length of each value.
const MAX_ROWS: usize = 20;
const MAX_VALUE: usize = 1000;
/// Values that are shown to who sets a service, and how deep they are looked for.
const MAX_RECEIVED: usize = 60;
const MAX_DEPTH: usize = 5;

/// What a service is given, by the keys of its fields.
pub type Inputs = Map<String, Json>;

/// What an outside service takes: it always asks the same.
pub fn fields(definition: &Definition) -> Vec<Field> {
    let field = |input: &Input| Field {
        required: input.required,
        norm: input.norm.clone(),
        ..Field::new(
            input.key.clone(),
            input.labels.clone(),
            input.input_type.into(),
        )
    };
    definition.inputs.iter().map(field).collect()
}

/// The values as they are sent, or why they are refused. `norms`: those that its texts
/// respect.
pub fn check_inputs(definition: &Definition, norms: &[Norm], inputs: &Inputs) -> Result<Inputs> {
    let checked = base::check(&fields(definition), norms, inputs)?;
    for (key, value) in &checked {
        if written(value).chars().count() > MAX_INPUT {
            let error = Error::invalid(Common::TooLong { max: MAX_INPUT });
            return Err(error.on(format!("inputs.{key}")));
        }
    }
    Ok(checked)
}

/// The same for whoever has no transaction open.
async fn checked(
    db: &Db,
    ctx: &Context,
    definition: &Definition,
    inputs: &Inputs,
) -> Result<Inputs> {
    let keys = definition.norms();
    let norms = match keys.is_empty() {
        true => Vec::new(),
        false => {
            let mut tx = db.begin(ctx, Permission::Member).await?;
            crm_schemas::norms(&mut tx, &keys).await?
        }
    };
    check_inputs(definition, &norms, inputs)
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

/// Every value is written the way that its place asks for: none can change where the
/// request goes, nor add anything to it.
pub fn request(
    definition: &Definition,
    inputs: &Inputs,
    key: Option<&Secret>,
    same: Option<Uuid>,
) -> Result<Request<Vec<u8>>> {
    let mut url = definition.url()?;
    let refused = |value: &Value, reason: Common| {
        let error = Error::invalid(reason);
        match value {
            Value::Input(key) => error.on(format!("inputs.{key}")),
            Value::Text(_) => error.on("definition.sent"),
        }
    };
    let given = |value: &Value| match value {
        Value::Input(key) => inputs.get(key).cloned().unwrap_or_else(|| {
            // A site was always given an empty text for one that is missing.
            let input = definition.input(key);
            match input.is_none_or(|input| input.input_type == InputType::Text) {
                true => "".into(),
                false => Json::Null,
            }
        }),
        Value::Text(text) => text.as_str().into(),
    };
    let value = |value: &Value| written(&given(value));
    let sent = |place: Place| definition.sent.iter().filter(move |one| one.place == place);

    let mut path = segments(&url);
    for one in sent(Place::Path) {
        let value = value(&one.value);
        if value.is_empty() {
            return Err(refused(&one.value, Common::Required));
        }
        let hole = format!("{{{}}}", one.name);
        for part in path.iter_mut().filter(|part| part.contains(&hole)) {
            *part = part.replace(&hole, &value);
            // They would lead to another part of the site.
            if matches!(part.as_str(), "." | "..") {
                return Err(refused(&one.value, Common::ForbiddenCharacter));
            }
        }
    }
    if let Ok(mut parts) = url.path_segments_mut() {
        parts.clear().extend(&path);
    }
    for one in sent(Place::Query) {
        url.query_pairs_mut()
            .append_pair(&one.name, &value(&one.value));
    }
    let access = definition.access.as_ref().zip(key);
    if let Some((access, key)) = access
        && access.place == KeyPlace::Query
    {
        url.query_pairs_mut()
            .append_pair(&access.name, key.reveal());
    }

    let mut request = Request::builder()
        .method(definition.method.told())
        .uri(url.as_str())
        .header(header::ACCEPT, "application/json")
        .header(header::USER_AGENT, "crm");
    for one in sent(Place::Header) {
        let value = HeaderValue::from_bytes(value(&one.value).as_bytes())
            .map_err(|_| refused(&one.value, Common::ForbiddenCharacter))?;
        request = request.header(&one.name, value);
    }
    if let Some((access, key)) = access {
        let written = match access.place {
            KeyPlace::Bearer => Some((header::AUTHORIZATION.as_str(), "Bearer ")),
            KeyPlace::Header => Some((access.name.as_str(), "")),
            KeyPlace::Query => None,
        };
        if let Some((name, before)) = written {
            let value = HeaderValue::from_bytes(format!("{before}{}", key.reveal()).as_bytes());
            let mut value = value.map_err(|_| Error::invalid(Common::ForbiddenCharacter))?;
            value.set_sensitive(true);
            request = request.header(name, value);
        }
    }
    if let Some(id) = same
        // Whoever described the service knows better what this site expects.
        && !(request.headers_ref()).is_some_and(|headers| headers.contains_key(SAME_CALL))
    {
        request = request.header(SAME_CALL, id.to_string());
    }
    let has_body = matches!(
        definition.method,
        Method::Post | Method::Put | Method::Patch
    );
    let pairs = sent(Place::Body).map(|one| (one.name.clone(), given(&one.value)));
    let body = match definition.body {
        _ if !has_body => Vec::new(),
        Body::Json => {
            request = request.header(header::CONTENT_TYPE, "application/json");
            // Always in the same order.
            serde_json::to_vec(&pairs.collect::<BTreeMap<_, _>>())?
        }
        Body::Form => {
            let form = "application/x-www-form-urlencoded";
            request = request.header(header::CONTENT_TYPE, form);
            // What a form is written like is what the parameters of an address are.
            let mut form_url = Url::parse("https://form/").map_err(|_| Error::Unavailable)?;
            form_url
                .query_pairs_mut()
                .extend_pairs(pairs.map(|(name, value)| (name, self::written(&value))));
            form_url.query().unwrap_or_default().into()
        }
    };
    request
        .body(body)
        .map_err(|_| Error::invalid(Reason::AddressUnreadable).on("definition.address"))
}

fn at<'a>(value: &'a Json, path: &[String]) -> Option<&'a Json> {
    path.iter().try_fold(value, |value, name| match value {
        Json::Array(items) => items.get(name.parse::<usize>().ok()?),
        _ => value.get(name),
    })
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

/// What is kept of an answer, or that it is not what the service says.
fn read(definition: &Definition, answer: &Json) -> std::result::Result<Vec<Found>, ServiceFailure> {
    let unreadable = ServiceFailure::ServiceUnreadable;
    let rows = at(answer, &definition.rows).ok_or(unreadable.clone())?;
    let rows = match rows {
        Json::Array(rows) if definition.several => rows.iter().collect(),
        Json::Null => Vec::new(),
        _ if definition.several => return Err(unreadable),
        one => vec![one],
    };
    let mut found = Vec::new();
    let (mut some, mut any) = (false, false);
    for row in rows.into_iter().take(MAX_ROWS) {
        let mut values = Found::new();
        for output in &definition.outputs {
            if let Some(value) = at(row, &output.path) {
                some = true;
                values.extend(told(value)?.map(|text| (output.key.clone(), text)));
            }
        }
        any = true;
        if !values.is_empty() {
            found.push(values);
        }
    }
    // Nothing of what was said to be there is: this is something else.
    if any && !some && !definition.outputs.is_empty() {
        return Err(unreadable);
    }
    Ok(found)
}

/// The longest list of objects of an answer, the closest to its top first.
fn list_in(answer: &Json) -> Vec<String> {
    let mut left = VecDeque::from([(Vec::new(), answer)]);
    let mut best: Option<(usize, Vec<String>)> = None;
    while let Some((path, value)) = left.pop_front() {
        match value {
            Json::Array(items) if items.iter().any(Json::is_object) => {
                if best.as_ref().is_none_or(|(count, _)| items.len() > *count) {
                    best = Some((items.len(), path));
                }
            }
            Json::Object(fields) if path.len() < MAX_DEPTH => {
                left.extend(fields.iter().map(|(name, value)| {
                    let path = path.iter().cloned().chain([name.clone()]);
                    (path.collect::<Vec<_>>(), value)
                }));
            }
            _ => {}
        }
    }
    best.map(|(_, path)| path).unwrap_or_default()
}

fn values_in(value: &Json, path: &mut Vec<String>, found: &mut Vec<Received>) {
    if found.len() >= MAX_RECEIVED {
        return;
    }
    let mut inside = |name: String, value: &Json| {
        path.push(name);
        values_in(value, path, found);
        path.pop();
    };
    match value {
        Json::Object(fields) => {
            for (name, value) in fields {
                inside(name.clone(), value);
            }
        }
        Json::Array(items) => {
            for (i, value) in items.iter().enumerate().take(2) {
                inside(i.to_string(), value);
            }
        }
        value => {
            if let Ok(Some(sample)) = told(value)
                && !path.is_empty()
                && path.len() <= MAX_DEPTH
            {
                let path = path.clone();
                found.push(Received { path, sample });
            }
        }
    }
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

/// What a service that changes something gives while it is not called.
fn example(definition: &Definition) -> Vec<Found> {
    let values = definition.outputs.iter();
    let values = values.filter(|output| !output.example.is_empty());
    let values: Found = values
        .map(|output| (output.key.clone(), output.example.clone()))
        .collect();
    vec![values]
}

/// `key` is the one that this environment has, and `same` what tells that two calls are
/// the same one. Without any transaction open.
async fn ask(
    caller: &Caller,
    ctx: &Context,
    definition: &Definition,
    inputs: &Inputs,
    key: Option<&Secret>,
    same: Option<Uuid>,
) -> Result<std::result::Result<Json, ServiceFailure>> {
    if definition.access.is_some() && key.is_none() {
        return Ok(Err(ServiceFailure::ServiceKeyMissing));
    }
    let request = request(definition, inputs, key, same)?;
    let answer = match caller.call(ctx, request).await {
        Ok(answer) => answer,
        // It never had one.
        Err(ServiceFailure::ServiceKeyRefused) if key.is_none() => {
            return Ok(Err(ServiceFailure::ServiceRefuses { status: 403 }));
        }
        Err(failure) => return Ok(Err(failure)),
    };
    let body = answer.into_body();
    if definition.outputs.is_empty() && definition.effect == Effect::Changes {
        // Many say nothing once it is done.
        let read = serde_json::from_slice(&body).unwrap_or_default();
        return Ok(Ok(cleaned(read, key)));
    }
    Ok(match serde_json::from_slice(&body) {
        Ok(read) => Ok(cleaned(read, key)),
        Err(_) => Err(ServiceFailure::ServiceUnreadable),
    })
}

fn cleaned(mut answer: Json, key: Option<&Secret>) -> Json {
    if let Some(key) = key {
        without_key(&mut answer, key);
    }
    answer
}

/// Whether it is only the example that is given: in a copy, unless someone there said
/// to really call it.
fn stays_here(definition: &Definition, opened: &Opened) -> bool {
    definition.effect == Effect::Changes && opened.copy && !opened.access.live
}

async fn opened(db: &Db, ctx: &Context, id: Uuid, definition: &Definition) -> Result<Opened> {
    services::open(db, ctx, id, &site(&definition.url()?)).await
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
    let trial = sent(db, caller, ctx, service, inputs, same).await?;
    match trial.failure {
        Some(failure) => Err(failure.into()),
        None => Ok(Answer {
            found: trial.results,
            example: trial.example,
        }),
    }
}

/// The same, with all that came for who sets it.
pub async fn tried(
    db: &Db,
    caller: &Caller,
    ctx: &Context,
    service: &Service,
    inputs: &Inputs,
) -> Result<ServiceTrial> {
    let inputs = checked(db, ctx, &service.definition, inputs).await?;
    sent(db, caller, ctx, service, &inputs, None).await
}

/// `inputs` are checked.
async fn sent(
    db: &Db,
    caller: &Caller,
    ctx: &Context,
    service: &Service,
    inputs: &Inputs,
    same: Option<Uuid>,
) -> Result<ServiceTrial> {
    let definition = &service.definition.0;
    check_code(db, ctx, &service.code(Default::default(), true)?).await?;
    let opened = opened(db, ctx, service.id, definition).await?;
    if stays_here(definition, &opened) {
        return Ok(ServiceTrial {
            example: true,
            results: example(definition),
            ..ServiceTrial::default()
        });
    }
    let answer = ask(caller, ctx, definition, inputs, opened.key.as_ref(), same).await?;
    let trial = trial(definition, answer);
    // Neither is its fault, and what is missing is told already.
    let told = matches!(
        trial.failure,
        Some(ServiceFailure::ServiceKeyMissing | ServiceFailure::ServiceTooManyCalls)
    );
    if !told && trial.failure != opened.access.failure {
        services::note_call(db, ctx, service.id, trial.failure.as_ref()).await?;
    }
    Ok(trial)
}

/// The same for one that nobody saved. `typed`: a key that nobody saved either.
pub async fn drafted(
    db: &Db,
    caller: &Caller,
    ctx: &Context,
    definition: &Definition,
    saved: Option<Uuid>,
    typed: Option<Secret>,
    inputs: &Inputs,
) -> Result<ServiceTrial> {
    let inputs = &checked(db, ctx, definition, inputs).await?;
    let opened = opened(db, ctx, saved.unwrap_or_default(), definition).await?;
    if stays_here(definition, &opened) {
        return Ok(ServiceTrial {
            example: true,
            results: example(definition),
            ..ServiceTrial::default()
        });
    }
    let key = typed.or(opened.key);
    let answer = ask(caller, ctx, definition, inputs, key.as_ref(), None).await?;
    Ok(trial(definition, answer))
}

fn trial(
    definition: &Definition,
    answer: std::result::Result<Json, ServiceFailure>,
) -> ServiceTrial {
    let answer = match answer {
        Ok(mut answer) => {
            // What is offered is always in the same order, to be found again.
            answer.sort_all_objects();
            answer
        }
        Err(failure) => {
            return ServiceTrial {
                failure: Some(failure),
                ..ServiceTrial::default()
            };
        }
    };
    let (failure, results) = match read(definition, &answer) {
        Ok(results) => (None, results),
        // Nobody said yet what it looks like.
        Err(_) if definition.outputs.is_empty() => (None, Vec::new()),
        Err(failure) => (Some(failure), Vec::new()),
    };
    let known = at(&answer, &definition.rows);
    let suits = |value: &&Json| !definition.several || value.is_array();
    let rows = match known.filter(suits) {
        Some(_) => definition.rows.clone(),
        None if definition.several => list_in(&answer),
        None => Vec::new(),
    };
    let first = at(&answer, &rows).and_then(|value| match value {
        Json::Array(items) if definition.several => items.first(),
        value => Some(value),
    });
    let mut received = Vec::new();
    if let Some(first) = first {
        values_in(first, &mut Vec::new(), &mut received);
    }
    ServiceTrial {
        failure,
        example: false,
        results,
        rows,
        received,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn service(value: Json) -> Definition {
        let mut whole = json!({
            "effect": "reads", "several": true, "method": "GET", "body": "json",
            "inputs": [{ "key": "q", "labels": { "en": "Text" } }],
            "address": "https://api.example.com/search", "sent": [], "access": null,
            "rows": [], "outputs": [],
        });
        for (key, value) in value.as_object().unwrap() {
            whole[key] = value.clone();
        }
        serde_json::from_value(whole).unwrap()
    }

    fn given(q: &str) -> Inputs {
        Inputs::from_iter([("q".to_owned(), q.into())])
    }

    fn sent(place: &str, name: &str) -> Json {
        json!([{ "place": place, "name": name, "value": { "input": "q" } }])
    }

    #[test]
    fn a_value_never_leaves_its_place() {
        let nasty = "a&key=x#y/../z?é %2F\"}";
        let key = Secret::new("key", "k&1=2").unwrap();
        let query = service(json!({
            "sent": sent("query", "q"), "access": { "place": "query", "name": "key" },
        }));
        let uri = request(&query, &given(nasty), Some(&key), None).unwrap();
        let url = Url::parse(&uri.uri().to_string()).unwrap();
        let pairs: Vec<_> = url.query_pairs().into_owned().collect();
        assert_eq!(
            pairs,
            [("q", nasty), ("key", "k&1=2")].map(|(a, b)| (a.to_owned(), b.to_owned()))
        );
        assert_eq!(url.path(), "/search");

        let path = service(json!({
            "address": "https://api.example.com/cities/{q}/streets", "sent": sent("path", "q"),
        }));
        let url = request(&path, &given(nasty), None, None)
            .unwrap()
            .uri()
            .to_string();
        assert_eq!(
            url,
            "https://api.example.com/cities/a&key=x%23y%2F..%2Fz%3F%C3%A9%20%252F%22%7D/streets"
        );
        for nowhere in ["", ".", ".."] {
            assert!(
                request(&path, &given(nowhere), None, None).is_err(),
                "{nowhere}"
            );
        }

        let header = service(json!({ "sent": sent("header", "X-Text") }));
        assert!(request(&header, &given("a\r\nHost: other"), None, None).is_err());
        assert_eq!(
            request(&header, &given("a"), None, None).unwrap().headers()["x-text"],
            "a"
        );

        let body = |body: &str| {
            let service = service(json!({
                "method": "POST", "effect": "changes", "body": body, "sent": sent("body", "text"),
            }));
            request(&service, &given(nasty), None, None)
                .unwrap()
                .into_body()
        };
        let read: Json = serde_json::from_slice(&body("json")).unwrap();
        assert_eq!(read, json!({ "text": nasty }));
        let form = String::from_utf8(body("form")).unwrap();
        let read = Url::parse(&format!("https://a.com/?{form}")).unwrap();
        assert_eq!(read.query_pairs().count(), 1);
        assert_eq!(read.query_pairs().next().unwrap().1, nasty);
    }

    #[test]
    fn a_value_is_sent_as_its_type() {
        let input = |key: &str, more: Json| {
            let mut input = json!({ "key": key, "labels": { "en": key } });
            input
                .as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            input
        };
        let sent = |place: &str| -> Json {
            let sent = ["count", "urgent", "day", "text"];
            let one = |key| json!({ "place": place, "name": key, "value": { "input": key } });
            sent.map(one).into_iter().collect()
        };
        let inputs = json!([
            input("count", json!({ "type": "number", "required": true })),
            input("urgent", json!({ "type": "boolean" })),
            input("day", json!({ "type": "date" })),
            input("text", json!({})),
        ]);
        let of = |place: &str| {
            service(json!({
                "method": "POST", "effect": "changes", "inputs": inputs, "sent": sent(place),
            }))
        };
        let given = |values: Json| values.as_object().unwrap().clone();
        let body = |values: Json| -> Json {
            let service = of("body");
            let checked = check_inputs(&service, &[], &given(values)).unwrap();
            serde_json::from_slice(request(&service, &checked, None, None).unwrap().body()).unwrap()
        };
        let all = json!({ "count": 2.5, "urgent": false, "day": "2026-03-01", "text": "a" });
        assert_eq!(body(all.clone()), all);
        // A form that only knows texts is understood.
        assert_eq!(
            body(json!({ "count": " 12 ", "urgent": "true", "day": "" })),
            json!({ "count": 12, "urgent": true, "day": null, "text": "" })
        );
        let query = request(&of("query"), &given(all), None, None).unwrap();
        assert_eq!(
            query.uri().query(),
            Some("count=2.5&urgent=false&day=2026-03-01&text=a")
        );

        for (values, field) in [
            (json!({}), "inputs.count"),
            (json!({ "count": "" }), "inputs.count"),
            (json!({ "count": "a lot" }), "inputs.count"),
            (json!({ "count": 1, "urgent": "maybe" }), "inputs.urgent"),
            (json!({ "count": 1, "day": "2026-02-30" }), "inputs.day"),
            (json!({ "count": 1, "text": 3 }), "inputs.text"),
            (json!({ "count": 1, "other": "a" }), "inputs.other"),
        ] {
            let refused = check_inputs(&of("body"), &[], &given(values)).unwrap_err();
            assert_eq!(refused.field(), Some(field));
        }
    }

    #[test]
    fn a_key_goes_where_the_site_wants_it() {
        let key = Secret::new("key", "s3cret").unwrap();
        for (access, header, value) in [
            (
                json!({ "place": "bearer" }),
                "authorization",
                "Bearer s3cret",
            ),
            (
                json!({ "place": "header", "name": "X-Key" }),
                "x-key",
                "s3cret",
            ),
        ] {
            let request = request(
                &service(json!({ "access": access })),
                &given("a"),
                Some(&key),
                None,
            );
            let request = request.unwrap();
            assert_eq!(request.headers()[header], value);
            // Nobody reads it in what is told of the request.
            assert!(!format!("{request:?}").contains("s3cret"));
        }
    }

    #[test]
    fn the_same_call_tells_it() {
        let id = Uuid::now_v7();
        let of = |service: &Definition, same| {
            let request = request(service, &given("a"), None, same).unwrap();
            let told = request.headers().get_all(SAME_CALL).iter();
            told.map(|value| value.to_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let plain = service(json!({}));
        assert_eq!(of(&plain, Some(id)), [id.to_string()]);
        assert_eq!(of(&plain, None), [] as [&str; 0]);
        // The service says what it is itself.
        let own = service(json!({ "sent": sent("header", "idempotency-key") }));
        assert_eq!(of(&own, Some(id)), ["a"]);
    }

    #[test]
    fn only_what_was_asked_for_is_kept() {
        let output =
            |key: &str, path: &[&str]| json!({ "key": key, "labels": { "en": key }, "path": path });
        let service = service(json!({
            "rows": ["features"],
            "outputs": [output("street", &["properties", "name"]), output("lon", &["at", "0"])],
        }));
        let answer = json!({ "count": 2, "features": [
            { "properties": { "name": " 12 quai " }, "at": [5.3, 43.2] },
            { "properties": { "name": null }, "at": [] },
        ] });
        let found = read(&service, &answer).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            (&*found[0]["street"], &*found[0]["lon"]),
            ("12 quai", "5.3")
        );

        for other in [
            json!({}),
            json!({ "features": {} }),
            json!({ "features": [{ "other": 1 }] }),
            json!({ "features": [{ "properties": { "name": { "a": 1 } } }] }),
            json!([1]),
        ] {
            let failure = read(&service, &other).unwrap_err();
            assert_eq!(failure, ServiceFailure::ServiceUnreadable, "{other}");
        }
        // Nothing found is no failure.
        assert_eq!(read(&service, &json!({ "features": [] })).unwrap().len(), 0);
    }

    #[test]
    fn what_came_is_offered() {
        let answer = json!({ "query": "x", "tags": ["a"], "data": { "results": [
            { "street": "12 quai", "geo": { "lat": 1.5 }, "none": null },
        ] } });
        let trial = trial(&service(json!({})), Ok(answer));
        assert_eq!(trial.failure, None);
        assert_eq!(trial.rows, ["data", "results"]);
        let received: Vec<_> = trial
            .received
            .iter()
            .map(|one| one.path.join("."))
            .collect();
        assert_eq!(received, ["geo.lat", "street"]);
    }

    #[test]
    fn a_key_that_comes_back_is_lost() {
        let key = Secret::new("key", "s3cret").unwrap();
        let answer =
            json!({ "a": "Bearer s3cret", "s3cret": 1, "b": [{ "c": "s3cret" }], "d": "x" });
        let cleaned = cleaned(answer, Some(&key));
        assert_eq!(
            cleaned,
            json!({ "a": null, "b": [{ "c": null }], "d": "x" })
        );
    }
}

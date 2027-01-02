//! Numbers that records get by themselves, and that a script of the tenant writes.
//!
//! No script runs while a transaction is open. So whatever makes a record is done twice: the
//! first time says which numbers are missing, and nothing of it is saved. They are worked out,
//! then it is done again with them. When someone else took one meanwhile, the database refuses
//! it, and it is done again with the next one.
//!
//! [`again`] is around all that can make a record: the requests, the messages that come in, the
//! reactions to events, the long works. [`take`] is called where a record is written, and
//! [`reads`] where a rule is.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use axum::body::{Body, Bytes};
use axum::extract::{Request, State};
use axum::http::{Method, header};
use axum::middleware::Next;
use axum::response::Response;
use crm_scripts::{Failure, Reads};
use futures_util::{StreamExt, stream};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::{Context, Db, Error, Result};

/// How many numbers are tried for one record before it is refused.
pub const MAX_TRIES: usize = 100;
/// Something that changes each time it is done is not done again for ever.
const MAX_TIMES: usize = MAX_TRIES + 50;
/// From then on, the number worked out for a record that is not quite the same will do.
const PATIENCE: usize = 5;

/// A request that holds more than this brings files, and no record.
const MAX_BODY: usize = 8 * 1024 * 1024;

/// A number that a record lacks.
#[derive(Clone, Debug)]
pub struct Wanted {
    /// The field that has it.
    pub field: Uuid,
    /// What its record says, for the rule.
    pub data: Value,
    /// How many were tried already.
    pub tries: usize,
}

struct Entry {
    wanted: Wanted,
    /// Of the record, without what is drawn again each time.
    looks: String,
    /// Or why there is none, as an [`Error`] tells it.
    number: Option<std::result::Result<String, Map<String, Value>>>,
    /// By the current time.
    used: bool,
}

#[derive(Default)]
struct Scope {
    entries: Vec<Entry>,
    rules: HashMap<String, Option<std::result::Result<Reads, Failure>>>,
    times: usize,
    /// It cannot be saved this time.
    lacks: bool,
    /// It was not.
    halted: bool,
}

tokio::task_local! {
    static SCOPE: Arc<Mutex<Scope>>;
}

fn lock(scope: &Mutex<Scope>) -> MutexGuard<'_, Scope> {
    scope.lock().unwrap_or_else(PoisonError::into_inner)
}

fn here<T>(look: impl FnOnce(&mut Scope) -> T) -> Result<T> {
    let found = SCOPE.try_with(|scope| look(&mut lock(scope)));
    found.map_err(|_| Error::Internal("nobody works out numbers here".to_owned()))
}

/// Which one it is, to say that it is [`taken`].
#[derive(Clone, Copy, Debug)]
pub struct Spot(usize);

/// The number of a new record, for this field. `None` if it is not known yet: what is being
/// done will not be saved, and is done again once it is. An error if there can be none.
pub fn take(field: Uuid, data: &Value) -> Result<Option<(String, Spot)>> {
    here(|scope| scope.take(field, data))?
}

impl Scope {
    fn take(&mut self, field: Uuid, data: &Value) -> Result<Option<(String, Spot)>> {
        let looks = looks(data);
        let free = |one: &Entry| one.wanted.field == field && !one.used;
        let same = |one: &Entry| free(one) && one.looks == looks;
        let mut found = self.entries.iter().position(same);
        if found.is_none() && self.times >= PATIENCE {
            found = self.entries.iter().position(free);
        }
        let Some(at) = found else {
            self.entries.push(Entry {
                wanted: Wanted {
                    field,
                    data: data.clone(),
                    tries: 0,
                },
                looks,
                number: None,
                used: true,
            });
            self.lacks = true;
            return Ok(None);
        };
        let entry = &mut self.entries[at];
        entry.used = true;
        match &entry.number {
            Some(Ok(number)) => Ok(Some((number.clone(), Spot(at)))),
            Some(Err(why)) => Err(Error::conflict(why.clone())),
            None => {
                self.lacks = true;
                Ok(None)
            }
        }
    }
}

/// Two records that are made the same way have other ids each time.
fn looks(data: &Value) -> String {
    fn plain(value: &Value) -> Value {
        match value {
            Value::String(text) if Uuid::try_parse(text).is_ok() => "id".into(),
            Value::Array(all) => all.iter().map(plain).collect(),
            Value::Object(all) => {
                let all = all.iter().map(|(key, one)| (key.clone(), plain(one)));
                Value::Object(all.collect())
            }
            other => other.clone(),
        }
    }
    plain(data).to_string()
}

/// Someone else has this number: the next one will be tried. Nothing more can be done this
/// time, but to return this.
pub fn taken(spot: Spot) -> Error {
    let _ = here(|scope| {
        if let Some(entry) = scope.entries.get_mut(spot.0) {
            entry.number = None;
        }
        scope.halted = true;
    });
    Error::Again
}

/// What the rule of a number reads, or why it cannot be read.
pub fn reads(rule: &str) -> Result<std::result::Result<Reads, Failure>> {
    here(|scope| match scope.rules.get(rule) {
        Some(Some(found)) => Ok(found.clone()),
        _ => {
            scope.rules.insert(rule.to_owned(), None);
            scope.halted = true;
            Err(Error::Again)
        }
    })?
}

/// Refuses to save while something is missing.
pub(crate) fn check() -> Result<()> {
    let halted = here(|scope| {
        scope.halted |= scope.lacks;
        scope.halted
    });
    match halted {
        Ok(true) => Err(Error::Again),
        _ => Ok(()),
    }
}

/// Does something that may make records, as many times as it takes for them to have their
/// numbers. It saves all that it does at once, or nothing. What does more than that has one of
/// these around each part.
pub async fn again<T, F>(db: &Db, tenant: Uuid, mut work: impl FnMut() -> F) -> T
where
    F: Future<Output = T>,
{
    let scope = Arc::<Mutex<Scope>>::default();
    loop {
        let done = SCOPE.scope(scope.clone(), work()).await;
        let (numbers, rules) = {
            let mut scope = lock(&scope);
            let halted = std::mem::take(&mut scope.halted);
            scope.lacks = false;
            scope.times += 1;
            if !halted || scope.times > MAX_TIMES {
                return done;
            }
            let entries = scope.entries.iter().enumerate();
            let numbers: Vec<_> = entries
                .filter(|(_, one)| one.used && one.number.is_none())
                .map(|(at, one)| (at, one.wanted.clone()))
                .collect();
            let rules = scope.rules.iter().filter(|(_, found)| found.is_none());
            let rules: Vec<_> = rules.map(|(rule, _)| rule.clone()).collect();
            scope.entries.iter_mut().for_each(|one| one.used = false);
            (numbers, rules)
        };
        for rule in rules {
            let found = db.scripts().reads_rule(tenant, &rule).await;
            lock(&scope).rules.insert(rule, Some(found));
        }
        for (at, mut wanted) in numbers {
            let number = match number(db, tenant, &mut wanted).await {
                Ok(number) => Ok(number),
                Err(error) => match error.reason() {
                    Some(why) => Err(why.clone()),
                    None => {
                        tracing::error!(?error, %tenant, "a number could not be worked out");
                        return done;
                    }
                },
            };
            let entry = &mut lock(&scope).entries[at];
            entry.wanted = wanted;
            entry.number = Some(number);
        }
    }
}

async fn number(db: &Db, tenant: Uuid, wanted: &mut Wanted) -> Result<String> {
    let ctx = Context::unrestricted(tenant, "system:numbers");
    for module in db.settings().modules() {
        if let Some(number) = module.number(db, &ctx, wanted).await? {
            return Ok(number);
        }
    }
    Err(Error::Internal("nobody works out this number".to_owned()))
}

/// Does a request again if it takes that: see [`again`].
pub(crate) async fn replay(
    State(db): State<Db>,
    ctx: Context,
    request: Request,
    next: Next,
) -> Response {
    let (head, body) = request.into_parts();
    let has = |name| head.headers.get(name).and_then(|one| one.to_str().ok());
    let is_file = has(header::CONTENT_TYPE).is_some_and(|kind| !kind.contains("json"));
    let size = has(header::CONTENT_LENGTH).and_then(|size| size.parse::<usize>().ok());
    if head.method == Method::GET || is_file || size.is_some_and(|size| size > MAX_BODY) {
        return next.run(Request::from_parts(head, body)).await;
    }
    let body = match whole(body).await {
        Ok(body) => body,
        // A file that does not say so, or more than what is kept: whoever reads it has their
        // own limit.
        Err(body) => return next.run(Request::from_parts(head, body)).await,
    };
    let work = || {
        let request = Request::from_parts(head.clone(), Body::from(body.clone()));
        next.clone().run(request)
    };
    again(&db, ctx.tenant_id(), work).await
}

/// All of a body, or the same one if it is too long or if it stops before its end.
async fn whole(body: Body) -> std::result::Result<Bytes, Body> {
    let mut left = body.into_data_stream();
    let (mut parts, mut size) = (Vec::new(), 0);
    while let Some(part) = left.next().await {
        size += part.as_ref().map_or(0, Bytes::len);
        let stops = part.is_err() || size > MAX_BODY;
        parts.push(part);
        if stops {
            return Err(Body::from_stream(stream::iter(parts).chain(left)));
        }
    }
    let parts = parts.into_iter().flatten().collect::<Vec<_>>();
    Ok(parts.concat().into())
}

#[cfg(test)]
mod tests {
    use axum::body::to_bytes;
    use serde_json::json;

    use super::*;

    fn ready(scope: &mut Scope, numbers: &[&str]) {
        for (entry, number) in scope.entries.iter_mut().zip(numbers) {
            entry.number = Some(Ok((*number).to_owned()));
            entry.used = false;
        }
        scope.times += 1;
    }

    #[test]
    fn each_record_gets_the_number_that_was_worked_out_for_it() {
        let (mut scope, field) = (Scope::default(), Uuid::now_v7());
        let of = |name: &str| json!({ "name": name, "account": Uuid::now_v7() });
        for name in ["a", "b", "b"] {
            assert!(scope.take(field, &of(name)).unwrap().is_none());
        }
        assert!(scope.lacks);
        ready(&mut scope, &["1", "2", "3"]);
        // The first one is not made any more: the others keep theirs.
        for expected in ["2", "3"] {
            let (number, _) = scope.take(field, &of("b")).unwrap().unwrap();
            assert_eq!(number, expected);
        }
        assert!(scope.take(field, &of("b")).unwrap().is_none());
        assert!(scope.take(Uuid::now_v7(), &of("a")).unwrap().is_none());
    }

    #[test]
    fn what_changes_each_time_ends_with_a_number() {
        let (mut scope, field) = (Scope::default(), Uuid::now_v7());
        scope.take(field, &json!({ "at": 1 })).unwrap();
        ready(&mut scope, &["1"]);
        assert!(scope.take(field, &json!({ "at": 2 })).unwrap().is_none());
        ready(&mut scope, &["1", "2"]);
        scope.times = PATIENCE;
        assert!(scope.take(field, &json!({ "at": 3 })).unwrap().is_some());
    }

    #[tokio::test]
    async fn what_is_too_long_to_be_kept_goes_through_as_it_is() {
        for (size, kept) in [(0, true), (MAX_BODY, true), (MAX_BODY + 1, false)] {
            let sent: Vec<u8> = (0..=u8::MAX).cycle().take(size).collect();
            let parts = sent.chunks(65_536).map(Bytes::copy_from_slice);
            let parts: Vec<_> = parts.map(Ok::<_, std::io::Error>).collect();
            let got = match whole(Body::from_stream(stream::iter(parts))).await {
                Ok(body) => body,
                Err(body) => {
                    assert!(!kept);
                    to_bytes(body, usize::MAX).await.unwrap()
                }
            };
            assert!(got == sent, "{size}");
        }
    }

    #[test]
    fn why_there_is_none_is_told() {
        let (mut scope, field) = (Scope::default(), Uuid::now_v7());
        scope.take(field, &json!({})).unwrap();
        ready(&mut scope, &["1"]);
        let why = json!({ "reason": "counter_stuck" });
        scope.entries[0].number = Some(Err(why.as_object().unwrap().clone()));
        let refused = scope.take(field, &json!({})).unwrap_err();
        assert_eq!(refused.reason().unwrap()["reason"], "counter_stuck");
    }
}

//! Calls a service written in Rust, and brings its file.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Instant;

use crm_kernel::registries::{self, Package};
use crm_kernel::services::Caller;
use crm_kernel::{Context, Db, Error, Reason as Common, Result, TenantTx};
use crm_sandbox::{Failure, MAX_MEMORY, MAX_TIME, RustFile, Unusable, Wrong};
use serde::Serialize;
use serde_json::{Map, Value};
use tokio::sync::Semaphore;
use ts_rs::TS;
use uuid::Uuid;

use super::{RustContent, RustDefinition, RustKind, labels_of};
use crate::Reason;
use crate::base;
use crate::call::Inputs;
use crate::model::Found;

/// Files that stay ready to be called, the last used ones.
const READY: usize = 16;
/// Calls of a single company at the same time: one that computes for long keeps nobody else
/// waiting.
const AT_ONCE: usize = 2;

static FILES: Mutex<VecDeque<(String, Arc<RustFile>)>> = Mutex::new(VecDeque::new());
/// Of all the companies together: what is computed never takes the whole machine.
static PLACES: LazyLock<Semaphore> = LazyLock::new(|| {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    Semaphore::new((cores * 2).max(AT_ONCE * 2))
});
static TURNS: LazyLock<Mutex<HashMap<Uuid, Arc<Semaphore>>>> = LazyLock::new(Mutex::default);

fn turns_of(tenant: Uuid) -> Arc<Semaphore> {
    let mut turns = TURNS.lock().expect("never poisoned");
    let own = turns
        .entry(tenant)
        .or_insert_with(|| Arc::new(Semaphore::new(AT_ONCE)));
    own.clone()
}

fn known(digest: &str) -> Option<Arc<RustFile>> {
    let mut files = FILES.lock().expect("never poisoned");
    let at = files.iter().position(|(one, _)| one == digest)?;
    let found = files.remove(at)?;
    let file = found.1.clone();
    files.push_front(found);
    Some(file)
}

/// Computes on a thread of its own: it can take long.
async fn apart<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T> {
    let done = tokio::task::spawn_blocking(work).await;
    done.map_err(|error| Error::Internal(format!("a service in Rust: {error}")))
}

async fn open(
    digest: &str,
    bytes: Vec<u8>,
) -> Result<std::result::Result<Arc<RustFile>, Unusable>> {
    if let Some(file) = known(digest) {
        return Ok(Ok(file));
    }
    let opened = apart(move || RustFile::open(&bytes)).await?;
    Ok(opened.map(|file| {
        let file = Arc::new(file);
        let mut files = FILES.lock().expect("never poisoned");
        files.push_front((digest.to_owned(), file.clone()));
        files.truncate(READY);
        file
    }))
}

/// Why a package gives no service.
fn unusable(error: Unusable) -> Error {
    let reason = match error {
        Unusable::TooBig { max } => Common::PackageTooBig {
            max: max / (1024 * 1024),
        },
        Unusable::Asks(what) => {
            return Error::invalid(Reason::RustFileAsks { what }).on("package");
        }
        error => {
            tracing::info!(%error, "a file of a registry is not one of services");
            Common::PackageNotService
        }
    };
    Error::invalid(reason).on("package")
}

/// A version of a package as its registry has it, and what it tells. Nobody kept it yet.
pub struct Brought {
    registry: String,
    package: Package,
    pub services: Vec<(crm_kernel::culture::Labels, RustContent)>,
}

/// Whoever asks has checked the right to build, and has no transaction open.
pub async fn bring(
    db: &Db,
    ctx: &Context,
    caller: &Caller,
    (registry, package, version): (&str, &str, &str),
) -> Result<Brought> {
    let package = caller.package(db, ctx, registry, package, version).await?;
    let opened = open(&package.digest, package.file.clone()).await?;
    let services = opened.map_err(unusable)?.description().services.clone();
    Ok(Brought {
        registry: registry.to_owned(),
        package,
        services: services
            .iter()
            .map(|one| (labels_of(&one.label), one.into()))
            .collect(),
    })
}

impl Brought {
    /// Keeps the file for good, and gives what a module keeps of this service.
    pub async fn keep(self, db: &Db, content: RustContent) -> Result<RustDefinition> {
        let digest = registries::keep(db, &self.package.file).await?;
        Ok(RustDefinition {
            registry: self.registry,
            package: self.package.name,
            version: self.package.version,
            digest,
            content,
        })
    }
}

/// A decimal as it travels: see [`crm_sandbox`].
fn decimal(value: &Value) -> Option<String> {
    let number = value.as_number()?;
    if let Some(whole) = number.as_i64() {
        return Some(whole.to_string());
    }
    // Never written with an exponent.
    Some(number.as_f64()?.to_string())
}

/// The values as the file reads them.
fn given(content: &RustContent, values: &Inputs) -> Map<String, Value> {
    let given = values.iter().map(|(key, value)| {
        let field = content.inputs.iter().find(|one| one.key == *key);
        let is_decimal = field.is_some_and(|one| {
            matches!(
                one.kind,
                RustKind::Number | RustKind::Amount | RustKind::Percentage
            )
        });
        let written = is_decimal.then(|| decimal(value)).flatten();
        (
            key.clone(),
            written.map_or_else(|| value.clone(), Value::from),
        )
    });
    given.collect()
}

/// What it gives, as the other services do: each value as a text, in the order that it tells.
/// `432.00` is the number 432.
fn found(content: &RustContent, mut values: Map<String, Value>) -> Found {
    let outputs = content.outputs.iter();
    outputs
        .filter_map(|one| {
            let text = match values.remove(&one.key)? {
                Value::Null => return None,
                Value::String(text) => text,
                other => other.to_string(),
            };
            let text = match one.kind {
                RustKind::Number | RustKind::Amount | RustKind::Percentage
                    if text.contains('.') =>
                {
                    text.trim_end_matches('0').trim_end_matches('.').to_owned()
                }
                _ => text,
            };
            Some((one.key.clone(), text))
        })
        .collect()
}

/// What people are told when it gives no result.
fn failed(content: &RustContent, failure: Failure) -> Error {
    let reason = match failure {
        Failure::Refused { label, .. } => Reason::RustRefused {
            message: labels_of(&label),
        },
        Failure::Crashed => Reason::RustCrashed,
        Failure::TooLong => Reason::RustTooLong {
            seconds: MAX_TIME.as_secs(),
        },
        Failure::TooMuchMemory => Reason::RustTooMuchMemory {
            mebibytes: MAX_MEMORY / (1024 * 1024),
        },
        Failure::TooBig => Reason::RustValuesTooBig,
        Failure::Unknown => Reason::RustServiceGone {
            service: content.service.clone(),
        },
        Failure::Answer(mistakes) => {
            let wrong = mistakes.first().and_then(|one| {
                let mut outputs = content.outputs.iter();
                outputs.find(|output| output.key == one.field)
            });
            Reason::RustAnswerWrong {
                field: wrong.map(|one| one.labels.clone()),
            }
        }
        Failure::Inputs(mistakes) => {
            let Some(mistake) = mistakes.into_iter().next() else {
                return Error::Internal("a service refused its values without any".to_owned());
            };
            let on = format!("inputs.{}", mistake.field);
            return match mistake.wrong {
                Wrong::Missing => Error::invalid(Common::Required),
                Wrong::Unknown => Error::invalid(Reason::UnknownInput { key: mistake.field }),
                Wrong::Type | Wrong::Choice => Error::invalid(crm_schemas::Reason::UnknownValue),
            }
            .on(on);
        }
    };
    Error::conflict(reason)
}

async fn run(
    tenant: Uuid,
    definition: &RustDefinition,
    file: Arc<RustFile>,
    values: &Inputs,
) -> Result<Found> {
    let content = &definition.content;
    let (service, values) = (content.service.clone(), given(content, values));
    let turns = turns_of(tenant);
    let closed = |_| Error::Internal("no place is ever closed".to_owned());
    let _turn = turns.acquire().await.map_err(closed)?;
    let _place = PLACES.acquire().await.map_err(closed)?;
    let answer = apart(move || file.call(&service, &values)).await?;
    let answer = answer.map_err(|failure| failed(content, failure))?;
    Ok(found(content, answer))
}

async fn opened(definition: &RustDefinition, bytes: Option<Vec<u8>>) -> Result<Arc<RustFile>> {
    let missing = || Error::conflict(Reason::RustFileMissing);
    let file = open(&definition.digest, bytes.ok_or_else(missing)?).await?;
    // It was open once already: see [`bring`].
    file.map_err(|error| Error::Internal(format!("a file that was kept: {error}")))
}

/// Gives the values to the service, in the transaction of whoever calls. They are right.
pub async fn compute(
    tx: &mut TenantTx,
    definition: &RustDefinition,
    values: &Inputs,
) -> Result<Found> {
    let file = match known(&definition.digest) {
        Some(file) => file,
        None => {
            opened(
                definition,
                registries::kept_for(tx, &definition.digest).await?,
            )
            .await?
        }
    };
    run(tx.tenant_id(), definition, file, values).await
}

/// The same with no transaction open.
pub async fn computed(
    db: &Db,
    ctx: &Context,
    definition: &RustDefinition,
    values: &Inputs,
) -> Result<Found> {
    let file = match known(&definition.digest) {
        Some(file) => file,
        None => opened(definition, registries::kept(db, &definition.digest).await?).await?,
    };
    run(ctx.tenant_id(), definition, file, values).await
}

/// What comes of trying a service: a result, or why there is none.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct RustTrial {
    /// By key of what it gives: numbers and dates as texts.
    #[ts(type = "Record<string, string> | null")]
    pub outputs: Option<Found>,
    /// As an error tells it.
    pub trouble: Option<Value>,
    /// How long it took, in milliseconds.
    pub milliseconds: u32,
}

/// Refuses only what was typed wrong: all the rest is an answer.
pub async fn tried(
    db: &Db,
    ctx: &Context,
    definition: &RustDefinition,
    values: &Inputs,
) -> Result<RustTrial> {
    let values = base::check(&definition.content.fields(), &[], values)?;
    let start = Instant::now();
    let done = computed(db, ctx, definition, &values).await;
    let milliseconds = u32::try_from(start.elapsed().as_millis()).unwrap_or(u32::MAX);
    let (outputs, trouble) = match done {
        Ok(outputs) => (Some(outputs), None),
        Err(error) => match (&error, error.reason()) {
            (Error::Conflict(_), Some(reason)) => (None, Some(Value::Object(reason.clone()))),
            _ => return Err(error),
        },
    };
    Ok(RustTrial {
        outputs,
        trouble,
        milliseconds,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::rust::RustField;

    fn content() -> RustContent {
        let field = |key: &str, kind| RustField {
            key: key.to_owned(),
            labels: crm_kernel::culture::Labels::in_every_language(key),
            kind,
            required: false,
            choices: Vec::new(),
        };
        RustContent {
            service: "price".to_owned(),
            description: crm_kernel::culture::Labels::default(),
            inputs: vec![
                field("price", RustKind::Amount),
                field("code", RustKind::Text),
            ],
            outputs: vec![
                field("total", RustKind::Amount),
                field("free", RustKind::YesNo),
                field("code", RustKind::Text),
            ],
            refusals: Vec::new(),
        }
    }

    #[test]
    fn a_number_is_given_without_exponent() {
        for (value, text) in [
            (json!(4), "4"),
            (json!(-12.5), "-12.5"),
            (json!(1e21), "1000000000000000000000"),
            (json!(0.000_000_1), "0.0000001"),
        ] {
            let values = Inputs::from_iter([("price".to_owned(), value)]);
            assert_eq!(given(&content(), &values)["price"], text);
        }
        let values = Inputs::from_iter([("code".to_owned(), json!("12"))]);
        assert_eq!(given(&content(), &values)["code"], "12");
    }

    #[test]
    fn a_result_is_told_in_the_order_of_the_service() {
        let values = json!({ "code": "1.50", "free": true, "total": "432.00" });
        let Value::Object(values) = values else {
            unreachable!()
        };
        let found = found(&content(), values);
        let found: Vec<_> = found
            .iter()
            .map(|(key, text)| (key.as_str(), text.as_str()))
            .collect();
        assert_eq!(
            found,
            [("total", "432"), ("free", "true"), ("code", "1.50")]
        );
    }

    #[test]
    fn a_wrong_answer_names_what_is_wrong() {
        let mistake = crm_sandbox::Mistake {
            field: "total".to_owned(),
            wrong: Wrong::Type,
        };
        let error = failed(&content(), Failure::Answer(vec![mistake]));
        let reason = error.reason().unwrap();
        assert_eq!(reason["reason"], "rust_answer_wrong");
        assert_eq!(reason["field"]["fr"], "total");
    }
}

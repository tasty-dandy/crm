use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Map, Value, json};
use wasmi::errors::LimiterError;
use wasmi::{
    Config, EnforcedLimits, Engine, Error, Instance, Linker, Memory, Module, ResourceLimiter,
    Store, TrapCode, TypedFunc, TypedResumableCall, WasmParams, WasmResults,
};

use crate::value::mistakes;
use crate::{Description, MAX_FILE, MAX_JSON, MAX_MEMORY, MAX_TIME, Mistake, Texts, Unreadable};

/// The clock is looked at each time that this much work is done: a few milliseconds.
const WORK: u64 = 5_000_000;

/// Why a file is not one of services.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unusable {
    #[error("the file is bigger than {max} bytes")]
    TooBig { max: usize },
    /// Not WebAssembly, or not what the library makes.
    #[error("not a file of services: {0}")]
    NotServices(String),
    /// It wants something from outside: network, files, clock…
    #[error("the file asks for something outside of it: {}", .0.join(", "))]
    Asks(Vec<String>),
    #[error(transparent)]
    Unreadable(#[from] Unreadable),
    /// It fails as soon as it is asked what it holds.
    #[error("the file cannot tell what it holds: {0}")]
    Silent(Box<Failure>),
}

/// Why a call gave no result.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
    #[error("no such service")]
    Unknown,
    #[error("these values do not suit the service")]
    Inputs(Vec<Mistake>),
    #[error("the values are bigger than {} bytes", MAX_JSON)]
    TooBig,
    /// One of the answers that the service tells it can give.
    #[error("the service refused: {key}")]
    Refused { key: String, label: Texts },
    /// It stopped in the middle.
    #[error("the service crashed")]
    Crashed,
    #[error("the service did not end in time")]
    TooLong,
    #[error("the service took too much memory")]
    TooMuchMemory,
    /// What it gave back is not what it tells: empty when it is not even readable.
    #[error("the service gave back something else than what it tells")]
    Answer(Vec<Mistake>),
}

/// A file of services, ready to be called, several times and at once if need be.
pub struct RustFile {
    // With its own engine, which keeps what it compiled until it is dropped.
    engine: Engine,
    module: Module,
    description: Description,
    max_time: Duration,
}

/// What a service answers.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Answer {
    Ok(Map<String, Value>),
    Refused(String),
}

impl RustFile {
    /// Reads a file and what it tells about itself.
    pub fn open(bytes: &[u8]) -> Result<Self, Unusable> {
        if bytes.len() > MAX_FILE {
            return Err(Unusable::TooBig { max: MAX_FILE });
        }
        // The engine also reads the text form of WebAssembly, for its own tests.
        if !bytes.starts_with(b"\0asm") {
            return Err(Unusable::NotServices("not WebAssembly".into()));
        }
        let mut config = Config::default();
        config
            .consume_fuel(true)
            .allow_start_fn(false)
            .ignore_custom_sections(true)
            .enforced_limits(EnforcedLimits::strict());
        let engine = Engine::new(&config);
        let module = Module::new(&engine, bytes)
            .map_err(|error| Unusable::NotServices(error.to_string()))?;
        let asked: Vec<_> = (module.imports())
            .map(|import| format!("{}.{}", import.module(), import.name()))
            .take(20)
            .collect();
        if !asked.is_empty() {
            return Err(Unusable::Asks(asked));
        }
        for name in ["memory", "crm_alloc", "crm_describe", "crm_call"] {
            if module.get_export(name).is_none() {
                return Err(Unusable::NotServices(format!("no {name}")));
            }
        }
        let mut file = Self {
            engine,
            module,
            description: Description {
                format: 0,
                needs: vec![],
                services: vec![],
            },
            max_time: MAX_TIME,
        };
        let described = (file.start())
            .and_then(|mut call| call.describe())
            .map_err(|failure| Unusable::Silent(Box::new(failure)))?;
        file.description = Description::read(&described)?;
        Ok(file)
    }

    pub fn description(&self) -> &Description {
        &self.description
    }

    /// Calls one of its services. Nothing is kept from one call to the next: each has a memory
    /// of its own. It computes, so it must not be awaited on a thread that serves others.
    pub fn call(
        &self,
        service: &str,
        inputs: &Map<String, Value>,
    ) -> Result<Map<String, Value>, Failure> {
        let told = self.description.service(service).ok_or(Failure::Unknown)?;
        let wrong = mistakes(&told.inputs, inputs);
        if !wrong.is_empty() {
            return Err(Failure::Inputs(wrong));
        }
        let asked = json!({"service": service, "inputs": inputs}).to_string();
        if asked.len() > MAX_JSON {
            return Err(Failure::TooBig);
        }
        let answer = self.start()?.call(asked.as_bytes())?;
        match serde_json::from_slice(&answer) {
            Ok(Answer::Ok(outputs)) => {
                let wrong = mistakes(&told.outputs, &outputs);
                (wrong.is_empty().then_some(outputs)).ok_or(Failure::Answer(wrong))
            }
            Ok(Answer::Refused(key)) => {
                let refusal = told.refusals.iter().find(|refusal| refusal.key == key);
                let refusal = refusal.ok_or_else(|| Failure::Answer(vec![]))?;
                let label = refusal.label.clone();
                Err(Failure::Refused { key, label })
            }
            Err(_) => Err(Failure::Answer(vec![])),
        }
    }

    fn start(&self) -> Result<Call, Failure> {
        let mut store = Store::new(&self.engine, Limits { over: false });
        store.limiter(|limits| limits);
        let until = Instant::now() + self.max_time;
        // There is fuel: see `consume_fuel`.
        let _ = store.set_fuel(WORK);
        let started = Linker::new(&self.engine).instantiate_and_start(&mut store, &self.module);
        let instance = started.map_err(|error| failure(&store, &error))?;
        let memory = instance.get_memory(&store, "memory");
        let memory = memory.ok_or_else(|| Failure::Answer(vec![]))?;
        Ok(Call {
            store,
            instance,
            memory,
            until,
        })
    }
}

/// What a call can take. What it asks beyond that is refused, and it usually crashes then: the
/// reason is kept here.
struct Limits {
    over: bool,
}

impl ResourceLimiter for Limits {
    fn memory_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> Result<bool, LimiterError> {
        self.over |= desired > MAX_MEMORY;
        Ok(desired <= MAX_MEMORY)
    }

    fn table_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> Result<bool, LimiterError> {
        let right = desired <= 100_000;
        self.over |= !right;
        Ok(right)
    }

    fn instances(&self) -> usize {
        1
    }

    fn tables(&self) -> usize {
        10
    }

    fn memories(&self) -> usize {
        1
    }
}

fn failure(store: &Store<Limits>, error: &Error) -> Failure {
    let full = matches!(
        error.as_trap_code(),
        Some(TrapCode::GrowthOperationLimited | TrapCode::OutOfSystemMemory)
    );
    if full || store.data().over {
        Failure::TooMuchMemory
    } else {
        Failure::Crashed
    }
}

struct Call {
    store: Store<Limits>,
    instance: Instance,
    memory: Memory,
    until: Instant,
}

impl Call {
    fn describe(&mut self) -> Result<Vec<u8>, Failure> {
        let described = self.run("crm_describe", ())?;
        self.read(described)
    }

    fn call(&mut self, asked: &[u8]) -> Result<Vec<u8>, Failure> {
        let len = u32::try_from(asked.len()).map_err(|_| Failure::TooBig)?;
        let at: u32 = self.run("crm_alloc", len)?;
        let written = (self.memory).write(&mut self.store, at as usize, asked);
        written.map_err(|_| Failure::Answer(vec![]))?;
        let answer = self.run("crm_call", (at, len))?;
        self.read(answer)
    }

    /// Where and how long, in a single number: the two halves.
    fn read(&self, place: u64) -> Result<Vec<u8>, Failure> {
        let at = (place >> 32) as usize;
        let len = (place & 0xffff_ffff) as usize;
        if len > MAX_JSON {
            return Err(Failure::Answer(vec![]));
        }
        let bytes = self.memory.data(&self.store).get(at..at + len);
        Ok(bytes.ok_or_else(|| Failure::Answer(vec![]))?.to_vec())
    }

    fn run<P: WasmParams, R: WasmResults>(&mut self, name: &str, with: P) -> Result<R, Failure> {
        let function: TypedFunc<P, R> = (self.instance)
            .get_typed_func(&self.store, name)
            .map_err(|_| Failure::Answer(vec![]))?;
        let mut state = function.call_resumable(&mut self.store, with);
        loop {
            match state.map_err(|error| failure(&self.store, &error))? {
                TypedResumableCall::Finished(result) => return Ok(result),
                TypedResumableCall::OutOfFuel(stopped) => {
                    if Instant::now() >= self.until {
                        return Err(Failure::TooLong);
                    }
                    let _ = (self.store).set_fuel(WORK.max(stopped.required_fuel()));
                    state = stopped.resume(&mut self.store);
                }
                // It calls nothing outside.
                TypedResumableCall::HostTrap(_) => return Err(Failure::Crashed),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Wrong;

    /// A file that tells `description`, and whose only function to call does `body`: with a
    /// memory of a page, a description at 1024, and `answer` at 32768.
    fn file(description: &Value, answer: &str, body: &str, more: &str) -> Vec<u8> {
        let hex =
            |text: &str| -> String { text.bytes().map(|byte| format!("\\{byte:02x}")).collect() };
        let description = description.to_string();
        let place = |at: u64, text: &str| at << 32 | text.len() as u64;
        let wat = format!(
            r#"(module {more}
                (memory (export "memory") 1)
                (global $calls (mut i32) (i32.const 0))
                (data (i32.const 1024) "{}")
                (data (i32.const 32768) "{}")
                (func (export "crm_alloc") (param i32) (result i32) (i32.const 49152))
                (func (export "crm_describe") (result i64) (i64.const {}))
                (func $call (export "crm_call") (param i32 i32) (result i64) {body}
                    (i64.const {})))"#,
            hex(&description),
            hex(answer),
            place(1024, &description),
            place(32768, answer),
        );
        wat::parse_str(wat).unwrap()
    }

    fn described() -> Value {
        json!({"format": 1, "services": [{
            "key": "price", "label": {"fr": "Calculer un prix"},
            "inputs": [
                {"key": "quantity", "label": {"fr": "Quantité"}, "type": "number", "required": true},
                {"key": "on", "label": {"fr": "Le"}, "type": "date", "required": false},
            ],
            "outputs": [
                {"key": "total", "label": {"fr": "Total"}, "type": "amount", "required": true},
            ],
            "refusals": [{"key": "too_large", "label": {"fr": "Remise trop grande"}}],
        }]})
    }

    fn inputs(json: Value) -> Map<String, Value> {
        serde_json::from_value(json).unwrap()
    }

    fn call(answer: &str, body: &str) -> Result<Map<String, Value>, Failure> {
        let mut file = RustFile::open(&file(&described(), answer, body, "")).unwrap();
        file.max_time = Duration::from_millis(200);
        file.call("price", &inputs(json!({"quantity": "2"})))
    }

    const RIGHT: &str = r#"{"ok": {"total": "432.00"}}"#;

    #[test]
    fn a_service_answers_with_what_it_tells() {
        assert_eq!(call(RIGHT, "").unwrap(), inputs(json!({"total": "432.00"})));
        let refused = call(r#"{"refused": "too_large"}"#, "");
        let label = Texts::from([("fr".to_owned(), "Remise trop grande".to_owned())]);
        let key = "too_large".to_owned();
        assert_eq!(refused, Err(Failure::Refused { key, label }));
    }

    #[test]
    fn values_that_do_not_suit_never_reach_it() {
        // It would crash.
        let file = file(&described(), RIGHT, "(unreachable)", "");
        let file = RustFile::open(&file).unwrap();
        let wrong = |json: Value| match file.call("price", &inputs(json)) {
            Err(Failure::Inputs(wrong)) => {
                let wrong = wrong.into_iter().map(|one| (one.field, one.wrong));
                wrong.collect::<Vec<_>>()
            }
            other => panic!("{other:?}"),
        };
        assert_eq!(wrong(json!({})), [("quantity".into(), Wrong::Missing)]);
        // A number is a text: nothing goes through floating point.
        let number = wrong(json!({"quantity": 2, "on": "2027-02-30", "colour": "red"}));
        let expected = [
            ("quantity".into(), Wrong::Type),
            ("on".into(), Wrong::Type),
            ("colour".into(), Wrong::Unknown),
        ];
        assert_eq!(number, expected);
        let unknown = file.call("other", &Map::new());
        assert_eq!(unknown, Err(Failure::Unknown));
    }

    #[test]
    fn an_answer_of_another_type_is_told() {
        let wrong = |answer| match call(answer, "") {
            Err(Failure::Answer(wrong)) => wrong.len(),
            other => panic!("{other:?}"),
        };
        assert_eq!(wrong(r#"{"ok": {"total": 432}}"#), 1);
        assert_eq!(wrong(r#"{"ok": {}}"#), 1);
        assert_eq!(wrong(r#"{"refused": "unheard_of"}"#), 0);
        assert_eq!(wrong("nothing readable"), 0);
    }

    #[test]
    fn a_call_is_stopped_when_it_crashes_or_takes_too_much() {
        assert_eq!(call(RIGHT, "(unreachable)"), Err(Failure::Crashed));
        let deeper = "(drop (call $call (i32.const 0) (i32.const 0)))";
        assert_eq!(call(RIGHT, deeper), Err(Failure::Crashed));
        assert_eq!(call(RIGHT, "(loop $l (br $l))"), Err(Failure::TooLong));
        // What Rust does when it is given no memory.
        let hungry = "(if (i32.eq (memory.grow (i32.const 2000)) (i32.const -1))
            (then (unreachable)))";
        assert_eq!(call(RIGHT, hungry), Err(Failure::TooMuchMemory));
        // Within its right.
        assert!(call(RIGHT, "(drop (memory.grow (i32.const 500)))").is_ok());
    }

    #[test]
    fn nothing_is_kept_from_one_call_to_the_next() {
        let once = "(if (global.get $calls) (then (unreachable)))
            (global.set $calls (i32.const 1))";
        let file = RustFile::open(&file(&described(), RIGHT, once, "")).unwrap();
        for _ in 0..3 {
            assert!(
                file.call("price", &inputs(json!({"quantity": "1"})))
                    .is_ok()
            );
        }
    }

    #[test]
    fn files_of_something_else_are_refused() {
        let why = |bytes: &[u8]| RustFile::open(bytes).err().unwrap();
        assert!(matches!(why(b"PK\x03\x04"), Unusable::NotServices(_)));
        assert!(matches!(why(b"\0asm\x01\0\0\0"), Unusable::NotServices(_)));
        assert!(matches!(
            why(b"\0asm\x01\0\0\0rest"),
            Unusable::NotServices(_)
        ));
        let too_big = vec![0; MAX_FILE + 1];
        assert_eq!(why(&too_big), Unusable::TooBig { max: MAX_FILE });
        let clock = r#"(import "wasi_snapshot_preview1" "clock_time_get" (func))"#;
        let asking = file(&described(), RIGHT, "", clock);
        let asked = vec!["wasi_snapshot_preview1.clock_time_get".to_owned()];
        assert_eq!(why(&asking), Unusable::Asks(asked));
        let newer = file(&json!({"format": 2}), RIGHT, "", "");
        assert_eq!(why(&newer), Unusable::Unreadable(Unreadable::Newer(2)));
    }
}

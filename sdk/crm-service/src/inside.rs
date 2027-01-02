//! What the macros write. Nothing here is made to be used by hand.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

pub use serde_json::Value;
use serde_json::json;

use crate::types::decimal_text;
use crate::{Amount, Date, Number, Percentage};

/// A text by language.
pub type Texts = &'static [(&'static str, &'static str)];
/// A key and its label.
pub type Choice = (&'static str, Texts);
pub type Values = serde_json::Map<String, Value>;

#[derive(Clone, Copy)]
pub struct Field {
    pub key: &'static str,
    pub label: Texts,
    pub kind: &'static str,
    pub required: bool,
    pub choices: &'static [Choice],
}

#[derive(Clone, Copy)]
pub struct Service {
    pub key: &'static str,
    pub label: Texts,
    pub description: Texts,
    pub inputs: &'static [Field],
    pub outputs: &'static [Field],
    pub refusals: &'static [Choice],
    pub call: fn(Values) -> Option<Value>,
}

/// What a field can be.
#[diagnostic::on_unimplemented(
    message = "`{Self}` n'est pas un type du CRM",
    label = "type inconnu du CRM",
    note = "types possibles : String, Number, Amount, Percentage, Date, bool, une liste avec \
            #[derive(Choices)], et Option<…> pour un champ facultatif. Un nombre à virgule \
            flottante (f32, f64) n'est jamais exact : utilisez Number ou Amount"
)]
pub trait Typed: Sized {
    const KIND: &'static str;
    const REQUIRED: bool = true;
    const CHOICES: &'static [Choice] = &[];
    fn read(value: Value) -> Option<Self>;
    fn write(self) -> Value;
}

impl Typed for String {
    const KIND: &'static str = "text";
    fn read(value: Value) -> Option<Self> {
        match value {
            Value::String(text) => Some(text),
            _ => None,
        }
    }
    fn write(self) -> Value {
        self.into()
    }
}

impl Typed for bool {
    const KIND: &'static str = "yes_no";
    fn read(value: Value) -> Option<Self> {
        value.as_bool()
    }
    fn write(self) -> Value {
        self.into()
    }
}

impl Typed for Date {
    const KIND: &'static str = "date";
    fn read(value: Value) -> Option<Self> {
        value.as_str()?.parse().ok()
    }
    fn write(self) -> Value {
        self.to_string().into()
    }
}

macro_rules! decimals {
    ($($name:ident $kind:literal),+) => {$(
        impl Typed for $name {
            const KIND: &'static str = $kind;
            fn read(value: Value) -> Option<Self> {
                value.as_str()?.parse().ok()
            }
            fn write(self) -> Value {
                decimal_text(self.0).into()
            }
        }
    )+};
}
decimals!(Number "number", Amount "amount", Percentage "percentage");

impl<T: Typed> Typed for Option<T> {
    const KIND: &'static str = T::KIND;
    const REQUIRED: bool = false;
    const CHOICES: &'static [Choice] = T::CHOICES;
    fn read(value: Value) -> Option<Self> {
        match value {
            Value::Null => Some(None),
            value => T::read(value).map(Some),
        }
    }
    fn write(self) -> Value {
        self.map_or(Value::Null, T::write)
    }
}

/// What a service receives: see `#[derive(Inputs)]`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` ne dit pas ce que le service reçoit",
    note = "écrivez #[derive(Inputs)] au-dessus de la structure"
)]
pub trait Inputs: Sized {
    const FIELDS: &'static [Field];
    fn read(values: Values) -> Option<Self>;
}

/// What a service gives back: see `#[derive(Outputs)]`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` ne dit pas ce que le service rend",
    note = "écrivez #[derive(Outputs)] au-dessus de la structure"
)]
pub trait Outputs {
    const FIELDS: &'static [Field];
    fn write(self) -> Value;
}

/// The errors that a service can give back: see `#[derive(Refusals)]`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` ne dit pas quelles erreurs le service peut rendre",
    note = "écrivez #[derive(Refusals)] au-dessus de l'énumération"
)]
pub trait Refusals {
    const CHOICES: &'static [Choice];
    fn key(&self) -> &'static str;
}

/// What a function returns: its outputs, or a `Result` of them and its errors.
pub trait Returned {
    const OUTPUTS: &'static [Field];
    const REFUSALS: &'static [Choice];
    fn answer(self) -> Value;
}

impl<T: Outputs> Returned for T {
    const OUTPUTS: &'static [Field] = T::FIELDS;
    const REFUSALS: &'static [Choice] = &[];
    fn answer(self) -> Value {
        json!({"ok": self.write()})
    }
}

impl<T: Outputs, E: Refusals> Returned for Result<T, E> {
    const OUTPUTS: &'static [Field] = T::FIELDS;
    const REFUSALS: &'static [Choice] = E::CHOICES;
    fn answer(self) -> Value {
        match self {
            Ok(outputs) => outputs.answer(),
            Err(refusal) => json!({"refused": refusal.key()}),
        }
    }
}

/// The value of a field, or what an absent one is.
pub fn take<T: Typed>(values: &mut Values, key: &str) -> Option<T> {
    T::read(values.remove(key).unwrap_or(Value::Null))
}

/// Writes what the file holds, as the CRM reads it.
pub fn description(services: &[Service]) -> Vec<u8> {
    crate::describe::file(services).to_string().into_bytes()
}

/// Answers a request of the CRM. What it cannot read has no answer the CRM knows: it tells so.
pub fn answer(services: &[Service], asked: &[u8]) -> Vec<u8> {
    let answer = || {
        let mut asked: Values = serde_json::from_slice(asked).ok()?;
        let key = asked.remove("service")?;
        let service = services.iter().find(|one| key == one.key)?;
        match asked.remove("inputs")? {
            Value::Object(inputs) => (service.call)(inputs),
            _ => None,
        }
    };
    let answer = answer().unwrap_or_else(|| json!({"unreadable": true}));
    answer.to_string().into_bytes()
}

#[cfg(target_arch = "wasm32")]
pub use wasm::{alloc, call, describe};

#[cfg(target_arch = "wasm32")]
mod wasm {
    use alloc::vec::Vec;

    use super::Service;

    #[global_allocator]
    static MEMORY: dlmalloc::GlobalDlmalloc = dlmalloc::GlobalDlmalloc;

    /// The CRM tells that the service crashed, and nothing is saved.
    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
        core::arch::wasm32::unreachable()
    }

    /// Where and how long, in a single number. Never freed: a call has a memory of its own.
    fn place(bytes: Vec<u8>) -> u64 {
        let bytes = bytes.leak();
        (bytes.as_ptr() as u64) << 32 | bytes.len() as u64
    }

    pub fn alloc(len: usize) -> *mut u8 {
        alloc::vec![0; len].leak().as_mut_ptr()
    }

    pub fn describe(services: &[Service]) -> u64 {
        place(super::description(services))
    }

    /// # Safety
    /// `at` comes from [`alloc`], called with the same `len`.
    pub unsafe fn call(services: &[Service], at: *mut u8, len: usize) -> u64 {
        // SAFETY: see above.
        let asked = unsafe { core::slice::from_raw_parts(at, len) };
        place(super::answer(services, asked))
    }
}

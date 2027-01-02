//! What lets a script read the records of the CRM: `record("account", $.account)`.
//!
//! The process of a script still opens nothing. It writes which record it wants where its
//! answer goes, and waits: the CRM reads the record, for whoever it runs the script for,
//! and hands it over. A script only has this function when whoever runs it says so.

use std::collections::HashMap;
use std::io::{self, Write as _};
use std::pin::Pin;
#[cfg(test)]
use std::sync::LazyLock;
use std::sync::mpsc::Receiver;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use urban_json::ast::{CallNode, NodeKind};
use urban_json::{Error, FunctionInfo, FunctionRegistry, Value};

use crate::{Failure, apart, checks};

/// Name of the function. It takes the type of a record, then its id.
pub const RECORD: &str = "record";

const SIGNATURE: &str = "record(object!, key!)";

/// Name of the function that takes the next number of a counter. Only the rule of a number
/// has it. The CRM is asked for it as for a record, of which this is the type and the counter
/// the id: twice the same counter in a rule is one number.
pub const AUTONUM: &str = "autonum";

const AUTONUM_SIGNATURE: &str = "autonum(counter!)";

/// What a script has on top of the functions that only compute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    Nothing,
    Records,
    Numbers,
}

/// Records that a script can read, and how big they are together, in bytes.
pub const MAX_RECORDS: usize = 50;
pub const MAX_READ: usize = crate::MAX_JSON;

/// Whoever reads for a script. What it does not give is told the same way whatever the
/// reason: a script learns nothing of a record that its person does not see.
pub trait Records: Send + Sync {
    /// A record as JSON. `Err` when it could not be looked for, which the script is not told.
    fn read<'a>(
        &'a self,
        wanted: &'a Wanted,
    ) -> Pin<Box<dyn Future<Output = Result<Option<String>, Unread>> + Send + 'a>>;
}

/// The CRM could not look for a record. Whoever reads says why in the logs.
#[derive(Clone, Copy, Debug)]
pub struct Unread;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Wanted {
    /// Type of the record: `account`, `m_support:ticket`.
    pub object: String,
    /// Its id, as the script has it: it can be anything.
    pub key: String,
}

/// The type of record that this call asks for. `None` if it is not a call of this
/// function, and an error if it is not written there: nobody could tell what is read.
pub fn object_in(call: &CallNode) -> Option<Result<&str, String>> {
    if !call.name.eq_ignore_ascii_case(RECORD) {
        return None;
    }
    let object = call.arguments.first().map(|argument| &argument.kind);
    Some(match object {
        Some(NodeKind::Constant(Value::String(object))) => Ok(object.as_ref()),
        _ => Err(format!(
            "utilisation : {RECORD}(\"objet\", clé), avec le nom de l'objet entre guillemets"
        )),
    })
}

/// The counter that this call takes a number of, in the same way.
pub fn counter_in(call: &CallNode) -> Option<Result<&str, String>> {
    if !call.name.eq_ignore_ascii_case(AUTONUM) {
        return None;
    }
    let counter = call.arguments.first().map(|argument| &argument.kind);
    Some(match counter {
        Some(NodeKind::Constant(Value::String(counter))) => Ok(counter.as_ref()),
        _ => Err(format!(
            "utilisation : {AUTONUM}(\"compteur\"), avec la clé du compteur entre guillemets"
        )),
    })
}

/// To check a script that has this function: it never runs with it.
#[cfg(test)]
pub static KNOWN: LazyLock<FunctionRegistry> = LazyLock::new(|| {
    with(Extra::Records, |_| {
        Err(Error::new("no record is read there"))
    })
});

/// The same for the rule of a number.
#[cfg(test)]
pub static NUMBERS: LazyLock<FunctionRegistry> = LazyLock::new(|| {
    with(Extra::Numbers, |_| {
        Err(Error::new("no number is taken there"))
    })
});

fn with(
    extra: Extra,
    read: impl Fn(Wanted) -> Result<Value, Error> + Send + Sync + 'static,
) -> FunctionRegistry {
    let mut functions = checks::FUNCTIONS.clone();
    if extra == Extra::Numbers {
        functions.register(FunctionInfo::new(AUTONUM_SIGNATURE, move |_, args| {
            let Value::String(key) = args.get(0) else {
                return Ok(Value::Null);
            };
            read(Wanted {
                object: AUTONUM.to_owned(),
                key: key.to_string(),
            })
        }));
        return functions;
    }
    functions.register(FunctionInfo::new(SIGNATURE, move |_, args| {
        let text = |value: &Value| match value {
            Value::String(text) => text.trim().to_owned(),
            Value::Null => String::new(),
            other => other.to_json(),
        };
        let (object, key) = (text(args.get(0)), text(args.get(1)));
        if key.is_empty() {
            return Ok(Value::Null);
        }
        read(Wanted { object, key })
    }));
    functions
}

/// What the script has in its process. `given`: what the CRM hands over, in the order
/// that it was asked for. The same record is only asked for once.
pub fn asking(extra: Extra, given: Receiver<String>) -> FunctionRegistry {
    let asked = Mutex::new((given, HashMap::<Wanted, Value>::new()));
    with(extra, move |wanted| {
        let mut asked = asked.lock().unwrap_or_else(PoisonError::into_inner);
        let (given, known) = &mut *asked;
        if let Some(value) = known.get(&wanted) {
            return Ok(value.clone());
        }
        let gone = |_: io::Error| Error::new("the CRM is gone");
        let question = serde_json::to_vec(&wanted).unwrap_or_default();
        let mut output = io::stdout().lock();
        (output.write_all(&apart::framed(apart::WANTED, &question)))
            .and_then(|()| output.flush())
            .map_err(gone)?;
        drop(output);
        let record = given
            .recv()
            .map_err(|_| gone(io::ErrorKind::BrokenPipe.into()))?;
        let record = Value::parse(&record)?;
        known.insert(wanted, record.clone());
        Ok(record)
    })
}

/// What was read for one script.
#[derive(Debug, Default)]
pub struct Count {
    records: usize,
    size: usize,
}

impl Count {
    /// Before one more is looked for.
    pub fn ask(&mut self) -> Result<(), Failure> {
        self.records += 1;
        match self.records > MAX_RECORDS {
            true => Err(Failure::TooManyRecords { max: MAX_RECORDS }),
            false => Ok(()),
        }
    }

    /// Before it is handed over.
    pub fn give(&mut self, record: &str) -> Result<(), Failure> {
        self.size += record.len();
        match self.size > MAX_READ {
            true => Err(Failure::TooBig(crate::Big::Data)),
            false => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_reads_no_more_than_it_can() {
        let mut count = Count::default();
        for _ in 0..MAX_RECORDS {
            assert_eq!(count.ask(), Ok(()));
        }
        let max = MAX_RECORDS;
        assert_eq!(count.ask(), Err(Failure::TooManyRecords { max }));
        assert_eq!(count.give(&"x".repeat(MAX_READ)), Ok(()));
        assert!(count.give("x").is_err());
    }
}

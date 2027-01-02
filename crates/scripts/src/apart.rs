//! The process that runs one script, then ends.

use std::io::{self, Read, Write};
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, channel};
use std::thread;

use rustix::process::{Resource, Rlimit, nice, setrlimit};
use urban_json::{FunctionRegistry, Template};

use crate::records::Extra;
use crate::{Ask, Failure, MAX_DATA, MAX_MEMORY, MAX_SCRIPT, MAX_SECONDS, Warnings};
use crate::{checks, reads, records, script};

/// Before its answer, one byte says what it is, then come its warnings, in JSON, after their
/// size.
pub const DONE: u8 = b'+';
pub const FAILED: u8 = b'-';
/// Instead, with a size: a record that it wants before it goes on.
pub const WANTED: u8 = b'<';

/// The engine goes down into nested values: its own stack, whatever the machine.
const STACK: usize = 32 * 1024 * 1024;

/// What it is, its size, and the text.
pub fn framed(kind: u8, text: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(5 + text.len());
    frame.push(kind);
    frame.extend_from_slice(&(text.len() as u32).to_le_bytes());
    frame.extend_from_slice(text);
    frame
}

/// What is asked, what else the script can do, then the size of the script, of the
/// data, and both. What a script reads is told as [`crate::Reads`].
pub fn request(ask: Ask, extra: Extra, script: &str, data: &str) -> Vec<u8> {
    let mut request = Vec::with_capacity(10 + script.len() + data.len());
    request.push(match ask {
        Ask::Reads => b'?',
        Ask::Value => b'=',
        Ask::Rows => b'[',
    });
    request.push(match extra {
        Extra::Nothing => 0,
        Extra::Records => 1,
        Extra::Numbers => 2,
    });
    request.extend_from_slice(&(script.len() as u32).to_le_bytes());
    request.extend_from_slice(&(data.len() as u32).to_le_bytes());
    request.extend_from_slice(script.as_bytes());
    request.extend_from_slice(data.as_bytes());
    request
}

/// Runs the script given on the standard input. To be called before anything
/// else in the program: nothing is connected nor read yet.
///
/// The input stays open as long as the CRM wants the answer. Once it is closed,
/// because the CRM stopped, whatever the reason, this process stops too.
pub fn run_apart() -> ExitCode {
    if let Err(error) = give_up_rights() {
        eprintln!("cannot be limited: {error}");
        return ExitCode::FAILURE;
    }
    let mut input = io::stdin().lock();
    let Ok(asked) = read(&mut input) else {
        return ExitCode::FAILURE;
    };
    let (give, given) = channel();
    let started = thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || std::process::exit(answer(&asked, given)));
    if started.is_err() {
        return ExitCode::FAILURE;
    }
    while let Ok(record) = read_record(&mut input) {
        if give.send(record).is_err() {
            break;
        }
    }
    ExitCode::FAILURE
}

/// For good: a limit that is lowered cannot be raised again.
fn give_up_rights() -> io::Result<()> {
    let limit = |resource, soft, hard| {
        setrlimit(
            resource,
            Rlimit {
                current: Some(soft),
                maximum: Some(hard),
            },
        )
    };
    // Neither file nor connection can be opened any more.
    limit(Resource::Nofile, 0, 0)?;
    limit(Resource::Fsize, 0, 0)?;
    limit(Resource::Core, 0, 0)?;
    limit(Resource::Data, MAX_MEMORY, MAX_MEMORY)?;
    limit(Resource::Cpu, MAX_SECONDS, MAX_SECONDS + 1)?;
    // The CRM itself goes first.
    nice(10)?;
    Ok(())
}

/// A record that the CRM hands over.
fn read_record(input: &mut impl Read) -> io::Result<String> {
    let mut size = [0; 4];
    input.read_exact(&mut size)?;
    let size = u32::from_le_bytes(size) as usize;
    if size > MAX_DATA {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    read_text(input, size)
}

#[derive(Debug, PartialEq)]
struct Asked {
    ask: Ask,
    extra: Extra,
    script: String,
    data: String,
}

fn read(input: &mut impl Read) -> io::Result<Asked> {
    let mut start = [0; 2];
    input.read_exact(&mut start)?;
    let [ask, extra] = start;
    let ask = match ask {
        b'?' => Ask::Reads,
        b'=' => Ask::Value,
        b'[' => Ask::Rows,
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    let extra = match extra {
        0 => Extra::Nothing,
        1 => Extra::Records,
        2 => Extra::Numbers,
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    let mut size = [0; 4];
    input.read_exact(&mut size)?;
    let script_size = u32::from_le_bytes(size) as usize;
    input.read_exact(&mut size)?;
    let data_size = u32::from_le_bytes(size) as usize;
    if script_size > MAX_SCRIPT || data_size > MAX_DATA {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let script = read_text(input, script_size)?;
    let data = read_text(input, data_size)?;
    Ok(Asked {
        ask,
        extra,
        script,
        data,
    })
}

fn read_text(input: &mut impl Read, size: usize) -> io::Result<String> {
    let mut text = vec![0; size];
    input.read_exact(&mut text)?;
    String::from_utf8(text).map_err(|_| io::ErrorKind::InvalidData.into())
}

fn answer(asked: &Asked, given: Receiver<String>) -> i32 {
    let reading;
    let functions: &FunctionRegistry = match asked.extra {
        Extra::Nothing => &checks::FUNCTIONS,
        extra => {
            reading = records::asking(extra, given);
            &reading
        }
    };
    let (result, warnings) = match asked.ask {
        ask @ (Ask::Value | Ask::Rows) => script::run(&asked.script, &asked.data, ask, functions),
        Ask::Reads => {
            let read = script::read(&asked.script, functions);
            let told = |script: Template| serde_json::to_string(&reads::of(script.ast()));
            let read = read.map(|script| told(script).unwrap_or_default());
            (read, Warnings::default())
        }
    };
    let warnings = serde_json::to_vec(&warnings).unwrap_or_default();
    let (kind, content) = match result {
        Ok(result) => (DONE, result),
        Err(failure) => (FAILED, failure_text(&failure)),
    };
    let mut output = io::stdout().lock();
    let sent = (output.write_all(&[kind]))
        .and_then(|()| output.write_all(&(warnings.len() as u32).to_le_bytes()))
        .and_then(|()| output.write_all(&warnings))
        .and_then(|()| output.write_all(content.as_bytes()))
        .and_then(|()| output.flush());
    i32::from(sent.is_err())
}

/// The three parts of an answer: what it is, its warnings, and the rest.
pub fn parts(answer: &[u8]) -> Option<(u8, Warnings, &[u8])> {
    let (kind, rest) = answer.split_first()?;
    let (size, rest) = rest.split_first_chunk()?;
    let (warnings, rest) = rest.split_at_checked(u32::from_le_bytes(*size) as usize)?;
    Some((*kind, serde_json::from_slice(warnings).ok()?, rest))
}

/// What the engine says can repeat the data: it is cut.
fn failure_text(failure: &Failure) -> String {
    let mut failure = failure.clone();
    if let Failure::Invalid { detail, .. }
    | Failure::Script { detail, .. }
    | Failure::Data { detail } = &mut failure
        && let Some((end, _)) = detail.char_indices().nth(300)
    {
        detail.truncate(end);
        detail.push('…');
    }
    serde_json::to_string(&failure).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked_is_read_as_it_was() {
        for (ask, script, data) in [
            (Ask::Rows, "$.é", "{}"),
            (Ask::Reads, "$", ""),
            (Ask::Value, "", ""),
        ] {
            for extra in [Extra::Nothing, Extra::Records, Extra::Numbers] {
                let request = request(ask, extra, script, data);
                let asked = Asked {
                    ask,
                    extra,
                    script: script.to_owned(),
                    data: data.to_owned(),
                };
                assert_eq!(read(&mut request.as_slice()).unwrap(), asked);
            }
        }
    }

    #[test]
    fn a_long_explanation_is_cut() {
        let text = failure_text(&Failure::Data {
            detail: "é".repeat(5_000),
        });
        assert!(text.len() < 1_000);
        assert!(serde_json::from_str::<Failure>(&text).is_ok());
    }
}

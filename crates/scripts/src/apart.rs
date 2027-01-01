//! The process that runs one script, then ends.

use std::io::{self, Read, Write};
use std::process::ExitCode;
use std::thread;

use rustix::process::{Resource, Rlimit, nice, setrlimit};

use crate::{Failure, MAX_DATA, MAX_MEMORY, MAX_SCRIPT, MAX_SECONDS, reads, script};

/// Before its answer, one byte says what it is.
pub const DONE: u8 = b'+';
pub const FAILED: u8 = b'-';

/// The engine goes down into nested values: its own stack, whatever the machine.
const STACK: usize = 32 * 1024 * 1024;

/// What is asked: the size of the script, then of the data, then both. Without
/// data, the script is only read: the answer is what it reads, as [`crate::Reads`].
pub fn request(script: &str, data: Option<&str>) -> Vec<u8> {
    let data_size = data.map_or(u32::MAX, |data| data.len() as u32);
    let mut request = Vec::with_capacity(8 + script.len() + data.map_or(0, str::len));
    request.extend_from_slice(&(script.len() as u32).to_le_bytes());
    request.extend_from_slice(&data_size.to_le_bytes());
    request.extend_from_slice(script.as_bytes());
    request.extend_from_slice(data.unwrap_or_default().as_bytes());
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
    let Ok((script, data)) = read(&mut input) else {
        return ExitCode::FAILURE;
    };
    let started = thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || std::process::exit(answer(&script, data.as_deref())));
    if started.is_err() {
        return ExitCode::FAILURE;
    }
    let _ = io::copy(&mut input, &mut io::sink());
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

fn read(input: &mut impl Read) -> io::Result<(String, Option<String>)> {
    let mut size = [0; 4];
    input.read_exact(&mut size)?;
    let script_size = u32::from_le_bytes(size) as usize;
    input.read_exact(&mut size)?;
    let data_size = match u32::from_le_bytes(size) {
        u32::MAX => None,
        size => Some(size as usize),
    };
    if script_size > MAX_SCRIPT || data_size.is_some_and(|size| size > MAX_DATA) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let script = read_text(input, script_size)?;
    let data = (data_size.map(|size| read_text(input, size))).transpose()?;
    Ok((script, data))
}

fn read_text(input: &mut impl Read, size: usize) -> io::Result<String> {
    let mut text = vec![0; size];
    input.read_exact(&mut text)?;
    String::from_utf8(text).map_err(|_| io::ErrorKind::InvalidData.into())
}

fn answer(text: &str, data: Option<&str>) -> i32 {
    let result = match data {
        Some(data) => script::run(text, data),
        None => script::read(text)
            .map(|script| serde_json::to_string(&reads::of(script.ast())).unwrap_or_default()),
    };
    let (kind, content) = match result {
        Ok(result) => (DONE, result),
        Err(failure) => (FAILED, failure_text(&failure)),
    };
    let mut output = io::stdout().lock();
    let sent = (output.write_all(&[kind]))
        .and_then(|()| output.write_all(content.as_bytes()))
        .and_then(|()| output.flush());
    i32::from(sent.is_err())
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
        for (script, data) in [("$.é", Some("{}")), ("$", None), ("", Some(""))] {
            let request = request(script, data);
            let (read_script, read_data) = read(&mut request.as_slice()).unwrap();
            assert_eq!((read_script.as_str(), read_data.as_deref()), (script, data));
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

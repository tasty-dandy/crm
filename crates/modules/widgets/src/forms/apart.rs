//! Reading code takes a stack as deep as what is inside it: a thread of its own, with
//! enough for anything of that length, so that nothing can stop the program.

use std::collections::VecDeque;
use std::sync::{Arc, LazyLock, Mutex};

use crm_kernel::{Error, Result};
use tokio::sync::Semaphore;

use super::code::{self, Files, Problem, Script};

/// For each byte of code. A line of `(` needs the most, about half of it.
const STACK: usize = 4096;
/// For anything else.
const LEAST: usize = 1 << 20;
/// Codes that are kept once read, those asked for last.
const KEPT: usize = 32;

/// One at a time: it is a matter of milliseconds, unless someone looks for trouble.
static TURN: Semaphore = Semaphore::const_new(1);

type Known = (String, Arc<Vec<Script>>);
static KNOWN: LazyLock<Mutex<VecDeque<Known>>> = LazyLock::new(Mutex::default);

fn known(key: &str) -> Option<Arc<Vec<Script>>> {
    let mut known = KNOWN.lock().ok()?;
    let place = known.iter().position(|(other, _)| other == key)?;
    let found = known.remove(place)?;
    known.push_front(found.clone());
    Some(found.1)
}

/// `fingerprint` is that of the files.
pub async fn compile(
    files: &Files,
    fingerprint: &str,
    main: &str,
    places: &[String],
) -> Result<Arc<Vec<Script>>> {
    let key = format!("{fingerprint} {main} {}", places.join(" "));
    if let Some(found) = known(&key) {
        return Ok(found);
    }
    let failed = |why: String| Error::Internal(format!("code cannot be read: {why}"));
    let _turn = TURN.acquire().await.map_err(|e| failed(e.to_string()))?;
    let (files, main, places) = (files.clone(), main.to_owned(), places.to_vec());
    let work = move || -> std::io::Result<_> {
        let length: usize = files.values().map(String::len).sum();
        let thread = std::thread::Builder::new().stack_size(LEAST + length * STACK);
        let thread = thread.spawn(move || {
            let places: Vec<_> = places.iter().map(String::as_str).collect();
            code::compile(&files, &main, &places)
        })?;
        Ok(thread.join())
    };
    let done: std::result::Result<Vec<Script>, Problem> = tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| failed(error.to_string()))?
        .map_err(|error| failed(error.to_string()))?
        .map_err(|_| failed("it panicked".to_owned()))?;
    let scripts = Arc::new(done?);
    if let Ok(mut known) = KNOWN.lock() {
        known.push_front((key, scripts.clone()));
        known.truncate(KEPT);
    }
    Ok(scripts)
}

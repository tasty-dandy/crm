//! Starts a process for each script, and stops it in time.

use std::collections::HashMap;
use std::os::unix::process::ExitStatusExt as _;
use std::path::PathBuf;
use std::process::{ExitStatus, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::process::Command;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::timeout;
use uuid::Uuid;

use crate::apart::{DONE, FAILED, WANTED, parts, request};
use crate::records::{Count, Extra, Records, Wanted};
use crate::{
    AT_ONCE, AT_ONCE_BY_TENANT, Ask, Big, COMMAND, Failure, MAX_DATA, MAX_JSON, MAX_SCRIPT,
};
use crate::{MAX_SECONDS, Reads, Warnings};

/// How long a process lives at most, whatever it does. Its limit of processor
/// comes first, unless the machine is very busy.
const LIFE: Duration = Duration::from_secs(5 * MAX_SECONDS);
/// How long a script waits for its turn.
const WAIT: Duration = Duration::from_secs(30);

/// Linux leads there to the program that runs, even once its file was replaced.
const THIS_PROGRAM: &str = "/proc/self/exe";

/// How big the warnings of a script are at most, once written: they are cut before.
const MAX_WARNED: usize = 256 * 1024;

const SIGABRT: i32 = 6;
const SIGKILL: i32 = 9;
const SIGXCPU: i32 = 24;

/// One for the whole program: it counts what runs.
#[derive(Debug)]
pub struct Runner {
    program: PathBuf,
    all: Arc<Semaphore>,
    /// Those who have something running, or waiting.
    tenants: Mutex<HashMap<Uuid, Arc<Semaphore>>>,
}

impl Default for Runner {
    fn default() -> Self {
        Self::new(THIS_PROGRAM)
    }
}

impl Runner {
    /// `program` answers to [`COMMAND`] by calling [`run_apart`](crate::run_apart).
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            all: Arc::new(Semaphore::new(AT_ONCE)),
            tenants: Mutex::default(),
        }
    }

    /// Refuses a script that is badly written, without running it.
    pub async fn check(&self, tenant: Uuid, script: &str) -> Result<(), Failure> {
        self.reads(tenant, script).await.map(drop)
    }

    /// What a script reads that can read records too: see [`Records`].
    pub async fn reads_records(&self, tenant: Uuid, script: &str) -> Result<Reads, Failure> {
        self.reads_with(tenant, script, Extra::Records).await
    }

    /// The same for the rule of a number: see [`Self::number`].
    pub async fn reads_rule(&self, tenant: Uuid, rule: &str) -> Result<Reads, Failure> {
        self.reads_with(tenant, rule, Extra::Numbers).await
    }

    async fn reads_with(&self, tenant: Uuid, script: &str, extra: Extra) -> Result<Reads, Failure> {
        let request = request(Ask::Reads, extra, script, "");
        let told = self.ask(tenant, script, "", &request, None).await.0?;
        serde_json::from_str(&told).map_err(|_| Failure::Stopped)
    }

    /// Runs the rule of a number, with whoever gives the next one of each counter: see
    /// [`AUTONUM`](crate::AUTONUM).
    pub async fn number(
        &self,
        tenant: Uuid,
        rule: &str,
        data: &str,
        counters: &dyn Records,
    ) -> Result<String, Failure> {
        let request = request(Ask::Value, Extra::Numbers, rule, data);
        self.ask(tenant, rule, data, &request, Some(counters))
            .await
            .0
    }

    /// Runs one, with whoever reads the records that it wants.
    pub async fn run_with(
        &self,
        tenant: Uuid,
        script: &str,
        data: &str,
        records: &dyn Records,
    ) -> Result<String, Failure> {
        let request = request(Ask::Value, Extra::Records, script, data);
        self.ask(tenant, script, data, &request, Some(records))
            .await
            .0
    }

    /// The same, and tells what it reads.
    pub async fn reads(&self, tenant: Uuid, script: &str) -> Result<Reads, Failure> {
        let told = self.plain(tenant, Ask::Reads, script, "").await.0?;
        serde_json::from_str(&told).map_err(|_| Failure::Stopped)
    }

    /// Runs a script on data, both as texts: numbers stay exact, whatever their
    /// size. Gives JSON back.
    pub async fn run(&self, tenant: Uuid, script: &str, data: &str) -> Result<String, Failure> {
        self.plain(tenant, Ask::Value, script, data).await.0
    }

    /// The same, for rows to write in records: see [`Ask::Rows`]. With what the script warns
    /// about, whatever it gives.
    pub async fn rows(
        &self,
        tenant: Uuid,
        script: &str,
        data: &str,
    ) -> (Result<String, Failure>, Warnings) {
        self.plain(tenant, Ask::Rows, script, data).await
    }

    async fn plain(
        &self,
        tenant: Uuid,
        ask: Ask,
        script: &str,
        data: &str,
    ) -> (Result<String, Failure>, Warnings) {
        let request = request(ask, Extra::Nothing, script, data);
        self.ask(tenant, script, data, &request, None).await
    }

    async fn ask(
        &self,
        tenant: Uuid,
        script: &str,
        data: &str,
        request: &[u8],
        records: Option<&dyn Records>,
    ) -> (Result<String, Failure>, Warnings) {
        let failed = |failure| (Err(failure), Warnings::default());
        if script.len() > MAX_SCRIPT {
            return failed(Failure::TooBig(Big::Script));
        }
        if data.len() > MAX_DATA {
            return failed(Failure::TooBig(Big::Data));
        }
        let Ok(_turn) = timeout(WAIT, self.turn(tenant)).await else {
            return failed(Failure::Busy);
        };
        let answer = self.start(request, records).await;
        answer.unwrap_or_else(failed)
    }

    /// Its own turn comes first: the scripts of a tenant that wait take the place
    /// of nobody else.
    async fn turn(&self, tenant: Uuid) -> Option<[OwnedSemaphorePermit; 2]> {
        let own = {
            let mut tenants = (self.tenants.lock()).unwrap_or_else(PoisonError::into_inner);
            tenants.retain(|_, turns| Arc::strong_count(turns) > 1);
            let turns = tenants
                .entry(tenant)
                .or_insert_with(|| Arc::new(Semaphore::new(AT_ONCE_BY_TENANT)));
            turns.clone()
        };
        let own = own.acquire_owned().await.ok()?;
        let all = self.all.clone().acquire_owned().await.ok()?;
        Some([own, all])
    }

    async fn start(
        &self,
        request: &[u8],
        records: Option<&dyn Records>,
    ) -> Result<(Result<String, Failure>, Warnings), Failure> {
        let mut process = Command::new(&self.program)
            .arg(COMMAND)
            .env_clear()
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // Also when whoever waits for the result gives up.
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| {
                tracing::error!(%error, "a script could not be started");
                Failure::Stopped
            })?;
        let (Some(mut input), Some(output), Some(errors)) = (
            process.stdin.take(),
            process.stdout.take(),
            process.stderr.take(),
        ) else {
            return Err(Failure::Stopped);
        };
        let exchange = async {
            // It may stop before it has read everything: its status tells why.
            let _ = input.write_all(request).await;
            let answer = async {
                let answer = answer(output, &mut input, records).await;
                if answer.is_err() {
                    // It waits for a record that it will not have.
                    let _ = process.start_kill();
                }
                answer
            };
            let (output, errors) = tokio::join!(answer, read(errors, 4096));
            let status = process.wait().await;
            // Closed before, the process would believe that the CRM has stopped.
            drop(input);
            (output, errors, status)
        };
        let Ok((output, errors, status)) = timeout(LIFE, exchange).await else {
            // It did not even have the time to compute for too long.
            let _ = process.kill().await;
            return Err(Failure::Busy);
        };
        let status = status.map_err(|error| {
            tracing::error!(%error, "a script was lost");
            Failure::Stopped
        })?;
        match parts(&output?) {
            Some((DONE, warnings, result)) if status.success() => {
                let result = String::from_utf8(result.to_vec());
                Ok((result.map_err(|_| Failure::Stopped), warnings))
            }
            Some((FAILED, warnings, failure)) if status.success() => {
                let failure = serde_json::from_slice(failure).unwrap_or(Failure::Stopped);
                Ok((Err(failure), warnings))
            }
            _ => Err(stopped(status, &errors)),
        }
    }
}

/// What a process writes, once it was handed the records that it wanted.
async fn answer(
    mut output: impl AsyncRead + Unpin,
    input: &mut (impl AsyncWrite + Unpin),
    records: Option<&dyn Records>,
) -> Result<Vec<u8>, Failure> {
    let mut count = Count::default();
    loop {
        let mut all = vec![0];
        if output.read_exact(&mut all).await.is_err() {
            return Ok(Vec::new());
        }
        if all != [WANTED] {
            all.extend(read(output, 4 + MAX_WARNED + MAX_JSON).await);
            return Ok(all);
        }
        let records = records.ok_or(Failure::Stopped)?;
        count.ask()?;
        let wanted = wanted(&mut output).await.ok_or(Failure::Stopped)?;
        let record = records.read(&wanted).await.map_err(|_| Failure::Stopped)?;
        let record = record.unwrap_or_else(|| "null".to_owned());
        count.give(&record)?;
        // It may stop meanwhile: its status tells why.
        let _ = input.write_all(&(record.len() as u32).to_le_bytes()).await;
        let _ = input.write_all(record.as_bytes()).await;
    }
}

/// The record that a process wants. `None` if this is not what it says.
async fn wanted(output: &mut (impl AsyncRead + Unpin)) -> Option<Wanted> {
    let size = output.read_u32_le().await.ok()? as usize;
    if size > MAX_SCRIPT {
        return None;
    }
    let mut wanted = vec![0; size];
    output.read_exact(&mut wanted).await.ok()?;
    serde_json::from_slice(&wanted).ok()
}

/// At most this many bytes: the process writes no more by itself.
async fn read(from: impl AsyncRead + Unpin, max: usize) -> Vec<u8> {
    let mut content = Vec::new();
    let _ = from.take(max as u64).read_to_end(&mut content).await;
    content
}

/// Why a process ended without answering.
fn stopped(status: ExitStatus, errors: &[u8]) -> Failure {
    let errors = String::from_utf8_lossy(errors);
    match status.signal() {
        Some(SIGXCPU) => Failure::TooLong,
        // Past its limit of memory, Rust ends the process with these words.
        Some(SIGABRT) if errors.contains("memory allocation of") => Failure::TooMuchMemory,
        // By the system itself: the machine lacks memory, whoever takes it.
        Some(SIGKILL) => {
            tracing::error!("a script was killed: the machine lacks memory");
            Failure::Stopped
        }
        _ => {
            tracing::error!(%status, %errors, "a script stopped for no known reason");
            Failure::Stopped
        }
    }
}

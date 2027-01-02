//! The scripts of tenants, in the process that runs them for real.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crm_scripts::{
    Big, Failure, MAX_DATA, MAX_SCRIPT, Made, Origin, Place, Places, Read, Reads, Rows, Runner,
};
use uuid::Uuid;

const PROGRAM: &str = env!("CARGO_BIN_EXE_crm");

/// Some nine hundred million turns, that keep almost nothing.
pub const ENDLESS: &str = r#"{ "n:": range(0, 30000),
  "a": [ { "$source": n:, "b": count([ { "$source": n:, "$where": $ < 0 } ]) } ] }"#;

fn runner() -> Runner {
    Runner::new(PROGRAM)
}

/// The same program under a name of its own, to find what it started.
struct Named(PathBuf);

impl Named {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("crm-scripts-{}", Uuid::now_v7()));
        std::os::unix::fs::symlink(PROGRAM, &path).unwrap();
        Self(path)
    }

    /// How many are still there.
    fn running(&self) -> usize {
        let name = self.0.to_str().unwrap();
        (fs::read_dir("/proc").unwrap().flatten())
            .filter_map(|entry| fs::read(entry.path().join("cmdline")).ok())
            .filter(|line| line.starts_with(name.as_bytes()))
            .count()
    }
}

impl Drop for Named {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_script_changes_json_into_another() {
    let script = r#"{ "number": $.numero, "customer": upper($.client.nom) }"#;
    let data = r#"{ "numero": 12, "client": { "nom": "Norelia" } }"#;
    let result = runner().run(Uuid::nil(), script, data).await.unwrap();
    assert_eq!(result, r#"{"number":12,"customer":"NORELIA"}"#);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refusal_says_where_and_whose_it_is() {
    let runner = runner();
    let refusal = runner
        .check(Uuid::nil(), "{\n  \"a\": $.b,\n  \"c\" 1\n}")
        .await;
    let Err(Failure::Invalid { at, .. }) = &refusal else {
        panic!("{refusal:?}")
    };
    assert_eq!((at.line, at.column), (3, 7));
    assert_eq!(runner.check(Uuid::nil(), "{ \"a\": $.b }").await, Ok(()));
    let path = vec!["b".to_owned(), "c".to_owned()];
    let fields = [("a", Some(vec![path.clone()])), ("d", Some(Vec::new()))];
    let reads = Reads {
        counters: Vec::new(),
        made: Some(vec![Made {
            at: Place { line: 1, column: 1 },
            plain: true,
            fields: fields.map(|(name, read)| (name.to_owned(), read)).into(),
        }]),
        records: Vec::new(),
        gives: Some(vec!["a".to_owned(), "d".to_owned()]),
        paths: vec![path.clone()],
        unknown: false,
        changes: true,
        rows: Rows {
            from: vec![path.clone()],
            ..Rows::default()
        },
        places: Places {
            reads: vec![Read {
                path,
                at: Place { line: 1, column: 8 },
            }],
            unseen: None,
        },
    };
    let told = runner.reads(Uuid::nil(), "{ \"a\": $.b.c, \"d\": now() }");
    assert_eq!(told.await, Ok(reads));

    let wrong = runner.run(Uuid::nil(), "$.a #integer", r#"{ "a": "x" }"#);
    assert_eq!(wrong.await.unwrap_err().origin(), Origin::Data);
    let wrong = runner.run(
        Uuid::nil(),
        r#"datepart($.a, "x")"#,
        r#"{ "a": "2026-12-31" }"#,
    );
    assert_eq!(wrong.await.unwrap_err().origin(), Origin::Script);

    let long = " ".repeat(MAX_SCRIPT + 1);
    assert_eq!(
        runner.check(Uuid::nil(), &long).await,
        Err(Failure::TooBig(Big::Script))
    );
    let long = " ".repeat(MAX_DATA + 1);
    assert_eq!(
        runner.run(Uuid::nil(), "1", &long).await,
        Err(Failure::TooBig(Big::Data))
    );
    let long = r#"[ { "$source": range(0, 300000), "a": "abcdef" } ]"#;
    assert_eq!(
        runner.run(Uuid::nil(), long, "null").await,
        Err(Failure::TooBig(Big::Result))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_endless_script_is_really_stopped() {
    let program = Named::new();
    let runner = Arc::new(Runner::new(&program.0));
    let start = Instant::now();
    let endless = {
        let runner = runner.clone();
        tokio::spawn(async move { runner.run(Uuid::from_u128(1), ENDLESS, "null").await })
    };
    // Another tenant meanwhile.
    tokio::time::sleep(Duration::from_millis(300)).await;
    let other = Instant::now();
    let result = runner.run(Uuid::from_u128(2), "$.a", r#"{ "a": 1 }"#).await;
    assert_eq!(result.as_deref(), Ok("1"));
    assert!(other.elapsed() < Duration::from_secs(1));
    assert!(!endless.is_finished());
    assert_eq!(program.running(), 1);

    assert_eq!(endless.await.unwrap(), Err(Failure::TooLong));
    assert!(start.elapsed() < Duration::from_secs(9), "{start:?}");
    assert_eq!(program.running(), 0);

    // The same when whoever waited for it gave up.
    let abandoned = runner.run(Uuid::nil(), ENDLESS, "null");
    let abandoned = tokio::time::timeout(Duration::from_millis(300), abandoned).await;
    assert!(abandoned.is_err());
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(program.running(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tenant_that_computes_all_the_time_leaves_room_for_others() {
    let runner = Arc::new(runner());
    let busy: Vec<_> = (0..8)
        .map(|_| {
            let runner = runner.clone();
            tokio::spawn(async move { runner.run(Uuid::from_u128(1), ENDLESS, "null").await })
        })
        .collect();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let start = Instant::now();
    for _ in 0..10 {
        let result = runner.run(Uuid::from_u128(2), "1", "null").await;
        assert_eq!(result.as_deref(), Ok("1"));
    }
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
    for task in &busy {
        task.abort();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_script_that_takes_all_the_memory_is_stopped() {
    let runner = runner();
    // Each turn keeps a text of a million characters.
    let script = r#"[ { "$source": range(0, 100000), "a": repeat(concat("x", $), 300000) } ]"#;
    assert_eq!(
        runner.run(Uuid::nil(), script, "null").await,
        Err(Failure::TooMuchMemory)
    );
    // The CRM goes on.
    assert!(runner.run(Uuid::nil(), "1", "null").await.is_ok());
}

/// What the program does by itself, given its request by hand.
fn start(script: &str, data: &str) -> std::process::Child {
    let mut child = Command::new(PROGRAM)
        .arg(crm_scripts::COMMAND)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    // To be run, and not only read, without any record.
    let mut request = vec![b'=', 0];
    request.extend_from_slice(&(script.len() as u32).to_le_bytes());
    request.extend_from_slice(&(data.len() as u32).to_le_bytes());
    request.extend_from_slice(script.as_bytes());
    request.extend_from_slice(data.as_bytes());
    child.stdin.as_mut().unwrap().write_all(&request).unwrap();
    child
}

#[test]
fn a_script_stops_with_the_crm() {
    let mut child = start(ENDLESS, "null");
    std::thread::sleep(Duration::from_millis(300));
    assert!(child.try_wait().unwrap().is_none());
    // What the system does when the CRM ends, even killed.
    drop(child.stdin.take());
    let start = Instant::now();
    child.wait().unwrap();
    assert!(start.elapsed() < Duration::from_millis(500));
}

#[test]
fn a_script_has_neither_secret_nor_file_nor_connection() {
    let mut child = start(ENDLESS, "null");
    std::thread::sleep(Duration::from_millis(300));
    let process = Path::new("/proc").join(child.id().to_string());
    assert_eq!(fs::read(process.join("environ")).unwrap(), b"");
    // No connection, and no right to open anything.
    for entry in fs::read_dir(process.join("fd")).unwrap().flatten() {
        let open = fs::read_link(entry.path()).unwrap();
        let open = open.to_string_lossy().into_owned();
        assert!(!open.starts_with("socket:"), "{open}");
    }
    let limits = fs::read_to_string(process.join("limits")).unwrap();
    let limit = |name: &str| {
        let line = limits.lines().find(|line| line.starts_with(name)).unwrap();
        line[name.len()..]
            .split_whitespace()
            .next()
            .unwrap()
            .to_owned()
    };
    assert_eq!(limit("Max open files"), "0");
    assert_eq!(limit("Max file size"), "0");
    assert_eq!(limit("Max data size"), crm_scripts::MAX_MEMORY.to_string());
    child.kill().unwrap();
    child.wait().unwrap();
}

/// `cargo test … a_hundred_short_scripts -- --nocapture` shows the time.
#[tokio::test(flavor = "multi_thread")]
async fn a_hundred_short_scripts_are_quick() {
    let runner = runner();
    let script = r#"{ "number": $.numero, "customer": upper($.client.nom) }"#;
    let data = r#"{ "numero": 12, "client": { "nom": "Norelia" } }"#;
    let mut times = Vec::new();
    for _ in 0..100 {
        let start = Instant::now();
        runner.run(Uuid::nil(), script, data).await.unwrap();
        times.push(start.elapsed());
    }
    let total: Duration = times.iter().sum();
    times.sort();
    println!(
        "100 scripts: {total:?}, median {:?}, last {:?}",
        times[50], times[99]
    );
    assert!(total < Duration::from_secs(10), "{total:?}");
}

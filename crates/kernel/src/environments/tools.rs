//! The two programs that fill the database of a copy: Supabase applies the
//! versions of the settings, Greenmask copies a part of the records and masks
//! people. The CRM only writes what tells them what to do, and runs them.

use std::collections::VecDeque;
use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use openidconnect::url::Url;
use percent_encoding::percent_decode_str;
use serde_json::{Value, json};
use sqlx::postgres::PgConnectOptions;
use sqlx::{ConnectOptions, Connection};
use tokio::process::Command;
use uuid::Uuid;

use super::copied::{CopiedTable, Mask};
use crate::{Error, Result};

/// Lines kept of what a program says when it fails.
const LINES: usize = 40;

/// Where Greenmask keeps what it copies, in between.
const DUMPS: &str = "dumps";
/// What tells Greenmask what to do.
const GREENMASK: &str = "greenmask.yml";

/// A database, as these programs are told where it is. The password goes apart:
/// anyone on the machine can read the arguments of a program.
struct Target {
    url: String,
    password: Option<String>,
}

impl Target {
    fn new(options: &PgConnectOptions) -> Result<Self> {
        let mut url = options.to_url_lossy();
        let password = url.password().map(|password| {
            percent_decode_str(password)
                .decode_utf8_lossy()
                .into_owned()
        });
        // Only `sqlx` knows this parameter.
        let known: Vec<(String, String)> = url
            .query_pairs()
            .filter(|(name, _)| name != "statement-cache-capacity")
            .map(|(name, value)| (name.into_owned(), value.into_owned()))
            .collect();
        url.query_pairs_mut().clear().extend_pairs(known);
        without_password(&mut url)?;
        Ok(Self {
            url: url.into(),
            password,
        })
    }
}

fn without_password(url: &mut Url) -> Result<()> {
    url.set_password(None)
        .map_err(|()| Error::Internal("no address for the database".to_owned()))
}

/// Applies files to a database, in the order of their paths, once each. What
/// those of `known` do is already done there, whether Supabase did it or not.
pub async fn apply(
    database: &PgConnectOptions,
    known: &[(String, String)],
    files: &[(String, String)],
) -> Result<()> {
    let folder = Folder::new()?;
    for (path, content) in known.iter().chain(files) {
        let path = folder.0.join(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(file_error)?;
        }
        fs::write(path, content).map_err(file_error)?;
    }
    let target = Target::new(database)?;
    let remote = format!("--remote={}", target.url);
    let supabase = async |arguments: &[&str]| {
        let arguments = [arguments, &["--yes", "--agent", "no", &remote]].concat();
        let settings = [("DO_NOT_TRACK", "1")];
        run("supabase", &arguments, &folder, &target, &settings).await
    };
    let done: Vec<&str> = known
        .iter()
        .filter_map(|(path, _)| moment_of(path))
        .collect();
    if !done.is_empty() {
        let repair = ["migration", "repair", "--status", "applied"];
        supabase(&[&repair[..], &done].concat()).await?;
    }
    supabase(&["db", "push"]).await
}

/// How Supabase calls a file: `20260101000000` for
/// `supabase/migrations/20260101000000_v1.sql`.
pub fn moment_of(path: &str) -> Option<&str> {
    Some(path.rsplit('/').next()?.split_once('_')?.0)
}

/// Saves a whole database, as it is, in a new folder. Nothing remains there
/// after a failure.
pub async fn back_up(database: &PgConnectOptions, place: &Path) -> Result<()> {
    dump(database, place, &[], &[]).await
}

/// The same for the system database, where the rows of each tenant are hidden from those who
/// do not ask for all of them: Greenmask would leave them out without a word.
pub async fn back_up_system(database: &PgConnectOptions, place: &Path) -> Result<()> {
    let everything = [("PGOPTIONS", "-c app.whole_backup=on")];
    // Under such a policy, PostgreSQL also gives the columns that it computes itself, and
    // then refuses them when they are put back: the others are named.
    let mut connection = database.connect().await?;
    let tables: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT n.nspname::text, c.relname::text,
                format('SELECT %s FROM %I.%I',
                       string_agg(quote_ident(a.attname), ', ' ORDER BY a.attnum)
                           FILTER (WHERE a.attgenerated = ''), n.nspname, c.relname)
         FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
             JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped
         WHERE c.relkind = 'r' AND c.relrowsecurity
         GROUP BY n.nspname, c.relname HAVING bool_or(a.attgenerated <> '')",
    )
    .fetch_all(&mut connection)
    .await?;
    connection.close().await?;
    let tables = tables
        .into_iter()
        .map(|(schema, name, query)| json!({ "schema": schema, "name": name, "query": query }));
    dump(database, place, &everything, &tables.collect::<Vec<_>>()).await
}

/// `tables` are those to read in their own way.
async fn dump(
    database: &PgConnectOptions,
    place: &Path,
    session: &[(&str, &str)],
    tables: &[Value],
) -> Result<()> {
    let folder = Folder::new()?;
    let target = Target::new(database)?;
    let place = std::path::absolute(place).map_err(file_error)?;
    let settings = json!({
        "common": { "pg_bin_path": programs(&[database]).await?, "tmp_dir": "." },
        "log": { "level": "warn" },
        "storage": { "type": "directory", "directory": { "path": place } },
        "dump": {
            "pg_dump_options": { "dbname": target.url },
            "transformation": tables,
        },
    });
    let settings = serde_json::to_vec_pretty(&settings)?;
    fs::write(folder.0.join(GREENMASK), settings).map_err(file_error)?;
    let mut builder = DirBuilder::new();
    builder.recursive(true).mode(0o700);
    builder.create(&place).map_err(file_error)?;
    let place = Unfinished(Some(place));
    let arguments = ["--config", GREENMASK, "dump"];
    run("greenmask", &arguments, &folder, &target, session).await?;
    place.keep();
    Ok(())
}

/// Puts a whole backup in a database, still empty.
pub async fn restore(place: &Path, database: &PgConnectOptions) -> Result<()> {
    let folder = Folder::new()?;
    let target = Target::new(database)?;
    let place = std::path::absolute(place).map_err(file_error)?;
    let settings = json!({
        "common": { "pg_bin_path": programs(&[database]).await?, "tmp_dir": "." },
        "log": { "level": "warn" },
        "storage": { "type": "directory", "directory": { "path": place } },
        "restore": { "pg_restore_options": {
            "dbname": target.url,
            "exit-on-error": true,
            // The server may be entered under another name since.
            "no-owner": true,
            "no-privileges": true,
        } },
    });
    let settings = serde_json::to_vec_pretty(&settings)?;
    fs::write(folder.0.join(GREENMASK), settings).map_err(file_error)?;
    let arguments = ["--config", GREENMASK, "restore", "latest"];
    run("greenmask", &arguments, &folder, &target, &[]).await
}

/// What a folder takes, in bytes. `None` if it is not there.
pub fn size_of(folder: &Path) -> Option<u64> {
    let mut total = 0;
    for entry in fs::read_dir(folder).ok()? {
        let entry = entry.ok()?;
        let known = entry.metadata().ok()?;
        total += if known.is_dir() {
            size_of(&entry.path())?
        } else {
            known.len()
        };
    }
    Some(total)
}

/// A backup, that goes away unless it is whole.
struct Unfinished(Option<PathBuf>);

impl Unfinished {
    fn keep(mut self) {
        self.0 = None;
    }
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        if let Some(path) = &self.0
            && let Err(error) = fs::remove_dir_all(path)
        {
            tracing::error!(%error, path = %path.display(), "a half-made backup remains");
        }
    }
}

/// Copies these tables from a database to another, that has the same ones,
/// still empty.
pub async fn copy(
    from: &PgConnectOptions,
    to: &PgConnectOptions,
    tables: &[CopiedTable],
) -> Result<()> {
    let folder = Folder::new()?;
    let programs = programs(&[from, to]).await?;
    let (from, to) = (Target::new(from)?, Target::new(to)?);
    fs::create_dir(folder.0.join(DUMPS)).map_err(file_error)?;
    // JSON is YAML too.
    let settings = settings(&from.url, &to.url, tables, &programs);
    let settings = serde_json::to_vec_pretty(&settings)?;
    fs::write(folder.0.join(GREENMASK), settings).map_err(file_error)?;
    let settings = ["--config", GREENMASK];
    run(
        "greenmask",
        &[&settings[..], &["dump"]].concat(),
        &folder,
        &from,
        &[],
    )
    .await?;
    // Rows put there without an event, as by a migration. The history of the
    // copy starts with them. The values made up for it can be the same by chance.
    let session = format!(
        "-c app.actor=migration -c app.made_up=on -c app.operation_id={}",
        Uuid::now_v7()
    );
    let arguments = [&settings[..], &["restore", "latest"]].concat();
    run(
        "greenmask",
        &arguments,
        &folder,
        &to,
        &[("PGOPTIONS", &session)],
    )
    .await
}

fn settings(from: &str, to: &str, tables: &[CopiedTable], programs: &Path) -> Value {
    let names: Vec<_> = tables.iter().map(|table| &table.name).collect();
    let transformed: Vec<_> = tables.iter().map(transformation).collect();
    json!({
        "common": { "pg_bin_path": programs, "tmp_dir": "." },
        "log": { "level": "warn" },
        "storage": { "type": "directory", "directory": { "path": DUMPS } },
        "dump": {
            "pg_dump_options": { "dbname": from, "data-only": true, "table": names },
            "transformation": transformed,
        },
        "restore": { "pg_restore_options": {
            "dbname": to,
            "data-only": true,
            "exit-on-error": true,
            "restore-in-order": true,
        } },
    })
}

fn transformation(table: &CopiedTable) -> Value {
    let (schema, name) = table.name.split_once('.').unwrap_or_default();
    let conditions: Vec<_> = table.condition.iter().collect();
    let masks: Vec<_> = table.masks.iter().map(transformer).collect();
    json!({
        "schema": schema,
        "name": name,
        "subset_conds": conditions,
        "transformers": masks,
    })
}

fn transformer(mask: &Mask) -> Value {
    let (name, parameters) = match mask {
        Mask::Empty(column) => ("SetNull", json!({ "column": column })),
        Mask::Text(column) => ("RandomSentence", json!({ "column": column })),
        Mask::Person {
            first_name,
            last_name,
        } => (
            "RandomPerson",
            json!({ "columns": [
                { "name": first_name, "template": "{{ .FirstName }}", "keep_null": true },
                { "name": last_name, "template": "{{ .LastName }}" },
            ] }),
        ),
        // This domain never exists.
        Mask::Email(column) => (
            "RandomEmail",
            json!({ "column": column, "max_random_length": 16, "domains": ["example.invalid"] }),
        ),
        Mask::Phone(column) => ("RandomE164PhoneNumber", json!({ "column": column })),
    };
    json!({ "name": name, "params": parameters })
}

/// Where the programs of PostgreSQL are, that Greenmask uses with these
/// databases. A program older than its server refuses to read it, and a newer
/// one gives it orders that it does not know: the closest one is taken.
async fn programs(databases: &[&PgConnectOptions]) -> Result<PathBuf> {
    let mut server = 0;
    for database in databases {
        server = server.max(version_of(database).await?);
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut found = Vec::new();
    for folder in std::env::split_paths(&path) {
        let program = folder.join("pg_dump");
        if program.is_file() {
            let said = Command::new(&program).arg("--version").output().await;
            let said = said.map_err(file_error)?.stdout;
            if let Some(version) = major(&String::from_utf8_lossy(&said)) {
                found.push((version, folder));
            }
        }
    }
    closest(found, server).ok_or_else(|| {
        Error::Internal(format!(
            "no pg_dump is installed for PostgreSQL {server}, or a newer one"
        ))
    })
}

/// `16` for a server in version 16.4.
async fn version_of(database: &PgConnectOptions) -> Result<u32> {
    let mut connection = database.connect().await?;
    let version: i32 = sqlx::query_scalar("SELECT current_setting('server_version_num')::int")
        .fetch_one(&mut connection)
        .await?;
    connection.close().await?;
    Ok(version.unsigned_abs() / 10_000)
}

/// `16` for `pg_dump (PostgreSQL) 16.4 (Debian 16.4-1)`.
fn major(said: &str) -> Option<u32> {
    let (_, version) = said.split_once("(PostgreSQL) ")?;
    version
        .split(|letter: char| !letter.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}

/// The first one of the oldest version that knows this server.
fn closest(found: Vec<(u32, PathBuf)>, server: u32) -> Option<PathBuf> {
    let known = found.into_iter().filter(|(version, _)| *version >= server);
    Some(known.min_by_key(|(version, _)| *version)?.1)
}

async fn run(
    program: &str,
    arguments: &[&str],
    folder: &Folder,
    target: &Target,
    more: &[(&str, &str)],
) -> Result<()> {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .current_dir(&folder.0)
        // Nothing of what the CRM knows, such as its own keys.
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", &folder.0)
        .envs(more.iter().copied())
        .stdin(Stdio::null())
        .kill_on_drop(true);
    if let Some(password) = &target.password {
        command.env("PGPASSWORD", password);
    }
    let output = command
        .output()
        .await
        .map_err(|error| Error::Internal(format!("{program} cannot be started: {error}")))?;
    if output.status.success() {
        return Ok(());
    }
    let mut last = VecDeque::new();
    for line in [output.stdout, output.stderr]
        .iter()
        .flat_map(|text| text.split(|byte| *byte == b'\n'))
        .filter(|line| !line.is_empty())
    {
        if last.len() == LINES {
            last.pop_front();
        }
        last.push_back(String::from_utf8_lossy(line).into_owned());
    }
    let said = Vec::from(last).join("\n");
    Err(Error::Internal(format!(
        "{program}: {}\n{said}",
        output.status
    )))
}

/// Only for the user of the program, and gone with this value.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Result<Self> {
        let path = std::env::temp_dir().join(format!("crm-{}", Uuid::now_v7()));
        DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .map_err(file_error)?;
        Ok(Self(path))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            tracing::error!(%error, path = %self.0.display(), "a temporary folder remains");
        }
    }
}

pub fn file_error(error: io::Error) -> Error {
    Error::Internal(format!("files: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_password_stays_out_of_the_address() {
        let options = "postgres://crm:p%40ss%2F@db.example.com:5433/norelia?sslmode=require";
        let target = Target::new(&options.parse().unwrap()).unwrap();
        assert_eq!(
            target.url,
            "postgres://crm@db.example.com:5433/norelia?sslmode=require"
        );
        assert_eq!(target.password.as_deref(), Some("p@ss/"));
    }

    #[test]
    fn the_programs_of_the_closest_version_are_taken() {
        assert_eq!(major("pg_dump (PostgreSQL) 16.4 (Debian 16.4-1)"), Some(16));
        assert_eq!(major("pg_dump (PostgreSQL) 18beta1"), Some(18));
        assert_eq!(major("something else"), None);
        let found = || vec![(17, "new".into()), (16, "old".into()), (16, "other".into())];
        assert_eq!(closest(found(), 16), Some("old".into()));
        assert_eq!(closest(found(), 17), Some("new".into()));
        assert_eq!(closest(found(), 15), Some("old".into()));
        assert_eq!(closest(found(), 18), None);
    }

    #[test]
    fn only_the_tables_given_are_copied() {
        let tables = [CopiedTable::new("contacts.emails")
            .only("contacts.emails.kind = 'work'".to_owned())
            .mask(Mask::Email("value"))];
        let settings = settings("from", "to", &tables, Path::new("/usr/bin"));
        let dump = &settings["dump"];
        assert_eq!(dump["pg_dump_options"]["table"], json!(["contacts.emails"]));
        let table = &dump["transformation"][0];
        assert_eq!(table["schema"], "contacts");
        assert_eq!(table["subset_conds"][0], "contacts.emails.kind = 'work'");
        assert_eq!(table["transformers"][0]["name"], "RandomEmail");
    }
}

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
use sqlx::ConnectOptions;
use sqlx::postgres::PgConnectOptions;
use tokio::process::Command;
use uuid::Uuid;

use super::copied::{CopiedTable, Mask};
use crate::{Error, Result};

/// Lines kept of what a program says when it fails.
const LINES: usize = 40;

/// Where Greenmask keeps what it copies, in between.
const DUMPS: &str = "dumps";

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

/// Applies files to a database, in the order of their paths, once each.
pub async fn apply(database: &PgConnectOptions, files: &[(String, String)]) -> Result<()> {
    let folder = Folder::new()?;
    for (path, content) in files {
        let path = folder.0.join(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(file_error)?;
        }
        fs::write(path, content).map_err(file_error)?;
    }
    let target = Target::new(database)?;
    let remote = format!("--remote={}", target.url);
    let arguments = ["db", "push", "--yes", "--agent", "no", &remote];
    run(
        "supabase",
        &arguments,
        &folder,
        &target,
        &[("DO_NOT_TRACK", "1")],
    )
    .await
}

/// Copies these tables from a database to another, that has the same ones,
/// still empty.
pub async fn copy(
    from: &PgConnectOptions,
    to: &PgConnectOptions,
    tables: &[CopiedTable],
) -> Result<()> {
    let folder = Folder::new()?;
    let (from, to) = (Target::new(from)?, Target::new(to)?);
    fs::create_dir(folder.0.join(DUMPS)).map_err(file_error)?;
    // JSON is YAML too.
    let settings = settings(&from.url, &to.url, tables, &programs()?);
    let settings = serde_json::to_vec_pretty(&settings)?;
    fs::write(folder.0.join("greenmask.yml"), settings).map_err(file_error)?;
    let settings = ["--config", "greenmask.yml"];
    run(
        "greenmask",
        &[&settings[..], &["dump"]].concat(),
        &folder,
        &from,
        &[],
    )
    .await?;
    // Rows put there without an event, as by a migration. The history of the
    // copy starts with them.
    let session = format!(
        "-c app.actor=migration -c app.operation_id={}",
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
    let names: Vec<_> = tables.iter().map(|table| table.name).collect();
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

/// Where the programs of PostgreSQL are, that Greenmask uses.
fn programs() -> Result<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .find(|folder| folder.join("pg_dump").is_file())
        .ok_or_else(|| Error::Internal("pg_dump is not installed".to_owned()))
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

fn file_error(error: io::Error) -> Error {
    Error::Internal(format!("temporary files: {error}"))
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

//! The versions of the settings of a tenant: a single line, kept here and sent
//! to its git repository. What is applied is only ever read from here.

use std::collections::BTreeMap;

use chrono::{DateTime, Duration, SubsecRound, Utc};
use serde::Serialize;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use super::git::{Remote, Update};
use super::objects;
use super::pack::{Files, Pack};
use super::settings::{Settings, SettingsState};
use crate::db::SystemTx;
use crate::outside::Http;
use crate::{Context, Db, Error, Permission, Reason, Result, events};

/// Holds one file for each table of settings.
const SETTINGS: &str = "settings/";

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "SettingsVersion")]
pub struct View {
    number: i32,
    /// `None` for the first one: the settings when the repository was linked.
    name: Option<String>,
    created_at: DateTime<Utc>,
    /// Whether it is in the git repository.
    sent: bool,
}

/// The one that the tenant has.
pub async fn current(tx: &mut SystemTx) -> Result<Option<View>> {
    Ok(sqlx::query_as(
        "SELECT v.number, v.name, v.created_at, f.sent_at IS NOT NULL AS sent
         FROM system.tenants t
         JOIN system.settings_versions v ON v.id = t.version_id
         JOIN system.settings_version_files f ON f.version_id = v.id
         WHERE t.id = system.current_tenant()",
    )
    .fetch_optional(tx.conn())
    .await?)
}

/// Number and commit of each one.
pub async fn commits(tx: &mut SystemTx) -> Result<Vec<(i32, String)>> {
    let query = "SELECT number, commit_id FROM system.settings_versions";
    Ok(sqlx::query_as(query).fetch_all(tx.conn()).await?)
}

/// Keeps the settings as they are as the first version, unless there is one.
pub async fn start(db: &Db, ctx: &Context, settings: &Settings) -> Result<()> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    let state = settings.read(&mut tx).await?;
    drop(tx);
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    // One version at a time.
    sqlx::query("SELECT FROM system.git_repositories FOR UPDATE")
        .execute(tx.conn())
        .await?;
    if last(&mut tx).await?.is_some() {
        return Ok(());
    }
    let id = record(&mut tx, settings, &state, None).await?;
    sqlx::query("UPDATE system.tenants SET version_id = $1 WHERE id = $2")
        .bind(id)
        .bind(ctx.tenant_id)
        .execute(tx.conn())
        .await?;
    events::record_system(&mut tx, objects::VERSION_RECORDED, id).await?;
    tx.commit().await
}

#[derive(sqlx::FromRow)]
struct Last {
    number: i32,
    commit_id: String,
    created_at: DateTime<Utc>,
    files: Json<Files>,
}

async fn last(tx: &mut SystemTx) -> Result<Option<Last>> {
    Ok(sqlx::query_as(
        "SELECT v.number, v.commit_id, v.created_at, f.files
         FROM system.settings_versions v
         JOIN system.settings_version_files f ON f.version_id = v.id
         ORDER BY v.number DESC LIMIT 1",
    )
    .fetch_optional(tx.conn())
    .await?)
}

/// Adds a version after the last one.
async fn record(
    tx: &mut SystemTx,
    settings: &Settings,
    state: &SettingsState,
    name: Option<&str>,
) -> Result<Uuid> {
    let last = last(tx).await?;
    let before = last
        .as_ref()
        .map(|last| state_of(&last.files))
        .transpose()?;
    let number = last.as_ref().map_or(1, |last| last.number + 1);
    // Git counts in seconds, and the files are applied in the order of time.
    let mut created_at = Utc::now().trunc_subsecs(0);
    if let Some(last) = &last {
        created_at = created_at.max(last.created_at + Duration::seconds(1));
    }
    let mut files = Files::from([("crm.json".to_owned(), pretty(&settings.requirements())?)]);
    for (table, rows) in state {
        files.insert(format!("{SETTINGS}{table}.json"), pretty(rows)?);
    }
    let path = format!(
        "supabase/migrations/{}_v{number}.sql",
        created_at.format("%Y%m%d%H%M%S")
    );
    let migration = settings.migration(number, before.as_ref(), state);
    let mut all = migrations(tx).await?;
    all.insert(path.clone(), migration.clone());
    all.extend(files.clone());
    let commit_id = Pack::default()
        .commit(
            &all,
            last.as_ref().map(|last| last.commit_id.as_str()),
            created_at.timestamp(),
            &message(number, name),
        )
        .map_err(|error| Error::Internal(error.to_string()))?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO system.settings_versions (id, number, name, commit_id, created_at)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(number)
    .bind(name)
    .bind(commit_id)
    .bind(created_at)
    .execute(tx.conn())
    .await?;
    sqlx::query(
        "INSERT INTO system.settings_version_files (version_id, files, migration_path, migration)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(Json(files))
    .bind(path)
    .bind(migration)
    .execute(tx.conn())
    .await?;
    Ok(id)
}

/// The settings that the files of a version describe.
fn state_of(files: &Files) -> Result<SettingsState> {
    let mut state = SettingsState::new();
    for (path, content) in files {
        let table = path.strip_prefix(SETTINGS);
        if let Some(table) = table.and_then(|path| path.strip_suffix(".json")) {
            state.insert(table.to_owned(), serde_json::from_str(content)?);
        }
    }
    Ok(state)
}

fn message(number: i32, name: Option<&str>) -> String {
    match name {
        Some(name) => format!("v{number} · {name}"),
        None => format!("v{number}"),
    }
}

/// One value on each line, to be compared at a glance.
fn pretty(value: &impl Serialize) -> Result<String> {
    Ok(serde_json::to_string_pretty(value)? + "\n")
}

/// The files that lead from each version to the next, by path.
async fn migrations(tx: &mut SystemTx) -> Result<Files> {
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT migration_path, migration FROM system.settings_version_files")
            .fetch_all(tx.conn())
            .await?;
    Ok(rows.into_iter().collect())
}

#[derive(sqlx::FromRow)]
struct Stored {
    number: i32,
    name: Option<String>,
    commit_id: String,
    created_at: DateTime<Utc>,
}

/// Sends to the repository the versions it does not have yet. Nothing is
/// written if someone else changed what the CRM keeps there.
///
/// The outer error is ours, the inner one tells what is wrong over there.
pub async fn send(
    db: &Db,
    ctx: &Context,
    http: &Http,
    remote: &mut Remote,
) -> Result<std::result::Result<(), Reason>> {
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    let versions: Vec<Stored> = sqlx::query_as(
        "SELECT number, name, commit_id, created_at FROM system.settings_versions ORDER BY number",
    )
    .fetch_all(tx.conn())
    .await?;
    drop(tx);
    let mut attempt = None;
    loop {
        let refs = match remote.check(http).await {
            Ok(refs) => refs,
            Err(reason) => return Ok(Err(reason)),
        };
        let commits: BTreeMap<i32, &str> = versions
            .iter()
            .map(|version| (version.number, version.commit_id.as_str()))
            .collect();
        let update = match Update::new(&refs, &commits) {
            Ok(Some(update)) => update,
            Ok(None) => break,
            Err(reason) => return Ok(Err(reason)),
        };
        // An answer may have been lost, or someone else sent the same.
        if let Some(attempt) = attempt {
            return Ok(Err(attempt));
        }
        let pack = pack(db, ctx, &versions, update.known).await?;
        let pushed = remote.push(http, &update, pack).await;
        attempt = Some(pushed.err().unwrap_or(Reason::RepositoryRejects));
    }
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    sqlx::query(
        "UPDATE system.settings_version_files f SET sent_at = now()
         FROM system.settings_versions v
         WHERE v.id = f.version_id AND f.sent_at IS NULL AND v.number <= $1",
    )
    .bind(versions.last().map_or(0, |version| version.number))
    .execute(tx.conn())
    .await?;
    tx.commit().await?;
    Ok(Ok(()))
}

/// All the versions after a number, that the repository has already.
async fn pack(db: &Db, ctx: &Context, versions: &[Stored], known: i32) -> Result<Vec<u8>> {
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    let rows: Vec<(i32, String, String, Option<Json<Files>>)> = sqlx::query_as(
        "SELECT v.number, f.migration_path, f.migration, CASE WHEN v.number > $1 THEN f.files END
         FROM system.settings_versions v
         JOIN system.settings_version_files f ON f.version_id = v.id
         ORDER BY v.number",
    )
    .bind(known)
    .fetch_all(tx.conn())
    .await?;
    drop(tx);
    let mut pack = Pack::default();
    let mut migrations = Files::new();
    let mut parent = None;
    for (version, (_, path, migration, files)) in versions.iter().zip(rows) {
        migrations.insert(path, migration);
        if let Some(Json(mut files)) = files {
            files.extend(migrations.clone());
            let text = message(version.number, version.name.as_deref());
            let seconds = version.created_at.timestamp();
            let id = pack
                .commit(&files, parent, seconds, &text)
                .map_err(|error| Error::Internal(error.to_string()))?;
            if id != version.commit_id {
                let number = version.number;
                return Err(Error::Internal(format!("version {number} was altered")));
            }
        }
        parent = Some(version.commit_id.as_str());
    }
    Ok(pack.into_bytes())
}

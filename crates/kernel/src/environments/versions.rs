//! The versions of the settings of a tenant: a single line, kept here and sent
//! to its git repository. What is applied is only ever read from here.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Duration, SubsecRound, Utc};
use serde::Serialize;
use serde_json::Value;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use super::git::{Remote, Update};
use super::pack::{Files, Pack};
use super::settings::{RowFiles, Settings, SettingsState};
use super::{branches, objects, updates};
use crate::db::SystemTx;
use crate::outside::Http;
use crate::{Context, Db, Error, Permission, Reason, Result, auth, events};

/// Holds one file for each table of settings.
const SETTINGS: &str = "settings/";
/// Holds a folder for each module that the tenant made, with the same files for
/// what belongs to it.
const MODULES: &str = "modules/";
/// Tells the form of the tables that a version was made with.
const REQUIREMENTS: &str = "crm.json";
/// How many times the same is sent to a repository before giving up.
const ATTEMPTS: u32 = 2;

#[derive(Clone, Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "SettingsVersion")]
pub struct View {
    pub number: i32,
    /// `None` for those taken as they were in the production: when the
    /// repository was linked, then when the first copy was made.
    pub name: Option<String>,
    /// Who made it, if a person did.
    author: Option<String>,
    /// How many changes it brings. `None` for those taken as they were.
    changes: Option<i32>,
    created_at: DateTime<Utc>,
    /// Whether it is in the git repository.
    sent: bool,
}

/// Each one, by id.
pub async fn all(tx: &mut SystemTx) -> Result<HashMap<Uuid, View>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        id: Uuid,
        #[sqlx(flatten)]
        view: View,
    }
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT v.id, v.number, v.name, u.name AS author, v.changes, v.created_at,
                f.sent_at IS NOT NULL AS sent
         FROM system.settings_versions v
             JOIN system.settings_version_files f ON f.version_id = v.id
             LEFT JOIN system.users u ON v.created_by = 'user:' || u.id",
    )
    .fetch_all(tx.conn())
    .await?;
    Ok(rows.into_iter().map(|row| (row.id, row.view)).collect())
}

/// Number and commit of each one.
pub async fn commits(tx: &mut SystemTx) -> Result<Vec<(i32, String)>> {
    let query = "SELECT number, commit_id FROM system.settings_versions";
    Ok(sqlx::query_as(query).fetch_all(tx.conn()).await?)
}

/// Keeps the settings as they are as the first version, unless there is one.
pub async fn start(db: &Db, ctx: &Context) -> Result<()> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    let state = db.settings().read(&mut tx).await?;
    drop(tx);
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    lock(&mut tx).await?;
    if last(&mut tx).await?.is_none() {
        adopt(&mut tx, db.settings(), &state).await?;
        tx.commit().await?;
    }
    Ok(())
}

/// Locks the settings of a production, and returns the version that they are
/// at: a new one if they changed since the last.
pub async fn settle(db: &Db, ctx: &Context) -> Result<Uuid> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    // Waits for the changes in progress.
    let kept: bool =
        sqlx::query_scalar("UPDATE kernel.settings_lock SET locked = true RETURNING kept")
            .fetch_one(tx.conn())
            .await?;
    let state = db.settings().read(&mut tx).await?;
    tx.commit().await?;
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    lock(&mut tx).await?;
    if updates::is_running(&mut tx, ctx.tenant_id).await? {
        // Neither what they were, nor what they will be.
        return Err(Error::Unavailable);
    }
    let current: Option<(Uuid, Json<Files>)> = sqlx::query_as(
        "SELECT f.version_id, f.files
         FROM system.tenants t JOIN system.settings_version_files f ON f.version_id = t.version_id
         WHERE t.id = system.current_tenant()",
    )
    .fetch_optional(tx.conn())
    .await?;
    if let Some((id, files)) = current {
        let known = state_of(db.settings(), &files)?;
        // What a production that has copies changes by itself makes no version: those that
        // the copies prepare would take it away.
        if known == state || (kept && db.settings().same_but_live(&known, &state)) {
            return Ok(id);
        }
    }
    let id = adopt(&mut tx, db.settings(), &state).await?;
    tx.commit().await?;
    Ok(id)
}

/// One version at a time.
pub async fn lock(tx: &mut SystemTx) -> Result<()> {
    sqlx::query("SELECT FROM system.git_repositories FOR UPDATE")
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Records the settings that the tenant has as its new version.
async fn adopt(tx: &mut SystemTx, settings: &Settings, state: &SettingsState) -> Result<Uuid> {
    let id = record(tx, settings, state, None, None).await?;
    sqlx::query("UPDATE system.tenants SET version_id = $1 WHERE id = system.current_tenant()")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record_system(tx, objects::VERSION_RECORDED, id).await?;
    Ok(id)
}

/// Records that a tenant has the settings of a version. The transaction goes on
/// with that tenant.
pub async fn give(tx: &mut SystemTx, tenant: Uuid, version: Uuid) -> Result<()> {
    if tenant != tx.tenant_id() {
        tx.turn_to(tenant).await?;
    }
    sqlx::query("UPDATE system.tenants SET version_id = $2 WHERE id = $1")
        .bind(tenant)
        .bind(version)
        .execute(tx.conn())
        .await?;
    events::record_system(tx, auth::TENANT_VERSION_CHANGED, tenant).await
}

/// Records which version a production has once it went back to settings of before: the one that
/// was `known` then, unless they had changed since. None, as long as there is no version at all.
pub async fn bring_back(
    tx: &mut SystemTx,
    settings: &Settings,
    known: Option<Uuid>,
    now: &SettingsState,
) -> Result<()> {
    if let Some(known) = known
        && settings.same_but_live(&state(tx, settings, known).await?, now)
    {
        return give(tx, tx.tenant_id(), known).await;
    }
    if last(tx).await?.is_some() {
        adopt(tx, settings, now).await?;
    }
    Ok(())
}

/// The files that lead from nothing to a version, in order, with the settings
/// that they give.
///
/// Those made for tables that had another form are written again for the ones
/// of today: they are applied to databases that this program has just made.
pub async fn files_up_to(
    tx: &mut SystemTx,
    settings: &Settings,
    id: Uuid,
) -> Result<(Vec<(String, String)>, SettingsState)> {
    let versions: Vec<(i32, String, String, Json<Files>)> = sqlx::query_as(
        "SELECT v.number, f.migration_path, f.migration, f.files
         FROM system.settings_versions v
         JOIN system.settings_version_files f ON f.version_id = v.id
         WHERE v.number <= (SELECT number FROM system.settings_versions WHERE id = $1)
         ORDER BY v.number",
    )
    .bind(id)
    .fetch_all(tx.conn())
    .await?;
    let current = pretty(&settings.requirements())?;
    let mut before = None;
    let mut all = Vec::with_capacity(versions.len());
    for (number, path, migration, Json(files)) in versions {
        let state = state_of(settings, &files)?;
        let migration = if files.get(REQUIREMENTS) == Some(&current) {
            migration
        } else {
            settings.migration(number, before.as_ref(), &state, &[])
        };
        all.push((path, migration));
        before = Some(state);
    }
    Ok((all, before.ok_or(Error::NotFound)?))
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

/// The number of the last version, and that of another.
pub async fn last_and(tx: &mut SystemTx, id: Uuid) -> Result<(i32, i32)> {
    Ok(sqlx::query_as(
        "SELECT max(number), max(number) FILTER (WHERE id = $1) FROM system.settings_versions",
    )
    .bind(id)
    .fetch_one(tx.conn())
    .await?)
}

/// Where the file that leads to a version is.
pub async fn path(tx: &mut SystemTx, id: Uuid) -> Result<String> {
    Ok(sqlx::query_scalar(
        "SELECT migration_path FROM system.settings_version_files WHERE version_id = $1",
    )
    .bind(id)
    .fetch_one(tx.conn())
    .await?)
}

/// The settings of a version.
pub async fn state(tx: &mut SystemTx, settings: &Settings, id: Uuid) -> Result<SettingsState> {
    let Json(files): Json<Files> =
        sqlx::query_scalar("SELECT files FROM system.settings_version_files WHERE version_id = $1")
            .bind(id)
            .fetch_one(tx.conn())
            .await?;
    state_of(settings, &files)
}

/// Adds a version after the last one. `changes` is how many it brings, if they
/// were counted.
pub async fn record(
    tx: &mut SystemTx,
    settings: &Settings,
    state: &SettingsState,
    name: Option<&str>,
    changes: Option<i32>,
) -> Result<Uuid> {
    let last = last(tx).await?;
    let before = last
        .as_ref()
        .map(|last| state_of(settings, &last.files))
        .transpose()?;
    let number = last.as_ref().map_or(1, |last| last.number + 1);
    // Git counts in seconds, and the files are applied in the order of time.
    let mut created_at = Utc::now().trunc_subsecs(0);
    if let Some(last) = &last {
        created_at = created_at.max(last.created_at + Duration::seconds(1));
    }
    let mut files = Files::from([(REQUIREMENTS.to_owned(), pretty(&settings.requirements())?)]);
    files.extend(files_of(settings, state)?);
    let path = format!(
        "supabase/migrations/{}_v{number}.sql",
        created_at.format("%Y%m%d%H%M%S")
    );
    let migration = settings.migration(number, before.as_ref(), state, &[]);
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
        "INSERT INTO system.settings_versions (id, number, name, commit_id, created_at, changes)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(number)
    .bind(name)
    .bind(commit_id)
    .bind(created_at)
    .bind(changes)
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

/// The files that describe settings: one for each table, and one more for each
/// module of the tenant that has rows there.
fn files_of(settings: &Settings, state: &SettingsState) -> Result<Files> {
    let mut files = Files::new();
    for (name, rows) in state {
        let table = settings.tables().find(|table| table.name() == name);
        let modules = table.and_then(|table| table.module);
        let modules = modules.map_or_else(HashMap::new, |modules| modules(state));
        let mut others = Vec::new();
        let mut by_module: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
        for row in rows {
            match row["id"].as_str().and_then(|id| modules.get(id)) {
                Some(module) => by_module.entry(module).or_default().push(row),
                None => others.push(row),
            }
        }
        let apart = table.and_then(|table| table.files);
        for (module, rows) in by_module {
            let content = match apart {
                None => pretty(&rows)?,
                Some(apart) => pretty(&put_apart(module, &rows, apart, &mut files)?)?,
            };
            files.insert(format!("{MODULES}{module}/{name}.json"), content);
        }
        if !others.is_empty() || !table.is_some_and(|table| table.only_modules) {
            files.insert(format!("{SETTINGS}{name}.json"), pretty(&others)?);
        }
    }
    Ok(files)
}

/// The rows, with only the names of the files that they hold: these go on their own.
fn put_apart(
    module: &str,
    rows: &[&Value],
    RowFiles { column, folder }: RowFiles,
    files: &mut Files,
) -> Result<Vec<Value>> {
    let mut left = Vec::new();
    for &row in rows {
        let held: Files = serde_json::from_value(row[column].clone())?;
        let mut row = row.clone();
        row[column] = held.keys().cloned().collect();
        let place = format!("{MODULES}{module}/{folder}/{}", key_of(&row)?);
        let held = held.into_iter();
        files.extend(held.map(|(name, content)| (format!("{place}/{name}"), content)));
        left.push(row);
    }
    Ok(left)
}

/// Gives back their files to such rows. `path` is where they were.
fn put_together(
    path: &str,
    rows: &mut [Value],
    RowFiles { column, folder }: RowFiles,
    files: &Files,
) -> Result<()> {
    let within = path.rsplit_once('/').map_or("", |(within, _)| within);
    for row in rows {
        let place = format!("{within}/{folder}/{}", key_of(row)?);
        let names: Vec<String> = serde_json::from_value(row[column].clone())?;
        let mut held = Files::new();
        for name in names {
            let content = files.get(&format!("{place}/{name}"));
            let missing = || Error::Internal(format!("{place}/{name} is missing"));
            held.insert(name.clone(), content.ok_or_else(missing)?.clone());
        }
        row[column] = serde_json::to_value(held)?;
    }
    Ok(())
}

fn key_of(row: &Value) -> Result<&str> {
    let key = row["key"].as_str();
    key.ok_or_else(|| Error::Internal("a setting with files has no key".to_owned()))
}

/// Name of the table that a file describes, whole or for one module.
fn table_of(path: &str) -> Option<&str> {
    let name = path.strip_prefix(SETTINGS).or_else(|| {
        let (_, name) = path.strip_prefix(MODULES)?.split_once('/')?;
        Some(name)
    });
    name?.strip_suffix(".json")
}

/// The settings that the files of a version describe, in the form of today.
fn state_of(settings: &Settings, files: &Files) -> Result<SettingsState> {
    let mut state = SettingsState::new();
    for (path, content) in files {
        if let Some(table) = table_of(path) {
            let mut rows: Vec<Value> = serde_json::from_str(content)?;
            let known = settings.tables().find(|known| known.name() == table);
            if let Some(apart) = known.and_then(|table| table.files) {
                put_together(path, &mut rows, apart, files)?;
            }
            state.entry(table.to_owned()).or_default().extend(rows);
        }
    }
    let made = files
        .get(REQUIREMENTS)
        .map(|made| serde_json::from_str(made));
    settings.complete(&mut state, &made.transpose()?.unwrap_or_default());
    // As the database gives them, whichever files they come from.
    for rows in state.values_mut() {
        rows.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    }
    Ok(settings.upgraded(state))
}

fn message(number: i32, name: Option<&str>) -> String {
    match name {
        Some(name) => format!("v{number} · {name}"),
        None => format!("v{number}"),
    }
}

/// One value on each line, to be compared at a glance. Always in the same order: that
/// of the maps of `serde_json` depends on what the other crates ask from it.
fn pretty(value: &impl Serialize) -> Result<String> {
    let mut value = serde_json::to_value(value)?;
    value.sort_all_objects();
    Ok(serde_json::to_string_pretty(&value)? + "\n")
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
    let mut attempts = 0;
    let mut attempt = None;
    let (versions, targets, gone, removal) = loop {
        let refs = match remote.check(http).await {
            Ok(refs) => refs,
            Err(reason) => return Ok(Err(reason)),
        };
        // Read after what is there: a branch never goes back to where an
        // environment was, as the repository refuses what is out of date.
        let mut tx = db.begin_system(ctx, Permission::Admin).await?;
        let versions: Vec<Stored> = sqlx::query_as(
            "SELECT number, name, commit_id, created_at
             FROM system.settings_versions ORDER BY number",
        )
        .fetch_all(tx.conn())
        .await?;
        let targets = branches::targets(tx.conn(), ctx.tenant_id).await?;
        let gone = branches::gone(tx.conn(), ctx.tenant_id).await?;
        drop(tx);
        let places: Vec<_> = (targets.iter())
            .map(|target| (target.name.as_str(), target.number))
            .collect();
        let commits: BTreeMap<i32, &str> = versions
            .iter()
            .map(|version| (version.number, version.commit_id.as_str()))
            .collect();
        let update = match Update::new(&refs, &commits, &places) {
            Ok(Some(update)) => update,
            Ok(None) => {
                let removal = Update::removal(&refs, &commits, &gone);
                break (versions, targets, gone, removal);
            }
            Err(reason) => return Ok(Err(reason)),
        };
        // An answer may have been lost, someone else sent the same, or an
        // environment moved meanwhile.
        if attempts == ATTEMPTS
            && let Some(attempt) = attempt
        {
            return Ok(Err(attempt));
        }
        attempts += 1;
        let pack = pack(db, ctx, &versions, update.known).await?;
        let pushed = remote.push(http, &update, pack).await;
        attempt = Some(pushed.err().unwrap_or(Reason::RepositoryRejects));
    };
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    sqlx::query(
        "UPDATE system.settings_version_files f SET sent_at = now()
         FROM system.settings_versions v
         WHERE v.id = f.version_id AND f.sent_at IS NULL AND v.number <= $1",
    )
    .bind(versions.last().map_or(0, |version| version.number))
    .execute(tx.conn())
    .await?;
    branches::reached(tx.conn(), &targets).await?;
    tx.commit().await?;
    if gone.is_empty() {
        return Ok(Ok(()));
    }
    // Apart from the rest: a repository may protect a branch, which then stays
    // there and holds nothing up.
    if let Some(removal) = removal {
        match remote.push(http, &removal, Vec::new()).await {
            Ok(()) => {}
            Err(Reason::RepositoryRejects) => {
                tracing::warn!(tenant_id = %ctx.tenant_id, "a git repository keeps a branch");
            }
            Err(reason) => return Ok(Err(reason)),
        }
    }
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    branches::forget(tx.conn(), ctx.tenant_id, &gone).await?;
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_file_is_written_the_same_whatever_the_order_of_its_columns() {
        let written = pretty(&[json!({ "id": 1, "definition": { "b": 1, "a": 2 } })]).unwrap();
        let other = pretty(&[json!({ "definition": { "a": 2, "b": 1 }, "id": 1 })]).unwrap();
        assert_eq!(written, other);
        assert!(written.find("definition") < written.find("id\""));
    }
}

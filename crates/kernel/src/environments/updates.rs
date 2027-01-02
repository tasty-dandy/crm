//! Putting in production a version tried in a copy: the database is saved, the
//! records wait, the version is applied in one go, the records go on. A copy
//! takes the last version in the same way, without being saved. Going back to a
//! backup is an update too: it is put in another database, that takes the place
//! of the first. There the records wait from the start: what would be written
//! meanwhile would be lost.
//!
//! Whether it was applied is only ever read in the database itself. Whatever
//! stops in between, whoever finds an update unfinished brings it to its end:
//! the records never wait for good.

use std::collections::{BTreeMap, HashMap};
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::time::Duration;

use axum::Extension;
use axum::extract::State;
use chrono::{DateTime, Utc};
use futures_util::FutureExt;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, PgConnection, PgPool};
use ts_rs::TS;
use uuid::Uuid;

use super::changes::{self, Change};
use super::code::{self, MissingKey, NewCode};
use super::copies::{self, Environments, check_production};
use super::deliveries::{Delivery, WidgetDelivery};
use super::profiles;
use super::removed::{self, Held, Removal};
use super::settings::{SettingsState, literal};
use super::wholes::{self, HeldRows, Mark, check_held};
use super::{batches, objects, repository, tools, versions};
use crate::auth::{self, Oidc};
use crate::backups;
use crate::db::SystemTx;
use crate::duplicates::Duplicates;
use crate::events::MessagesTouched;
use crate::files;
use crate::http::{Json, Path};
use crate::retention::Sooner;
use crate::view_reads::{self, ReadView};
use crate::{
    Context, Db, Error, Permission, Reason, Result, TenantTx, events, people, receivers, services,
};

/// How long a screen waits for the end before showing that it goes on.
const PATIENCE: Duration = Duration::from_secs(2);
/// Longest an update takes, with its backup.
const LIMIT: Duration = Duration::from_secs(3600);
/// Between two looks for updates that nobody finishes.
const PAUSE: Duration = Duration::from_secs(5);
/// Code of PostgreSQL when it waits too long for others.
const BUSY: &str = "55P03";

/// The last update of a production, or of a copy, over or not.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "SettingsUpdate")]
pub struct View {
    /// The copy where the version was tried, and its name then. `None` for a
    /// return to a backup.
    source_id: Option<Uuid>,
    source: Option<String>,
    /// When that backup was made, and what names it.
    restored_at: Option<DateTime<Utc>>,
    restored_id: Option<Uuid>,
    /// Number of the version, that a backup may not have.
    version: Option<i32>,
    /// Who asked for it, if a person did.
    author: Option<String>,
    started_at: DateTime<Utc>,
    ended_at: Option<DateTime<Utc>>,
    /// Then nothing changed.
    failure: Option<Failure>,
    /// `None` once it is over.
    step: Option<Step>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, sqlx::Type, TS)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[ts(export, rename = "SettingsUpdateStep")]
enum Step {
    Waiting,
    /// The records only wait if it is to go back to another backup.
    Backup,
    /// The records wait.
    Apply,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, sqlx::Type, TS)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[ts(export, rename = "SettingsUpdateFailure")]
enum Failure {
    /// The server of the database did not answer.
    Unreachable,
    /// People were working for too long on what had to change.
    Busy,
    /// The database could not be saved.
    Backup,
    /// Meanwhile, records got a setting that was going away, or several values
    /// for what is to have only one.
    Used,
    /// The program stopped.
    Stopped,
    Unexpected,
}

/// That of a copy if one is given, of the production otherwise.
pub async fn latest(tx: &mut SystemTx, copy: Option<Uuid>) -> Result<Option<View>> {
    Ok(sqlx::query_as(
        "SELECT s.source_id, s.source, b.made_at AS restored_at, s.restored_id, v.number AS version, u.name AS author, s.started_at,
                s.ended_at, s.failure, r.step
         FROM system.settings_updates s
             LEFT JOIN system.settings_versions v ON v.id = s.version_id
             LEFT JOIN system.backups b ON b.id = s.restored_id
             LEFT JOIN system.running_updates r ON r.update_id = s.id
             LEFT JOIN system.users u ON s.started_by = 'user:' || u.id
         WHERE s.in_copy = ($1 IS NOT NULL) AND ($1 IS NULL OR s.source_id = $1)
         ORDER BY s.id DESC LIMIT 1",
    )
    .bind(copy)
    .fetch_optional(tx.conn())
    .await?)
}

/// Whether the tenant is getting a version.
pub async fn is_running(tx: &mut SystemTx, tenant: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.running_updates WHERE tenant_id = $1)",
    )
    .bind(tenant)
    .fetch_one(tx.conn())
    .await?)
}

/// What putting the version of a copy in production would do.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct SettingsUpdatePreview {
    /// The version that the production has.
    from: Option<versions::View>,
    to: versions::View,
    /// Why it cannot be put there, with what the production changed by itself.
    #[ts(type = "Record<string, unknown> | null")]
    refused: Option<Map<String, Value>>,
    changes: Vec<PlannedChange>,
    /// The code that is accepted by asking for the version.
    code: Vec<NewCode>,
    /// The outside services that do nothing in the production until it has their key.
    keys: Vec<MissingKey>,
    /// The records that come with it.
    deliveries: Vec<Delivery>,
    /// The widgets that come with it, by module.
    widgets: Vec<WidgetDelivery>,
    /// The views that it takes something from, and that programs of the production read.
    views: Vec<ReadView>,
    /// The messages received by the production that it concerns.
    messages: MessagesTouched,
    /// The records of the production that leave sooner.
    sooner: Vec<Sooner>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct PlannedChange {
    #[serde(flatten)]
    change: Change,
    /// Records of the production have what goes away: someone chooses what
    /// becomes of it.
    used: Option<UsedSetting>,
    /// How many records of the production have several values for what is to
    /// have only one. Nothing can be done until they are corrected.
    #[ts(type = "number | null")]
    several: Option<i64>,
    /// The records of the production that are the same one twice for this rule. Nothing
    /// can be done either.
    duplicates: Option<Duplicates>,
    /// What it writes by itself in the records of the production.
    adjusted: Option<Adjusted>,
    /// What comes back to the production, for a module or an object that was
    /// archived.
    back: Vec<HeldRows>,
    /// It takes the place of what the production added by itself under the same name.
    replaces: bool,
}

/// What happens to the records for a field from now on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Adjusted {
    /// Those where several rows have it: only the most recent one keeps it.
    #[ts(type = "number")]
    pub several: i64,
    /// Those where none has it while one always does: the oldest one gets it.
    #[ts(type = "number")]
    pub none: i64,
    /// Those that have no number yet, for a field that gives one: they get it, the oldest ones
    /// first.
    #[ts(type = "number")]
    pub numbered: i64,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct UsedSetting {
    /// Names it in the answer.
    id: String,
    /// How many records have it.
    #[ts(type = "number")]
    count: i64,
    held: Held,
    /// Not if a new setting took its place, nor if it was archived already.
    can_keep: bool,
    /// Not for what records have and never lose.
    can_erase: bool,
    /// It was, and someone wants it gone for good.
    archived: bool,
    /// The tables that go away with a module or an object, with what they have.
    tables: Vec<HeldRows>,
}

/// A setting that goes away while something has it.
pub(super) struct Used {
    pub removal: Removal,
    /// How many records.
    pub count: i64,
    /// Of each of its tables, those that are empty left out.
    pub tables: Vec<HeldRows>,
    can_keep: bool,
}

/// The copy that a version comes from, with the versions of both sides.
struct Source {
    name: String,
    version: Uuid,
    /// The version of the production, and what its settings are.
    current: Uuid,
    before: SettingsState,
    after: SettingsState,
}

impl Source {
    /// What the production goes from and to, with what it changed by itself since.
    async fn really(
        &self,
        db: &Db,
        company: &mut TenantTx,
    ) -> Result<(SettingsState, SettingsState)> {
        let (mut before, mut after) = (self.before.clone(), self.after.clone());
        (db.settings().with_live(company, &mut before, &mut after)).await?;
        Ok((before, after))
    }
}

/// Refused if there is nothing to put in production. `ctx` is that one.
async fn source(db: &Db, tx: &mut SystemTx, ctx: &Context, copy: Uuid) -> Result<Source> {
    let found: Option<(String, Option<Uuid>)> = sqlx::query_as(
        "SELECT name, version_id FROM system.tenants
         WHERE id = $1 AND production_id = $2 AND state = 'open'",
    )
    .bind(copy)
    .bind(ctx.tenant_id)
    .fetch_optional(tx.conn())
    .await?;
    let (name, version) = found.ok_or(Error::NotFound)?;
    let version = version.ok_or(Error::NotFound)?;
    let current: Option<Uuid> =
        sqlx::query_scalar("SELECT version_id FROM system.tenants WHERE id = $1")
            .bind(ctx.tenant_id)
            .fetch_one(tx.conn())
            .await?;
    let current = current.ok_or(Error::NotFound)?;
    let (_, from) = versions::last_and(tx, current).await?;
    let (_, to) = versions::last_and(tx, version).await?;
    if to <= from {
        return Err(Error::conflict(Reason::NothingToApply));
    }
    Ok(Source {
        name,
        version,
        current,
        before: versions::state(tx, db.settings(), current).await?,
        after: versions::state(tx, db.settings(), version).await?,
    })
}

/// The settings that go away while something has them, with how many.
pub(super) async fn used(
    db: &Db,
    system: &mut SystemTx,
    company: &mut TenantTx,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<Used>> {
    let mut used = Vec::new();
    for removal in db.settings().removals(before, after) {
        let mut count = removed::count(company, &removal.used).await?;
        if removal.held == Held::Profile {
            // Those who are invited have it already.
            let id = removal.id.parse().map_err(|_| Error::NotFound)?;
            count += auth::waiting_invitations(system, id).await?;
        }
        if count == 0 {
            continue;
        }
        let mut tables = Vec::new();
        for (one, query) in removal.tables.iter().zip(&removal.used) {
            let count = removed::count(company, std::slice::from_ref(query)).await?;
            if count > 0 {
                tables.push(HeldRows {
                    table: one.table.clone(),
                    labels: one.labels.clone(),
                    one: one.one.clone(),
                    count,
                });
            }
        }
        let can_keep = match &removal.whole {
            _ if removal.archived => false,
            Some(whole) => db.settings().can_return(before, after, whole),
            None => removal.keep.is_some(),
        };
        used.push(Used {
            removal,
            count,
            tables,
            can_keep,
        });
    }
    Ok(used)
}

/// The changes that the records do not allow yet, by the `id` of what changes,
/// with how many are to be corrected.
async fn several(
    db: &Db,
    company: &mut TenantTx,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<HashMap<String, i64>> {
    let mut found = HashMap::new();
    for correction in db.settings().corrections(before, after) {
        let count = removed::count(company, &correction.counts).await?;
        if count > 0 {
            found.insert(correction.id, count);
        }
    }
    Ok(found)
}

/// The records of the production that are the same one twice for what the changes ask, by the
/// id of the setting.
pub(super) async fn duplicates(
    db: &Db,
    company: &mut TenantTx,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<HashMap<String, Duplicates>> {
    let mut found = HashMap::new();
    for module in db.settings().modules() {
        let all = module.duplicates(company, before, after).await?;
        found.extend(all.into_iter().map(|(id, one)| (id.to_string(), one)));
    }
    Ok(found)
}

/// Refuses such changes, naming the first one, and those that take away what records
/// still need.
async fn check_several(
    db: &Db,
    company: &mut TenantTx,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<()> {
    check_held(company, before, after).await?;
    let found = several(db, company, before, after).await?;
    let mut twice = duplicates(db, company, before, after).await?;
    if found.is_empty() && twice.is_empty() {
        return Ok(());
    }
    let changes = changes::describe(db.settings(), before, after)?;
    if found.is_empty() {
        let first = changes.into_iter().find_map(|change| {
            let duplicates = twice.remove(change.row.as_str()?)?;
            Some((change.title?, duplicates))
        });
        let (name, duplicates) =
            first.ok_or_else(|| Error::Internal("nothing tells what refuses them".to_owned()))?;
        return Err(Error::conflict(Reason::DuplicatesOf { name, duplicates }));
    }
    let first = changes.into_iter().find_map(|change| {
        let count = *found.get(change.row.as_str()?)?;
        Some((change.title?, count))
    });
    let (name, count) =
        first.ok_or_else(|| Error::Internal("nothing tells what has several values".to_owned()))?;
    Err(Error::conflict(Reason::SeveralValuesOf { name, count }))
}

pub(super) async fn preview(
    State(db): State<Db>,
    ctx: Context,
    Path(copy): Path<Uuid>,
) -> Result<Json<SettingsUpdatePreview>> {
    ctx.require(Permission::Admin)?;
    check_production(&db, ctx.tenant_id).await?;
    let mut company = db.begin(&ctx, Permission::Admin).await?;
    let mut system = db.begin_system(&ctx, Permission::Admin).await?;
    let source = source(&db, &mut system, &ctx, copy).await?;
    let (before, after) = &source.really(&db, &mut company).await?;
    let refused = db.settings().check(after).err();
    let mut replaced = db.settings().replaced(before, after);
    let mut used = used(&db, &mut system, &mut company, before, after).await?;
    let several = several(&db, &mut company, before, after).await?;
    let mut twice = duplicates(&db, &mut company, before, after).await?;
    let mut adjusted = HashMap::new();
    for module in db.settings().modules() {
        let all = module.adjusted(&mut company, before, after).await?;
        adjusted.extend(all.into_iter().map(|(id, one)| (id.to_string(), one)));
    }
    let code = code::to_accept(&mut system, db.settings(), before, after).await?;
    let keys = code::missing_keys(&db, &mut system, after).await?;
    let deliveries = db
        .settings()
        .deliveries(&mut company, before, after)
        .await?;
    let widgets = db.settings().widgets(&mut company, before, after).await?;
    let views = view_reads::broken(&mut company, db.settings(), before, after).await?;
    let mut messages = MessagesTouched::default();
    for module in db.settings().modules() {
        let touched = module.touched_messages(&mut company, before, after).await?;
        messages.count += touched.count;
        messages.at_once += touched.at_once;
    }
    let mut sooner = Vec::new();
    for module in db.settings().modules() {
        sooner.extend(module.sooner(&mut company, before, after).await?);
    }
    let mut back = wholes::back(before, after);
    let mut versions = versions::all(&mut system).await?;
    let mut changes = changes::describe(db.settings(), before, after)?;
    // It is told with what takes its place.
    changes.retain(|change| {
        let mut gone = replaced.values();
        !gone.any(|id| change.row.as_str() == Some(id))
    });
    let changes = changes.into_iter().map(|change| {
        let place = used
            .iter()
            .position(|used| change.row.as_str() == Some(&used.removal.id));
        let used = place.map(|place| used.swap_remove(place));
        PlannedChange {
            several: change.row.as_str().and_then(|id| several.get(id).copied()),
            duplicates: change.row.as_str().and_then(|id| twice.remove(id)),
            adjusted: change.row.as_str().and_then(|id| adjusted.remove(id)),
            used: used.map(|used| UsedSetting {
                id: used.removal.id,
                count: used.count,
                held: used.removal.held,
                can_keep: used.can_keep,
                can_erase: !used.removal.never_erased,
                archived: used.removal.archived,
                tables: used.tables,
            }),
            back: change
                .row
                .as_str()
                .and_then(|id| back.remove(id))
                .unwrap_or_default(),
            replaces: (change.row.as_str()).is_some_and(|id| replaced.remove(id).is_some()),
            change,
        }
    });
    let changes = changes.collect();
    Ok(Json(SettingsUpdatePreview {
        refused: refused.map(|error| error.told()),
        changes,
        code,
        keys,
        deliveries,
        widgets,
        views,
        messages,
        sooner,
        from: versions.remove(&source.current),
        to: versions.remove(&source.version).ok_or(Error::NotFound)?,
    }))
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
enum SettingChoice {
    /// Archived: nobody can choose it any more, and the records keep it.
    Keep,
    Erase,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub(super) struct SettingsUpdateInput {
    /// Number of the version that was shown.
    version: i32,
    /// What becomes of the settings that go away and that records have, by id.
    choices: HashMap<String, SettingChoice>,
    /// The fingerprint of each code that is accepted, by its id.
    #[serde(default)]
    #[ts(optional, as = "Option<BTreeMap<Uuid, String>>")]
    accepted: BTreeMap<Uuid, String>,
    /// The keys to outside services, by the id of each one. Kept for the production
    /// only, encrypted, and never shown again.
    #[serde(default)]
    #[ts(optional, as = "Option<BTreeMap<Uuid, String>>")]
    keys: BTreeMap<Uuid, String>,
}

/// Starts putting the version of a copy in production. How it ended is in the
/// environments, then or later.
pub(super) async fn start(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
    Path(copy): Path<Uuid>,
    Json(input): Json<SettingsUpdateInput>,
) -> Result<Json<Environments>> {
    ctx.require(Permission::Admin)?;
    check_production(&db, ctx.tenant_id).await?;
    let id = batches::whole({
        let (db, ctx) = (db.clone(), ctx.clone());
        async move { prepare(&db, &oidc, &ctx, copy, input).await }
    })
    .await?;
    see_to_it(&db, id).await;
    Ok(Json(copies::find(&db, &ctx).await?))
}

pub(super) async fn see_to_it(db: &Db, id: Uuid) {
    let db = db.clone();
    let work = tokio::spawn(async move { finish(&db, id, Turn::Wait).await });
    let _ = tokio::time::timeout(PATIENCE, work).await;
}

/// Starts giving the last version to a copy that does not have it: the next
/// changes start from there. Its records lose the settings that are gone.
pub(super) async fn catch_up(State(db): State<Db>, ctx: Context) -> Result<Json<Environments>> {
    ctx.require(Permission::Admin)?;
    let production = copies::production_of(&db, ctx.tenant_id).await?;
    let production = ctx.of(production.ok_or(Error::NotFound)?);
    let id = batches::whole({
        let (db, ctx) = (db.clone(), ctx.clone());
        async move { prepare_copy(&db, &ctx, &production).await }
    })
    .await?;
    see_to_it(&db, id).await;
    Ok(Json(copies::find(&db, &ctx).await?))
}

async fn prepare_copy(db: &Db, ctx: &Context, production: &Context) -> Result<Uuid> {
    let copy = ctx.tenant_id;
    let mut company = db.begin(ctx, Permission::Admin).await?;
    let mut tx = db.begin_system(production, Permission::Admin).await?;
    versions::lock(&mut tx).await?;
    if is_running(&mut tx, copy).await? {
        return Err(Error::conflict(Reason::UpdateInProgress));
    }
    check_not_copied(&mut tx, copy).await?;
    if batches::opened(&mut tx).await?.contains_key(&copy) {
        return Err(Error::conflict(Reason::BatchOpen));
    }
    let (name, current): (String, Option<Uuid>) =
        sqlx::query_as("SELECT name, version_id FROM system.tenants WHERE id = $1")
            .bind(copy)
            .fetch_one(tx.conn())
            .await?;
    let current = current.ok_or_else(|| Error::Internal("the copy has no version".to_owned()))?;
    let (last, number) = versions::last_and(&mut tx, current).await?;
    if number == last {
        return Err(Error::conflict(Reason::NothingToApply));
    }
    let version: Uuid =
        sqlx::query_scalar("SELECT id FROM system.settings_versions WHERE number = $1")
            .bind(last)
            .fetch_one(tx.conn())
            .await?;
    let before = versions::state(&mut tx, db.settings(), current).await?;
    let after = versions::state(&mut tx, db.settings(), version).await?;
    db.settings().check(&after)?;
    check_several(db, &mut company, &before, &after).await?;
    profiles::check_admin(&mut company, &after).await?;
    drop(company);
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO system.settings_updates
             (id, source_id, source, from_id, version_id, erased, in_copy)
         VALUES ($1, $2, $3, $4, $5, '{}', true)",
    )
    .bind(id)
    .bind(copy)
    .bind(name)
    .bind(current)
    .bind(version)
    .execute(tx.conn())
    .await?;
    events::record_system(&mut tx, objects::UPDATE_STARTED, id).await?;
    run_soon(&mut tx, id, copy).await?;
    tx.commit().await?;
    Ok(id)
}

/// Keeps what going back to a backup needs. `version` is that of then, if it is known.
pub(super) async fn go_back(
    tx: &mut SystemTx,
    ctx: &Context,
    restored: Uuid,
    version: Option<Uuid>,
) -> Result<Uuid> {
    if is_running(tx, ctx.tenant_id).await? {
        return Err(Error::conflict(Reason::UpdateInProgress));
    }
    check_not_copied(tx, ctx.tenant_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO system.settings_updates (id, restored_id, from_id, version_id, erased)
         SELECT $1, $2, version_id, $3, '{}' FROM system.tenants WHERE id = $4",
    )
    .bind(id)
    .bind(restored)
    .bind(version)
    .bind(ctx.tenant_id)
    .execute(tx.conn())
    .await?;
    events::record_system(tx, objects::UPDATE_STARTED, id).await?;
    run_soon(tx, id, ctx.tenant_id).await?;
    Ok(id)
}

/// From then on, someone sees to it.
async fn run_soon(tx: &mut SystemTx, id: Uuid, tenant: Uuid) -> Result<()> {
    sqlx::query("INSERT INTO system.running_updates (update_id, tenant_id) VALUES ($1, $2)")
        .bind(id)
        .bind(tenant)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Keeps all that the update needs. From then on, it goes to its end.
async fn prepare(
    db: &Db,
    oidc: &Arc<Oidc>,
    ctx: &Context,
    copy: Uuid,
    input: SettingsUpdateInput,
) -> Result<Uuid> {
    let mut company = db.begin(ctx, Permission::Admin).await?;
    // The database of the copy only changes to keep something there.
    let keeps = input.choices.values().any(|&c| c == SettingChoice::Keep);
    let (mut there, mut system) = if keeps {
        copies::check_copy(db, ctx, copy).await?;
        let (there, system) = batches::both(db, &ctx.of(copy), ctx).await?;
        (Some(there), system)
    } else {
        let mut system = db.begin_system(ctx, Permission::Admin).await?;
        versions::lock(&mut system).await?;
        (None, system)
    };
    if is_running(&mut system, ctx.tenant_id).await? {
        return Err(Error::conflict(Reason::UpdateInProgress));
    }
    check_not_copied(&mut system, ctx.tenant_id).await?;
    if batches::opened(&mut system).await?.contains_key(&copy) {
        return Err(Error::conflict(Reason::BatchOpen));
    }
    let source = source(db, &mut system, ctx, copy).await?;
    let (last, number) = versions::last_and(&mut system, source.version).await?;
    if number != input.version {
        return Err(Error::conflict(Reason::VersionChanged));
    }
    let (before, after) = source.really(db, &mut company).await?;
    db.settings().check(&source.after)?;
    db.settings().check(&after)?;
    check_several(db, &mut company, &before, &after).await?;
    let used = used(db, &mut system, &mut company, &before, &after).await?;
    let (mut erased, mut kept, mut aside) = (Vec::new(), Vec::new(), Vec::new());
    for used in used {
        let Used {
            mut removal,
            can_keep,
            tables,
            ..
        } = used;
        match input.choices.get(&removal.id) {
            Some(SettingChoice::Erase) if !removal.never_erased => erased.push(removal.id),
            Some(SettingChoice::Keep) if can_keep => {
                kept.extend(removal.keep.take().into_iter().flatten());
                aside.extend(removal.whole.take().map(|whole| (whole, removal, tables)));
            }
            _ => return Err(Error::conflict(Reason::UsedSettings)),
        }
    }
    let mut state = source.after.clone();
    let keeps = !kept.is_empty() || !aside.is_empty();
    // As PostgreSQL writes it.
    let now = Utc::now().format("%Y-%m-%dT%H:%M:%S+00:00").to_string();
    removed::put_back(&mut state, kept, &now);
    for (whole, removal, mut held) in aside {
        // What was put aside before does not come back with it.
        held.retain(|one| {
            let mut tables = removal.tables.iter();
            !tables.any(|table| table.table == one.table && table.apart)
        });
        let mark = Mark {
            id: &removal.id,
            at: &now,
            by: &ctx.actor,
            held: &held,
        };
        db.settings()
            .put_aside(&mut state, &source.before, &whole, &mark);
    }
    if keeps {
        // One that stays may need another that is erased.
        db.settings().check(&state)?;
        let (mut before, mut after) = (source.before.clone(), state.clone());
        (db.settings()
            .with_live(&mut company, &mut before, &mut after))
        .await?;
        db.settings().check(&after)?;
    }
    profiles::check_admin(&mut company, &state).await?;
    drop(company);
    let mut version = source.version;
    if let Some(there) = there.as_mut().filter(|_| keeps) {
        // What is kept is a version too, that the copy gets first.
        if last != number {
            return Err(Error::conflict(Reason::CopyBehind { version: last }));
        }
        batches::check_none_open(&mut system).await?;
        let settings = db.settings();
        let sql = settings.migration(number + 1, Some(&source.after), &state, &[]);
        sqlx::raw_sql(AssertSqlSafe(sql))
            .execute(there.conn())
            .await
            .map_err(|error| {
                if is_busy(&error) {
                    Error::Unavailable
                } else {
                    error.into()
                }
            })?;
        let state = settings.read(there).await?;
        let count = changes::describe(settings, &source.before, &state)?.len();
        let name = versions::all(&mut system).await?.remove(&source.version);
        let name = name.and_then(|version| version.name);
        let count = i32::try_from(count).ok();
        version = versions::record(&mut system, settings, &state, name.as_deref(), count).await?;
        events::record_system(&mut system, objects::VERSION_RECORDED, version).await?;
        versions::give(&mut system, copy, version).await?;
        system.turn_to(ctx.tenant_id).await?;
    }
    code::accept(&mut system, db.settings(), &state, &input.accepted, version).await?;
    code::give_keys(db, &mut system, &state, &input.keys).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO system.settings_updates (id, source_id, source, from_id, version_id, erased)
         VALUES ($1, $2, $3, $4, $5, $6::uuid[])",
    )
    .bind(id)
    .bind(copy)
    .bind(source.name)
    .bind(source.current)
    .bind(version)
    .bind(erased)
    .execute(system.conn())
    .await?;
    events::record_system(&mut system, objects::UPDATE_STARTED, id).await?;
    run_soon(&mut system, id, ctx.tenant_id).await?;
    // If it stops in between, the copy has a little more than its version says,
    // and asking again finishes the job.
    if let Some(there) = there {
        there.commit().await?;
    }
    system.commit().await?;
    if version != source.version {
        repository::send_soon(db, oidc, ctx);
    }
    Ok(id)
}

/// A copy being made reads the records of its source.
async fn check_not_copied(tx: &mut SystemTx, source: Uuid) -> Result<()> {
    let copied: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.tenants t
                            JOIN system.creations c ON c.tenant_id = t.id
                        WHERE t.source_id = $1 AND c.failure IS NULL)",
    )
    .bind(source)
    .fetch_one(tx.conn())
    .await?;
    if copied {
        return Err(Error::conflict(Reason::CopyInProgress));
    }
    Ok(())
}

/// Finishes, for as long as it runs, the updates that a program stopped
/// half-way.
pub async fn keep_finishing(db: Db) {
    loop {
        if let Err(error) = finish_all(&db).await {
            tracing::error!(?error, "updates of settings cannot be looked for");
        }
        tokio::time::sleep(PAUSE).await;
    }
}

/// Finishes those that nobody is seeing to. The others are left alone.
pub async fn finish_all(db: &Db) -> Result<()> {
    let running: Vec<Uuid> = sqlx::query_scalar("SELECT update_id FROM system.running_updates")
        .fetch_all(db.system())
        .await?;
    for id in running {
        // Already logged. The others have their chance.
        let _ = finish(db, id, Turn::Skip).await;
    }
    Ok(())
}

/// What to do when another is already seeing to the same update.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    Wait,
    Skip,
}

/// Held as long as the transaction is open, so also until the program stops.
async fn lock(tx: &mut PgConnection, id: Uuid, turn: Turn) -> Result<bool> {
    let query = match turn {
        Turn::Wait => {
            "SELECT true FROM pg_advisory_xact_lock(hashtextextended('system.updates:' || $1, 0))"
        }
        Turn::Skip => {
            "SELECT pg_try_advisory_xact_lock(hashtextextended('system.updates:' || $1, 0))"
        }
    };
    Ok(sqlx::query_scalar(query)
        .bind(id.to_string())
        .fetch_one(tx)
        .await?)
}

/// Brings an update to its end, from wherever it stopped.
async fn finish(db: &Db, id: Uuid, turn: Turn) -> Result<()> {
    let _place = db.creations().acquire().await.expect("never closed");
    let result = async {
        let mut guard = db.system().begin().await?;
        if !lock(&mut guard, id, turn).await? {
            return Ok(());
        }
        // Read once alone: another may just have finished it.
        let Some(update) = Running::find(db, id).await? else {
            return Ok(());
        };
        if !backups::take_turn(&mut guard, update.tenant_id, turn == Turn::Wait).await? {
            return Ok(());
        }
        let failure = if update.step == Step::Waiting {
            let work = AssertUnwindSafe(update.run(db)).catch_unwind();
            let failed = match tokio::time::timeout(LIMIT, work).await {
                Ok(Ok(Ok(()))) => None,
                Ok(Ok(Err(failed))) => Some(failed),
                Ok(Err(_)) => Some(Failed::from(Error::Internal("panic".to_owned()))),
                Err(_) => Some(Failed::from(Error::Internal("too long".to_owned()))),
            };
            failed.map(|Failed { failure, error }| {
                tracing::error!(?error, update = %id, "a version could not be applied");
                failure
            })
        } else {
            Some(Failure::Stopped)
        };
        update.end(db, failure).await
    }
    .await;
    if let Err(error) = &result {
        tracing::error!(?error, update = %id, "an update of settings is not over");
    }
    result
}

/// Why an update changed nothing: what people are told, and what the logs are.
struct Failed {
    failure: Failure,
    error: Error,
}

impl From<Error> for Failed {
    fn from(error: Error) -> Self {
        let failure = match &error {
            Error::Database(cause) if is_busy(cause) => Failure::Busy,
            // As Supabase says it.
            Error::Internal(said) if said.contains(BUSY) => Failure::Busy,
            _ => match auth::Failure::of(&error) {
                auth::Failure::Unreachable => Failure::Unreachable,
                auth::Failure::Unexpected => Failure::Unexpected,
            },
        };
        Self { failure, error }
    }
}

impl From<sqlx::Error> for Failed {
    fn from(error: sqlx::Error) -> Self {
        Error::from(error).into()
    }
}

/// A record got what this version does not allow, while it was being applied.
fn changed_since(error: Error) -> Failed {
    match error {
        Error::Conflict(_) => Failed {
            failure: Failure::Used,
            error,
        },
        error => error.into(),
    }
}

pub(super) fn is_busy(error: &sqlx::Error) -> bool {
    let code = error.as_database_error().and_then(|error| error.code());
    code.is_some_and(|code| code == BUSY)
}

/// An update that is not over.
#[derive(sqlx::FromRow)]
struct Running {
    #[sqlx(rename = "update_id")]
    id: Uuid,
    /// The one that gets the version.
    tenant_id: Uuid,
    /// The one that has the versions. The same, unless a copy gets it.
    production_id: Uuid,
    in_copy: bool,
    step: Step,
    /// Both are known, unless a backup is put back.
    from_id: Option<Uuid>,
    version_id: Option<Uuid>,
    /// Settings that nobody wanted to keep.
    erased: Vec<Uuid>,
    /// The backup that is put back, if it is not to get a new version.
    restored_id: Option<Uuid>,
    /// Who asked for it.
    actor: String,
}

impl Running {
    async fn find(db: &Db, id: Uuid) -> Result<Option<Self>> {
        let mut tx = db.system().begin().await?;
        let production: Option<Uuid> = sqlx::query_scalar(
            "SELECT COALESCE(t.production_id, t.id)
             FROM system.running_updates r JOIN system.tenants t ON t.id = r.tenant_id
             WHERE r.update_id = $1",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
        drop(tx);
        let Some(production) = production else {
            return Ok(None);
        };
        let ctx = Context::unrestricted(production, "system:settings");
        let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
        Ok(sqlx::query_as(
            "SELECT r.update_id, r.tenant_id, u.tenant_id AS production_id, u.in_copy, r.step,
                    u.from_id, u.version_id, u.erased, u.restored_id, u.started_by AS actor
             FROM system.running_updates r JOIN system.settings_updates u ON u.id = r.update_id
             WHERE r.update_id = $1",
        )
        .bind(id)
        .fetch_optional(tx.conn())
        .await?)
    }

    fn context(&self) -> Context {
        Context::unrestricted(self.tenant_id, self.actor.clone())
    }

    /// The same person, where the versions are.
    fn versions(&self) -> Context {
        self.context().of(self.production_id)
    }

    /// The version that it had, and the one that it gets.
    fn both(&self) -> Result<(Uuid, Uuid)> {
        let both = self.from_id.zip(self.version_id);
        both.ok_or_else(|| Error::Internal("an update has no version".to_owned()))
    }

    async fn reach(&self, db: &Db, step: Step) -> Result<()> {
        sqlx::query("UPDATE system.running_updates SET step = $2 WHERE update_id = $1")
            .bind(self.id)
            .bind(step)
            .execute(db.system())
            .await?;
        Ok(())
    }

    async fn run(&self, db: &Db) -> std::result::Result<(), Failed> {
        let ctx = self.context();
        let database = db.options(&auth::address_of(db, self.tenant_id).await?)?;
        if let Some(restored) = self.restored_id {
            self.reach(db, Step::Backup).await?;
            self.pause(db, &ctx).await?;
            self.back_up(db, &ctx, &database).await?;
            self.reach(db, Step::Apply).await?;
            return Ok(self.restore(db, &ctx, restored).await?);
        }
        let (from, to) = self.both()?;
        let versions = self.versions();
        let mut system = db.begin_system(&versions, Permission::Admin).await?;
        let (known, mut before) = versions::files_up_to(&mut system, db.settings(), from).await?;
        let mut after = versions::state(&mut system, db.settings(), to).await?;
        let (_, number) = versions::last_and(&mut system, to).await?;
        let path = versions::path(&mut system, to).await?;
        drop(system);
        if self.in_copy {
            self.reach(db, Step::Apply).await?;
            self.pause(db, &ctx).await?;
            let mut company = db.begin(&ctx, Permission::Admin).await?;
            check_several(db, &mut company, &before, &after)
                .await
                .map_err(changed_since)?;
            profiles::check_admin(&mut company, &after)
                .await
                .map_err(changed_since)?;
        } else {
            self.reach(db, Step::Backup).await?;
            // Before a long backup that would be for nothing.
            self.check(db, &ctx, &before, &after).await?;
            self.back_up(db, &ctx, &database).await?;
            backups::tidy(db, Some(self.tenant_id)).await;
            self.reach(db, Step::Apply).await?;
            self.pause(db, &ctx).await?;
            // What was written during the backup counts too.
            (before, after) = self.check(db, &ctx, &before, &after).await?;
        }

        let removals = db.settings().removals(&before, &after).into_iter();
        let erase: Vec<_> = removals.flat_map(|removal| removal.erase).collect();
        let version = db
            .settings()
            .migration(number, Some(&before), &after, &erase);
        let file = format!(
            "SELECT set_config('app.actor', {}, true);\n\nSELECT kernel.continue_update('{}');\n\n{version}",
            literal(&self.actor),
            self.id,
        );
        tools::apply(&database, &known, &[(path, file)]).await?;
        Ok(())
    }

    /// Nothing that the records have goes away without being asked for. Returns what the
    /// production really goes from and to.
    async fn check(
        &self,
        db: &Db,
        ctx: &Context,
        before: &SettingsState,
        after: &SettingsState,
    ) -> std::result::Result<(SettingsState, SettingsState), Failed> {
        let mut system = db.begin_system(ctx, Permission::Admin).await?;
        let mut company = db.begin(ctx, Permission::Admin).await?;
        let (mut before, mut after) = (before.clone(), after.clone());
        (db.settings()
            .with_live(&mut company, &mut before, &mut after))
        .await?;
        db.settings().check(&after).map_err(changed_since)?;
        // As when someone asked, unless a record changed since.
        check_several(db, &mut company, &before, &after)
            .await
            .map_err(changed_since)?;
        profiles::check_admin(&mut company, &after)
            .await
            .map_err(changed_since)?;
        let used = used(db, &mut system, &mut company, &before, &after).await?;
        drop((system, company));
        let chosen: Vec<String> = self.erased.iter().map(Uuid::to_string).collect();
        if let Some(Used { removal, .. }) =
            used.iter().find(|one| !chosen.contains(&one.removal.id))
        {
            return Err(Failed {
                failure: Failure::Used,
                error: Error::Internal(format!("{} is used", removal.id)),
            });
        }
        Ok((before, after))
    }

    async fn back_up(
        &self,
        db: &Db,
        ctx: &Context,
        database: &PgConnectOptions,
    ) -> std::result::Result<(), Failed> {
        let made = backups::save(db, ctx, database, self.id, self.from_id, false)
            .await
            .map_err(|error| Failed {
                failure: Failure::Backup,
                error,
            })?;
        Ok(self.saved(db, ctx, &made).await?)
    }

    async fn saved(&self, db: &Db, ctx: &Context, made: &backups::Made) -> Result<()> {
        let mut tx = db.begin_system(ctx, Permission::Admin).await?;
        backups::record(tx.conn(), made).await?;
        events::record_system(&mut tx, objects::UPDATE_BACKED_UP, self.id).await?;
        tx.commit().await
    }

    /// Puts a backup in a new database, then lets everyone in there, all at
    /// once. Until then, the former one is read as before.
    async fn restore(&self, db: &Db, ctx: &Context, restored: Uuid) -> Result<()> {
        let former = auth::address_of(db, self.tenant_id).await?;
        let place = backups::path(db, Some(self.tenant_id), restored);
        let new = auth::make_room(db, ctx).await?;
        tools::restore(&place, &db.options(&new)?).await?;

        let mut people = db.begin(ctx, Permission::Admin).await?;
        let pool = db.connect(&new)?;
        let ready = async {
            auth::bring_up(db, ctx, &pool, &mut people).await?;
            let both = settle(db, ctx, &pool, &mut people).await?;
            // Nobody reads there what had to go since.
            events::clean(db, ctx, &pool).await?;
            Ok::<_, Error>(both)
        };
        let ready = ready.await;
        pool.close().await;
        let (before, after) = ready?;

        let mut system = db.begin_system(ctx, Permission::Admin).await?;
        versions::lock(&mut system).await?;
        auth::settle(&mut system, &former, &new).await?;
        versions::bring_back(&mut system, db.settings(), self.version_id, &after).await?;
        move_invitations(db, &mut system, &before, &after).await?;
        self.close(system, None).await?;
        backups::tidy(db, Some(self.tenant_id)).await;
        // Whoever was still waiting to change people there cannot any more.
        if let Err(error) = auth::drop_spares(db, Some(self.tenant_id)).await {
            tracing::error!(?error, "a former database remains");
        }
        drop(people);
        // Some of those of that day were erased since.
        if let Err(error) = files::settle(db, self.tenant_id).await {
            tracing::error!(?error, "the files of a tenant are not those of its records");
        }
        Ok(())
    }

    /// From then on, nobody changes the records.
    async fn pause(&self, db: &Db, ctx: &Context) -> Result<()> {
        let patience = "SET LOCAL lock_timeout = '10s'";
        let mut tx = db.begin(ctx, Permission::Admin).await?;
        sqlx::query(patience).execute(tx.conn()).await?;
        sqlx::query("UPDATE kernel.settings_lock SET update_id = $1")
            .bind(self.id)
            .execute(tx.conn())
            .await?;
        tx.commit().await?;
        // Those who started before may not have seen it.
        let mut tx = db.begin(ctx, Permission::Admin).await?;
        sqlx::query(patience).execute(tx.conn()).await?;
        hold_records(&mut tx).await?;
        tx.commit().await
    }

    /// Lets the records go on, then writes how it ended. `failure` is why the
    /// version was not applied, if it was not.
    async fn end(&self, db: &Db, failure: Option<Failure>) -> Result<()> {
        let (ctx, versions) = (self.context(), self.versions());
        if self.restored_id.is_some() {
            if Self::find(db, self.id).await?.is_none() {
                // Over since everyone is in the other database.
                return Ok(());
            }
            let mut company = db.begin(&ctx, Permission::Admin).await?;
            self.resume(&mut company).await?;
            company.commit().await?;
            let system = db.begin_system(&versions, Permission::Admin).await?;
            self.close(system, failure.or(Some(Failure::Unexpected)))
                .await?;
            backups::tidy(db, Some(self.tenant_id)).await;
            return auth::drop_spares(db, Some(self.tenant_id)).await;
        }
        let (from, to) = self.both()?;
        let mut system = db.begin_system(&versions, Permission::Admin).await?;
        let path = versions::path(&mut system, to).await?;
        let after = versions::state(&mut system, db.settings(), to).await?;
        let before = versions::state(&mut system, db.settings(), from).await?;
        drop(system);

        let mut company = db.begin(&ctx, Permission::Admin).await?;
        // Waits for the file, if it is still being applied. Afterwards, it can
        // no longer be.
        self.resume(&mut company).await?;
        let applied = is_applied(&mut company, &path).await?;
        company.commit().await?;

        if !applied {
            let failure = failure.unwrap_or(Failure::Unexpected);
            let system = db.begin_system(&versions, Permission::Admin).await?;
            return self.close(system, Some(failure)).await;
        }
        let gone = code::gone(db.settings(), &before, &after)?;
        services::forget(db, &ctx, &gone).await?;
        let gone = db.settings().receivers_gone(&before, &after);
        receivers::forget(db, &ctx, &gone).await?;
        let mut system = db.begin_system(&versions, Permission::Admin).await?;
        versions::give(&mut system, self.tenant_id, to).await?;
        move_invitations(db, &mut system, &before, &after).await?;
        if self.in_copy {
            system.turn_to(self.production_id).await?;
        }
        self.close(system, None).await
    }

    async fn resume(&self, company: &mut TenantTx) -> Result<()> {
        sqlx::query("UPDATE kernel.settings_lock SET update_id = NULL WHERE update_id = $1")
            .bind(self.id)
            .execute(company.conn())
            .await?;
        Ok(())
    }

    async fn close(&self, mut tx: SystemTx, failure: Option<Failure>) -> Result<()> {
        sqlx::query(
            "UPDATE system.settings_updates SET ended_at = now(), failure = $2 WHERE id = $1",
        )
        .bind(self.id)
        .bind(failure)
        .execute(tx.conn())
        .await?;
        let how = match failure {
            None => objects::UPDATE_APPLIED,
            Some(_) => objects::UPDATE_FAILED,
        };
        events::record_system(&mut tx, how, self.id).await?;
        sqlx::query("DELETE FROM system.running_updates WHERE update_id = $1")
            .bind(self.id)
            .execute(tx.conn())
            .await?;
        tx.commit().await
    }
}

/// The settings of a database just filled with a backup are held as those of the former one:
/// they only change by versions while there are copies. Whoever was anonymised since is again,
/// before anyone enters. Returns the settings of both.
async fn settle(
    db: &Db,
    ctx: &Context,
    pool: &PgPool,
    former: &mut TenantTx,
) -> Result<(SettingsState, SettingsState)> {
    let before = db.settings().read(former).await?;
    let locked: bool = sqlx::query_scalar("SELECT locked FROM kernel.settings_lock")
        .fetch_one(former.conn())
        .await?;
    let (mut company, _) = db.start(pool, ctx).await?;
    sqlx::query("UPDATE kernel.settings_lock SET locked = $1")
        .bind(locked)
        .execute(company.conn())
        .await?;
    let after = db.settings().read(&mut company).await?;
    company.commit().await?;
    let (mut company, _) = db.start(pool, ctx).await?;
    people::redo(db, &mut company).await?;
    company.commit().await?;
    Ok((before, after))
}

/// Until the end of the transaction, nobody changes the records, nor the settings that change
/// in the production too. Waits for those who are doing so.
pub(super) async fn hold_records(tx: &mut TenantTx) -> Result<()> {
    let tables: Option<String> = sqlx::query_scalar(
        "SELECT string_agg(tgrelid::regclass::text, ', ' ORDER BY tgrelid)
         FROM pg_trigger WHERE tgfoid IN ('kernel.refuse_locked_records'::regproc,
                                          'kernel.refuse_locked_live_settings'::regproc)",
    )
    .fetch_one(tx.conn())
    .await?;
    if let Some(tables) = tables {
        let query = format!("LOCK TABLE {tables} IN SHARE MODE");
        sqlx::query(AssertSqlSafe(query)).execute(tx.conn()).await?;
    }
    Ok(())
}

/// Those who are invited with a profile that goes away get the default one.
pub(super) async fn move_invitations(
    db: &Db,
    system: &mut SystemTx,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<()> {
    let gone = db.settings().removals(before, after).into_iter();
    let gone: Vec<Uuid> = gone
        .filter(|removal| removal.held == Held::Profile)
        .filter_map(|removal| removal.id.parse().ok())
        .collect();
    if let Some(profile) = profiles::default(after) {
        auth::move_invitations(system, &gone, profile).await?;
    }
    Ok(())
}

/// Whether Supabase applied a file to this database.
async fn is_applied(tx: &mut TenantTx, path: &str) -> Result<bool> {
    let known: bool = sqlx::query_scalar(
        "SELECT to_regclass('supabase_migrations.schema_migrations') IS NOT NULL",
    )
    .fetch_one(tx.conn())
    .await?;
    if !known {
        return Ok(false);
    }
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM supabase_migrations.schema_migrations WHERE version = $1)",
    )
    .bind(tools::moment_of(path))
    .fetch_one(tx.conn())
    .await?)
}

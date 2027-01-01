//! Changing the settings of a copy: from when someone starts until they say it
//! is over, the settings can be changed and the records cannot. What changed is
//! then a new version, to be tried there with the records.

use std::collections::HashMap;
use std::sync::Arc;

use axum::Extension;
use axum::extract::State;
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use super::changes::{self, Change};
use super::settings::SettingsState;
use super::{copies, objects, repository, versions};
use crate::actions::Action;
use crate::auth::Oidc;
use crate::culture::Names;
use crate::db::SystemTx;
use crate::http::Json;
use crate::text::required;
use crate::{Context, Db, Error, Permission, Reason, Result, TenantTx, events};

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "SettingsBatch")]
pub struct Opening {
    #[serde(skip)]
    #[ts(skip)]
    pub id: Uuid,
    /// Who started, if a person did.
    pub author: Option<String>,
    /// Name of the program that did it for them.
    pub connection: Option<String>,
    pub opened_at: DateTime<Utc>,
}

/// « Modifier les réglages », for the screens and for the programs. What would refuse it is
/// not told to the screens beforehand: it depends on what happens in the other copies.
pub const CHANGE: Action<&str> = Action {
    key: "change_settings",
    names: Names::new(
        "Modifier les réglages",
        "Change the settings",
        "Modificar los ajustes",
        "Einstellungen ändern",
        "Modificare le impostazioni",
    ),
    off: None,
};

/// By copy, in all those of a production.
pub async fn opened(tx: &mut SystemTx) -> Result<HashMap<Uuid, Opening>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        environment_id: Uuid,
        #[sqlx(flatten)]
        opening: Opening,
    }
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT b.environment_id, b.id, u.name AS author, b.connection_name AS connection,
                b.opened_at
         FROM system.settings_batches b
             LEFT JOIN system.users u ON b.opened_by = 'user:' || u.id
         WHERE b.closed_at IS NULL",
    )
    .fetch_all(tx.conn())
    .await?;
    let rows = rows.into_iter();
    Ok(rows.map(|row| (row.environment_id, row.opening)).collect())
}

/// The batch that is open in a copy, and the version that it started from.
#[derive(sqlx::FromRow)]
struct Open {
    id: Uuid,
    base_id: Uuid,
}

async fn find(tx: &mut SystemTx, copy: Uuid) -> Result<Option<Open>> {
    Ok(sqlx::query_as(
        "SELECT id, base_id FROM system.settings_batches
         WHERE environment_id = $1 AND closed_at IS NULL",
    )
    .bind(copy)
    .fetch_optional(tx.conn())
    .await?)
}

/// The same person or program, with every right in both.
struct Sides {
    copy: Context,
    /// Only that one has batches.
    production: Context,
}

/// Refused to those who may not change the settings of a copy in batches. What
/// they get here is for that only: nothing else asks for these sides.
async fn sides(db: &Db, ctx: &Context) -> Result<Sides> {
    if !may_change(db, |permission| ctx.allows(permission)) {
        ctx.require(Permission::Admin)?;
    }
    let production = copies::production_of(db, ctx.tenant_id).await?;
    Ok(Sides {
        copy: ctx.of(ctx.tenant_id),
        production: ctx.of(production.ok_or(Error::NotFound)?),
    })
}

/// Whether someone may start and end changing the settings of a copy.
pub(crate) fn may_change(db: &Db, allowed: impl Fn(Permission) -> bool) -> bool {
    let mut batches = db.settings().batches();
    allowed(Permission::Admin) || batches.any(allowed)
}

/// For what a tenant only ever changes in a copy, even before it has any: the
/// other settings can be changed in its production until then.
pub async fn check_batch(tx: &mut TenantTx) -> Result<()> {
    // Whoever ends the batch waits for this change.
    let lock =
        sqlx::query_as("SELECT locked, batch IS NOT NULL FROM kernel.settings_lock FOR SHARE")
            .fetch_one(tx.conn())
            .await?;
    in_batch(lock)
}

fn in_batch((locked, open): (bool, bool)) -> Result<()> {
    match (open, locked) {
        (true, _) => Ok(()),
        (false, true) => Err(Error::conflict(Reason::SettingsLocked)),
        (false, false) => Err(Error::conflict(Reason::OnlyInCopy)),
    }
}

/// What would refuse a change of the settings now, to tell it before anyone tries.
/// Nobody waits for it.
pub struct SettingsLock {
    /// For those that [`check_batch`] protects.
    pub in_batch: Option<Error>,
    /// For the others.
    pub any: Option<Error>,
    /// For those that change in the production too: see
    /// [`SettingsTable::live`](super::SettingsTable::live).
    pub live: Option<Error>,
}

pub async fn settings_lock(tx: &mut TenantTx) -> Result<SettingsLock> {
    let (locked, open, kept, updated): (bool, bool, bool, bool) = sqlx::query_as(
        "SELECT locked, batch IS NOT NULL, kept, update_id IS NOT NULL FROM kernel.settings_lock",
    )
    .fetch_one(tx.conn())
    .await?;
    let refused = || Error::conflict(Reason::SettingsLocked);
    Ok(SettingsLock {
        in_batch: in_batch((locked, open)).err(),
        any: locked.then(refused),
        // Only a production keeps them locked.
        live: match updated {
            true => Some(Error::conflict(Reason::RecordsPaused)),
            false => (locked && !kept).then(refused),
        },
    })
}

/// Both transactions of a change to a batch, one at a time for a production.
/// What the copy may change is in its own database, and what is written in
/// either can be written again: whatever stops half-way, asking again finishes.
pub(super) async fn both(
    db: &Db,
    ctx: &Context,
    production: &Context,
) -> Result<(TenantTx, SystemTx)> {
    let company = db.begin(ctx, Permission::Admin).await?;
    let mut system = db.begin_system(production, Permission::Admin).await?;
    versions::lock(&mut system).await?;
    Ok((company, system))
}

/// Goes to the end even if the person does not wait for the answer.
pub(super) async fn whole<T: Send + 'static>(
    work: impl Future<Output = Result<T>> + Send + 'static,
) -> Result<T> {
    let done = tokio::spawn(work).await;
    done.map_err(|error| Error::Internal(error.to_string()))?
}

/// What is being changed.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct SettingsChanges {
    opening: Opening,
    /// Name of what the changes are compared with.
    since: versions::View,
    changes: Vec<Change>,
}

/// `None` if the settings are not being changed.
pub(super) async fn show(
    State(db): State<Db>,
    ctx: Context,
) -> Result<Json<Option<SettingsChanges>>> {
    Ok(Json(shown(&db, &sides(&db, &ctx).await?).await?))
}

async fn shown(db: &Db, Sides { copy, production }: &Sides) -> Result<Option<SettingsChanges>> {
    let mut tx = db.begin_system(production, Permission::Admin).await?;
    let Some(batch) = find(&mut tx, copy.tenant_id).await? else {
        return Ok(None);
    };
    let opening = opened(&mut tx).await?.remove(&copy.tenant_id);
    let opening = opening.ok_or(Error::NotFound)?;
    let before = versions::state(&mut tx, db.settings(), batch.base_id).await?;
    let since = versions::all(&mut tx).await?.remove(&batch.base_id);
    let since = since.ok_or(Error::NotFound)?;
    drop(tx);
    let mut tx = db.begin(copy, Permission::Admin).await?;
    let after = db.settings().read(&mut tx).await?;
    let changes = changes::describe(db.settings(), &before, &after)?;
    Ok(Some(SettingsChanges {
        opening,
        since,
        changes,
    }))
}

/// Whether the settings of a copy are being changed, for the programs.
pub enum Batch {
    /// Who started, and what changed since.
    Open(Opening, Vec<Change>),
    /// What would refuse to start, if anything does.
    Closed(Option<Error>),
}

/// `None` in a production: nobody changes its settings there in batches.
pub async fn batch(db: &Db, ctx: &Context) -> Result<Option<Batch>> {
    if copies::production_of(db, ctx.tenant_id).await?.is_none() {
        return Ok(None);
    }
    let sides = sides(db, ctx).await?;
    if let Some(shown) = shown(db, &sides).await? {
        return Ok(Some(Batch::Open(shown.opening, shown.changes)));
    }
    let mut tx = db
        .begin_system(&sides.production, Permission::Admin)
        .await?;
    let refused = match check_start(&mut tx, sides.copy.tenant_id).await {
        Ok(_) => None,
        Err(error @ Error::Conflict(_)) => Some(error),
        Err(error) => return Err(error),
    };
    Ok(Some(Batch::Closed(refused)))
}

/// What the settings of a copy were when someone started to change them. `None` if
/// they are not being changed.
pub async fn settings_since(db: &Db, ctx: &Context) -> Result<Option<SettingsState>> {
    if copies::production_of(db, ctx.tenant_id).await?.is_none() {
        return Ok(None);
    }
    let Sides { copy, production } = sides(db, ctx).await?;
    let mut tx = db.begin_system(&production, Permission::Admin).await?;
    let Some(batch) = find(&mut tx, copy.tenant_id).await? else {
        return Ok(None);
    };
    let state = versions::state(&mut tx, db.settings(), batch.base_id).await?;
    Ok(Some(state))
}

/// Starts changing the settings, or goes on.
pub(super) async fn open(State(db): State<Db>, ctx: Context) -> Result<StatusCode> {
    start(&db, &ctx).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The same for the programs, that never end it. Returns the batch.
pub async fn start(db: &Db, ctx: &Context) -> Result<Uuid> {
    let Sides { copy, production } = sides(db, ctx).await?;
    let db = db.clone();
    whole(async move {
        let (mut company, mut system) = both(&db, &copy, &production).await?;
        let id = match find(&mut system, copy.tenant_id).await? {
            Some(batch) => batch.id,
            None => {
                let program = program(&mut company, &copy).await?;
                create(&mut system, copy.tenant_id, program).await?
            }
        };
        system.commit().await?;
        sqlx::query("UPDATE kernel.settings_lock SET locked = false, batch = $1")
            .bind(id)
            .execute(company.conn())
            .await?;
        company.commit().await?;
        Ok(id)
    })
    .await
}

/// Name of a copy whose settings are being changed.
pub async fn open_one(tx: &mut SystemTx) -> Result<Option<String>> {
    Ok(sqlx::query_scalar(
        "SELECT environment FROM system.settings_batches WHERE closed_at IS NULL LIMIT 1",
    )
    .fetch_optional(tx.conn())
    .await?)
}

/// Refused when this copy cannot start now. Its name, and the version that it has.
async fn check_start(tx: &mut SystemTx, copy: Uuid) -> Result<(String, Uuid)> {
    let (name, base_id): (String, Option<Uuid>) =
        sqlx::query_as("SELECT name, version_id FROM system.tenants WHERE id = $1")
            .bind(copy)
            .fetch_one(tx.conn())
            .await?;
    let base_id = base_id.ok_or_else(|| Error::Internal("the copy has no version".to_owned()))?;
    let copied: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.tenants WHERE source_id = $1 AND state = 'creating')",
    )
    .bind(copy)
    .fetch_one(tx.conn())
    .await?;
    if copied {
        return Err(Error::conflict(Reason::CopyInProgress));
    }
    // The versions are a single line: the next one starts from the last.
    if let Some(environment) = open_one(tx).await? {
        return Err(Error::conflict(Reason::OtherBatchOpen { environment }));
    }
    let (last, base) = versions::last_and(tx, base_id).await?;
    if last != base {
        return Err(Error::conflict(Reason::CopyBehind { version: last }));
    }
    Ok((name, base_id))
}

/// Name of the one that works for the person, if it is not them.
async fn program(company: &mut TenantTx, ctx: &Context) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar("SELECT name FROM kernel.connections WHERE id = $1")
            .bind(ctx.connection)
            .fetch_optional(company.conn())
            .await?,
    )
}

async fn create(tx: &mut SystemTx, copy: Uuid, program: Option<String>) -> Result<Uuid> {
    let (name, base_id) = check_start(tx, copy).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO system.settings_batches (id, environment_id, environment, base_id,
                                              connection_name)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(copy)
    .bind(name)
    .bind(base_id)
    .bind(program)
    .execute(tx.conn())
    .await?;
    events::record_system(tx, objects::BATCH_OPENED, id).await?;
    Ok(id)
}

/// Locks the settings again. Returns the batch, what the settings were when it
/// was opened, and what they are.
async fn end(
    db: &Db,
    company: &mut TenantTx,
    system: &mut SystemTx,
) -> Result<(Open, SettingsState, SettingsState)> {
    let batch = find(system, company.tenant_id()).await?;
    let batch = batch.ok_or_else(|| Error::conflict(Reason::NoOpenBatch))?;
    let before = versions::state(system, db.settings(), batch.base_id).await?;
    // Waits for the changes in progress.
    sqlx::query("UPDATE kernel.settings_lock SET locked = true, batch = NULL")
        .execute(company.conn())
        .await?;
    let after = db.settings().read(company).await?;
    Ok((batch, before, after))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub(super) struct BatchEnd {
    /// What the changes are for.
    name: String,
}

/// The version that was made.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct NewVersion {
    /// `None` if nothing changed.
    number: Option<i32>,
}

/// The changes are over: they are a new version, that leaves for the git
/// repository without anyone waiting for it.
pub(super) async fn close(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
    Json(input): Json<BatchEnd>,
) -> Result<Json<NewVersion>> {
    let Sides { copy, production } = sides(&db, &ctx).await?;
    let name = required("name", input.name)?;
    for module in db.settings().modules() {
        module.check_closing(&db, &copy).await?;
    }
    whole(async move {
        let (mut company, mut system) = both(&db, &copy, &production).await?;
        let (batch, before, after) = end(&db, &mut company, &mut system).await?;
        let (last, base) = versions::last_and(&mut system, batch.base_id).await?;
        if last != base {
            return Err(Error::conflict(Reason::CopyBehind { version: last }));
        }
        let version = if before == after {
            None
        } else {
            let count = changes::describe(db.settings(), &before, &after)?.len();
            let count = i32::try_from(count).ok();
            let id =
                versions::record(&mut system, db.settings(), &after, Some(&name), count).await?;
            events::record_system(&mut system, objects::VERSION_RECORDED, id).await?;
            Some(id)
        };
        finish(&mut system, &batch, version).await?;
        events::record_system(&mut system, objects::BATCH_CLOSED, batch.id).await?;
        if let Some(version) = version {
            versions::give(&mut system, copy.tenant_id, version).await?;
        }
        company.commit().await?;
        system.commit().await?;
        if version.is_some() {
            repository::send_soon(&db, &oidc, &production);
        }
        let number = version.map(|_| last + 1);
        Ok(Json(NewVersion { number }))
    })
    .await
}

/// Puts the settings back as they were when the changes started. Only an
/// administrator throws changes away: they may be those of someone else.
pub(super) async fn give_up(State(db): State<Db>, ctx: Context) -> Result<StatusCode> {
    let Sides { copy, production } = sides(&db, &ctx).await?;
    whole(async move {
        let (mut company, mut system) = both(&db, &copy, &production).await?;
        let (batch, before, after) = end(&db, &mut company, &mut system).await?;
        if before != after {
            ctx.require(Permission::Admin)?;
            let (_, base) = versions::last_and(&mut system, batch.base_id).await?;
            // Not a file for Supabase: this leads to no version.
            let back = db.settings().migration(base, Some(&after), &before, &[]);
            sqlx::raw_sql(AssertSqlSafe(back))
                .execute(company.conn())
                .await?;
        }
        finish(&mut system, &batch, None).await?;
        events::record_system(&mut system, objects::BATCH_ABANDONED, batch.id).await?;
        company.commit().await?;
        system.commit().await
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The copy goes away with what was being changed there.
pub(super) async fn drop_open(tx: &mut SystemTx, copy: Uuid) -> Result<()> {
    let Some(batch) = find(tx, copy).await? else {
        return Ok(());
    };
    finish(tx, &batch, None).await?;
    events::record_system(tx, objects::BATCH_ABANDONED, batch.id).await
}

async fn finish(tx: &mut SystemTx, batch: &Open, version: Option<Uuid>) -> Result<()> {
    sqlx::query(
        "UPDATE system.settings_batches SET closed_at = now(), version_id = $2 WHERE id = $1",
    )
    .bind(batch.id)
    .bind(version)
    .execute(tx.conn())
    .await?;
    Ok(())
}

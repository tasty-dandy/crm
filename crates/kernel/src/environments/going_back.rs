//! Going back to the version that the changes of a copy started from. The records that people
//! typed meanwhile stay, without what only the changes let them have. All of it is done in one
//! transaction: if anything fails, nothing changed.

use std::collections::{HashMap, HashSet};

use axum::extract::State;
use axum::http::StatusCode;
use serde::Serialize;
use sqlx::AssertSqlSafe;
use ts_rs::TS;

use super::batches::{self, Open, Sides};
use super::changes::{self, Change};
use super::removed::{ARCHIVED, Correction, Held, Tried};
use super::settings::{Settings, SettingsState};
use super::updates::{self, Used};
use super::wholes::HeldRows;
use super::{code, objects, profiles, removed, versions};
use crate::actions::Action;
use crate::culture::Names;
use crate::db::SystemTx;
use crate::http::Json;
use crate::{
    Context, Db, Error, Permission, Reason, Result, TenantTx, events, receivers, services,
};

/// What becomes of the records that have something of a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
enum TrialLoss {
    /// The value they have there is erased.
    Value,
    /// What has it is deleted, and the rest of the record stays.
    Part,
    /// The records themselves.
    Records,
    /// People, who get the profile that every tenant has for its members.
    Profile,
    /// They have several values, and only keep the first one.
    Several,
    /// They stop following it.
    Followed,
}

impl From<Held> for TrialLoss {
    fn from(held: Held) -> Self {
        match held {
            Held::Value => Self::Value,
            Held::Part => Self::Part,
            Held::Records => Self::Records,
            Held::Profile => Self::Profile,
        }
    }
}

/// What someone typed to try a change, and that goes away with it.
#[derive(Serialize, TS)]
#[ts(export)]
struct LostTrial {
    #[serde(flatten)]
    change: Change,
    loss: TrialLoss,
    /// How many records.
    #[ts(type = "number")]
    count: i64,
    /// What goes away with a module or an object.
    tables: Vec<HeldRows>,
}

/// A setting that the changes took away, and that comes back.
#[derive(Serialize, TS)]
#[ts(export)]
struct ComesBack {
    #[serde(flatten)]
    change: Change,
    /// How many records still have what it had there. `None` if all of it was erased.
    #[ts(type = "number | null")]
    count: Option<i64>,
}

/// What going back to the last version would do.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct SettingsWayBack {
    /// That version.
    to: versions::View,
    /// How many changes are lost.
    changes: usize,
    lost: Vec<LostTrial>,
    back: Vec<ComesBack>,
    /// To do it, as the records are.
    action: Action<&'static str>,
}

const BACK: Names = Names::new(
    "Revenir à la dernière version",
    "Go back to the last version",
    "Volver a la última versión",
    "Zur letzten Version zurückkehren",
    "Tornare all'ultima versione",
);

/// What the records lose by going from the changes, `now`, to what was there `before` them.
struct Undone {
    used: Vec<Used>,
    corrections: Vec<(Correction, i64)>,
    followed: Vec<(Tried, i64)>,
}

impl Undone {
    /// `copy` is the tenant.
    async fn read(
        db: &Db,
        company: &mut TenantTx,
        system: &mut SystemTx,
        (now, before): (&SettingsState, &SettingsState),
    ) -> Result<Self> {
        let production = system.tenant_id();
        // The people invited are those of the copy.
        system.turn_to(company.tenant_id()).await?;
        let used = updates::used(db, system, company, now, before).await?;
        system.turn_to(production).await?;
        let mut corrections = Vec::new();
        for one in db.settings().corrections(now, before) {
            let count = removed::count(company, &one.counts).await?;
            corrections.push((one, count));
        }
        let mut followed = Vec::new();
        for one in db.settings().followed(now, before) {
            let count = removed::count(company, std::slice::from_ref(&one.used)).await?;
            followed.push((one, count));
        }
        Ok(Self {
            used,
            corrections,
            followed,
        })
    }

    /// Of each setting, by the id of its row.
    fn told(self) -> HashMap<String, (TrialLoss, i64, Vec<HeldRows>)> {
        let followed = self.followed.into_iter();
        let followed = followed.map(|(one, count)| (one.id, TrialLoss::Followed, count, vec![]));
        let several = self.corrections.into_iter();
        let several = several.map(|(one, count)| (one.id, TrialLoss::Several, count, vec![]));
        let used = self.used.into_iter();
        let used = used.map(|one| {
            let loss = one.removal.held.into();
            (one.removal.id, loss, one.count, one.tables)
        });
        let all = followed.chain(several).chain(used);
        all.filter(|(_, _, count, _)| *count > 0)
            .map(|(id, loss, count, tables)| (id, (loss, count, tables)))
            .collect()
    }
}

/// What would refuse to go back, as the records are.
async fn refusal(
    db: &Db,
    company: &mut TenantTx,
    now: &SettingsState,
    before: &SettingsState,
) -> Result<Option<Error>> {
    let mut twice = updates::duplicates(db, company, now, before).await?;
    if !twice.is_empty() {
        let changes = changes::describe(db.settings(), now, before)?.into_iter();
        let mut named = changes.filter_map(|change| {
            let duplicates = twice.remove(change.row.as_str()?)?;
            Some((change.title?, duplicates))
        });
        let (name, duplicates) = named
            .next()
            .ok_or_else(|| Error::Internal("nothing tells what is there twice".to_owned()))?;
        return Ok(Some(Error::conflict(Reason::DuplicatesOf {
            name,
            duplicates,
        })));
    }
    match profiles::check_admin(company, before).await {
        Err(error) if error.reason().is_some() => Ok(Some(error)),
        other => other.map(|()| None),
    }
}

/// The settings without those that the changes put aside, as if these were gone: what records
/// have there tells what they find again.
fn without_aside(now: &SettingsState, before: &SettingsState) -> SettingsState {
    let mut left = now.clone();
    for (table, rows) in &mut left {
        let was = removed::rows(before, table);
        rows.retain(|row| {
            let old = was.iter().find(|other| other["id"] == row["id"]);
            row[ARCHIVED].is_null() || old.is_none_or(|old| !old[ARCHIVED].is_null())
        });
    }
    left
}

/// What comes back: by the id of its row, how many records still have something there.
async fn coming_back(
    settings: &Settings,
    company: &mut TenantTx,
    now: &SettingsState,
    before: &SettingsState,
) -> Result<HashMap<String, Option<i64>>> {
    let mut found = HashMap::new();
    for removal in settings.removals(now, &without_aside(now, before)) {
        let count = removed::count(company, &removal.used).await?;
        if count > 0 {
            found.insert(removal.id, Some(count));
        }
    }
    let gone = settings.removals(before, now).into_iter();
    let gone = gone.filter(|removal| removal.whole.is_some());
    found.extend(gone.map(|removal| (removal.id, None)));
    Ok(found)
}

/// Told before anyone does it.
pub(super) async fn preview(State(db): State<Db>, ctx: Context) -> Result<Json<SettingsWayBack>> {
    ctx.require(Permission::Admin)?;
    let Sides { copy, production } = batches::sides(&db, &ctx).await?;
    let mut system = db.begin_system(&production, Permission::Admin).await?;
    let batch = batches::find(&mut system, copy.tenant_id).await?;
    let batch = batch.ok_or_else(|| Error::conflict(Reason::NoOpenBatch))?;
    let before = versions::state(&mut system, db.settings(), batch.base_id).await?;
    let to = versions::all(&mut system).await?.remove(&batch.base_id);
    let to = to.ok_or(Error::NotFound)?;
    let mut company = db.begin(&copy, Permission::Admin).await?;
    let now = db.settings().read(&mut company).await?;
    let changes = changes::describe(db.settings(), &before, &now)?.len();
    let undone = Undone::read(&db, &mut company, &mut system, (&now, &before)).await?;
    let mut undone = undone.told();
    let mut coming = coming_back(db.settings(), &mut company, &now, &before).await?;
    let (mut lost, mut back) = (Vec::new(), Vec::new());
    let mut told = HashSet::new();
    for change in changes::describe(db.settings(), &now, &before)? {
        let Some(id) = change.row.as_str().map(str::to_owned) else {
            continue;
        };
        if !told.insert(id.clone()) {
            continue;
        }
        if let Some((loss, count, tables)) = undone.remove(&id) {
            lost.push(LostTrial {
                change,
                loss,
                count,
                tables,
            });
        } else if let Some(count) = coming.remove(&id) {
            back.push(ComesBack { change, count });
        }
    }
    let refused = refusal(&db, &mut company, &now, &before).await?;
    Ok(Json(SettingsWayBack {
        to,
        changes,
        lost,
        back,
        action: Action::new("go_back", BACK, refused.as_ref()),
    }))
}

/// Puts the settings back as they were when the changes started. Only an
/// administrator throws changes away: they may be those of someone else.
pub(super) async fn go_back(State(db): State<Db>, ctx: Context) -> Result<StatusCode> {
    let Sides { copy, production } = batches::sides(&db, &ctx).await?;
    batches::whole(async move {
        let (mut company, mut system) = batches::both(&db, &copy, &production).await?;
        // Rather refuse than keep everyone waiting.
        sqlx::query("SET LOCAL lock_timeout = '10s'")
            .execute(company.conn())
            .await?;
        let ended = batches::end(&db, &mut company, &mut system).await;
        let (batch, before, now) = ended.map_err(waited)?;
        let changed = before != now;
        if changed {
            ctx.require(Permission::Admin)?;
            undo(&db, &mut company, &mut system, &batch, (&now, &before))
                .await
                .map_err(waited)?;
        }
        batches::finish(&mut system, &batch, None).await?;
        events::record_system(&mut system, objects::BATCH_ABANDONED, batch.id).await?;
        company.commit().await?;
        system.commit().await?;
        if changed && let Err(error) = forget(&db, &copy, &now, &before).await {
            // Nothing uses them any more.
            tracing::error!(?error, "the keys of settings that were given up remain");
        }
        Ok(())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Someone was working for too long on what had to change: asking again may do.
fn waited(error: Error) -> Error {
    match error {
        Error::Database(cause) if updates::is_busy(&cause) => Error::Unavailable,
        error => error,
    }
}

async fn undo(
    db: &Db,
    company: &mut TenantTx,
    system: &mut SystemTx,
    batch: &Open,
    (now, before): (&SettingsState, &SettingsState),
) -> Result<()> {
    updates::hold_records(company).await?;
    if let Some(refused) = refusal(db, company, now, before).await? {
        return Err(refused);
    }
    let settings = db.settings();
    let (_, number) = versions::last_and(system, batch.base_id).await?;
    let corrections = settings.corrections(now, before).into_iter();
    let first: Vec<_> = corrections.flat_map(|one| one.erase).collect();
    let removals = settings.removals(now, before).into_iter();
    let followed = settings.followed(now, before).into_iter();
    let erase = removals.flat_map(|removal| removal.erase);
    let erase: Vec<_> = erase.chain(followed.map(|one| one.erase)).collect();
    // Not a file for Supabase: this leads to no version.
    let back = settings.way_back(number, now, before, &first, &erase);
    sqlx::raw_sql(AssertSqlSafe(back))
        .execute(company.conn())
        .await?;
    let production = system.tenant_id();
    system.turn_to(company.tenant_id()).await?;
    updates::move_invitations(db, system, now, before).await?;
    system.turn_to(production).await
}

/// The keys that were given for what does not exist any more.
async fn forget(
    db: &Db,
    copy: &Context,
    now: &SettingsState,
    before: &SettingsState,
) -> Result<()> {
    let gone = code::gone(db.settings(), now, before)?;
    services::forget(db, copy, &gone).await?;
    let gone = db.settings().receivers_gone(now, before);
    receivers::forget(db, copy, &gone).await
}

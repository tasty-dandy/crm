//! The code that a tenant writes in its modules, for the screens. The program never
//! runs it: it only lets it go where someone accepted exactly this one. In a copy,
//! whoever makes modules tries it freely.

use std::collections::{BTreeMap, HashSet};

use serde::Serialize;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use super::objects;
use super::settings::{Settings, SettingsState};
use crate::culture::Labels;
use crate::db::SystemTx;
use crate::services::{self, Secret};
use crate::{Context, Db, Error, Permission, Reason, Result, events};

/// What a setting has of it.
#[derive(Clone, Debug)]
pub struct Code {
    /// Of the setting.
    pub id: Uuid,
    pub labels: Labels,
    /// Name of its module.
    pub module: Labels,
    /// SHA-256 of all its files, that changes with any of them.
    pub fingerprint: String,
    /// What it may ask for, besides showing what it is given.
    pub rights: Vec<CodeRight>,
    /// Content of each one, by name.
    pub files: BTreeMap<String, String>,
    /// For what is no code, but sends something out of the CRM: that is what someone
    /// accepts, and the fingerprint is that of all that tells how it is sent.
    pub sends: Option<Sends>,
}

#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct CodeRight {
    pub key: String,
    pub names: Labels,
}

/// What leaves the CRM for an outside service.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct Sends {
    /// Where: `https://api.example.com`.
    pub site: String,
    /// The information that is sent, as people know it.
    pub what: Vec<Labels>,
    /// It changes something there.
    pub changes: bool,
    /// Each environment has its own key to it.
    pub needs_key: bool,
    /// What writes what is sent, and what is kept of the answer, by name.
    pub scripts: BTreeMap<String, String>,
}

/// A service that waits for its key.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(super) struct MissingKey {
    id: Uuid,
    labels: Labels,
    module: Labels,
    site: String,
}

/// What an administrator has to accept.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(super) struct NewCode {
    id: Uuid,
    labels: Labels,
    module: Labels,
    fingerprint: String,
    files: BTreeMap<String, String>,
    /// Those that the production has, for a setting that it has already.
    before: Option<BTreeMap<String, String>>,
    rights: Vec<AskedRight>,
    /// For what is no code: what it sends, and what the one that the production has
    /// already does.
    sends: Option<Sends>,
    sent: Option<Sends>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct AskedRight {
    #[serde(flatten)]
    right: CodeRight,
    /// The one that the production has may not do it.
    new: bool,
}

/// Whether someone accepted this code, with all that it may do now.
async fn is_accepted(tx: &mut SystemTx, code: &Code) -> Result<bool> {
    let rights: Vec<_> = code.rights.iter().map(|right| right.key.as_str()).collect();
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.accepted_code
                        WHERE code_id = $1 AND fingerprint = $2 AND rights @> $3::text[])",
    )
    .bind(code.id)
    .bind(&code.fingerprint)
    .bind(rights)
    .fetch_one(tx.conn())
    .await?)
}

/// Those of the settings to come that nobody accepted yet. The transaction is that
/// of the production.
async fn waiting(
    tx: &mut SystemTx,
    settings: &Settings,
    after: &SettingsState,
) -> Result<Vec<Code>> {
    let mut waiting = Vec::new();
    for code in settings.code(after)? {
        if !is_accepted(tx, &code).await? {
            waiting.push(code);
        }
    }
    Ok(waiting)
}

pub(super) async fn to_accept(
    tx: &mut SystemTx,
    settings: &Settings,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<NewCode>> {
    let mut known = settings.code(before)?;
    let waiting = waiting(tx, settings, after).await?.into_iter();
    let new = waiting.map(|code| {
        let place = known.iter().position(|known| known.id == code.id);
        let known = place.map(|place| known.swap_remove(place));
        let had = known.as_ref().map_or(&[][..], |known| &known.rights);
        NewCode {
            rights: (code.rights.into_iter())
                .map(|right| AskedRight {
                    new: known.is_some() && !had.iter().any(|had| had.key == right.key),
                    right,
                })
                .collect(),
            sends: code.sends,
            sent: known.as_ref().and_then(|known| known.sends.clone()),
            id: code.id,
            labels: code.labels,
            module: code.module,
            fingerprint: code.fingerprint,
            files: code.files,
            before: known.map(|known| known.files),
        }
    });
    Ok(new.collect())
}

/// The services of the settings to come whose key the production does not have.
pub(super) async fn missing_keys(
    db: &Db,
    tx: &mut SystemTx,
    after: &SettingsState,
) -> Result<Vec<MissingKey>> {
    let known: HashSet<(Uuid, String)> =
        sqlx::query_as("SELECT service_id, site FROM system.service_access WHERE site IS NOT NULL")
            .fetch_all(tx.conn())
            .await?
            .into_iter()
            .collect();
    let code = db.settings().code(after)?.into_iter();
    let missing = code.filter_map(|code| {
        let sends = code.sends.filter(|sends| sends.needs_key)?;
        let there = known.contains(&(code.id, sends.site.clone()));
        (!there).then_some(MissingKey {
            id: code.id,
            labels: code.labels,
            module: code.module,
            site: sends.site,
        })
    });
    Ok(missing.collect())
}

/// Keeps the keys that whoever asks gives with the version, each one for the site
/// that it was shown for.
pub(super) async fn give_keys(
    db: &Db,
    tx: &mut SystemTx,
    after: &SettingsState,
    keys: &BTreeMap<Uuid, String>,
) -> Result<()> {
    if keys.is_empty() {
        return Ok(());
    }
    for code in db.settings().code(after)? {
        let Some(sends) = code.sends.filter(|sends| sends.needs_key) else {
            continue;
        };
        if let Some(key) = keys.get(&code.id) {
            let key = Secret::new(&format!("keys.{}", code.id), key)?;
            services::keep_key(db, tx, code.id, &code.labels, &sends.site, &key).await?;
        }
    }
    Ok(())
}

/// What some settings had and others have no more.
pub(super) fn gone(
    settings: &Settings,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<Uuid>> {
    let left: HashSet<Uuid> = settings.code(after)?.iter().map(|code| code.id).collect();
    let gone = settings.code(before)?.into_iter().map(|code| code.id);
    Ok(gone.filter(|id| !left.contains(id)).collect())
}

/// Keeps that whoever asks accepts what has to be. `accepted` gives the fingerprint
/// that they were shown for each one: the rest is refused.
pub(super) async fn accept(
    tx: &mut SystemTx,
    settings: &Settings,
    after: &SettingsState,
    accepted: &BTreeMap<Uuid, String>,
    version: Uuid,
) -> Result<()> {
    for code in waiting(tx, settings, after).await? {
        if accepted.get(&code.id) != Some(&code.fingerprint) {
            let name = code.labels;
            return Err(Error::conflict(Reason::CodeNotAccepted { name }));
        }
        let id = Uuid::now_v7();
        let rights: Vec<_> = code.rights.iter().map(|right| right.key.as_str()).collect();
        sqlx::query(
            "INSERT INTO system.accepted_code (id, code_id, labels, fingerprint, rights, version_id)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(id)
        .bind(code.id)
        .bind(Json(code.labels))
        .bind(code.fingerprint)
        .bind(rights)
        .bind(version)
        .execute(tx.conn())
        .await?;
        events::record_system(tx, objects::CODE_ACCEPTED, id).await?;
    }
    Ok(())
}

/// To call before any code of a tenant is given to a browser, and before anything is
/// done for it. In a production, refuses the one that nobody accepted.
pub async fn check_code(db: &Db, ctx: &Context, code: &Code) -> Result<()> {
    let mut tx = db.begin_system(ctx, Permission::Member).await?;
    let copy: bool = sqlx::query_scalar(
        "SELECT production_id IS NOT NULL FROM system.tenants WHERE id = system.current_tenant()",
    )
    .fetch_one(tx.conn())
    .await?;
    if copy || is_accepted(&mut tx, code).await? {
        return Ok(());
    }
    Err(Error::conflict(Reason::CodeStopped))
}

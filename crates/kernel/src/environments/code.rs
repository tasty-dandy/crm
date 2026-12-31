//! The code that a tenant writes in its modules, for the screens. The program never
//! runs it: it only lets it go where someone accepted exactly this one. In a copy,
//! whoever makes modules tries it freely.

use std::collections::BTreeMap;

use serde::Serialize;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use super::objects;
use super::settings::{Settings, SettingsState};
use crate::culture::{Labels, Names};
use crate::db::SystemTx;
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
}

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[ts(export)]
pub struct CodeRight {
    pub key: &'static str,
    pub names: Names,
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
    let rights: Vec<_> = code.rights.iter().map(|right| right.key).collect();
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
            rights: (code.rights.iter())
                .map(|&right| AskedRight {
                    right,
                    new: known.is_some() && !had.iter().any(|had| had.key == right.key),
                })
                .collect(),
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
        let rights: Vec<_> = code.rights.iter().map(|right| right.key).collect();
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

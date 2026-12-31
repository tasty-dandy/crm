//! Settings that rely on others: a guard on a property, for instance. What
//! something relies on can be archived, never deleted.

use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

use crate::culture::Labels;
use crate::{Error, Reason, Result, TenantTx};

/// A setting that others may rely on, under the names that never change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting<'a> {
    /// Type of object: `list_value`, for instance. A property is a
    /// `schema.field`.
    pub kind: &'a str,
    /// What it is a part of: the table of a property, the list of a value.
    pub within: &'a str,
    pub key: &'a str,
}

/// Something that relies on a setting.
#[derive(Clone, Debug, Serialize, TS, PartialEq, Eq)]
#[ts(export)]
pub struct Usage {
    /// Its type of object.
    pub object: &'static str,
    pub id: Uuid,
    pub labels: Labels,
}

/// Until the end of the transaction, no setting starts to rely on another, nor
/// is one deleted. To call before saving a setting that relies on others.
pub async fn lock(tx: &mut TenantTx) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('kernel.uses', 0))")
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// What relies on a setting, in all the modules.
pub async fn of(tx: &mut TenantTx, setting: Setting<'_>) -> Result<Vec<Usage>> {
    let settings = tx.settings();
    let mut uses = Vec::new();
    for module in settings.modules() {
        uses.extend(module.uses(tx, &setting).await?);
    }
    Ok(uses)
}

/// Everything saved that cannot be used as it is, in all the modules.
pub async fn unsound(tx: &mut TenantTx) -> Result<Vec<Usage>> {
    let settings = tx.settings();
    let mut unsound = Vec::new();
    for module in settings.modules() {
        unsound.extend(module.unsound(tx).await?);
    }
    Ok(unsound)
}

/// To call before deleting a setting: refuses if something relies on it, and
/// tells what.
pub async fn check_none(tx: &mut TenantTx, setting: Setting<'_>) -> Result<()> {
    lock(tx).await?;
    let used_by = of(tx, setting).await?;
    if used_by.is_empty() {
        Ok(())
    } else {
        Err(Error::conflict(Reason::SettingUsed { used_by }))
    }
}

//! Two records of the same type become one. One is kept, and all that is about the other one
//! joins it. The other stays, archived, and leads to the one that was kept: see [`kept`].
//!
//! Each module moves what is its own, and nothing else: see [`crate::Module::merge`]. It tells
//! every column where it has the id of a record ([`Holding`]): one that forgets is refused when
//! the program starts, as for a table that it does not track. Whoever knows all the types of
//! record does the rest, and undoes the transaction if anything fails.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::culture::Labels;
use crate::records::RecordType;
use crate::{Context, Error, Permission, Reason, Result, TenantTx, events};

/// Ends the name of the permission to merge the records of a type.
pub const PERMISSION: &str = ".merge";

/// A column where a module has the id of a record, and what becomes of it in a merge.
#[derive(Clone, Copy, Debug)]
pub struct Holding {
    /// Full name.
    pub table: &'static str,
    pub column: &'static str,
    pub fate: Fate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// It leads to the record that is kept from then on: see [`crate::Module::merge`].
    Follows,
    /// It stays as it is, for this reason: it tells what happened, for instance.
    Stays(&'static str),
}

impl Holding {
    pub const fn follows(table: &'static str, column: &'static str) -> Self {
        Self {
            table,
            column,
            fate: Fate::Follows,
        }
    }

    pub const fn stays(table: &'static str, column: &'static str, why: &'static str) -> Self {
        Self {
            table,
            column,
            fate: Fate::Stays(why),
        }
    }
}

/// One of the two records.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "MergeSide")]
pub enum Side {
    /// The one that stays.
    Kept,
    Other,
}

/// A merge that is being done.
#[derive(Debug)]
pub struct Merge<'a> {
    pub record: &'a RecordType,
    pub kept: Uuid,
    pub other: Uuid,
    /// What was chosen, by the key of each [`Question`].
    pub answers: &'a BTreeMap<String, Side>,
}

/// What each record has, and that only one can have once they are merged.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, rename = "MergeQuestion")]
pub struct Question {
    /// Starts with the name of its module.
    pub key: String,
    pub labels: Labels,
    /// What the record that stays has.
    pub kept: Labels,
    pub other: Labels,
}

/// What a merge moves from a record to the other, or leaves there.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, rename = "MergeMoved")]
pub struct Moved {
    /// « Adresses », for instance.
    pub labels: Labels,
    /// How many join the record that stays.
    #[ts(type = "number")]
    pub moved: i64,
    /// How many are on both sides, and are there once.
    #[ts(type = "number")]
    pub same: i64,
    /// How many the record that stays has at the end. `None` where it says nothing.
    #[ts(type = "number | null")]
    pub total: Option<i64>,
    /// Those that stop: the other record had them in progress.
    #[ts(type = "number")]
    pub stopped: i64,
    /// Whoever lacks it may not know that there is such a thing.
    #[serde(skip)]
    #[ts(skip)]
    pub needs: Option<Permission>,
}

impl Moved {
    pub fn new(labels: impl Into<Labels>, moved: i64) -> Self {
        Self {
            labels: labels.into(),
            moved,
            same: 0,
            total: None,
            stopped: 0,
            needs: None,
        }
    }

    pub fn is_nothing(&self) -> bool {
        self.moved == 0 && self.same == 0 && self.stopped == 0
    }
}

impl Merge<'_> {
    pub fn object(&self) -> &'static str {
        self.record.object.name
    }

    /// What was chosen. Refused as long as nobody chose.
    pub fn answer(&self, key: &str) -> Result<Side> {
        let chosen = self.answers.get(key).copied();
        chosen.ok_or_else(|| Error::conflict(Reason::MergeChoice).on(key))
    }

    /// Has every row of a table that leads to the other record lead to the one that stays. Gives
    /// how many. The names only come from the code, or were checked.
    pub async fn follow(&self, tx: &mut TenantTx, table: &str, column: &str) -> Result<i64> {
        let moved = sqlx::query(AssertSqlSafe(format!(
            "UPDATE {table} SET {column} = $1 WHERE {column} = $2"
        )))
        .bind(self.kept)
        .bind(self.other)
        .execute(tx.conn())
        .await?;
        Ok(i64::try_from(moved.rows_affected()).unwrap_or(i64::MAX))
    }
}

/// What has to be chosen before, by all the modules.
pub async fn questions(tx: &mut TenantTx, merge: &Merge<'_>) -> Result<Vec<Question>> {
    let mut all = Vec::new();
    for module in tx.settings().modules() {
        all.extend(module.merge_questions(tx, merge).await?);
    }
    Ok(all)
}

/// Every module moves what is its own, whether whoever asks sees it or not. Gives what did.
pub async fn follow_all(tx: &mut TenantTx, merge: &Merge<'_>) -> Result<Vec<Moved>> {
    let asking = tx.context().clone();
    let all = Context::unrestricted(tx.tenant_id(), asking.actor.clone());
    tx.asked_by(all);
    let moved = move_all(tx, merge).await;
    tx.asked_by(asking);
    let mut moved = moved?;
    moved.retain(|one| one.needs.is_none_or(|needs| tx.allows(needs)));
    Ok(moved)
}

async fn move_all(tx: &mut TenantTx, merge: &Merge<'_>) -> Result<Vec<Moved>> {
    let mut all = Vec::new();
    for module in tx.settings().modules() {
        all.extend(module.merge(tx, merge).await?);
    }
    all.retain(|one| !one.is_nothing());
    Ok(all)
}

/// The other record leads to the one that stays from now on: to call once it is archived, and
/// before anything moves.
pub async fn note(tx: &mut TenantTx, merge: &Merge<'_>) -> Result<()> {
    sqlx::query("INSERT INTO kernel.merged (record_id, object, into_id) VALUES ($1, $2, $3)")
        .bind(merge.other)
        .bind(merge.object())
        .bind(merge.kept)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Both records tell it in their history.
pub async fn tell(tx: &mut TenantTx, merge: &Merge<'_>) -> Result<()> {
    let object = merge.record.object;
    let name = format!("{}.merged", object.name);
    let event = object.events.iter().find(|event| event.name() == name);
    let event = *event.ok_or_else(|| Error::Internal(format!("no event {name}")))?;
    for (one, with) in [(merge.other, merge.kept), (merge.kept, merge.other)] {
        events::record_about(tx, event, one, &[(object.name, with)]).await?;
    }
    Ok(())
}

/// A record that was merged into another one.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Merged {
    /// The one that stands for it today: that one may have been merged since.
    pub into_id: Uuid,
    pub merged_at: DateTime<Utc>,
    /// An actor, as the journal has it.
    pub merged_by: String,
}

/// None for a record that was not merged.
pub async fn merged(tx: &mut TenantTx, record: Uuid) -> Result<Option<Merged>> {
    Ok(sqlx::query_as(
        "SELECT kernel.kept(into_id) AS into_id, merged_at, merged_by
         FROM kernel.merged WHERE record_id = $1",
    )
    .bind(record)
    .fetch_optional(tx.conn())
    .await?)
}

/// The record that stands for this one today: itself, unless it was merged. For whatever comes
/// with the id of a record that it got before.
pub async fn kept(tx: &mut TenantTx, record: Uuid) -> Result<Uuid> {
    Ok(sqlx::query_scalar("SELECT kernel.kept($1)")
        .bind(record)
        .fetch_one(tx.conn())
        .await?)
}

/// For a record that was merged: the one that stands for it today, with whether it is still
/// active.
pub async fn standing(tx: &mut TenantTx, record: Uuid) -> Result<Option<(Uuid, bool)>> {
    let found: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT kernel.kept(into_id), object FROM kernel.merged WHERE record_id = $1",
    )
    .bind(record)
    .fetch_optional(tx.conn())
    .await?;
    let Some((kept, object)) = found else {
        return Ok(None);
    };
    let records = tx.records().await?;
    let Some(table) = records.iter().find(|one| one.object.name == object) else {
        return Ok(None);
    };
    // The name only comes from the code, or was checked.
    let active: Option<bool> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT archived_at IS NULL FROM {} WHERE id = $1",
        table.object.table
    )))
    .bind(kept)
    .fetch_optional(tx.conn())
    .await?;
    Ok(Some((kept, active.unwrap_or(false))))
}

/// Those that were merged into this one, directly or not.
pub async fn merged_into(tx: &mut TenantTx, record: Uuid) -> Result<Vec<Uuid>> {
    Ok(sqlx::query_scalar(
        "WITH RECURSIVE way (id) AS (
             SELECT record_id FROM kernel.merged WHERE into_id = $1
             UNION ALL
             SELECT m.record_id FROM way JOIN kernel.merged m ON m.into_id = way.id
         )
         SELECT id FROM way ORDER BY id",
    )
    .bind(record)
    .fetch_all(tx.conn())
    .await?)
}

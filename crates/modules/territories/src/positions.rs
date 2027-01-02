//! The cell of each address that has a position, whatever it is the address of. Only the
//! smallest is kept: see [`crate::cells`].
//!
//! It is saved with the address. When the smallest level changes, all of them are worked out
//! again behind, by small parts.

use std::collections::HashMap;

use crm_kernel::timezone::Located;
use crm_kernel::{Result, TenantTx};
use serde::Serialize;
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::cells::{self, Cell};
use crate::grid::levels;

/// Done in one go.
const PART: i64 = 1000;

/// How many addresses have their cell, among those that have a position.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "TerritoryProgress")]
pub(crate) struct Progress {
    done: i64,
    total: i64,
}

/// A table of addresses, and its two columns for the position.
struct Places {
    table: &'static str,
    latitude: &'static str,
    longitude: &'static str,
}

fn all(tx: &TenantTx) -> Vec<Places> {
    let located = tx.located().into_iter();
    let known = located.filter_map(|one: &Located| {
        let (latitude, longitude) = one.position?;
        Some(Places {
            table: one.table,
            latitude,
            longitude,
        })
    });
    known.collect()
}

/// Until the end of the transaction, no address is given the cell of a level that changes.
pub(crate) async fn lock(tx: &mut TenantTx) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('territories.grid', 0))")
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Those who give a cell do not wait for each other, only for the level.
pub(crate) async fn lock_shared(tx: &mut TenantTx) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock_shared(hashtextextended('territories.grid', 0))")
        .execute(tx.conn())
        .await?;
    Ok(())
}

type Place = (Uuid, Option<f64>, Option<f64>);

/// Keeps the cells of these addresses, and takes back those of the addresses that have no
/// position any more.
async fn keep(tx: &mut TenantTx, table: &str, places: &[Place], level: i16) -> Result<()> {
    let mut ids = Vec::new();
    let mut found = Vec::new();
    let mut without = Vec::new();
    for (id, latitude, longitude) in places {
        let place = latitude.zip(*longitude);
        match place.and_then(|(latitude, longitude)| cells::at(latitude, longitude, level)) {
            Some(cell) => {
                ids.push(*id);
                found.push(cells::stored(cell));
            }
            None => without.push(*id),
        }
    }
    sqlx::query(
        "INSERT INTO territories.positions AS p (table_name, row_id, cell)
         SELECT $1, * FROM unnest($2::uuid[], $3::bigint[])
         ON CONFLICT (table_name, row_id) DO UPDATE SET cell = excluded.cell
         WHERE p.cell <> excluded.cell",
    )
    .bind(table)
    .bind(ids)
    .bind(found)
    .execute(tx.conn())
    .await?;
    forget(tx, table, &without).await
}

async fn forget(tx: &mut TenantTx, table: &str, ids: &[Uuid]) -> Result<()> {
    if !ids.is_empty() {
        sqlx::query(
            "DELETE FROM territories.positions WHERE table_name = $1 AND row_id = ANY ($2)",
        )
        .bind(table)
        .bind(ids)
        .execute(tx.conn())
        .await?;
    }
    Ok(())
}

/// At the end of every operation: see [`crm_kernel::Module::settle`].
pub(crate) async fn settle(tx: &mut TenantTx) -> Result<()> {
    for places in all(tx) {
        let mut changed: Vec<Uuid> = sqlx::query_scalar(
            "SELECT DISTINCT row_id FROM kernel.tracking
             WHERE operation_id = kernel.current_operation() AND table_name = $1",
        )
        .bind(places.table)
        .fetch_all(tx.conn())
        .await?;
        if changed.is_empty() {
            continue;
        }
        lock_shared(tx).await?;
        let level = levels(tx).await?.smallest;
        let now: Vec<Place> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT id, {}, {} FROM {} WHERE id = ANY ($1)",
            places.latitude, places.longitude, places.table
        )))
        .bind(&changed)
        .fetch_all(tx.conn())
        .await?;
        keep(tx, places.table, &now, level).await?;
        changed.retain(|id| now.iter().all(|(there, ..)| there != id));
        forget(tx, places.table, &changed).await?;
    }
    Ok(())
}

/// Works out some cells again after a change of level: see [`crm_kernel::Module::work`].
pub(crate) async fn work(tx: &mut TenantTx) -> Result<bool> {
    let places = all(tx);
    if places.is_empty() {
        return Ok(false);
    }
    let level = levels(tx).await?.smallest;
    let done: Vec<String> =
        sqlx::query_scalar("SELECT table_name FROM territories.computed WHERE done AND level = $1")
            .bind(level)
            .fetch_all(tx.conn())
            .await?;
    let Some(places) = (places.into_iter()).find(|one| !done.iter().any(|name| name == one.table))
    else {
        return Ok(false);
    };
    lock_shared(tx).await?;
    // It may have changed while this waited.
    let level = levels(tx).await?.smallest;
    sqlx::query(
        "INSERT INTO territories.computed AS c (table_name, level) VALUES ($1, $2)
         ON CONFLICT (table_name) DO UPDATE SET level = excluded.level, cursor = NULL, done = false
         WHERE c.level <> excluded.level",
    )
    .bind(places.table)
    .bind(level)
    .execute(tx.conn())
    .await?;
    let (cursor, done): (Option<Uuid>, bool) = sqlx::query_as(
        "SELECT cursor, done FROM territories.computed WHERE table_name = $1 FOR UPDATE",
    )
    .bind(places.table)
    .fetch_one(tx.conn())
    .await?;
    if done {
        // By another program, just before.
        return Ok(true);
    }
    // Whoever is moving one of them ends first.
    let part: Vec<Place> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT id, {0}, {1} FROM {2}
         WHERE ($1::uuid IS NULL OR id > $1) AND {0} IS NOT NULL ORDER BY id LIMIT $2 FOR SHARE",
        places.latitude, places.longitude, places.table
    )))
    .bind(cursor)
    .bind(PART)
    .fetch_all(tx.conn())
    .await?;
    keep(tx, places.table, &part, level).await?;
    let last = part.last().map(|(id, ..)| *id);
    sqlx::query(
        "UPDATE territories.computed SET cursor = COALESCE($2, cursor), done = $3
         WHERE table_name = $1",
    )
    .bind(places.table)
    .bind(last)
    .bind(i64::try_from(part.len()).unwrap_or(PART) < PART)
    .execute(tx.conn())
    .await?;
    Ok(true)
}

pub(crate) async fn progress(tx: &mut TenantTx, level: i16) -> Result<Option<Progress>> {
    let mut all_done = Progress { done: 0, total: 0 };
    for places in all(tx) {
        let (done, total): (i64, i64) = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT count(*) FILTER (WHERE territories.level(p.cell) = $2), count(*)
             FROM {2} a LEFT JOIN territories.positions p ON p.table_name = $1 AND p.row_id = a.id
             WHERE a.{0} IS NOT NULL AND a.{1} IS NOT NULL",
            places.latitude, places.longitude, places.table
        )))
        .bind(places.table)
        .bind(i32::from(level))
        .fetch_one(tx.conn())
        .await?;
        all_done.done += done;
        all_done.total += total;
    }
    Ok((all_done.done < all_done.total).then_some(all_done))
}

/// The cells of these addresses, from the largest level to the smallest. One that is not
/// there has no position, or waits for its turn after a change of level.
///
/// # Errors
///
/// Only when the database fails.
pub async fn cells_of(
    tx: &mut TenantTx,
    table: &str,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, Vec<Cell>>> {
    let levels = levels(tx).await?;
    let rows: Vec<(Uuid, i64)> = sqlx::query_as(
        "SELECT row_id, cell FROM territories.positions
         WHERE table_name = $1 AND row_id = ANY ($2) AND territories.level(cell) = $3",
    )
    .bind(table)
    .bind(ids)
    .bind(i32::from(levels.smallest))
    .fetch_all(tx.conn())
    .await?;
    let found = rows
        .into_iter()
        .filter_map(|(id, cell)| Some((id, cells::up(cells::read(cell)?, levels.largest))));
    Ok(found.collect())
}

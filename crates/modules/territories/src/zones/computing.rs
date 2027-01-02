//! The cells of the contours of each file, worked out behind by small parts, and again when the
//! levels change. The zones of a set stay where they were until all the new ones are done.

use crm_kernel::{Error, Result, TenantTx};
use serde::Serialize;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use super::contours::{self, Kept, Tiled};
use super::model::{Candidate, Overlap, Settled, sorted};
use crate::cells::{self, area};
use crate::grid::{Levels, levels};
use crate::positions::lock_shared;

/// Contours done in one go, and about how many cells.
const PART: i64 = 500;
const PART_CELLS: f64 = 150_000.0;

/// How many contours have their cells.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ZoneProgress")]
pub struct Progress {
    done: i32,
    total: i32,
}

/// The cells of a file, for some levels.
#[derive(Clone, Copy, Debug, sqlx::FromRow)]
pub struct Computation {
    pub id: i64,
    pub largest: i16,
    pub smallest: i16,
    cursor: i32,
    pub done: bool,
}

/// That of the levels of now, if it was started.
pub async fn of(tx: &mut TenantTx, file: Uuid) -> Result<Option<Computation>> {
    let Levels { largest, smallest } = levels(tx).await?;
    let found = sqlx::query_as(
        "SELECT id, largest, smallest, cursor, done FROM territories.computations
         WHERE file_id = $1 AND largest = $2 AND smallest = $3",
    )
    .bind(file)
    .bind(largest)
    .bind(smallest)
    .fetch_optional(tx.conn())
    .await?;
    Ok(found)
}

/// The one to show: that of now, or the last one that was done.
pub async fn shown(tx: &mut TenantTx, file: Uuid) -> Result<Option<Computation>> {
    let found = sqlx::query_as(
        "SELECT id, largest, smallest, cursor, done FROM territories.computations
         WHERE file_id = $1 AND done ORDER BY active DESC, id DESC LIMIT 1",
    )
    .bind(file)
    .fetch_optional(tx.conn())
    .await?;
    Ok(found)
}

/// Nothing once all of them are done.
pub async fn progress(tx: &mut TenantTx, file: Uuid, total: i32) -> Result<Option<Progress>> {
    let now = of(tx, file).await?;
    Ok(match now {
        Some(Computation { done: true, .. }) => None,
        Some(Computation { cursor, .. }) => Some(Progress {
            done: cursor,
            total,
        }),
        None => Some(Progress { done: 0, total }),
    })
}

/// Erases a file that nothing uses any more.
async fn sweep(tx: &mut TenantTx) -> Result<bool> {
    let gone = sqlx::query(
        "DELETE FROM territories.zone_files
         WHERE id = (SELECT id FROM territories.zone_files WHERE state = 'gone'
                     LIMIT 1 FOR UPDATE SKIP LOCKED)",
    )
    .execute(tx.conn())
    .await?;
    Ok(gone.rows_affected() > 0)
}

type Part = (i32, Vec<u8>, f64);

/// See [`crm_kernel::Module::work`].
pub async fn work(tx: &mut TenantTx) -> Result<bool> {
    let Levels { largest, smallest } = levels(tx).await?;
    let file: Option<(Uuid, bool)> = sqlx::query_as(
        "SELECT f.id, f.state = 'current' FROM territories.zone_files f
         WHERE f.state <> 'gone' AND NOT EXISTS (
             SELECT FROM territories.computations c
             WHERE c.file_id = f.id AND c.largest = $1 AND c.smallest = $2 AND c.done)
         -- Someone waits for a draft.
         ORDER BY f.state = 'draft' DESC, f.sent_at LIMIT 1",
    )
    .bind(largest)
    .bind(smallest)
    .fetch_optional(tx.conn())
    .await?;
    let Some((file, _)) = file else {
        return sweep(tx).await;
    };
    lock_shared(tx).await?;
    if levels(tx).await? != (Levels { largest, smallest }) {
        return Ok(true);
    }
    // Nobody saves it nor throws it away meanwhile.
    let current: Option<bool> = sqlx::query_scalar(
        "SELECT state = 'current' FROM territories.zone_files
         WHERE id = $1 AND state <> 'gone' FOR UPDATE",
    )
    .bind(file)
    .fetch_optional(tx.conn())
    .await?;
    let Some(current) = current else {
        return Ok(true);
    };
    sqlx::query(
        "INSERT INTO territories.computations (file_id, largest, smallest) VALUES ($1, $2, $3)
         ON CONFLICT DO NOTHING",
    )
    .bind(file)
    .bind(largest)
    .bind(smallest)
    .execute(tx.conn())
    .await?;
    let now = of(tx, file).await?;
    let now = now.ok_or_else(|| Error::Internal("no computation".to_owned()))?;
    if now.done {
        return Ok(true);
    }
    let part: Vec<Part> = sqlx::query_as(
        "SELECT number, contour, area
         FROM (SELECT number, contour, area, sum(area) OVER (ORDER BY number) - area AS before
               FROM (SELECT number, contour, area FROM territories.contours
                     WHERE file_id = $1 AND number > $2 ORDER BY number LIMIT $3) next) part
         WHERE before <= $4 ORDER BY number",
    )
    .bind(file)
    .bind(now.cursor)
    .bind(PART)
    .bind(PART_CELLS * area(smallest))
    .fetch_all(tx.conn())
    .await?;
    let Some(last) = part.last().map(|(number, ..)| *number) else {
        finish(tx, file, now, current).await?;
        return Ok(true);
    };
    let tiled = tokio::task::spawn_blocking(move || tile(part, largest, smallest));
    let tiled = tiled
        .await
        .map_err(|error| Error::Internal(error.to_string()))??;
    keep(tx, now.id, &tiled).await?;
    sqlx::query("UPDATE territories.computations SET cursor = $2 WHERE id = $1")
        .bind(now.id)
        .bind(last)
        .execute(tx.conn())
        .await?;
    Ok(true)
}

fn tile(part: Vec<Part>, largest: i16, smallest: i16) -> Result<Vec<(i32, Tiled)>> {
    let part = part.into_iter().map(|(number, contour, area)| {
        let contour = contours::kept(&contour)?;
        Ok((number, contours::tiled(&contour, area, largest, smallest)?))
    });
    part.collect()
}

async fn keep(tx: &mut TenantTx, id: i64, tiled: &[(i32, Tiled)]) -> Result<()> {
    let of_each = tiled.iter().flat_map(|(number, tiled)| {
        let cells = tiled.cells.iter();
        cells.map(|cell| (cells::stored(*cell), *number))
    });
    let (found, numbers): (Vec<i64>, Vec<i32>) = of_each.unzip();
    sqlx::query(
        "INSERT INTO territories.zone_cells (computation, cell, number)
         SELECT $1, * FROM unnest($2::bigint[], $3::int[])",
    )
    .bind(id)
    .bind(found)
    .bind(numbers)
    .execute(tx.conn())
    .await?;
    let sizes = tiled
        .iter()
        .map(|(number, tiled)| (*number, tiled.smallest));
    let (numbers, sizes): (Vec<i32>, Vec<i64>) = sizes.unzip();
    sqlx::query(
        "INSERT INTO territories.zone_sizes (computation, number, cells)
         SELECT $1, * FROM unnest($2::int[], $3::bigint[])",
    )
    .bind(id)
    .bind(numbers)
    .bind(sizes)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Once all the contours have their cells.
async fn finish(tx: &mut TenantTx, file: Uuid, now: Computation, current: bool) -> Result<()> {
    // The database still believes that there is almost nothing there.
    sqlx::query("ANALYZE territories.zone_cells")
        .execute(tx.conn())
        .await?;
    // A cell that another contour has, itself or a larger one that holds it.
    sqlx::query(
        "INSERT INTO territories.overlaps (computation, first, second, cells)
         SELECT $1, least(a.number, b.number), greatest(a.number, b.number),
                sum((7::numeric ^ ($3 - territories.level(a.cell)))::bigint)
         FROM territories.zone_cells a
              CROSS JOIN LATERAL unnest(territories.holders(a.cell, $2)) held (cell)
              JOIN territories.zone_cells b
                   ON b.computation = $1 AND b.cell = held.cell AND b.number <> a.number
                      AND (b.cell <> a.cell OR a.number < b.number)
         WHERE a.computation = $1
         GROUP BY 2, 3",
    )
    .bind(now.id)
    .bind(i32::from(now.largest))
    .bind(i32::from(now.smallest))
    .execute(tx.conn())
    .await?;
    sqlx::query("UPDATE territories.computations SET done = true WHERE id = $1")
        .bind(now.id)
        .execute(tx.conn())
        .await?;
    if current {
        // Nobody is there to settle what the new levels show: the smallest zone wins.
        let set: Uuid =
            sqlx::query_scalar("SELECT set_id FROM territories.zone_files WHERE id = $1")
                .bind(file)
                .fetch_one(tx.conn())
                .await?;
        let zones: Vec<(i32, i64)> = sqlx::query_as(
            "SELECT z.number, s.cells FROM territories.zones z
                  JOIN territories.zone_sizes s ON s.computation = $2 AND s.number = z.number
             WHERE z.set_id = $1",
        )
        .bind(set)
        .bind(now.id)
        .fetch_all(tx.conn())
        .await?;
        let zones = zones.into_iter().map(|(number, cells)| Candidate {
            number,
            code: Some(number.to_string()),
            has_surface: true,
            cells,
        });
        let zones: Vec<_> = zones.collect();
        let overlaps = overlaps(tx, now.id).await?;
        let winners = winners(tx, file).await?;
        let settled = sorted(&zones, &overlaps, &winners, true).settled;
        activate(tx, file, now, set, &settled).await?;
    } else {
        forget_others(tx, file, now.id).await?;
    }
    Ok(())
}

pub async fn overlaps(tx: &mut TenantTx, id: i64) -> Result<Vec<Overlap>> {
    let all = sqlx::query_as(
        "SELECT first, second, cells FROM territories.overlaps
         WHERE computation = $1 ORDER BY cells DESC, first, second",
    )
    .bind(id)
    .fetch_all(tx.conn())
    .await?;
    Ok(all)
}

pub async fn winners(tx: &mut TenantTx, file: Uuid) -> Result<Vec<(i32, i32)>> {
    let Json(winners) =
        sqlx::query_scalar("SELECT winners FROM territories.zone_files WHERE id = $1")
            .bind(file)
            .fetch_one(tx.conn())
            .await?;
    Ok(winners)
}

async fn forget_others(tx: &mut TenantTx, file: Uuid, id: i64) -> Result<()> {
    sqlx::query("DELETE FROM territories.computations WHERE file_id = $1 AND id <> $2")
        .bind(file)
        .bind(id)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// From now on, the zones of the set are where this says. Each cell is then in a single one.
pub async fn activate(
    tx: &mut TenantTx,
    file: Uuid,
    now: Computation,
    set: Uuid,
    settled: &[Settled],
) -> Result<()> {
    sqlx::query(
        "DELETE FROM territories.zone_cells c
         WHERE c.computation = $1 AND NOT EXISTS (
             SELECT FROM territories.zones z WHERE z.set_id = $2 AND z.number = c.number)",
    )
    .bind(now.id)
    .bind(set)
    .execute(tx.conn())
    .await?;
    if !settled.is_empty() {
        let wins: Vec<i32> = settled.iter().map(|one| one.wins).collect();
        let loses: Vec<i32> = settled.iter().map(|one| one.loses).collect();
        let cells: Vec<i64> = settled.iter().map(|one| one.cells).collect();
        // What the winner has inside a larger cell of the other wins by itself.
        sqlx::query(
            "DELETE FROM territories.zone_cells c USING unnest($2::int[], $3::int[]) pair (wins, loses)
             WHERE c.computation = $1 AND c.number = pair.loses AND EXISTS (
                 SELECT FROM unnest(territories.holders(c.cell, $4)) held (cell)
                      JOIN territories.zone_cells w
                        ON w.computation = $1 AND w.cell = held.cell AND w.number = pair.wins)",
        )
        .bind(now.id)
        .bind(&wins)
        .bind(&loses)
        .bind(i32::from(now.largest))
        .execute(tx.conn())
        .await?;
        sqlx::query(
            "UPDATE territories.zone_sizes s SET cells = greatest(0, s.cells - lost.cells)
             FROM (SELECT number, sum(cells)::bigint AS cells
                   FROM unnest($2::int[], $3::bigint[]) pair (number, cells) GROUP BY number) lost
             WHERE s.computation = $1 AND s.number = lost.number",
        )
        .bind(now.id)
        .bind(&loses)
        .bind(&cells)
        .execute(tx.conn())
        .await?;
    }
    sqlx::query("UPDATE territories.computations SET active = true WHERE id = $1")
        .bind(now.id)
        .execute(tx.conn())
        .await?;
    forget_others(tx, file, now.id).await
}

/// What is kept of each contour, by its number from 1 on.
pub async fn add(
    tx: &mut TenantTx,
    file: Uuid,
    first: usize,
    part: &[(serde_json::Map<String, serde_json::Value>, Kept)],
) -> Result<()> {
    let mut insert = sqlx::QueryBuilder::new(
        "INSERT INTO territories.contours (file_id, number, properties, contour, outline, mark,
                                           west, south, east, north, area) ",
    );
    insert.push_values(
        part.iter().enumerate(),
        |mut row, (rank, (properties, kept))| {
            let number = i32::try_from(first + rank).unwrap_or(i32::MAX);
            let side = |rank: usize| kept.around.map(|around| around[rank]);
            row.push_bind(file)
                .push_bind(number)
                .push_bind(Json(properties))
                .push_bind(&kept.contour)
                .push_bind(&kept.outline)
                .push_bind(&kept.mark)
                .push_bind(side(0))
                .push_bind(side(1))
                .push_bind(side(2))
                .push_bind(side(3))
                .push_bind(kept.area);
        },
    );
    insert.build().execute(tx.conn()).await?;
    Ok(())
}

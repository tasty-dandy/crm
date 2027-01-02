//! A file that comes in, from the screen or from a program: it is read once, outside of any
//! transaction, and its rows then wait in the database for [`crate::work`].

use axum::body::Body;
use axum::http::StatusCode;
use crm_kernel::{Context, Db, Error, Result, TenantTx, auth, events};
use crm_schemas::Table;
use futures_util::StreamExt;
use sqlx::types::Json;
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::RUN;
use crate::cell::Cell;
use crate::file::{self, MAX_BYTES, Row, Sheet, same};
use crate::model::Settings;
use crate::objects::{IMPORT_STARTED, IMPORT_UNDONE};
use crate::plan::Plan;
use crate::reason::Reason;
use crate::refusals::is_reasons;
use crate::runs::Run;
use crate::store::{self, Import};
use crate::work;

/// Files that are read at the same time: each one can take a lot of memory.
static READERS: Semaphore = Semaphore::const_new(2);

/// Rows written in one go.
const TOGETHER: usize = 2_000;

/// Bytes that a row takes once it is a record, with its history and its event, beside what its
/// cells have.
const ROW_BYTES: usize = 1_500;
/// How many times a cell is written: to wait, in the record, and in its history.
const COPIES: usize = 3;

const MAX_NAME: usize = 200;

/// For how long what the rows held is kept: to import a trial without sending its file again,
/// and to correct what was refused.
const KEEP_TRIAL: i32 = 7;
const KEEP_REFUSED: i32 = 90;

/// The whole file, within the limit.
async fn bytes(body: Body) -> Result<Vec<u8>> {
    let mut parts = body.into_data_stream();
    let mut bytes = Vec::new();
    while let Some(part) = parts.next().await {
        let part = part.map_err(|error| Error::BadRequest {
            status: StatusCode::BAD_REQUEST,
            detail: error.to_string(),
        })?;
        if bytes.len() + part.len() > MAX_BYTES {
            let megabytes = MAX_BYTES >> 20;
            return Err(Error::invalid(Reason::FileTooBig { megabytes }).on("file"));
        }
        bytes.extend_from_slice(&part);
    }
    Ok(bytes)
}

pub async fn read(body: Body, sheet: Option<String>) -> Result<Sheet> {
    // First: who sends slowly keeps nobody waiting.
    let bytes = bytes(body).await?;
    let turn = READERS.acquire().await.map_err(|_| Error::Unavailable)?;
    let read = tokio::task::spawn_blocking(move || file::read(&bytes, sheet.as_deref())).await;
    drop(turn);
    read.map_err(|error| Error::Internal(error.to_string()))?
}

/// What is known of a file before its rows are saved.
struct Ready {
    settings: Settings,
    sheet: Sheet,
    ignored: Vec<String>,
}

/// The columns that an import does not know. Refuses a file without those that it expects.
fn ignored(settings: &Settings, headers: &[String]) -> Result<Vec<String>> {
    let there: Vec<String> = headers.iter().map(|name| same(name)).collect();
    let used = settings.columns.iter().filter(|one| one.field.is_some());
    let missing = used.filter(|column| !there.contains(&same(&column.name)));
    let columns: Vec<String> = missing.map(|column| column.name.clone()).collect();
    if !columns.is_empty() {
        return Err(Error::invalid(Reason::ColumnsMissing { columns }).on("file"));
    }
    let known: Vec<String> = settings.columns.iter().map(|one| same(&one.name)).collect();
    let ignored = headers.iter().filter(|name| {
        // The one that the file of the refused rows adds says nothing new.
        !known.contains(&same(name)) && !is_reasons(name)
    });
    Ok(ignored.cloned().collect())
}

fn prepare(settings: Settings, sheet: Sheet) -> Result<Ready> {
    Ok(Ready {
        ignored: ignored(&settings, &sheet.headers)?,
        settings,
        sheet,
    })
}

async fn check_space(db: &Db, ctx: &Context, rows: &[Row]) -> Result<()> {
    let Some(left) = auth::space_left(db, ctx).await? else {
        return Ok(());
    };
    let cells = rows.iter().flat_map(|row| &row.cells);
    let weight: usize = cells.map(|cell| cell.weight()).sum();
    let needed = weight * COPIES + rows.len() * ROW_BYTES;
    match i64::try_from(needed).unwrap_or(i64::MAX) > left {
        true => Err(Error::conflict(Reason::NoSpaceForFile)),
        false => Ok(()),
    }
}

/// Whether someone is there to say what becomes of the rows that look like records: no
/// program does.
fn asks(ctx: &Context) -> bool {
    ctx.user_id().is_some() && !ctx.is_program()
}

/// Starts a run with the file that someone sends. Gives its id.
pub async fn receive(
    db: &Db,
    tables: &'static [Table],
    ctx: &Context,
    key: &str,
    (name, trial): (String, bool),
    body: Body,
) -> Result<Uuid> {
    // What would refuse it whatever the file is told first.
    let mut tx = db.begin(ctx, RUN).await?;
    let import = store::with_key(&mut tx, key).await?;
    check_ready(&mut tx, tables, &import).await?;
    if !trial {
        check_free(&mut tx, &import, None).await?;
    }
    drop(tx);
    let settings = import.settings();
    let sheet = read(body, settings.sheet.clone()).await?;
    let Ready {
        settings,
        sheet,
        ignored,
    } = prepare(settings, sheet)?;
    check_space(db, ctx, &sheet.rows).await?;

    let mut tx = db.begin(ctx, RUN).await?;
    let now = store::lock(&mut tx, import.id).await?;
    if now.version != import.version {
        return Err(Error::conflict(Reason::ImportChanged));
    }
    let id = Uuid::now_v7();
    let name: String = name.trim().chars().take(MAX_NAME).collect();
    sqlx::query(
        "INSERT INTO imports.runs (id, import_id, trial, state, file, headers, ignored, settings,
             version, total, actor, connection, keep_until, asks)
         VALUES ($1, $2, $3, 'running', $4, $5, $6, $7, $8, $9, $10, $11,
                 now() + make_interval(days => $12), $13)",
    )
    .bind(id)
    .bind(import.id)
    .bind(trial)
    .bind(name)
    .bind(&sheet.headers)
    .bind(ignored)
    .bind(Json(settings))
    .bind(import.version)
    .bind(i32::try_from(sheet.rows.len()).unwrap_or(i32::MAX))
    .bind(ctx.actor())
    .bind(ctx.connection())
    .bind(if trial { KEEP_TRIAL } else { KEEP_REFUSED })
    .bind(asks(ctx))
    .execute(tx.conn())
    .await?;
    for rows in sheet.rows.chunks(TOGETHER) {
        let numbers: Vec<i32> = rows.iter().map(|row| row.number).collect();
        let cells = rows.iter().map(|row| serde_json::to_string(&row.cells));
        let cells: Vec<String> = cells.collect::<std::result::Result<_, _>>()?;
        sqlx::query(
            "INSERT INTO imports.rows (run_id, number, cells)
             SELECT $1, number, cells::jsonb FROM unnest($2::int[], $3::text[]) r (number, cells)",
        )
        .bind(id)
        .bind(numbers)
        .bind(cells)
        .execute(tx.conn())
        .await?;
    }
    match trial {
        // Theirs from before says nothing any more.
        true => {
            sqlx::query(
                "DELETE FROM imports.runs
                 WHERE import_id = $1 AND trial AND actor = $2 AND id <> $3
                     AND connection IS NOT DISTINCT FROM $4",
            )
            .bind(import.id)
            .bind(ctx.actor())
            .bind(id)
            .bind(ctx.connection())
            .execute(tx.conn())
            .await?;
        }
        false => start(&mut tx, &now, id).await?,
    }
    tx.commit().await?;
    Ok(id)
}

/// Refuses an import whose object or fields are not there any more, before its file is read.
pub async fn check_ready(
    tx: &mut TenantTx,
    tables: &'static [Table],
    import: &Import,
) -> Result<()> {
    if import.archived {
        return Err(Error::conflict(Reason::ImportArchived));
    }
    let settings = import.settings();
    let headers: Vec<String> = settings
        .columns
        .iter()
        .map(|one| one.name.clone())
        .collect();
    Plan::of(tx, tables, &import.object, &settings, &headers).await?;
    Ok(())
}

/// One file at a time for an import: the order of two of them says which one is the last.
pub async fn check_free(tx: &mut TenantTx, import: &Import, run: Option<Uuid>) -> Result<()> {
    let busy: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM imports.runs
                        WHERE import_id = $1 AND id IS DISTINCT FROM $2 AND NOT trial
                            AND (state IN ('running', 'undoing') OR retrying))",
    )
    .bind(import.id)
    .bind(run)
    .fetch_one(tx.conn())
    .await?;
    match busy {
        true => Err(Error::conflict(Reason::ImportRunning)),
        false => Ok(()),
    }
}

/// Its rows are going to be written: what was needed to undo the run before goes away.
async fn start(tx: &mut TenantTx, import: &Import, run: Uuid) -> Result<()> {
    check_free(tx, import, Some(run)).await?;
    sqlx::query(
        "DELETE FROM imports.rows r USING imports.runs u
         WHERE r.run_id = u.id AND u.import_id = $1 AND NOT u.trial AND u.id <> $2
             AND r.state IN ('created', 'updated', 'unchanged')",
    )
    .bind(import.id)
    .bind(run)
    .execute(tx.conn())
    .await?;
    sqlx::query("UPDATE imports.imports SET last_run = $2 WHERE id = $1")
        .bind(import.id)
        .bind(run)
        .execute(tx.conn())
        .await?;
    events::record(tx, IMPORT_STARTED, import.id).await?;
    let cause = events::recorded(tx, import.id).await?;
    sqlx::query("UPDATE imports.runs SET cause = $2 WHERE id = $1")
        .bind(run)
        .bind(cause)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Imports the rows of a trial, without sending the file again.
pub async fn import_trial(
    tx: &mut TenantTx,
    tables: &'static [Table],
    ctx: &Context,
    (import, run): (Uuid, Uuid),
) -> Result<()> {
    let import = store::lock(tx, import).await?;
    check_ready(tx, tables, &import).await?;
    let changed = sqlx::query(
        "UPDATE imports.runs SET trial = false, state = 'running', created = 0, updated = 0,
             unchanged = 0, refused = 0, alike = 0, abandoned = 0, asks = $6, actor = $3,
             connection = $4, at = now(), ended_at = NULL, worked_at = now(),
             keep_until = now() + make_interval(days => $5)
         WHERE id = $1 AND trial AND state = 'done' AND version = $2",
    )
    .bind(run)
    .bind(import.version)
    .bind(ctx.actor())
    .bind(ctx.connection())
    .bind(KEEP_REFUSED)
    .bind(asks(ctx))
    .execute(tx.conn())
    .await?;
    if changed.rows_affected() == 0 {
        return Err(Error::conflict(Reason::ImportChanged));
    }
    wait_again(tx, run).await?;
    start(tx, &import, run).await
}

/// Tries the rows of a trial again with the import as it is now, without sending the file
/// again. They are kept until the same day.
pub async fn try_again(tx: &mut TenantTx, tables: &'static [Table], run: &Run) -> Result<()> {
    let import = store::lock(tx, run.import_id).await?;
    check_ready(tx, tables, &import).await?;
    let settings = import.settings();
    let changed = sqlx::query(
        "UPDATE imports.runs SET state = 'running', created = 0, updated = 0, unchanged = 0,
             refused = 0, alike = 0, abandoned = 0, stopped = NULL, ended_at = NULL,
             at = now(), worked_at = now(), settings = $2, version = $3, ignored = $4
         WHERE id = $1 AND trial",
    )
    .bind(run.id)
    .bind(Json(&settings))
    .bind(import.version)
    .bind(ignored(&settings, &run.headers)?)
    .execute(tx.conn())
    .await?;
    if changed.rows_affected() == 0 {
        return Err(Error::conflict(Reason::AlreadyImported));
    }
    wait_again(tx, run.id).await
}

/// All the rows of a trial are to be done again, but for those whose content was taken away
/// with what the CRM had of someone: nothing is left of them to import. What was said of those
/// that look like records stays.
async fn wait_again(tx: &mut TenantTx, run: Uuid) -> Result<()> {
    work::empty_keys(tx, run).await?;
    sqlx::query(
        "UPDATE imports.rows SET record_id = NULL, before = NULL, after = NULL, last_event = NULL,
             waits = NULL, parts = NULL,
             state = CASE WHEN cells IS NULL THEN 'refused' WHEN choice = 'skip' THEN 'abandoned'
                 ELSE 'waiting' END,
             problems = CASE WHEN cells IS NULL OR choice = 'skip' THEN COALESCE(problems, '[]') END
         WHERE run_id = $1",
    )
    .bind(run)
    .execute(tx.conn())
    .await?;
    sqlx::query(
        "UPDATE imports.runs SET (refused, abandoned) = (
             SELECT count(*) FILTER (WHERE state = 'refused'),
                 count(*) FILTER (WHERE state = 'abandoned')
             FROM imports.rows WHERE run_id = $1)
         WHERE id = $1",
    )
    .bind(run)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// What the file of a trial had, without sending it again.
pub async fn read_again(tx: &mut TenantTx, run: &Run) -> Result<Sheet> {
    let _turn = READERS.acquire().await.map_err(|_| Error::Unavailable)?;
    let rows: Vec<(i32, Json<Vec<Cell>>)> = sqlx::query_as(
        "SELECT number, cells FROM imports.rows
         WHERE run_id = $1 AND cells IS NOT NULL ORDER BY number",
    )
    .bind(run.id)
    .fetch_all(tx.conn())
    .await?;
    let rows = rows
        .into_iter()
        .map(|(number, Json(cells))| Row { number, cells });
    let name = run.settings.sheet.clone();
    Ok(Sheet {
        sheets: name.iter().cloned().collect(),
        name,
        headers: run.headers.clone(),
        rows: rows.collect(),
    })
}

/// Starts to undo the last run.
pub async fn undo(tx: &mut TenantTx, ctx: &Context, (import, run): (Uuid, Uuid)) -> Result<()> {
    store::lock(tx, import).await?;
    sqlx::query("UPDATE imports.imports SET undone_at = now() WHERE id = $1")
        .bind(import)
        .execute(tx.conn())
        .await?;
    events::record(tx, IMPORT_UNDONE, import).await?;
    let cause = events::recorded(tx, import).await?;
    sqlx::query(
        "UPDATE imports.runs SET state = 'undoing', stopped = NULL, undone_by = $2,
             undone_with = $3, undone_cause = $4, worked_at = now()
         WHERE id = $1",
    )
    .bind(run)
    .bind(ctx.actor())
    .bind(ctx.connection())
    .bind(cause)
    .execute(tx.conn())
    .await?;
    Ok(())
}

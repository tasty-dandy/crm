//! What programs send and read, under `/api/v1/imports`. The screen sends its files there too.
//! Nothing is ever taken out of these answers.

use std::collections::{BTreeMap, HashMap};

use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Error, Result, culture};
use crm_schemas::Table;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

use crate::cell::Cell;
use crate::model::Object;
use crate::preview::{self, Preview, Tested};
use crate::refusals::{Asked, Refused, Sight};
use crate::runs::{self, Run, State as RunState};
use crate::settling::Settling;
use crate::store::Import;
use crate::{RUN, alike, receive, routes, settling, store};

/// Of a page of refused rows.
pub const MOST: i64 = 500;

pub type Tables = Extension<&'static [Table]>;

pub fn routes(tables: &'static [Table]) -> Router<Db> {
    Router::new()
        .route("/imports/{import}", post(send))
        .route("/imports/{import}/runs/{run}", get(follow))
        .route("/imports/{import}/runs/{run}/rows", get(tried))
        .route("/imports/{import}/runs/{run}/similar", get(similar))
        .route("/imports/{import}/runs/{run}/refusals", get(refused))
        .route("/imports/{import}/runs/{run}/refusals/file", get(file))
        .layer(Extension(tables))
}

#[derive(Debug, Deserialize)]
pub struct Sending {
    /// Name of the file, for people.
    #[serde(default)]
    file: String,
    /// Nothing is saved: the answers say what would happen.
    #[serde(default)]
    trial: bool,
}

/// A file that was sent, and how far it is.
#[derive(Debug, Serialize, JsonSchema, TS)]
#[schemars(rename = "ImportRun")]
#[ts(export, rename = "ImportFollowed")]
pub struct Followed {
    /// The number to follow it with.
    pub id: Uuid,
    /// The `name` of the import, as in its address.
    pub import: String,
    /// Nothing is saved: the counts say what would happen.
    pub trial: bool,
    /// `running` and `undoing` are not over yet.
    pub state: RunState,
    /// Why it stopped before the end, or nothing. The records written before stay.
    #[ts(type = "{ reason: string } | null")]
    pub stopped: Option<Map<String, Value>>,
    pub file: String,
    /// Rows of the file, without the titles.
    pub rows: i32,
    pub created: i32,
    pub updated: i32,
    /// Already as the file says, or left as they were on purpose.
    pub unchanged: i32,
    /// Those that wait for someone to correct them, or to give them up.
    pub refused: i32,
    /// Set aside because they look like records of the CRM, or like another row: a person has to
    /// say whether they are the same ones. Always 0 for a file that a program sends: its rows
    /// are written, and `similar` counts them.
    pub alike: i32,
    /// Written although they look like records, or like another row: see `similar`, beside this
    /// address. Only those that the owner of the key sees.
    pub similar: i32,
    /// Refused, then given up, or left out on purpose.
    pub abandoned: i32,
    /// Columns of the file that the import does not know: they were left out.
    pub ignored_columns: Vec<String>,
    pub at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
}

/// The rows that a trial went through, until now.
#[derive(Debug, Serialize, JsonSchema)]
pub struct TriedRows {
    pub total: i32,
    pub rows: Vec<Tested>,
}

/// The rows that look like records, or like a row before them, for a duplicate rule that is not
/// sure. Nothing is refused for that.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SimilarRows {
    pub total: i32,
    pub rows: Vec<SimilarRow>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SimilarRow {
    /// As the spreadsheet counts them: the titles are in the row 1.
    pub number: i32,
    /// It waits for a person, and nothing is written. Otherwise it was written, or would be.
    pub set_aside: bool,
    /// The record that it made or changed. Nothing for a trial.
    pub record: Option<ToldRecord>,
    /// The records that it looks like, the nearest first: five at most, and only those that the
    /// owner of the key sees.
    pub similar: Vec<SimilarRecord>,
    /// The first row of the file that it looks like.
    pub similar_row: Option<i32>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "SimilarRowRecord")]
pub struct SimilarRecord {
    pub id: Uuid,
    pub name: String,
    pub archived: bool,
}

#[derive(Debug, Serialize, JsonSchema, TS)]
#[schemars(rename = "RefusedRows")]
#[ts(export, rename = "ImportRefusals")]
pub struct Refusals {
    pub total: i32,
    pub rows: Vec<RefusedRow>,
}

#[derive(Debug, Serialize, JsonSchema, TS)]
#[ts(export, rename = "ImportRefusedRow")]
pub struct RefusedRow {
    /// As the spreadsheet counts them: the titles are in the row 1.
    pub number: i32,
    /// All that is wrong with it.
    pub problems: Vec<Told>,
    /// What it has, by title: texts, numbers and booleans, and `2026-01-31` for a day. Nothing
    /// once it is no longer kept, and never a link to records that the owner of the key does not
    /// see. A masked value only tells its last characters, as in the records.
    pub cells: BTreeMap<String, Value>,
}

#[derive(Debug, Serialize, JsonSchema, TS)]
#[schemars(rename = "RowProblem")]
#[ts(export, rename = "ImportProblem")]
pub struct Told {
    /// Title of the column, if it is about one.
    pub column: Option<String>,
    /// A code that never changes, such as `not_a_date`.
    pub reason: String,
    /// For people, in the language that was asked for.
    pub text: String,
    /// The records that it is about, such as the one that already has the same value. Only
    /// those that the owner of the key sees.
    pub records: Vec<ToldRecord>,
}

#[derive(Debug, Serialize, JsonSchema, TS)]
#[schemars(rename = "RowProblemRecord")]
#[ts(export, rename = "ImportProblemRecord")]
pub struct ToldRecord {
    pub id: Uuid,
    pub name: String,
}

impl Followed {
    /// `similar`: how many were written although they look like others.
    fn of(import: String, run: Run, similar: i32) -> Self {
        Self {
            id: run.id,
            import,
            trial: run.trial,
            state: run.state,
            stopped: run.stopped,
            file: run.file,
            rows: run.total,
            created: run.created,
            updated: run.updated,
            unchanged: run.unchanged,
            refused: run.refused,
            alike: run.alike,
            similar,
            abandoned: run.abandoned,
            ignored_columns: run.ignored,
            at: run.at,
            ended_at: run.ended_at,
        }
    }
}

impl RefusedRow {
    /// `sight`: what whoever asks does not see of it. `seen`: names of its records.
    pub fn of(
        row: Refused,
        headers: &[String],
        language: culture::Language,
        sight: &Sight,
        seen: &HashMap<Uuid, String>,
    ) -> Self {
        let problems = row.problems.iter().map(|problem| Told {
            column: problem.column.clone(),
            reason: problem.reason().to_owned(),
            text: problem.text(language),
            records: problem
                .records()
                .filter_map(|(_, id)| {
                    let name = seen.get(&id)?.clone();
                    Some(ToldRecord { id, name })
                })
                .collect(),
        });
        Self {
            number: row.number,
            problems: problems.collect(),
            cells: match row.cells {
                Some(cells) => headers
                    .iter()
                    .cloned()
                    .zip(cells.iter().map(plain))
                    .enumerate()
                    .filter(|(at, _)| !sight.hides(*at))
                    .map(|(_, cell)| cell)
                    .collect(),
                None => BTreeMap::new(),
            },
        }
    }
}

fn plain(cell: &Cell) -> Value {
    match cell {
        Cell::Empty => Value::Null,
        Cell::Number(number) => (*number).into(),
        Cell::Boolean(value) => (*value).into(),
        _ => cell.told().into(),
    }
}

async fn send(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(key): Path<String>,
    Query(Sending { file, trial }): Query<Sending>,
    body: Body,
) -> Result<(StatusCode, Json<Followed>)> {
    let id = receive::receive(&db, tables, &ctx, &key, (file, trial), body).await?;
    let mut tx = db.begin(&ctx, RUN).await?;
    let run = runs::find(&mut tx, id).await?;
    Ok((StatusCode::ACCEPTED, Json(Followed::of(key, run, 0))))
}

#[derive(Deserialize)]
pub struct Page {
    limit: Option<i64>,
    offset: Option<i64>,
}

impl Page {
    pub fn part(&self) -> (i64, i64) {
        let limit = self.limit.unwrap_or(50).clamp(1, MOST);
        (limit, self.offset.unwrap_or(0).max(0))
    }
}

/// The run of this import, for someone who can write in its object.
async fn run_of(
    tx: &mut crm_kernel::TenantTx,
    tables: &'static [Table],
    key: &str,
    run: Uuid,
) -> Result<(Run, Import, Option<Object>)> {
    let import = store::with_key(tx, key).await?;
    let object = routes::check_seen(tx, tables, &import).await?;
    let run = runs::find(tx, run).await?;
    match run.import_id == import.id {
        true => Ok((run, import, object)),
        false => Err(Error::NotFound),
    }
}

async fn follow(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path((key, run)): Path<(String, Uuid)>,
) -> Result<Json<Followed>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let found = run_of(&mut tx, tables, &key, run).await?;
    let (_, _, similar) = Settling::of(tables, &found).count_alike(&mut tx).await?;
    Ok(Json(Followed::of(key, found.0, similar)))
}

async fn similar(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path((key, run)): Path<(String, Uuid)>,
    Query(page): Query<Page>,
) -> Result<Json<SimilarRows>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let found = run_of(&mut tx, tables, &key, run).await?;
    let settling = Settling::of(tables, &found);
    let all = alike::Asked::default();
    let alike::Page { total, rows } = settling.alike_page(&mut tx, &all, page.part()).await?;
    let rows = rows.into_iter().map(|row| SimilarRow {
        number: row.number,
        set_aside: row.aside,
        record: row.record.map(|one| ToldRecord {
            id: one.id,
            name: one.name,
        }),
        similar: row
            .records
            .into_iter()
            .map(|one| SimilarRecord {
                id: one.id,
                name: one.name,
                archived: one.archived,
            })
            .collect(),
        similar_row: row.row,
    });
    Ok(Json(SimilarRows {
        total,
        rows: rows.collect(),
    }))
}

async fn tried(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path((key, run)): Path<(String, Uuid)>,
    Query(page): Query<Page>,
) -> Result<Json<TriedRows>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let (run, import, object) = run_of(&mut tx, tables, &key, run).await?;
    let sight = settling::sight(&mut tx, &run, &import, object.as_ref()).await?;
    let preview = Preview::of(&run, object.as_ref(), &sight)?;
    let (total, mut rows) = preview
        .page(&mut tx, &preview::Asked::default(), true, page.part())
        .await?;
    for field in rows.iter_mut().flat_map(|row| &mut row.fields) {
        // For people: a program reads names that never change.
        (field.labels, field.words) = (None, None);
    }
    Ok(Json(TriedRows { total, rows }))
}

async fn refused(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    headers: HeaderMap,
    Path((key, run)): Path<(String, Uuid)>,
    Query(page): Query<Page>,
) -> Result<Json<Refusals>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let found = run_of(&mut tx, tables, &key, run).await?;
    let all = Asked::default();
    let refusals = routes::refusals_of(&mut tx, &ctx, &headers, &found, &all, page.part());
    Ok(Json(refusals.await?))
}

async fn file(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    headers: HeaderMap,
    Path((key, run)): Path<(String, Uuid)>,
) -> Result<Response> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let found = run_of(&mut tx, tables, &key, run).await?;
    routes::refusals_file(tx, &ctx, &headers, found).await
}

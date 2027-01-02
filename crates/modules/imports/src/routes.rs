//! What the screens call, under `/api/imports`.

use axum::body::Body;
use axum::extract::State;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, TimeDelta, Utc};
use crm_kernel::actions::Action;
use crm_kernel::culture::{self, Names};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Error, Result, TenantTx};
use crm_schemas::Table;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

use crate::alike::{self, Choosing, ChoosingAll};
use crate::model::{Object, Settings};
use crate::presets::{self, Offered};
use crate::preview::{self, Change, Preview, Tested};
use crate::published::{Page, Refusals, RefusedRow, Tables};
use crate::reading::{self, Fillable, Reading};
use crate::refusals::{self, Asked, Group};
use crate::runs::{self, Detail, Left, Run, Start, State as RunState, Undoing};
use crate::settling::{self, Correction, Lesson, Opened, Retry, Settled, Settling};
use crate::store::{self, Import, ImportInput};
use crate::{RUN, receive};

const SHEET: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
/// Runs that the page of an import shows.
const MOST_RUNS: i64 = 50;

const CREATE: Names = Names::new(
    "Nouvel import",
    "New import",
    "Nueva importación",
    "Neuer Import",
    "Nuova importazione",
);
const AGAIN: Names = Names::new(
    "Relancer avec un fichier",
    "Run again with a file",
    "Volver a lanzar con un archivo",
    "Mit einer Datei erneut starten",
    "Rilancia con un file",
);
const EDIT: Names = Names::new("Régler", "Set up", "Configurar", "Einrichten", "Configura");
const REMOVE: Names = Names::new("Retirer", "Remove", "Retirar", "Entfernen", "Rimuovi");

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ImportAction {
    Create,
    Run,
    Edit,
    Remove,
}

pub fn routes(tables: &'static [Table]) -> Router<Db> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/objects", get(objects))
        .route("/read", post(read))
        .route("/{id}", get(one).put(update).delete(remove))
        .route("/runs/{run}", get(run))
        .route("/runs/{run}/file", get(reading_again))
        .route("/runs/{run}/again", post(again))
        .route("/runs/{run}/preview", get(preview))
        .route("/runs/{run}/preview/changes", get(changes))
        .route("/runs/{run}/preview/rows/{number}", get(tried))
        .route("/runs/{run}/refusals", get(refused))
        .route("/runs/{run}/refusals/file", get(file))
        .route("/runs/{run}/refusals/groups", get(groups))
        .route("/runs/{run}/refusals/words", post(learn))
        .route("/runs/{run}/refusals/retry", post(retry))
        .route("/runs/{run}/refusals/rows/{number}", get(row).put(correct))
        .route("/runs/{run}/refusals/rows/{number}/abandon", post(abandon))
        .route("/runs/{run}/alike", get(alike_rows).post(choose_all))
        .route(
            "/runs/{run}/alike/rows/{number}",
            get(alike_row).put(choose),
        )
        .route("/runs/{run}/import", post(import))
        .route("/runs/{run}/undo", get(undoing).post(undo))
        .layer(Extension(tables))
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct Imports {
    create: Action<ImportAction>,
    imports: Vec<ImportSummary>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct ImportSummary {
    id: Uuid,
    /// The end of the address that files are sent to. Never changes.
    key: String,
    name: String,
    /// Name of the type of record that it fills.
    object: String,
    /// `None` when it is not there any more.
    plurals: Option<Names>,
    last: Option<Run>,
    /// Why it cannot run as it is, as in a refusal.
    #[ts(type = "{ reason: string } | null")]
    trouble: Option<Map<String, Value>>,
    /// In the order shown.
    actions: Vec<Action<ImportAction>>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct ImportDetail {
    #[serde(flatten)]
    summary: ImportSummary,
    settings: Settings,
    /// The preset of its settings, whether or not the person can choose it. `None` when there
    /// is none, or once it is not there any more.
    preset: Option<Offered>,
    version: i32,
    /// The last ones first.
    runs: Vec<Detail>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct ImportRunPage {
    #[serde(flatten)]
    detail: Detail,
    import_name: String,
    import_key: String,
    /// What has the properties of its records, or nothing once it is not there any more.
    target: Option<&'static str>,
    /// Its records are people: nobody recognises someone who was anonymised.
    people: bool,
    /// Name of the type of record that it fills.
    object: String,
    /// When a more recent file came, if one did.
    newer: Option<DateTime<Utc>>,
    /// Until when what its refused rows hold is kept.
    kept_until: Option<DateTime<Utc>>,
    /// Its rows that look like records.
    alike_rows: alike::Counts,
    /// Of a trial: how many of its records changed since.
    changed_since: i32,
    /// Of a trial: what its records would start.
    starts: Vec<Start>,
    /// Records that an undoing left.
    left: Vec<Left>,
}

/// The file of a trial, as if it were dropped again.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportFileAgain")]
struct FileAgain {
    #[serde(flatten)]
    detail: Detail,
    reading: Reading,
}

/// Whoever cannot write in the object does not know that it has imports: their rows say what
/// its records have.
async fn seen(
    tx: &mut TenantTx,
    tables: &'static [Table],
    import: &Import,
) -> Result<Option<Option<Object>>> {
    let object = Object::find(tx, tables, &import.object).await?;
    let hidden = object
        .as_ref()
        .is_some_and(|object| !tx.allows(object.write()));
    Ok((!hidden).then_some(object))
}

pub async fn check_seen(
    tx: &mut TenantTx,
    tables: &'static [Table],
    import: &Import,
) -> Result<Option<Object>> {
    seen(tx, tables, import).await?.ok_or(Error::NotFound)
}

async fn summary(
    tx: &mut TenantTx,
    tables: &'static [Table],
    import: Import,
    object: Option<&Object>,
    last: Option<Run>,
    busy: bool,
) -> Result<ImportSummary> {
    let trouble = match receive::check_ready(tx, tables, &import).await {
        Ok(()) => None,
        Err(error) if error.reason().is_some() => Some(error),
        Err(error) => return Err(error),
    };
    let running = busy.then(|| Error::conflict(crate::Reason::ImportRunning));
    let gone = object.is_none();
    let gone = gone.then(|| Error::conflict(crate::Reason::ObjectGone));
    Ok(ImportSummary {
        id: import.id,
        key: import.key,
        name: import.name,
        object: import.object,
        plurals: object.map(|object| object.table().names),
        last,
        actions: vec![
            Action::new(
                ImportAction::Run,
                AGAIN,
                trouble.as_ref().or(running.as_ref()),
            ),
            Action::new(ImportAction::Edit, EDIT, gone.as_ref()),
            Action::new(ImportAction::Remove, REMOVE, running.as_ref()),
        ],
        trouble: trouble.map(|error| error.told()),
    })
}

async fn list(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
) -> Result<Json<Imports>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let all = store::all(&mut tx).await?;
    let mut last = runs::last(&mut tx, &all).await?;
    let busy = runs::busy(&mut tx).await?;
    let mut imports = Vec::new();
    for import in all {
        let Some(object) = seen(&mut tx, tables, &import).await? else {
            continue;
        };
        let run = last.iter().position(|run| run.import_id == import.id);
        let run = run.map(|at| last.swap_remove(at));
        let busy = busy.contains(&import.id);
        imports.push(summary(&mut tx, tables, import, object.as_ref(), run, busy).await?);
    }
    let writes = Object::all(&mut tx).await?;
    let off = writes
        .is_empty()
        .then(|| Error::conflict(crate::Reason::NothingToFill));
    Ok(Json(Imports {
        create: Action::new(ImportAction::Create, CREATE, off.as_ref()),
        imports,
    }))
}

async fn objects(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
) -> Result<Json<Vec<Fillable>>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    Ok(Json(reading::objects(&mut tx, tables).await?))
}

#[derive(Deserialize)]
struct ToRead {
    object: String,
    sheet: Option<String>,
    /// The one that is being changed.
    import: Option<Uuid>,
}

/// What a file has. Nothing is saved.
async fn read(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Query(asked): Query<ToRead>,
    body: Body,
) -> Result<Json<Reading>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    store::object(&mut tx, tables, &asked.object).await?;
    let settings = match asked.import {
        Some(id) => Some(store::find(&mut tx, id).await?.settings()),
        None => None,
    };
    drop(tx);
    let kept = settings
        .as_ref()
        .and_then(|settings| settings.sheet.clone());
    let sheet = receive::read(body, asked.sheet.or(kept)).await?;
    let mut tx = db.begin(&ctx, RUN).await?;
    let object = store::object(&mut tx, tables, &asked.object).await?;
    Ok(Json(
        reading::told(&mut tx, &object, settings.as_ref(), None, sheet).await?,
    ))
}

async fn detail(tx: &mut TenantTx, tables: &'static [Table], id: Uuid) -> Result<ImportDetail> {
    let import = store::find(tx, id).await?;
    if import.archived {
        return Err(Error::NotFound);
    }
    let object = check_seen(tx, tables, &import).await?;
    let all = runs::of_import(tx, id, MOST_RUNS).await?;
    let last = all.iter().find(|run| import.last_run == Some(run.id));
    let (settings, version) = (import.settings(), import.version);
    let preset = match &object {
        Some(object) => presets::told(tx, object, &settings).await?,
        None => None,
    };
    let busy = all.iter().any(Run::is_underway);
    let runs = all
        .iter()
        .map(|run| run.clone().detail(&import, object.as_ref(), tx, busy))
        .collect();
    Ok(ImportDetail {
        summary: summary(tx, tables, import, object.as_ref(), last.cloned(), busy).await?,
        settings,
        preset,
        version,
        runs,
    })
}

async fn one(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<ImportDetail>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    Ok(Json(detail(&mut tx, tables, id).await?))
}

async fn create(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Json(input): Json<ImportInput>,
) -> Result<(StatusCode, Json<ImportDetail>)> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let id = store::create(&mut tx, tables, input).await?;
    let created = detail(&mut tx, tables, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn update(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<ImportInput>,
) -> Result<Json<ImportDetail>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    store::update(&mut tx, tables, id, input).await?;
    let saved = detail(&mut tx, tables, id).await?;
    tx.commit().await?;
    Ok(Json(saved))
}

async fn remove(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let import = store::lock(&mut tx, id).await?;
    check_seen(&mut tx, tables, &import).await?;
    receive::check_free(&mut tx, &import, None).await?;
    store::archive(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// With its import and its object.
async fn found(tx: &mut TenantTx, tables: &'static [Table], id: Uuid) -> Result<Found> {
    let run = runs::find(tx, id).await?;
    let import = store::find(tx, run.import_id).await?;
    let object = check_seen(tx, tables, &import).await?;
    Ok((run, import, object))
}

async fn page(
    tx: &mut TenantTx,
    ctx: &Context,
    headers: &HeaderMap,
    tables: &'static [Table],
    id: Uuid,
) -> Result<ImportRunPage> {
    let (run, import, object) = found(tx, tables, id).await?;
    let starts = match &object {
        Some(object) if run.trial && run.state == RunState::Done => run.starts(tx, object).await?,
        _ => Vec::new(),
    };
    let changed_since = match run.trial && run.state == RunState::Done {
        true => preview::changed_since(tx, id).await?,
        false => 0,
    };
    let language = culture::asked(tx, ctx, headers).await?;
    let left = match run.kept {
        0 => Vec::new(),
        _ => runs::left(tx, run.id, object.as_ref(), language).await?,
    };
    let busy = receive::check_free(tx, &import, None).await.is_err();
    let last = import.last_run.filter(|last| *last != id && !run.trial);
    let newer = match last {
        Some(last) => Some(runs::find(tx, last).await?.at),
        None => None,
    };
    let days = TimeDelta::days(crm_webhooks::usual_days(tx).await?.into());
    let kept_until = run.keep_until.map(|until| until.min(run.at + days));
    let settling = Settling {
        tables,
        run: &run,
        import: &import,
        object: object.as_ref(),
    };
    let alike = settling.alike_counts(tx, busy).await?;
    let retry = match run.refused > 0 && !run.trial {
        true => {
            let trouble = settling.trouble(tx).await?;
            let off = run.off_retry(&import, busy, trouble);
            Some(run.retry(off.as_ref()))
        }
        false => None,
    };
    let mut detail = run.detail(&import, object.as_ref(), tx, busy);
    detail.actions.extend(retry);
    Ok(ImportRunPage {
        detail,
        import_name: import.name,
        import_key: import.key,
        target: object.as_ref().map(|object| object.table().target),
        people: object.as_ref().is_some_and(Object::is_people),
        object: import.object,
        newer,
        kept_until,
        alike_rows: alike,
        changed_since,
        starts,
        left,
    })
}

async fn run(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<ImportRunPage>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    Ok(Json(page(&mut tx, &ctx, &headers, tables, id).await?))
}

type Found = (Run, Import, Option<Object>);

pub async fn refusals_of(
    tx: &mut TenantTx,
    ctx: &Context,
    headers: &HeaderMap,
    (run, import, object): &Found,
    asked: &Asked,
    part: (i64, i64),
) -> Result<Refusals> {
    let language = culture::asked(tx, ctx, headers).await?;
    let sight = settling::sight(tx, run, import, object.as_ref()).await?;
    let mut rows = refusals::page(tx, run.id, asked, &sight, part).await?;
    let seen = sight.apply(tx, object.as_ref(), &mut rows).await?;
    let total = refusals::count(tx, run.id, asked, &sight).await?;
    let rows = rows.into_iter();
    Ok(Refusals {
        total: i32::try_from(total).unwrap_or(i32::MAX),
        rows: rows
            .map(|row| RefusedRow::of(row, &run.headers, language, &sight, &seen))
            .collect(),
    })
}

async fn refused(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Query(page): Query<Page>,
    Query(asked): Query<Asked>,
) -> Result<Json<Refusals>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let found = found(&mut tx, tables, id).await?;
    let refusals = refusals_of(&mut tx, &ctx, &headers, &found, &asked, page.part()).await?;
    Ok(Json(refusals))
}

/// Ends the transaction: making the file takes a while.
pub async fn refusals_file(
    mut tx: TenantTx,
    ctx: &Context,
    headers: &HeaderMap,
    (run, import, object): Found,
) -> Result<Response> {
    if let Some(refused) = run.off_download(object.as_ref()) {
        return Err(refused);
    }
    let language = culture::asked(&mut tx, ctx, headers).await?;
    let sight = settling::sight(&mut tx, &run, &import, object.as_ref()).await?;
    let all = Asked::default();
    let mut rows = refusals::page(&mut tx, run.id, &all, &sight, (i64::MAX, 0)).await?;
    sight.apply(&mut tx, object.as_ref(), &mut rows).await?;
    drop(tx);
    let file = tokio::task::spawn_blocking(move || refusals::file(&run.headers, &rows, language));
    let file = file
        .await
        .map_err(|error| Error::Internal(error.to_string()))??;
    Ok(([(CONTENT_TYPE, SHEET), (CACHE_CONTROL, "no-store")], file).into_response())
}

async fn file(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Response> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let found = found(&mut tx, tables, id).await?;
    refusals_file(tx, &ctx, &headers, found).await
}

/// What is wrong with the refused rows, once for all those that are wrong in the same way.
async fn groups(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Group>>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let (run, ..) = found(&mut tx, tables, id).await?;
    let language = culture::asked(&mut tx, &ctx, &headers).await?;
    Ok(Json(refusals::groups(&mut tx, run.id, language).await?))
}

async fn row(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    headers: HeaderMap,
    Path((id, number)): Path<(Uuid, i32)>,
) -> Result<Json<Opened>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let (run, import, object) = found(&mut tx, tables, id).await?;
    let language = culture::asked(&mut tx, &ctx, &headers).await?;
    let settling = Settling {
        tables,
        run: &run,
        import: &import,
        object: object.as_ref(),
    };
    Ok(Json(settling.open(&mut tx, number, language).await?))
}

/// The same run, whose import nobody else changes until the end of the transaction.
async fn locked(tx: &mut TenantTx, tables: &'static [Table], id: Uuid) -> Result<Found> {
    let (run, ..) = found(tx, tables, id).await?;
    store::lock(tx, run.import_id).await?;
    found(tx, tables, id).await
}

async fn correct(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path((id, number)): Path<(Uuid, i32)>,
    Json(correction): Json<Correction>,
) -> Result<Json<Settled>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let found = locked(&mut tx, tables, id).await?;
    let settling = Settling::of(tables, &found);
    let settled = settling.correct(&mut tx, number, correction).await?;
    tx.commit().await?;
    Ok(Json(settled))
}

async fn abandon(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path((id, number)): Path<(Uuid, i32)>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let found = locked(&mut tx, tables, id).await?;
    let settling = Settling::of(tables, &found);
    settling.abandon(&mut tx, &ctx, number).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What a word means, for the rows that wait because of it and for the next files.
async fn learn(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(lesson): Json<Lesson>,
) -> Result<Json<ImportRunPage>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let found = locked(&mut tx, tables, id).await?;
    let settling = Settling::of(tables, &found);
    settling.learn(&mut tx, &ctx, lesson).await?;
    let started = page(&mut tx, &ctx, &headers, tables, id).await?;
    tx.commit().await?;
    Ok(Json(started))
}

async fn retry(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(retry): Json<Retry>,
) -> Result<Json<ImportRunPage>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let found = locked(&mut tx, tables, id).await?;
    let settling = Settling::of(tables, &found);
    settling.retry(&mut tx, &ctx, retry).await?;
    let started = page(&mut tx, &ctx, &headers, tables, id).await?;
    tx.commit().await?;
    Ok(Json(started))
}

/// Rows that look like records, by pages.
async fn alike_rows(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(page): Query<Page>,
    Query(asked): Query<alike::Asked>,
) -> Result<Json<alike::Page>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let found = found(&mut tx, tables, id).await?;
    let settling = Settling::of(tables, &found);
    Ok(Json(
        settling.alike_page(&mut tx, &asked, page.part()).await?,
    ))
}

async fn alike_row(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    headers: HeaderMap,
    Path((id, number)): Path<(Uuid, i32)>,
) -> Result<Json<alike::Opened>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let found = found(&mut tx, tables, id).await?;
    let language = culture::asked(&mut tx, &ctx, &headers).await?;
    let settling = Settling::of(tables, &found);
    Ok(Json(settling.open_alike(&mut tx, number, language).await?))
}

/// What a row that looks like a record is.
async fn choose(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    headers: HeaderMap,
    Path((id, number)): Path<(Uuid, i32)>,
    Json(choosing): Json<Choosing>,
) -> Result<Json<Settled>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let found = locked(&mut tx, tables, id).await?;
    let language = culture::asked(&mut tx, &ctx, &headers).await?;
    let settling = Settling::of(tables, &found);
    let settled = settling
        .choose(&mut tx, &ctx, number, choosing, language)
        .await?;
    tx.commit().await?;
    Ok(Json(settled))
}

/// The same for all those that wait.
async fn choose_all(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(choosing): Json<ChoosingAll>,
) -> Result<Json<ImportRunPage>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let found = locked(&mut tx, tables, id).await?;
    let settling = Settling::of(tables, &found);
    settling.choose_all(&mut tx, &ctx, choosing).await?;
    let started = page(&mut tx, &ctx, &headers, tables, id).await?;
    tx.commit().await?;
    Ok(Json(started))
}

/// Some of the records as a trial would make them: those of the rows that it went through.
async fn preview(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(page): Query<Page>,
    Query(asked): Query<preview::Asked>,
) -> Result<Json<preview::Page>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let (run, import, object) = found(&mut tx, tables, id).await?;
    let sight = settling::sight(&mut tx, &run, &import, object.as_ref()).await?;
    let preview = Preview::of(&run, object.as_ref(), &sight)?;
    let (total, rows) = preview.page(&mut tx, &asked, false, page.part()).await?;
    let rows = rows.into_iter().map(|one| one.row).collect();
    Ok(Json(preview::Page { total, rows }))
}

/// The fields that it would change.
async fn changes(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Change>>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let (run, import, object) = found(&mut tx, tables, id).await?;
    let sight = settling::sight(&mut tx, &run, &import, object.as_ref()).await?;
    let preview = Preview::of(&run, object.as_ref(), &sight)?;
    Ok(Json(preview.changes(&mut tx).await?))
}

async fn tried(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path((id, number)): Path<(Uuid, i32)>,
) -> Result<Json<Tested>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let (run, import, object) = found(&mut tx, tables, id).await?;
    let sight = settling::sight(&mut tx, &run, &import, object.as_ref()).await?;
    let preview = Preview::of(&run, object.as_ref(), &sight)?;
    Ok(Json(preview.row(&mut tx, number).await?))
}

/// What the file of a trial has, for whoever settles its import again. Nothing is saved.
async fn reading_again(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<FileAgain>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let (run, import, object) = found(&mut tx, tables, id).await?;
    check_again(&run, &import, &ctx)?;
    let object = object.ok_or_else(|| Error::conflict(crate::Reason::ObjectGone))?;
    let sight = settling::sight(&mut tx, &run, &import, Some(&object)).await?;
    let sheet = receive::read_again(&mut tx, &run).await?;
    let settings = import.settings();
    let reading = reading::told(&mut tx, &object, Some(&settings), Some(&sight), sheet).await?;
    let detail = run.detail(&import, Some(&object), &tx, false);
    Ok(Json(FileAgain { detail, reading }))
}

/// Whoever did not send the file does not know that it can be tried again.
fn check_again(run: &Run, import: &Import, ctx: &Context) -> Result<()> {
    if !run.is_sent_by(ctx) {
        return Err(Error::NotFound);
    }
    run.off_again(import).map_or(Ok(()), Err)
}

/// Tries its rows again, with the import as it is now.
async fn again(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<ImportRunPage>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let (run, import, _) = locked(&mut tx, tables, id).await?;
    check_again(&run, &import, &ctx)?;
    receive::try_again(&mut tx, tables, &run).await?;
    let started = page(&mut tx, &ctx, &headers, tables, id).await?;
    tx.commit().await?;
    Ok(Json(started))
}

/// Imports the rows of a trial.
async fn import(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<ImportRunPage>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let (run, import, _) = found(&mut tx, tables, id).await?;
    if let Some(refused) = run.off_import(&import, false) {
        return Err(refused);
    }
    receive::import_trial(&mut tx, tables, &ctx, (import.id, id)).await?;
    let started = page(&mut tx, &ctx, &headers, tables, id).await?;
    tx.commit().await?;
    Ok(Json(started))
}

/// What undoing it would do, told before anything is done.
async fn undoing(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Undoing>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let (run, import, object) = found(&mut tx, tables, id).await?;
    if let Some(refused) = run.off_undo(&import, object.as_ref(), &tx) {
        return Err(refused);
    }
    Ok(Json(run.undoing(&mut tx, tables, &import).await?))
}

async fn undo(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<ImportRunPage>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let (_, import, _) = found(&mut tx, tables, id).await?;
    // Nobody else starts anything meanwhile.
    let import = store::lock(&mut tx, import.id).await?;
    let (run, _, object) = found(&mut tx, tables, id).await?;
    if let Some(refused) = run.off_undo(&import, object.as_ref(), &tx) {
        return Err(refused);
    }
    receive::undo(&mut tx, &ctx, (import.id, id)).await?;
    let started = page(&mut tx, &ctx, &headers, tables, id).await?;
    tx.commit().await?;
    Ok(Json(started))
}

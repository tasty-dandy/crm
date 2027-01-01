//! What the screens call, under `/api/imports`.

use axum::body::Body;
use axum::extract::State;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use crm_kernel::actions::Action;
use crm_kernel::culture::{self, Language, Names};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Error, Result, TenantTx};
use crm_schemas::Table;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

use crate::model::{Object, Settings};
use crate::published::{Page, Refusals, RefusedRow, Tables};
use crate::reading::{self, Fillable, Reading};
use crate::refusals::{self, Refused};
use crate::runs::{self, Detail, Left, Run, Start, State as RunState, Undoing};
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
        .route("/runs/{run}/refusals", get(refused))
        .route("/runs/{run}/refusals/file", get(file))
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
    /// Of a trial: what its records would start.
    starts: Vec<Start>,
    /// Records that an undoing left.
    left: Vec<Left>,
}

/// Whoever cannot write in the object does not know that it has imports: their rows say what
/// its records have.
async fn seen(
    tx: &mut TenantTx,
    tables: &'static [Table],
    import: &Import,
) -> Result<Option<Option<Object>>> {
    let object = Object::find(tx, tables, &import.object).await?;
    let hidden = object.as_ref().is_some_and(|object| {
        let [_, write, _] = object.own.object.permissions;
        !tx.allows(write)
    });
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
) -> Result<ImportSummary> {
    let trouble = match receive::check_ready(tx, tables, &import).await {
        Ok(()) => None,
        Err(error) if error.reason().is_some() => Some(error),
        Err(error) => return Err(error),
    };
    let busy = last.as_ref().is_some_and(Run::is_underway);
    let running = busy.then(|| Error::conflict(crate::Reason::ImportRunning));
    let gone = object.is_none();
    let gone = gone.then(|| Error::conflict(crate::Reason::ObjectGone));
    Ok(ImportSummary {
        id: import.id,
        key: import.key,
        name: import.name,
        object: import.object,
        plurals: object.map(|object| object.own.table.names),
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
    let mut imports = Vec::new();
    for import in all {
        let Some(object) = seen(&mut tx, tables, &import).await? else {
            continue;
        };
        let run = last.iter().position(|run| run.import_id == import.id);
        let run = run.map(|at| last.swap_remove(at));
        imports.push(summary(&mut tx, tables, import, object.as_ref(), run).await?);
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
        reading::told(&mut tx, &object, settings.as_ref(), sheet).await?,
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
    let busy = all.iter().any(Run::is_underway);
    let runs = all
        .iter()
        .map(|run| run.clone().detail(&import, object.as_ref(), tx, busy))
        .collect();
    Ok(ImportDetail {
        summary: summary(tx, tables, import, object.as_ref(), last.cloned()).await?,
        settings,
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
async fn found(
    tx: &mut TenantTx,
    tables: &'static [Table],
    id: Uuid,
) -> Result<(Run, Import, Option<Object>)> {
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
    let language = culture::asked(tx, ctx, headers).await?;
    let left = match run.kept {
        0 => Vec::new(),
        _ => runs::left(tx, run.id, object.as_ref(), language).await?,
    };
    let busy = receive::check_free(tx, &import, None).await.is_err();
    Ok(ImportRunPage {
        detail: run.detail(&import, object.as_ref(), tx, busy),
        import_name: import.name,
        import_key: import.key,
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

pub async fn refusals_of(
    tx: &mut TenantTx,
    ctx: &Context,
    headers: &HeaderMap,
    run: Run,
    (limit, offset): (i64, i64),
) -> Result<Refusals> {
    let language = culture::asked(tx, ctx, headers).await?;
    let rows = refusals::page(tx, run.id, limit, offset).await?;
    let rows = rows.into_iter();
    Ok(Refusals {
        total: run.refused,
        rows: rows
            .map(|row| RefusedRow::of(row, &run.headers, language))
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
) -> Result<Json<Refusals>> {
    let mut tx = db.begin(&ctx, RUN).await?;
    let (run, ..) = found(&mut tx, tables, id).await?;
    let refusals = refusals_of(&mut tx, &ctx, &headers, run, page.part()).await?;
    Ok(Json(refusals))
}

pub async fn refusals_file(run: Run, rows: Vec<Refused>, language: Language) -> Result<Response> {
    if let Some(refused) = run.off_download() {
        return Err(refused);
    }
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
    let (run, ..) = found(&mut tx, tables, id).await?;
    let language = culture::asked(&mut tx, &ctx, &headers).await?;
    let rows = refusals::page(&mut tx, run.id, i64::MAX, 0).await?;
    drop(tx);
    refusals_file(run, rows, language).await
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

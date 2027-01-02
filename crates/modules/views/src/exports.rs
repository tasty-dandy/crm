//! What a list or a table shows, as a file for a spreadsheet: the same lines, columns and
//! order, for the same person. No right follows a file once it is gone, so this is a right
//! of its own, the columns that tell who someone is are only given when they are asked for,
//! and each file leaves a trace.

use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};
use crm_kernel::actions::Action;
use crm_kernel::culture::{Labels, Names};
use crm_kernel::events::{self, Column as Told, ObjectType};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::views::{self, Column, Lines, Page};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, timezone};
use crm_schemas::Personal;
use crm_widgets::reading::{self, Sort, Wanted};
use serde::{Deserialize, Serialize};
use sqlx::types::Json as Sql;
use ts_rs::TS;
use uuid::Uuid;

use crate::teller::{Teller, Words};
use crate::{Program, listing, reason, sheets};

/// For the whole CRM.
pub const EXPORT: Permission = Permission::new("views.export");

/// Lines of a file.
const MOST: i64 = 50_000;
pub const EXPORTS: &str = "views.exports";
const SHEET: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

const NAMES: Names = Names::new("Exporter", "Export", "Exportar", "Exportieren", "Esporta");

crm_kernel::declare_events! { EVENTS:
    DONE = "export.done", Names::new("Export vers un tableur", "Exported to a spreadsheet", "Exportación a una hoja de cálculo", "Export in eine Tabellenkalkulation", "Esportazione in un foglio di calcolo");
}

pub static OBJECTS: [ObjectType; 1] = [ObjectType {
    name: "export",
    names: Names::new("Export", "Export", "Exportación", "Export", "Esportazione"),
    table: EXPORTS,
    list: None,
    id: "id",
    title: &["labels"],
    links: &[],
    fields: &[
        Told {
            key: "labels",
            names: Names::new("Liste", "List", "Lista", "Liste", "Elenco"),
        },
        Told {
            key: "lines",
            names: Names::new("Lignes", "Lines", "Líneas", "Zeilen", "Righe"),
        },
        Told {
            key: "personal",
            names: Names::new(
                "Colonnes RGPD",
                "GDPR columns",
                "Columnas RGPD",
                "DSGVO-Spalten",
                "Colonne GDPR",
            ),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: EVENTS,
}];

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/{object}/export", get(offer_list).post(export_list))
        .route(
            "/screens/{screen}/widgets/{key}/export",
            get(offer_widget).post(export_widget),
        )
}

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
enum ExportAction {
    Export,
}

/// What a file would have, told before it is made.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct Export {
    export: Action<ExportAction>,
    /// The columns that tell who someone is: each one is kept only if it is asked for.
    personal: Vec<ExportColumn>,
    /// Why there are too many lines, as in a refusal.
    #[ts(type = "{ reason: string } | null")]
    too_many: Option<serde_json::Map<String, serde_json::Value>>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct ExportColumn {
    key: String,
    labels: Labels,
}

#[derive(Debug, Default, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct ExportInput {
    /// Keys of the columns to keep among those that tell who someone is.
    #[serde(default)]
    keep: Vec<String>,
}

/// What is read, for one line or for all of them.
enum From {
    List {
        object: String,
        parameters: Vec<(String, String)>,
    },
    Widget {
        screen: String,
        key: String,
        record: Option<Uuid>,
        sort: Option<String>,
        program: Program,
    },
}

struct Found {
    labels: Labels,
    columns: Vec<Column>,
    lines: Lines,
}

impl From {
    async fn read(
        &self,
        tx: &mut TenantTx,
        ctx: &Context,
        teller: &mut Teller,
        limit: i64,
    ) -> Result<Found> {
        let page = Page { limit, offset: 0 };
        match self {
            Self::List { object, parameters } => {
                let mut parameters = parameters.clone();
                let columns = taken(&mut parameters, "columns");
                let columns: Option<Vec<_>> =
                    columns.map(|all| all.split(',').map(str::to_owned).collect());
                let guard = taken(&mut parameters, "guard");
                let off_rule = taken(&mut parameters, "off_rule");
                let counted_by = taken(&mut parameters, "counted_by");
                let off_rule = off_rule.map(|id| id.parse()).transpose();
                let record = views::record(tx, object).await?;
                ctx.require(record.table.read)?;
                let listing = listing::listing(tx, object, columns.as_deref()).await?;
                let asked =
                    listing::asked(tx, teller, record.table.read, &listing, parameters).await?;
                let asked = views::Asked {
                    page,
                    guard,
                    counted_by,
                    off_rule: off_rule.map_err(|_| Error::NotFound)?,
                    ..asked
                };
                let lines = listing::lines(tx, object, &listing, &asked).await?;
                Ok(Found {
                    labels: record.table.names.into(),
                    columns: listing.columns,
                    lines,
                })
            }
            Self::Widget {
                screen,
                key,
                record,
                sort,
                program,
            } => {
                let screens = tx.screens().await?;
                let screen = screens.iter().find(|one| one.screen.key == *screen);
                let screen = screen.ok_or(Error::NotFound)?;
                let labels = reading::listed(tx, screen, key).await?;
                let components = program.components;
                let wanted = Wanted {
                    part: Some(page),
                    sort: sort.as_deref().map(Sort::read),
                };
                let table =
                    reading::table(tx, ctx, components, screen, key, *record, wanted).await?;
                let table = table.ok_or(Error::NotFound)?;
                Ok(Found {
                    labels,
                    columns: table.columns,
                    lines: table.lines,
                })
            }
        }
    }
}

fn taken(parameters: &mut Vec<(String, String)>, name: &str) -> Option<String> {
    let at = parameters.iter().position(|(one, _)| one == name)?;
    Some(parameters.remove(at).1)
}

/// Those that tell who someone is.
async fn personal(tx: &mut TenantTx, columns: &[Column]) -> Result<Vec<Column>> {
    let known = Personal::read(tx).await?;
    let records = tx.records().await?;
    let told = columns.iter().filter(|one| known.tells(one, &records));
    Ok(told.cloned().collect())
}

fn too_many(total: i64) -> Option<Error> {
    (total > MOST).then(|| reason::too_many_lines(total, MOST))
}

async fn offer(db: &Db, ctx: &Context, headers: &HeaderMap, from: From) -> Result<Json<Export>> {
    let mut tx = db.begin(ctx, EXPORT).await?;
    let words = Words::of(&mut tx, ctx, headers).await?;
    let mut teller = Teller::new(words, &[]);
    let found = from.read(&mut tx, ctx, &mut teller, 1).await?;
    let total = found.lines.total;
    let off = (total == 0).then(reason::nothing_to_export);
    let personal = personal(&mut tx, &found.columns).await?.into_iter();
    Ok(Json(Export {
        export: Action::new(ExportAction::Export, NAMES, off.as_ref()),
        personal: personal
            .map(|Column { key, labels, .. }| ExportColumn { key, labels })
            .collect(),
        too_many: too_many(total).map(|refused| refused.told()),
    }))
}

async fn export(
    db: &Db,
    ctx: &Context,
    headers: &HeaderMap,
    from: From,
    ExportInput { keep }: ExportInput,
) -> Result<Response> {
    let mut tx = db.begin(ctx, EXPORT).await?;
    one_at_a_time(&mut tx, ctx).await?;
    let words = Words::of(&mut tx, ctx, headers).await?;
    let mut teller = Teller::new(words, &[]);
    // One more than can be given: they can be counted without reading them all.
    let mut found = from.read(&mut tx, ctx, &mut teller, MOST + 1).await?;
    if let Some(refused) = too_many(found.lines.total) {
        return Err(refused);
    }
    if found.lines.lines.is_empty() {
        return Err(reason::nothing_to_export());
    }
    let personal = personal(&mut tx, &found.columns).await?;
    let (kept, left): (Vec<_>, Vec<_>) =
        (personal.into_iter()).partition(|column| keep.contains(&column.key));
    (found.columns).retain(|column| left.iter().all(|one| one.key != column.key));
    if found.columns.is_empty() {
        return Err(reason::nothing_to_export());
    }

    let (columns, lines) = (&found.columns, &found.lines.lines);
    let values = lines.iter().flat_map(|line| {
        let values = columns.iter();
        values.filter_map(|column| Some((column, line.values.get(&column.key)?)))
    });
    teller.learn(&mut tx, &values.collect::<Vec<_>>()).await?;
    let zone = timezone::of_company(&mut tx).await?;
    let at = |moment: chrono::DateTime<chrono::Utc>| moment.with_timezone(&zone).naive_local();
    let cells = sheets::cells(&teller, columns, lines, at);
    let name = teller.words.text(&found.labels);
    let file = tokio::task::spawn_blocking(move || sheets::file(&name, &cells)).await;
    let file = file.map_err(|error| Error::Internal(error.to_string()))??;

    let kept = kept
        .iter()
        .map(|column| teller.words.for_all(&column.labels));
    let kept = kept.collect::<Vec<_>>().join(", ");
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO views.exports (labels, lines, personal) VALUES ($1, $2, NULLIF($3, ''))
         RETURNING id",
    )
    .bind(Sql(&found.labels))
    .bind(found.lines.total)
    .bind(kept)
    .fetch_one(tx.conn())
    .await?;
    events::record(&mut tx, DONE, id).await?;
    tx.commit().await?;
    Ok(([(CONTENT_TYPE, SHEET), (CACHE_CONTROL, "no-store")], file).into_response())
}

/// Someone who asks again waits for the first file.
async fn one_at_a_time(tx: &mut TenantTx, ctx: &Context) -> Result<()> {
    let free: bool = sqlx::query_scalar(
        "SELECT pg_try_advisory_xact_lock(hashtext('views.exports'), hashtext($1))",
    )
    .bind(ctx.user_id().map(|id| id.to_string()).unwrap_or_default())
    .fetch_one(tx.conn())
    .await?;
    free.then_some(()).ok_or_else(reason::export_running)
}

type Parameters = Query<Vec<(String, String)>>;

async fn offer_list(
    State(db): State<Db>,
    ctx: Context,
    headers: HeaderMap,
    Path(object): Path<String>,
    Query(parameters): Parameters,
) -> Result<Json<Export>> {
    offer(&db, &ctx, &headers, From::List { object, parameters }).await
}

async fn export_list(
    State(db): State<Db>,
    ctx: Context,
    headers: HeaderMap,
    Path(object): Path<String>,
    Query(parameters): Parameters,
    Json(input): Json<ExportInput>,
) -> Result<Response> {
    let from = From::List { object, parameters };
    export(&db, &ctx, &headers, from, input).await
}

#[derive(Deserialize)]
struct Shown {
    /// The one of the page, if it shows one.
    record: Option<Uuid>,
    /// When it is not in its usual order: see [`Sort::read`].
    sort: Option<String>,
}

async fn offer_widget(
    State(db): State<Db>,
    Extension(program): Extension<Program>,
    ctx: Context,
    headers: HeaderMap,
    Path((screen, key)): Path<(String, String)>,
    Query(Shown { record, sort }): Query<Shown>,
) -> Result<Json<Export>> {
    let from = From::Widget {
        screen,
        key,
        record,
        sort,
        program,
    };
    offer(&db, &ctx, &headers, from).await
}

async fn export_widget(
    State(db): State<Db>,
    Extension(program): Extension<Program>,
    ctx: Context,
    headers: HeaderMap,
    Path((screen, key)): Path<(String, String)>,
    Query(Shown { record, sort }): Query<Shown>,
    Json(input): Json<ExportInput>,
) -> Result<Response> {
    let from = From::Widget {
        screen,
        key,
        record,
        sort,
        program,
    };
    export(&db, &ctx, &headers, from, input).await
}

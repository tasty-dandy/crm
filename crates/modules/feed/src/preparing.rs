//! Where the administrators prepare views for the reports, under « Données pour les
//! rapports ».

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use crm_guards::{Catalogue, Conditions};
use crm_kernel::actions::Action;
use crm_kernel::culture::{Labels, Names};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Error, Permission, Result, settings_lock};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

use crate::choosing::FeedAction;
use crate::exposure::Exposed;
use crate::options::{Options, Wishes};
use crate::reading::Reader;
use crate::refused::Refused;
use crate::tables::{self, Kind, PEOPLE, Table};
use crate::views::{self, Input, Update, View};

/// Rows of the preview.
const PREVIEWED: usize = 5;

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/views", get(all).post(create))
        .route("/views/preview", get(preview))
        .route("/views/{id}", put(update).delete(delete))
}

type Told = Action<FeedAction>;

#[derive(Serialize, TS)]
#[ts(export, rename = "ReportViews")]
struct Views {
    views: Vec<Detail>,
    /// What a view can be made of.
    objects: Vec<Object>,
    add: Told,
    update: Told,
    delete: Told,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ReportViewDetail")]
struct Detail {
    #[serde(flatten)]
    view: View,
    object_labels: Labels,
    guard_labels: Option<Labels>,
    /// Something that it relies on is not there any more, or its guard depends on who looks.
    broken: bool,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ReportViewObject")]
struct Object {
    object: String,
    /// Several of its records.
    labels: Labels,
    /// It also comes out as a whole.
    exposed: bool,
    /// Besides its identifier, that always comes out.
    columns: Vec<ViewColumn>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ReportViewColumn")]
struct ViewColumn {
    key: String,
    labels: Labels,
    /// It tells who someone is.
    personal: bool,
    /// It is that of a linked record.
    linked: bool,
}

async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<Views>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let tables = tables::all(&mut tx).await?;
    let exposed = Exposed::read(&mut tx).await?;
    let guards = crm_guards::all(&mut tx).await?;
    let lock = settings_lock(&mut tx).await?;
    let views = views::all(&mut tx).await?.into_iter();
    let views = views.filter_map(|view| {
        let main = views::main_of(&tables, &view.object)?;
        let guard = guards
            .iter()
            .find(|guard| Some(&guard.key) == view.guard.as_ref());
        Some(Detail {
            object_labels: main.labels.clone(),
            guard_labels: guard.map(|guard| guard.labels.clone()),
            broken: !views::is_sound(&view, &tables, &guards),
            view,
        })
    });
    let objects = tables.iter().filter(|table| table.kind == Kind::Record);
    let objects = objects.filter_map(|table| {
        let object = table.object.as_deref().filter(|object| *object != PEOPLE)?;
        Some(Object {
            object: object.to_owned(),
            labels: table.labels.clone(),
            exposed: exposed.of(object).is_some(),
            columns: columns_of(&tables, table),
        })
    });
    let told = |action, names| Action::new(action, names, lock.any.as_ref());
    Ok(Json(Views {
        views: views.collect(),
        objects: objects.collect(),
        add: told(
            FeedAction::AddView,
            Names::new(
                "Publier la vue",
                "Publish the view",
                "Publicar la vista",
                "Ansicht veröffentlichen",
                "Pubblica la vista",
            ),
        ),
        update: told(
            FeedAction::UpdateView,
            Names::new("Modifier", "Change", "Modificar", "Ändern", "Modifica"),
        ),
        delete: told(
            FeedAction::DeleteView,
            Names::new(
                "Supprimer la vue",
                "Delete the view",
                "Eliminar la vista",
                "Ansicht löschen",
                "Elimina la vista",
            ),
        ),
    }))
}

fn columns_of(tables: &[Table], main: &Table) -> Vec<ViewColumn> {
    let offered = views::offered(tables, main).into_iter();
    let columns = offered.map(|one| ViewColumn {
        labels: one.labels(),
        personal: one.column.personal,
        linked: one.through.is_some(),
        key: one.name,
    });
    columns.collect()
}

/// What is chosen so far.
#[derive(Deserialize)]
struct Chosen {
    object: String,
    guard: Option<String>,
    /// Separated by commas.
    columns: String,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ReportViewPreview")]
struct Preview {
    /// Names of its columns, in order.
    columns: Vec<String>,
    /// The first ones, as a program reads them.
    #[ts(type = "Array<Record<string, string | number | boolean | null>>")]
    rows: Vec<Map<String, Value>>,
    /// How many records come out, among those that are not archived.
    #[ts(type = "number")]
    met: i64,
    #[ts(type = "number")]
    total: i64,
}

fn told(refused: Refused) -> Error {
    match refused {
        Refused::By(error) => error,
        // Nothing was typed by hand: the query is ours.
        Refused::Told { message, .. } => Error::Internal(message),
    }
}

async fn preview(
    State(db): State<Db>,
    ctx: Context,
    Query(chosen): Query<Chosen>,
) -> Result<Json<Preview>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let tables = tables::all(&mut tx).await?;
    let columns: Vec<_> = chosen.columns.split(',').map(str::to_owned).collect();
    let (guard, columns) =
        views::checked(&mut tx, &tables, &chosen.object, chosen.guard, &columns).await?;
    let view = View {
        id: Uuid::nil(),
        key: "preview".to_owned(),
        labels: Labels::default(),
        object: chosen.object,
        guard,
        columns,
    };
    let guards = crm_guards::all(&mut tx).await?;
    let catalogue = Catalogue::load(&mut tx).await?;
    let table = views::table(&view, &tables, &guards, &catalogue, &ctx);
    let table = table.ok_or(Error::NotFound)?;
    let keys: Vec<_> = view.guard.iter().cloned().collect();
    let whole = Table {
        guard: None,
        ..table.clone()
    };
    let (page, met, total) = {
        let reader = Reader {
            tables: &[],
            catalogue: &catalogue,
            conditions: Conditions::load(&mut tx, &ctx, &catalogue, &keys, 1).await?,
            wishes: Wishes {
                page: PREVIEWED,
                exact: false,
            },
        };
        let options = Options::default();
        (
            reader.page(&table, None, &options).map_err(told)?,
            reader.count(&table, None, &options).map_err(told)?,
            reader.count(&whole, None, &options).map_err(told)?,
        )
    };
    let page = page.read(&mut tx).await.map_err(told)?;
    let rows = page.rows.iter().map(|row| serde_json::from_str(row));
    Ok(Json(Preview {
        columns: table.columns.iter().map(|one| one.name.clone()).collect(),
        rows: rows.collect::<std::result::Result<_, _>>()?,
        met: met.count(&mut tx).await.map_err(told)?,
        total: total.count(&mut tx).await.map_err(told)?,
    }))
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<Input>,
) -> Result<(StatusCode, Json<View>)> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let view = views::create(&mut tx, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(view)))
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<Update>,
) -> Result<Json<View>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let view = views::update(&mut tx, id, input).await?;
    tx.commit().await?;
    Ok(Json(view))
}

async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    views::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

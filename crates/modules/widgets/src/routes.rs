use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use crm_guards::Catalogue;
use crm_kernel::culture::Labels;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::screens::ScreenType;
use crm_kernel::{Context, Db, Error, Permission, Result};
use crm_schemas::WRITE;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::component::Component;
use crate::data::Data;
use crate::model::{Layout, LayoutInput, WidgetDetail, WidgetDraft, WidgetInput};
use crate::offer::ObjectView;
use crate::page::Page;
use crate::pages::{PageInput, PageUpdate, PageView};
use crate::{forms, layout, offer, page, pages, store};

pub fn routes(components: &'static [Component]) -> Router<Db> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/components", get(all_components))
        .nest("/forms", forms::routes())
        .route("/objects", get(objects))
        .route("/preview", get(try_one))
        .route("/screens", get(screens))
        .route(
            "/screens/{screen}/layout",
            get(read_layout).put(save_layout).delete(reset_layout),
        )
        .route("/screens/{screen}/page", get(read_page))
        .route("/screens/{screen}/data/{key}", get(read_data))
        .route("/screens/{screen}/preview", get(preview))
        .route("/pages", get(all_pages))
        .route("/pages/{module}", post(create_page))
        .route(
            "/pages/{module}/{key}",
            put(update_page).delete(delete_page),
        )
        .route("/{id}", get(detail).put(update).delete(delete))
        .layer(axum::Extension(Components(components)))
}

#[derive(Clone, Copy)]
struct Components(&'static [Component]);

type Installed = axum::Extension<Components>;

/// What this tenant can make widgets with, in the order shown to people.
async fn all_components(
    State(db): State<Db>,
    axum::Extension(Components(standard)): Installed,
    ctx: Context,
) -> Result<Json<Vec<Component>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(forms::with_standard(&mut tx, standard).await?))
}

/// Every member can read them: what they see depends on them.
async fn list(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<WidgetDetail>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let widgets = store::all(&mut tx).await?;
    Ok(Json(store::details(&mut tx, &ctx, widgets).await?))
}

async fn detail(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<WidgetDetail>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let widget = store::get(&mut tx, id).await?;
    one(store::details(&mut tx, &ctx, vec![widget]).await?)
}

fn one(details: Vec<WidgetDetail>) -> Result<Json<WidgetDetail>> {
    details.into_iter().next().map(Json).ok_or(Error::NotFound)
}

async fn create(
    State(db): State<Db>,
    axum::Extension(Components(standard)): Installed,
    ctx: Context,
    Json(input): Json<WidgetInput>,
) -> Result<(StatusCode, Json<WidgetDetail>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let components = forms::with_standard(&mut tx, standard).await?;
    let widget = store::create(&mut tx, &components, input).await?;
    let detail = one(store::details(&mut tx, &ctx, vec![widget]).await?)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, detail))
}

#[derive(Deserialize)]
struct Read {
    /// The one that was read, to refuse if someone changed it since.
    version: Option<String>,
}

async fn update(
    State(db): State<Db>,
    axum::Extension(Components(standard)): Installed,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(Read { version }): Query<Read>,
    Json(input): Json<WidgetInput>,
) -> Result<Json<WidgetDetail>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let components = forms::with_standard(&mut tx, standard).await?;
    let widget = store::update(&mut tx, &components, id, version, input).await?;
    let detail = one(store::details(&mut tx, &ctx, vec![widget]).await?)?;
    tx.commit().await?;
    Ok(detail)
}

async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    store::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What widgets can show, and the way from one to the other.
async fn objects(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<ObjectView>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let catalogue = Catalogue::load(&mut tx).await?;
    Ok(Json(offer::views(&catalogue, &ctx)))
}

/// A screen that can be arranged.
#[derive(Serialize, TS)]
#[ts(export, rename = "ArrangedScreen")]
struct ScreenView {
    key: &'static str,
    names: Labels,
    /// Type of the record that it shows.
    object: Option<&'static str>,
    /// Key of the module that it was made in, for a page of the tenant.
    module: Option<&'static str>,
    /// Its layout, as what uses a widget names it. None if nobody arranged it.
    layout: Option<Uuid>,
    supplied: Vec<SuppliedView>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "SuppliedWidget")]
struct SuppliedView {
    key: &'static str,
    names: Labels,
}

async fn screens(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<ScreenView>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let layouts = layout::all(&mut tx).await?;
    let screens = tx.screens().await?;
    let known = |screen: &&ScreenType| screen.page.is_none_or(|page| pages::is_known(&ctx, page));
    let view = |ScreenType {
                    screen,
                    supplied,
                    page,
                }: &ScreenType| ScreenView {
        key: screen.key,
        names: screen.names.into(),
        object: screen.object,
        module: page.map(|page| page.module),
        layout: layout::id_of(&layouts, screen.key),
        supplied: (supplied.iter())
            .map(|one| SuppliedView {
                key: one.key,
                names: one.names.into(),
            })
            .collect(),
    };
    Ok(Json(screens.iter().filter(known).map(view).collect()))
}

async fn read_layout(
    State(db): State<Db>,
    ctx: Context,
    Path(screen): Path<String>,
) -> Result<Json<Layout>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let screens = tx.screens().await?;
    let screen = layout::screen(&screens, &screen)?;
    if let Some(page) = screen.page.filter(|page| !pages::is_known(&ctx, page)) {
        ctx.require(page.read)?;
    }
    Ok(Json(layout::get(&mut tx, screen).await?))
}

/// A page of the tenant is saved whole, with who sees it: see [`update_page`].
fn arranged_here<'a>(screens: &'a [ScreenType], key: &str) -> Result<&'a ScreenType> {
    let screen = layout::screen(screens, key)?;
    match screen.page {
        None => Ok(screen),
        Some(_) => Err(Error::NotFound),
    }
}

async fn save_layout(
    State(db): State<Db>,
    axum::Extension(Components(standard)): Installed,
    ctx: Context,
    Path(screen): Path<String>,
    Json(input): Json<LayoutInput>,
) -> Result<Json<Layout>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let components = forms::with_standard(&mut tx, standard).await?;
    let screens = tx.screens().await?;
    let screen = arranged_here(&screens, &screen)?;
    let saved = layout::save(&mut tx, &components, screen, input).await?;
    tx.commit().await?;
    Ok(Json(saved))
}

#[derive(Deserialize)]
struct Known {
    /// The one that was read.
    version: String,
}

async fn reset_layout(
    State(db): State<Db>,
    ctx: Context,
    Path(screen): Path<String>,
    Query(Known { version }): Query<Known>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let screens = tx.screens().await?;
    let screen = arranged_here(&screens, &screen)?;
    layout::reset(&mut tx, screen, version).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Asked {
    /// The one shown, if the screen shows one.
    record: Option<Uuid>,
    /// It is shown as it was at some time.
    #[serde(default)]
    past: bool,
}

async fn read_page(
    State(db): State<Db>,
    axum::Extension(Components(standard)): Installed,
    ctx: Context,
    Path(screen): Path<String>,
    Query(Asked { record, past }): Query<Asked>,
) -> Result<Json<Page>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let components = forms::with_standard(&mut tx, standard).await?;
    let screens = tx.screens().await?;
    let screen = layout::screen(&screens, &screen)?;
    let page = page::of(&mut tx, &ctx, &components, screen, record, past).await?;
    Ok(Json(page))
}

async fn read_data(
    State(db): State<Db>,
    axum::Extension(Components(standard)): Installed,
    ctx: Context,
    Path((screen, key)): Path<(String, String)>,
    Query(Asked { record, .. }): Query<Asked>,
) -> Result<Json<Data>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let components = forms::with_standard(&mut tx, standard).await?;
    let screens = tx.screens().await?;
    let screen = layout::screen(&screens, &screen)?;
    let data = page::data(&mut tx, &ctx, &components, screen, &key, record).await?;
    Ok(Json(data))
}

/// The pages of the tenant that the person can open. All of them for whoever
/// arranges screens.
async fn all_pages(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<PageView>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(pages::views(&mut tx, &ctx).await?))
}

/// Pages are made and changed like the modules that they are in.
async fn create_page(
    State(db): State<Db>,
    ctx: Context,
    Path(module): Path<String>,
    Json(input): Json<PageInput>,
) -> Result<(StatusCode, Json<PageView>)> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    let page = pages::create(&mut tx, module, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(page)))
}

async fn update_page(
    State(db): State<Db>,
    axum::Extension(Components(standard)): Installed,
    ctx: Context,
    Path((module, key)): Path<(String, String)>,
    Json(input): Json<PageUpdate>,
) -> Result<Json<PageView>> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    let components = forms::with_standard(&mut tx, standard).await?;
    let page = pages::update(&mut tx, &components, (&module, &key), input).await?;
    tx.commit().await?;
    Ok(Json(page))
}

async fn delete_page(
    State(db): State<Db>,
    ctx: Context,
    Path((module, key)): Path<(String, String)>,
) -> Result<StatusCode> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    pages::delete(&mut tx, &module, &key).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// It changes nothing, so what is being set is in the address, in JSON.
#[derive(Deserialize)]
struct Drafted {
    record: Option<Uuid>,
    draft: String,
}

fn drafted(draft: &str) -> Result<WidgetDraft> {
    serde_json::from_str(draft).map_err(|error| Error::BadRequest {
        status: StatusCode::BAD_REQUEST,
        detail: error.to_string(),
    })
}

/// The same on the way from a record of any type, whatever the screens.
#[derive(Deserialize)]
struct Tried {
    /// Type of the record.
    from: String,
    record: Uuid,
    draft: String,
}

async fn try_one(
    State(db): State<Db>,
    axum::Extension(Components(standard)): Installed,
    ctx: Context,
    Query(Tried {
        from,
        record,
        draft,
    }): Query<Tried>,
) -> Result<Json<Data>> {
    let draft = drafted(&draft)?;
    let mut tx = db.begin(&ctx, WRITE).await?;
    let components = forms::with_standard(&mut tx, standard).await?;
    let from = Some(from.as_str());
    let data = page::preview(&mut tx, &ctx, &components, from, draft, Some(record)).await?;
    Ok(Json(data))
}

async fn preview(
    State(db): State<Db>,
    axum::Extension(Components(standard)): Installed,
    ctx: Context,
    Path(screen): Path<String>,
    Query(Drafted { record, draft }): Query<Drafted>,
) -> Result<Json<Data>> {
    let draft = drafted(&draft)?;
    let mut tx = db.begin(&ctx, WRITE).await?;
    let components = forms::with_standard(&mut tx, standard).await?;
    let screens = tx.screens().await?;
    let screen = layout::screen(&screens, &screen)?;
    let data = page::preview(
        &mut tx,
        &ctx,
        &components,
        screen.screen.object,
        draft,
        record,
    )
    .await?;
    Ok(Json(data))
}

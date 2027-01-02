use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use crm_filling::copies::{self, SourceView};
use crm_guards::Catalogue;
use crm_kernel::culture::Labels;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::screens::ScreenType;
use crm_kernel::views;
use crm_kernel::{Context, Db, Error, Permission, Reason, Result, TenantTx, settings_since};
use crm_schemas::{ActionForm, CREATE_MODULES, WRITE};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::button::Press;
use crate::component::Component;
use crate::data::{Data, Wanted};
use crate::model::{LayoutInput, LayoutView, Sort, WidgetChange, WidgetDetail, WidgetInput};
use crate::offer::ObjectView;
use crate::page::Page;
use crate::pages::{PageInput, PageUpdate, PageView};
use crate::{delivered, forms, layout, offer, page, page_building, pages, store, widget_building};

/// Lines read at once.
const MOST_LINES: i64 = 200;

pub fn routes(components: &'static [Component]) -> Router<Db> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/components", get(all_components))
        .nest("/forms", forms::routes())
        .route("/objects", get(objects))
        .route("/sources", get(sources))
        .route("/preview", get(try_one))
        .route("/form", get(widget_form))
        .route("/screens", get(screens))
        .route(
            "/screens/{screen}/layout",
            get(read_layout).put(save_layout).delete(reset_layout),
        )
        .route("/screens/{screen}/page", get(read_page))
        .route("/screens/{screen}/data/{key}", get(read_data))
        .route("/screens/{screen}/press/{key}", post(press))
        .route("/screens/{screen}/preview", get(preview))
        .route("/pages", get(all_pages))
        // Not below the pages: a module can have any key.
        .route("/new-page/{module}/form", get(new_page_form))
        .route("/pages/{module}/{key}/form", get(page_form))
        .route("/pages/{module}", post(create_page))
        .route(
            "/pages/{module}/{key}",
            put(update_page).delete(delete_page),
        )
        .route("/{id}", get(detail).put(update).delete(delete))
        .route("/{id}/delivered", get(as_delivered).post(take_back))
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

/// The widgets of a module of the tenant are changed like the module itself. That of
/// a widget is the one of its records.
fn check_right(ctx: &Context, object: &str) -> Result<()> {
    match crm_schemas::module_of(object) {
        Some(_) => ctx.require(CREATE_MODULES),
        None => Ok(()),
    }
}

/// The same for all those that are saved with a screen.
pub async fn check_rights(
    tx: &mut TenantTx,
    ctx: &Context,
    changes: &[WidgetChange],
) -> Result<()> {
    for change in changes {
        let widget = match change {
            WidgetChange::New { widget } => widget,
            WidgetChange::Changed { id, widget, .. } => {
                check_right(ctx, &store::get(tx, *id).await?.object)?;
                widget
            }
        };
        check_right(ctx, &widget.object)?;
    }
    Ok(())
}

async fn create(
    State(db): State<Db>,
    axum::Extension(Components(standard)): Installed,
    ctx: Context,
    Json(input): Json<WidgetInput>,
) -> Result<(StatusCode, Json<WidgetDetail>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    check_right(&ctx, &input.object)?;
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
    check_right(&ctx, &store::get(&mut tx, id).await?.object)?;
    check_right(&ctx, &input.object)?;
    let components = forms::with_standard(&mut tx, standard).await?;
    let widget = store::update(&mut tx, &components, id, version, input).await?;
    let detail = one(store::details(&mut tx, &ctx, vec![widget]).await?)?;
    tx.commit().await?;
    Ok(detail)
}

async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    check_right(&ctx, &store::get(&mut tx, id).await?.object)?;
    store::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The widget as its module had it when someone started to change the settings.
/// `None` if it is still the same, or new.
async fn as_delivered(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Option<WidgetInput>>> {
    ctx.require(CREATE_MODULES)?;
    let since = settings_since(&db, &ctx).await?;
    let mut tx = db.begin(&ctx, WRITE).await?;
    let widget = store::get(&mut tx, id).await?;
    Ok(Json(
        since.and_then(|since| delivered::former(&since, &widget)),
    ))
}

/// Gives up what was changed in it since then.
async fn take_back(
    State(db): State<Db>,
    axum::Extension(Components(standard)): Installed,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(Read { version }): Query<Read>,
) -> Result<Json<WidgetDetail>> {
    ctx.require(CREATE_MODULES)?;
    let since = settings_since(&db, &ctx).await?;
    let mut tx = db.begin(&ctx, WRITE).await?;
    let widget = store::get(&mut tx, id).await?;
    let former = since.and_then(|since| delivered::former(&since, &widget));
    let former = former.ok_or(Error::NotFound)?;
    let components = forms::with_standard(&mut tx, standard).await?;
    let widget = store::update(&mut tx, &components, id, version, former).await?;
    let detail = one(store::details(&mut tx, &ctx, vec![widget]).await?)?;
    tx.commit().await?;
    Ok(detail)
}

/// What widgets can show, and the way from one to the other.
async fn objects(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<ObjectView>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let catalogue = Catalogue::load(&mut tx).await?;
    Ok(Json(offer::views(&mut tx, &catalogue).await?))
}

#[derive(Deserialize)]
struct Given {
    /// Type of the records of a button.
    object: String,
    /// The event that it sends.
    event: String,
}

/// What a button can copy in the fields of its event.
async fn sources(
    State(db): State<Db>,
    ctx: Context,
    Query(Given { object, event }): Query<Given>,
) -> Result<Json<Vec<SourceView>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let catalogue = Catalogue::load(&mut tx).await?;
    let record = catalogue.record(&object).map_err(|_| Error::NotFound)?;
    ctx.require(crm_guards::read(record))?;
    let key = crm_schemas::event_in(&event).ok_or(Error::NotFound)?;
    let event = crm_schemas::event_with_fields(&mut tx, key).await?;
    let (_, fields) = event.ok_or(Error::NotFound)?;
    let fields: Vec<_> = fields.active_fields().collect();
    Ok(Json(copies::all(&catalogue, record, &fields)))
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
    /// Full name of the table whose properties it shows, when they can be chosen.
    fields: Option<&'static str>,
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
                fields: one.fields,
            })
            .collect(),
    };
    Ok(Json(screens.iter().filter(known).map(view).collect()))
}

async fn read_layout(
    State(db): State<Db>,
    ctx: Context,
    Path(screen): Path<String>,
) -> Result<Json<LayoutView>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let screens = tx.screens().await?;
    let screen = layout::screen(&screens, &screen)?;
    if let Some(page) = screen.page.filter(|page| !pages::is_known(&ctx, page)) {
        ctx.require(page.read)?;
    }
    let layout = layout::get(&mut tx, screen).await?;
    Ok(Json(layout::view(&mut tx, screen, layout).await?))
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
) -> Result<Json<LayoutView>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let components = forms::with_standard(&mut tx, standard).await?;
    let screens = tx.screens().await?;
    let screen = arranged_here(&screens, &screen)?;
    check_rights(&mut tx, &ctx, &input.widgets).await?;
    let saved = layout::save(&mut tx, &components, screen, input).await?;
    let saved = layout::view(&mut tx, screen, saved).await?;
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

/// Which lines of a widget, and in which order, when it is not as it says.
#[derive(Deserialize)]
struct Lines {
    record: Option<Uuid>,
    /// Key of the information of a column, after a « - » for the last ones first.
    sort: Option<String>,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

impl Lines {
    fn wanted(&self) -> Result<Wanted> {
        let within = |name: &str, number: i64, min: i64, max: i64| {
            let refused = Error::invalid(Reason::OutOfRange { min, max });
            let known = (min..=max).contains(&number);
            known.then_some(()).ok_or_else(|| refused.on(name))
        };
        let part = match self.limit {
            Some(limit) => {
                within("limit", limit, 1, MOST_LINES)?;
                within("offset", self.offset, 0, i64::from(i32::MAX))?;
                let offset = self.offset;
                Some(views::Page { limit, offset })
            }
            None => None,
        };
        let sort = self.sort.as_deref().map(Sort::read);
        Ok(Wanted { part, sort })
    }
}

async fn read_data(
    State(db): State<Db>,
    axum::Extension(Components(standard)): Installed,
    ctx: Context,
    Path((screen, key)): Path<(String, String)>,
    Query(asked): Query<Lines>,
) -> Result<Json<Data>> {
    let (record, wanted) = (asked.record, asked.wanted()?);
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let components = forms::with_standard(&mut tx, standard).await?;
    let screens = tx.screens().await?;
    let screen = layout::screen(&screens, &screen)?;
    let data = page::data_from(&mut tx, &ctx, &components, screen, &key, record, wanted).await?;
    Ok(Json(data))
}

#[derive(Deserialize)]
struct Shown {
    /// The one of the page.
    record: Uuid,
}

/// Whoever sees the record can have the right to do it, even without changing anything:
/// see [`crm_filling::check_press`].
async fn press(
    State(db): State<Db>,
    axum::Extension(Components(standard)): Installed,
    ctx: Context,
    Path((screen, key)): Path<(String, String)>,
    Query(Shown { record }): Query<Shown>,
    Json(input): Json<Press>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let components = forms::with_standard(&mut tx, standard).await?;
    let screens = tx.screens().await?;
    let screen = layout::screen(&screens, &screen)?;
    page::press(&mut tx, &ctx, &components, screen, &key, record, input).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The pages of the tenant that the person can open. All of them for whoever
/// arranges screens.
async fn all_pages(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<PageView>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(pages::views(&mut tx, &ctx).await?))
}

#[derive(Deserialize)]
struct NewKind {
    #[serde(default)]
    kind: pages::Kind,
}

/// What its grid asks.
async fn new_page_form(
    State(db): State<Db>,
    ctx: Context,
    Path(module): Path<String>,
    Query(NewKind { kind }): Query<NewKind>,
) -> Result<Json<ActionForm>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(page_building::new_form(&mut tx, &module, kind).await?))
}

/// As it is chosen so far.
#[derive(Deserialize)]
struct Placed {
    in_menu: bool,
    under: Option<String>,
}

async fn page_form(
    State(db): State<Db>,
    ctx: Context,
    Path((module, key)): Path<(String, String)>,
    Query(Placed { in_menu, under }): Query<Placed>,
) -> Result<Json<ActionForm>> {
    let mut tx = db.begin(&ctx, crm_schemas::WRITE).await?;
    let form = page_building::page_form(&mut tx, (&module, &key), in_menu, under);
    Ok(Json(form.await?))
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

/// A widget as it is being set. `id`: none for a new one.
#[derive(Deserialize)]
struct Setting {
    id: Option<Uuid>,
    draft: String,
}

/// What its grid asks.
async fn widget_form(
    State(db): State<Db>,
    axum::Extension(Components(standard)): Installed,
    ctx: Context,
    Query(Setting { id, draft }): Query<Setting>,
) -> Result<Json<ActionForm>> {
    let draft = drafted(&draft)?;
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let components = forms::with_standard(&mut tx, standard).await?;
    let form = widget_building::screen_form(&mut tx, &components, id, draft);
    Ok(Json(form.await?))
}

/// It changes nothing, so what is being set is in the address, in JSON.
#[derive(Deserialize)]
struct Drafted {
    record: Option<Uuid>,
    draft: String,
}

fn drafted<Draft: DeserializeOwned>(draft: &str) -> Result<Draft> {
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

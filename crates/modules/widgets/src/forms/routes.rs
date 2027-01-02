use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Extension, Router};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::services::Caller;
use crm_kernel::{Context, Db, Permission, Result, culture};
use crm_schemas::{CREATE_MODULES, ToldAction, WRITE, begin_module};
use crm_services::Found;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::code::Script;
use super::model::{Form, FormDetail, FormDraft, FormInput, check_files, check_key, check_places};
use super::rights::{self, Action, Call, Right};
use super::{building, store};
use crate::data::Data;
use crate::model::{Definition, WidgetDraft};
use crate::page;

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(all).post(create))
        .route("/new", get(new))
        .route("/preview", post(preview))
        .route("/{id}", get(detail).put(update).delete(delete))
        .route("/{id}/code", get(code))
        .route("/{id}/action", post(act))
        .route("/{id}/call", post(call))
}

async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Form>>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    Ok(Json(store::all(&mut tx).await?))
}

/// The action that makes one.
async fn new(State(db): State<Db>, ctx: Context) -> Result<Json<ToldAction>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    Ok(Json(building::adding(&mut tx).await?))
}

async fn detail(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<FormDetail>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let form = store::get(&mut tx, id).await?;
    Ok(Json(store::detail(&mut tx, form).await?))
}

/// What is wrong in it is told before anything is locked.
async fn checked(db: &Db, ctx: &Context, input: FormInput) -> Result<FormInput> {
    ctx.require(WRITE)?;
    let mut tx = db.begin(ctx, CREATE_MODULES).await?;
    let input = store::checked(&mut tx, input).await?;
    drop(tx);
    store::compiled(&input.key, &input.places, &input.files).await?;
    Ok(input)
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<FormInput>,
) -> Result<(StatusCode, Json<FormDetail>)> {
    // Whoever cannot save it there is told so first.
    drop(begin_module(&db, &ctx).await?);
    let input = checked(&db, &ctx, input).await?;
    let mut tx = begin_module(&db, &ctx).await?;
    let form = store::create(&mut tx, input).await?;
    let detail = store::detail(&mut tx, form).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(detail)))
}

#[derive(Deserialize)]
struct Known {
    /// The one that was read.
    version: String,
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(Known { version }): Query<Known>,
    Json(input): Json<FormInput>,
) -> Result<Json<FormDetail>> {
    drop(begin_module(&db, &ctx).await?);
    let input = checked(&db, &ctx, input).await?;
    let mut tx = begin_module(&db, &ctx).await?;
    let form = store::update(&mut tx, id, &version, input).await?;
    let detail = store::detail(&mut tx, form).await?;
    tx.commit().await?;
    Ok(Json(detail))
}

async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = begin_module(&db, &ctx).await?;
    store::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What a browser runs, in a frame of its own.
#[derive(Serialize, TS)]
#[ts(export)]
struct FormCode {
    /// Each one after those that it needs. The last one draws.
    scripts: Arc<Vec<Script>>,
    places: Vec<String>,
}

/// For everyone: what they see of it depends on them. In a production, only the code
/// that an administrator accepted.
async fn code(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<Json<FormCode>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let (form, files) = store::runnable(&db, &mut tx, &ctx, id).await?;
    drop(tx);
    let scripts = store::compiled(&form.key, &form.places, &files).await?;
    let places = form.places.0.into_iter().map(|place| place.key);
    Ok(Json(FormCode {
        scripts,
        places: places.collect(),
    }))
}

/// Says whether a form that runs may do something for this person. The screen asks
/// before it does anything: the form itself can only ask the screen.
async fn act(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(asked): Json<Action>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let (form, _) = store::runnable(&db, &mut tx, &ctx, id).await?;
    let ticked: Vec<_> = form
        .rights
        .iter()
        .filter_map(|key| Right::of(key))
        .collect();
    rights::check(&mut tx, &ctx, &ticked, &asked).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Calls a service that a form ticked, for whoever looks at it. The screen asks, and
/// gives the form what is kept of the answer: nothing else of the service.
async fn call(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Path(id): Path<Uuid>,
    Json(Call { service, inputs }): Json<Call>,
) -> Result<Json<Vec<Found>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let (form, _) = store::runnable(&db, &mut tx, &ctx, id).await?;
    let service = store::callable(&mut tx, &ctx, &form, &service).await?;
    // Nothing is kept waiting while the site answers.
    drop(tx);
    let found = crm_services::call(&db, &caller, &ctx, &service, &inputs).await?;
    Ok(Json(found))
}

#[derive(Serialize, TS)]
#[ts(export)]
struct FormPreview {
    code: FormCode,
    data: Data,
}

/// A form that nobody saved yet, with records of the copy that the person sees.
async fn preview(
    State(db): State<Db>,
    ctx: Context,
    Json(draft): Json<FormDraft>,
) -> Result<Json<FormPreview>> {
    // Nothing runs in a production that nobody accepted there.
    drop(begin_module(&db, &ctx).await?);
    check_key(&draft.key)?;
    check_files(&draft.files, &draft.key)?;
    let mut tx = db.begin(&ctx, CREATE_MODULES).await?;
    let language = culture::reference(&mut tx).await?.language();
    let places = check_places(draft.places, language)?;
    drop(tx);
    let scripts = store::compiled(&draft.key, &places, &draft.files).await?;
    let component = store::drafted(&draft.key, &places);
    let widget = WidgetDraft {
        component: component.key.clone(),
        object: draft.object.clone(),
        definition: Definition {
            places: draft.plugs,
            ..Definition::default()
        },
        from: Some(draft.object),
        path: Vec::new(),
    };
    let mut tx = db.begin(&ctx, CREATE_MODULES).await?;
    let data = page::preview(&mut tx, &ctx, &[component], None, widget, None).await?;
    Ok(Json(FormPreview {
        code: FormCode {
            scripts,
            places: places.into_iter().map(|place| place.key).collect(),
        },
        data,
    }))
}

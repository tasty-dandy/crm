use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::services::{self, Caller, Secret};
use crm_kernel::{Context, Db, Error, Permission, Result};
use crm_schemas::{Table, WRITE, begin_module, module_lock};
use serde::Deserialize;
use ts_rs::TS;
use uuid::Uuid;

use crate::base::{self, Field, Given, Offer};
use crate::call::{self, Draft, Inputs};
use crate::model::{
    FillInput, FillView, Proposal, Service, ServiceAction, ServiceDraft, ServiceInput,
    ServiceTrial, ServiceTry, ServiceView, Services,
};
use crate::{categories, contracts, fills, store};

pub fn routes(tables: &'static [Table]) -> Router<Db> {
    let fill = move |db, ctx, target, input| fill(tables, db, ctx, target, input);
    let search =
        move |db, ctx, caller, target, input| search(tables, db, ctx, caller, target, input);
    let update =
        move |db, ctx, caller, id, query, input| update(tables, db, ctx, caller, id, query, input);
    Router::new()
        .route("/", get(all).post(create))
        .route("/try", post(try_draft))
        .route("/offers", get(offers))
        .route("/offers/{name}/fields", get(fields))
        .route("/fills", get(every_fill))
        .route("/fills/{target}", put(fill).delete(empty))
        .route("/fills/{target}/search", post(search))
        .nest("/categories", categories::routes())
        .nest("/contracts", contracts::routes())
        .route("/{id}", get(detail).put(update).delete(delete))
        .route("/{id}/try", post(try_saved))
        .route("/{id}/key", put(give_key))
        .route("/{id}/live", put(set_live))
}

async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<Services>> {
    let copy = services::accesses(&db, &ctx).await?.copy;
    let refused = store::may_set(&ctx, copy).err();
    let mut tx = db.begin(&ctx, WRITE).await?;
    let lock = module_lock(&mut tx).await?;
    Ok(Json(Services {
        services: store::all(&mut tx).await?,
        add: ServiceAction::Add.told(lock.as_ref()),
        try_out: ServiceAction::Try.told(refused.as_ref()),
    }))
}

#[derive(Deserialize)]
struct By {
    /// Key of a module: only the services that it can call.
    module: Option<String>,
}

/// Every service and who proposes it, for whoever sets what calls them.
async fn offers(
    State(db): State<Db>,
    ctx: Context,
    Query(By { module }): Query<By>,
) -> Result<Json<Vec<Offer>>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    Ok(Json(base::offers(&mut tx, module.as_deref()).await?))
}

/// What a service asks for in this context: `?object=account`.
async fn fields(
    State(db): State<Db>,
    ctx: Context,
    Path(name): Path<String>,
    Query(given): Query<Given>,
) -> Result<Json<Vec<Field>>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let offer = base::find(&mut tx, &name).await?;
    Ok(Json(offer.fields(&mut tx, &given).await?))
}

async fn detail(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<ServiceView>> {
    Ok(Json(store::view(&db, &ctx, id).await?))
}

/// Whoever cannot save it there is told so first, then what is wrong in it.
async fn checked(
    db: &Db,
    ctx: &Context,
    caller: &Caller,
    input: ServiceInput,
) -> Result<ServiceInput> {
    let mut tx = begin_module(db, ctx).await?;
    let language = store::language(&mut tx).await?;
    drop(tx);
    store::checked(db, ctx, caller, language, input).await
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Json(input): Json<ServiceInput>,
) -> Result<(StatusCode, Json<ServiceView>)> {
    let input = checked(&db, &ctx, &caller, input).await?;
    let mut tx = begin_module(&db, &ctx).await?;
    let id = store::create(&mut tx, input).await?.id;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(store::view(&db, &ctx, id).await?)))
}

#[derive(Deserialize)]
struct Known {
    /// The one that was read.
    version: String,
}

async fn update(
    tables: &'static [Table],
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Path(id): Path<Uuid>,
    Query(Known { version }): Query<Known>,
    Json(input): Json<ServiceInput>,
) -> Result<Json<ServiceView>> {
    let input = checked(&db, &ctx, &caller, input).await?;
    let mut tx = begin_module(&db, &ctx).await?;
    store::update(&mut tx, tables, id, &version, input).await?;
    tx.commit().await?;
    Ok(Json(store::view(&db, &ctx, id).await?))
}

async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = begin_module(&db, &ctx).await?;
    store::delete(&mut tx, id).await?;
    tx.commit().await?;
    services::forget(&db, &ctx, &[id]).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Shows what leaves of a service that someone is writing, or calls it, in a copy.
async fn try_draft(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Json(draft): Json<ServiceDraft>,
) -> Result<Json<ServiceTrial>> {
    let mut tx = begin_module(&db, &ctx).await?;
    let language = store::language(&mut tx).await?;
    if let Some(id) = draft.service {
        store::get(&mut tx, id).await?;
    }
    let definition = draft.definition.checked(language)?;
    store::check_parts(&mut tx, &draft.module, &definition).await?;
    drop(tx);
    let typed = draft.access_key.filter(|key| !key.trim().is_empty());
    let typed = typed
        .map(|key| Secret::new("access_key", &key))
        .transpose()?;
    let of = Draft {
        module: &draft.module,
        definition: &definition,
        saved: draft.service,
        typed,
    };
    let trial = call::drafted(&db, &caller, &ctx, of, draft.asked).await;
    Ok(Json(trial?))
}

/// The service, for whoever sets what its environment has for it: who makes modules in
/// a copy, an administrator in a production.
async fn set_by(db: &Db, ctx: &Context, id: Uuid) -> Result<Service> {
    ctx.require(WRITE)?;
    store::may_set(ctx, services::accesses(db, ctx).await?.copy)?;
    let mut tx = db.begin(ctx, WRITE).await?;
    store::get(&mut tx, id).await
}

/// The same as it is saved.
async fn try_saved(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Path(id): Path<Uuid>,
    Json(asked): Json<ServiceTry>,
) -> Result<Json<ServiceTrial>> {
    let service = set_by(&db, &ctx, id).await?;
    let trial = call::tried(&db, &caller, &ctx, &service, asked).await?;
    Ok(Json(trial))
}

/// The key of this environment only. Nothing ever gives it back.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct ServiceKeyInput {
    access_key: String,
}

async fn give_key(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(ServiceKeyInput { access_key }): Json<ServiceKeyInput>,
) -> Result<StatusCode> {
    let service = set_by(&db, &ctx, id).await?;
    let opening = store::opening(&db, &ctx, &service.definition).await?;
    let way = opening.ok_or(Error::NotFound)?.way;
    if way.key_place().is_none() {
        return Err(Error::NotFound);
    }
    let key = Secret::new("access_key", &access_key)?;
    let site = way.origin();
    services::set_key(&db, &ctx, id, &service.labels, &site, &key).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct ServiceLiveInput {
    live: bool,
}

async fn set_live(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(ServiceLiveInput { live }): Json<ServiceLiveInput>,
) -> Result<StatusCode> {
    let service = set_by(&db, &ctx, id).await?;
    services::set_live(&db, &ctx, id, &service.labels, live).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn every_fill(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<FillView>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(fills::views(&mut tx).await?))
}

async fn fill(
    tables: &'static [Table],
    State(db): State<Db>,
    ctx: Context,
    Path(target): Path<String>,
    Json(input): Json<FillInput>,
) -> Result<StatusCode> {
    let mut tx = begin_module(&db, &ctx).await?;
    fills::save(&mut tx, tables, &target, input).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn empty(
    State(db): State<Db>,
    ctx: Context,
    Path(target): Path<String>,
) -> Result<StatusCode> {
    let mut tx = begin_module(&db, &ctx).await?;
    fills::delete(&mut tx, &target).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct FillSearch {
    text: String,
}

/// What the service of a table finds, for who may add rows to it.
async fn search(
    tables: &'static [Table],
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Path(target): Path<String>,
    Json(FillSearch { text }): Json<FillSearch>,
) -> Result<Json<Vec<Proposal>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let (fill, service) = fills::usable(&mut tx, &ctx, tables, &target).await?;
    // Nothing is kept waiting while the site answers.
    drop(tx);
    let input = service.definition.inputs.first().ok_or(Error::NotFound)?;
    let inputs = Inputs::from_iter([(input.key.clone(), text.trim().into())]);
    let found = call::call(&db, &caller, &ctx, &service, &inputs).await?;
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(fills::proposals(&mut tx, tables, &fill, found).await?))
}

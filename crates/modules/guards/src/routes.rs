use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use crm_kernel::actions::Action;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Error, Permission, Reason, Result};
use serde::Deserialize;
use uuid::Uuid;

use crate::WRITE;
use crate::building::{self, GuardDeed};
use crate::information::{Catalogue, TypeView};
use crate::model::{Group, GuardDetail, GuardInput, GuardUpdate};
use crate::store::{self, Count, Outcome, Record};

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/objects", get(objects))
        .route("/actions", get(actions))
        .route("/records", get(records))
        .route("/count", get(count))
        .route("/try", get(try_on))
        .route("/{id}/leaving", get(leaving))
        .route("/{id}", get(detail).put(update).delete(delete))
}

/// Every member can read them: what they see depends on them.
async fn list(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<GuardDetail>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let guards = store::all(&mut tx).await?;
    Ok(Json(store::details(&mut tx, guards).await?))
}

/// What the conditions can be about.
async fn objects(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<TypeView>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(Catalogue::load(&mut tx).await?.view()))
}

/// The buttons of the screens about the guards.
async fn actions(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Action<GuardDeed>>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(building::actions(&mut tx).await?))
}

async fn detail(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<GuardDetail>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let guard = store::get(&mut tx, id).await?;
    one(store::details(&mut tx, vec![guard]).await?)
}

fn one(details: Vec<GuardDetail>) -> Result<Json<GuardDetail>> {
    details.into_iter().next().map(Json).ok_or(Error::NotFound)
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<GuardInput>,
) -> Result<(StatusCode, Json<GuardDetail>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let guard = store::create(&mut tx, input).await?;
    let detail = one(store::details(&mut tx, vec![guard]).await?)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, detail))
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<GuardUpdate>,
) -> Result<Json<GuardDetail>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let guard = store::update(&mut tx, id, input).await?;
    let detail = one(store::details(&mut tx, vec![guard]).await?)?;
    tx.commit().await?;
    Ok(detail)
}

async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    store::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Conditions that may not be saved yet. These calls change nothing, so they are
/// in the address: they still work when nothing can be added any more.
#[derive(Deserialize)]
struct Asked {
    object: String,
    /// Type of the other record, and one of them.
    other: Option<String>,
    other_id: Option<Uuid>,
    /// In JSON.
    definition: String,
    /// The one to try on.
    record: Option<Uuid>,
}

/// Those that a guard would have instead of its own.
#[derive(Deserialize)]
struct Next {
    /// In JSON.
    definition: String,
}

fn parsed(definition: &str) -> Result<Group> {
    serde_json::from_str(definition).map_err(|error| Error::BadRequest {
        status: StatusCode::BAD_REQUEST,
        detail: error.to_string(),
    })
}

/// How many records meet the conditions, for the person who asks.
async fn count(
    State(db): State<Db>,
    ctx: Context,
    Query(asked): Query<Asked>,
) -> Result<Json<Count>> {
    let definition = parsed(&asked.definition)?;
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let (catalogue, guard) = store::checked(&mut tx, asked.object, asked.other, definition).await?;
    let count = store::count(&mut tx, &ctx, &catalogue, &guard, asked.other_id).await?;
    Ok(Json(count))
}

/// How many records a guard would leave out with other conditions, among those it lets in.
/// Only for one that needs no other record.
async fn leaving(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(next): Query<Next>,
) -> Result<Json<i64>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let guard = store::get(&mut tx, id).await?;
    if guard.other.is_some() {
        return Err(Error::invalid(crate::Reason::OtherRecordNeeded));
    }
    let definition = parsed(&next.definition)?;
    let object = guard.object.clone();
    let (catalogue, next) = store::checked(&mut tx, object, None, definition).await?;
    let leaving = store::leaving(&mut tx, &ctx, &catalogue, &guard, &next).await?;
    Ok(Json(leaving))
}

/// Whether a record meets the conditions, one by one.
async fn try_on(
    State(db): State<Db>,
    ctx: Context,
    Query(asked): Query<Asked>,
) -> Result<Json<Outcome>> {
    let definition = parsed(&asked.definition)?;
    let id = asked.record;
    let id = id.ok_or_else(|| Error::invalid(Reason::Required).on("record"))?;
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let (catalogue, guard) = store::checked(&mut tx, asked.object, asked.other, definition).await?;
    let outcome = store::try_on(&mut tx, &ctx, &catalogue, &guard, id, asked.other_id).await?;
    Ok(Json(outcome))
}

#[derive(Deserialize)]
struct Search {
    object: String,
    #[serde(default)]
    search: String,
    /// Only this one, even archived.
    id: Option<Uuid>,
}

/// Some records to try conditions on.
async fn records(
    State(db): State<Db>,
    ctx: Context,
    Query(Search { object, search, id }): Query<Search>,
) -> Result<Json<Vec<Record>>> {
    if search.contains('\0') {
        return Err(Error::invalid(Reason::ForbiddenCharacter).on("search"));
    }
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(
        store::records(&mut tx, &ctx, &object, &search, id).await?,
    ))
}

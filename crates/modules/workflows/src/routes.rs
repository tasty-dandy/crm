use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use crm_guards::Catalogue;
use crm_kernel::actions::Action;
use crm_kernel::culture::Labels;
use crm_kernel::events::BUSINESS;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, OWN_PREFIX, Permission, Result, TenantTx};
use crm_presets::{Sharing, Way};
use crm_services::Field;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::building::{self, WorkflowDeed};
use crate::composing::{self, ComposeInput, ComposedText};
use crate::following::{self, Added, Followed, InProgress, Press, WithGuard};
use crate::forcing::{self, Force};
use crate::moving::{self, Choices, Move};
use crate::objects::OVERDUE;
use crate::person;
use crate::sources::{self, Relation, Single};
use crate::store::{self, Workflow, WorkflowInput, WorkflowUpdate};
use crate::turns::{self, Candidate};
use crate::versions::{self, Followers, Version};

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(list))
        .route("/events", get(all_events))
        .route("/with_guard/{key}", get(with_guard))
        .route("/actions", get(actions))
        .route("/relations/{object}", get(relations))
        .route("/person", get(person_fields))
        .route("/turns/{team}", get(turns))
        .route("/single/{object}", get(single))
        .route("/records/{object}/{id}", get(followed))
        .route("/compose/{object}/{id}", post(compose))
        .route("/failures/{id}/retry", post(retry))
        .route("/calls/{id}/retry", post(call_again))
        .route("/instances/{id}/press", post(press))
        .route("/instances/{id}/records", post(add_record))
        .route("/instances/{id}/force", post(force))
        .route(
            "/instances/{id}/move",
            get(move_choices).post(change_version),
        )
        .route("/versions/of/{id}", get(versions))
        .route("/versions/{id}/records", get(followers))
        .route("/{module}", post(create))
        .route("/{module}/{key}", put(update).delete(delete))
}

/// A workflow, and the records that follow it.
#[derive(Serialize, TS)]
#[ts(export)]
struct WorkflowDetail {
    #[serde(flatten)]
    workflow: Workflow,
    /// The latest version first. None for whoever does not see these records.
    in_progress: Option<Vec<InProgress>>,
}

async fn details(tx: &mut TenantTx, workflows: Vec<Workflow>) -> Result<Vec<WorkflowDetail>> {
    if workflows.is_empty() {
        return Ok(Vec::new());
    }
    let records = tx.records().await?;
    let mut in_progress = following::in_progress(tx).await?;
    let sees = |object: &str| {
        let mut records = records.iter();
        let record = records.find(|record| record.object.name == object);
        record.is_some_and(|record| tx.allows(record.table.read))
    };
    let detail = |workflow: Workflow| WorkflowDetail {
        in_progress: sees(&workflow.object)
            .then(|| in_progress.remove(&workflow.id).unwrap_or_default()),
        workflow,
    };
    Ok(workflows.into_iter().map(detail).collect())
}

/// Every member can read them, as the other settings.
async fn list(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<WorkflowDetail>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let all = store::all(&mut tx).await?;
    Ok(Json(details(&mut tx, all).await?))
}

/// What can be done with them, for the screens.
async fn actions(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Action<WorkflowDeed>>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(building::actions(&mut tx).await?))
}

/// How someone would be chosen in a team, and for which field.
#[derive(Deserialize, TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
struct TeamTurnQuery {
    /// Type of the records, and their field.
    object: String,
    field: String,
    way: Way,
    guard: Option<String>,
    most: Option<u32>,
}

/// Where everyone of a team is: who receives the next record. For who sets this.
async fn turns(
    State(db): State<Db>,
    ctx: Context,
    Path(team): Path<Uuid>,
    Query(asked): Query<TeamTurnQuery>,
) -> Result<Json<Vec<Candidate>>> {
    let mut tx = db.begin(&ctx, crm_schemas::WRITE).await?;
    let sharing = Sharing {
        team,
        way: asked.way,
        guard: asked.guard.filter(|guard| !guard.is_empty()),
        most: asked.most,
        otherwise: None,
    };
    let counted = (asked.object.as_str(), asked.field.as_str());
    Ok(Json(turns::look(&mut tx, counted, &sharing).await?))
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Path(module): Path<String>,
    Json(input): Json<WorkflowInput>,
) -> Result<(StatusCode, Json<Workflow>)> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    let created = store::create(&mut tx, module, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path((module, key)): Path<(String, String)>,
    Json(input): Json<WorkflowUpdate>,
) -> Result<Json<Workflow>> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    let saved = store::update(&mut tx, (&module, &key), input).await?;
    tx.commit().await?;
    Ok(Json(saved))
}

async fn delete(
    State(db): State<Db>,
    ctx: Context,
    Path((module, key)): Path<(String, String)>,
) -> Result<StatusCode> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    store::delete(&mut tx, &module, &key).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// An event that a workflow can wait for.
#[derive(Serialize, TS)]
#[ts(export)]
struct WorkflowEvent {
    /// E.g. `account.created`.
    name: String,
    /// Its type of record, then what it is called. One that the tenant made has its module
    /// instead.
    of: String,
    object: Labels,
    labels: Labels,
    /// Key of the module that brings it, when the tenant made it: it can be sent from any
    /// record, which then starts or advances.
    module: Option<String>,
    /// The types of record that it is about: those that can start or advance with it. None
    /// for one that the tenant made.
    about: Vec<&'static str>,
    /// What people give with one that the tenant made, under the keys that an action reads
    /// them with. None for the others.
    fields: Vec<Field>,
}

async fn all_events(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<WorkflowEvent>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let catalogue = Catalogue::load(&mut tx).await?;
    let records = || catalogue.records().iter().map(|record| record.object.name);
    let events = store::heard(&catalogue).map(|(object, event)| WorkflowEvent {
        name: event.name().to_owned(),
        of: object.name.to_owned(),
        object: object.names.into(),
        labels: event.names().into(),
        module: None,
        about: match event.name() == OVERDUE.name() {
            true => records().collect(),
            false => {
                let related = event.related().iter().copied();
                [object.name].into_iter().chain(related).collect()
            }
        },
        fields: Vec::new(),
    });
    let mut events: Vec<_> = events.collect();
    let modules = crm_schemas::module_names(&mut tx).await?;
    for event in crm_schemas::business_events(&mut tx).await? {
        events.push(WorkflowEvent {
            name: format!("{BUSINESS}.{}", event.key),
            of: format!("{OWN_PREFIX}{}.{BUSINESS}", event.module),
            object: modules.get(&event.module).cloned().unwrap_or_default(),
            labels: event.labels,
            module: Some(event.module),
            about: Vec::new(),
            fields: sources::event_fields(&mut tx, &event.key).await?,
        });
    }
    Ok(Json(events))
}

/// The workflows whose records in progress look at this guard.
async fn with_guard(
    State(db): State<Db>,
    ctx: Context,
    Path(key): Path<String>,
) -> Result<Json<Vec<WithGuard>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(following::with_guard(&mut tx, &key).await?))
}

async fn followed(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id)): Path<(String, Uuid)>,
) -> Result<Json<Followed>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(following::followed(&mut tx, &object, id).await?))
}

/// Changes nothing: it is what a text would give for this record.
async fn compose(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id)): Path<(String, Uuid)>,
    Json(input): Json<ComposeInput>,
) -> Result<Json<ComposedText>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(composing::compose(&mut tx, &object, id, input).await?))
}

async fn press(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<Press>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    following::press(&mut tx, id, input).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The record counts among those of the workflow from now on.
async fn add_record(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<Added>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    following::add_record(&mut tx, id, input).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The record goes on although the condition is not met.
async fn force(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<Force>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    forcing::force(&mut tx, id, input).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Where the record can go in the version of today.
async fn move_choices(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Choices>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    Ok(Json(moving::choices(&mut tx, id).await?))
}

async fn change_version(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<Move>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    moving::change_version(&mut tx, id, input).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The versions of a workflow that records follow now, by the id of the workflow.
async fn versions(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Version>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(versions::of(&mut tx, id).await?))
}

#[derive(Deserialize)]
struct After {
    after: Option<Uuid>,
}

async fn followers(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(page): Query<After>,
) -> Result<Json<Followers>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(versions::followers(&mut tx, id, page.after).await?))
}

async fn retry(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    following::retry(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn call_again(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    following::call_again(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The records that those of a type lead to, that an action can use.
async fn relations(
    State(db): State<Db>,
    ctx: Context,
    Path(object): Path<String>,
) -> Result<Json<Vec<Relation>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let catalogue = Catalogue::load(&mut tx).await?;
    Ok(Json(sources::relations(&catalogue, &object)))
}

/// What an action can be given of the person who makes the passage.
async fn person_fields(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Field>>> {
    db.begin(&ctx, Permission::Member).await?;
    Ok(Json(person::fields()))
}

/// The fields that an event can find a record of this type by, with their value.
async fn single(
    State(db): State<Db>,
    ctx: Context,
    Path(object): Path<String>,
) -> Result<Json<Vec<Single>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let catalogue = Catalogue::load(&mut tx).await?;
    let all = sources::single(&mut tx, &catalogue, &object).await?;
    Ok(Json(all.into_iter().map(Single::from).collect()))
}

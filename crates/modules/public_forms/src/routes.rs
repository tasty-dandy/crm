//! What the administrators of a tenant do with its forms.

use std::collections::{HashMap, HashSet};

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::routing::{get, put};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use crm_kernel::actions::Action;
use crm_kernel::culture::Labels;
use crm_kernel::events::{IncomingError, RetentionDone};
use crm_kernel::fields::{Field, Kind};
use crm_kernel::http::{Json, Path};
use crm_kernel::receivers::{self, ReceiverView};
use crm_kernel::uses::Usage;
use crm_kernel::{Context, Db, Permission, Result, TenantTx};
use crm_schemas::{Table, block_of, needs_of};
use crm_transactions::row_field;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::asking::{self, Asked, Record};
use crate::building::FormDeed;
use crate::form::{Consent, Form, FormInput, Question};
use crate::receiving::PublicForm;
use crate::store::{self, Opening};

/// Deposits shown at once.
const PAGE: i64 = 25;

/// The tables that tenants can extend.
type Tables = &'static [Table];

pub fn routes(tables: Tables) -> Router<Db> {
    Router::new()
        .route("/forms", get(list).post(create))
        .route("/forms/actions", get(actions))
        .route("/modules/{module}/objects", get(objects))
        .route("/forms/{id}", put(update).delete(delete))
        .route("/forms/{id}/opening", put(open))
        .route("/forms/{id}/sites", put(set_sites))
        .route("/forms/{id}/address", get(address))
        .route("/forms/{id}/preview", get(preview))
        .route("/forms/{id}/deposits", get(deposits))
        .layer(Extension(tables))
}

/// A form, with what it is in this environment.
#[derive(Serialize, TS)]
#[ts(export, rename = "PublicFormView")]
struct FormView {
    id: Uuid,
    /// Key of the module that brings it.
    module: String,
    key: String,
    labels: Labels,
    object: String,
    /// One of these records.
    one: Option<Labels>,
    rule: Option<String>,
    /// Key of the event that it sends, and what listens to it.
    event: String,
    heard_by: Vec<Usage>,
    questions: Vec<Question>,
    #[ts(type = "Record<string, unknown>")]
    presets: Map<String, Value>,
    languages: Vec<crm_kernel::culture::Language>,
    thanks: Option<Labels>,
    page: Option<String>,
    closed: Option<Labels>,
    consent: Option<Consent>,
    campaign: bool,
    version: i32,
    open: bool,
    sites: Vec<String>,
    /// What a new record needs, and that nothing gives here: each deposit that makes one
    /// waits for someone.
    lacks: Vec<Labels>,
    actions: Vec<Action<FormDeed>>,
}

async fn view(tx: &mut TenantTx, form: Form, opening: Opening) -> Result<FormView> {
    let record = Record::find(tx, &form.object).await?;
    let heard_by = store::listening(tx, &form).await?;
    let input = form.clone().into_input();
    let lacks = record.iter().flat_map(|record| record.lacks(&input));
    let lacks = lacks.map(|field| field.labels.clone()).collect();
    let actions = deeds_of(tx, opening.open).await?;
    Ok(FormView {
        id: form.id,
        module: form.module,
        key: form.key,
        labels: form.labels,
        one: record.map(|record| record.labels()),
        object: form.object,
        rule: form.rule,
        event: form.event,
        heard_by,
        questions: form.questions,
        presets: form.presets,
        languages: form.languages,
        thanks: form.thanks,
        page: form.page,
        closed: form.closed,
        consent: form.consent,
        campaign: form.campaign,
        version: form.version,
        open: opening.open,
        sites: opening.sites,
        lacks,
        actions,
    })
}

/// With a form that is there. Whether it is open belongs to each environment: only an
/// administrator says so, and a production does not need a change of its settings for it.
async fn deeds_of(tx: &mut TenantTx, is_open: bool) -> Result<Vec<Action<FormDeed>>> {
    let settings = crm_schemas::module_lock(tx).await?;
    let here = tx.context().require(Permission::Admin).err();
    let turn = match is_open {
        true => FormDeed::Close,
        false => FormDeed::Open,
    };
    let of_settings = [FormDeed::Change, FormDeed::Delete]
        .map(|one| Action::new(one, one.names(), settings.as_ref()));
    let of_here = [turn, FormDeed::Sites].map(|one| Action::new(one, one.names(), here.as_ref()));
    Ok(of_settings.into_iter().chain(of_here).collect())
}

/// Every member can read them, as the other settings.
async fn list(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<FormView>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let mut openings = store::openings(&mut tx).await?;
    let mut views = Vec::new();
    for form in store::all(&mut tx).await? {
        let opening = openings.remove(&form.id).unwrap_or_default();
        views.push(view(&mut tx, form, opening).await?);
    }
    Ok(Json(views))
}

/// What can be done without one.
async fn actions(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Action<FormDeed>>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let lock = crm_schemas::module_lock(&mut tx).await?;
    let add = FormDeed::Add;
    Ok(Json(vec![Action::new(add, add.names(), lock.as_ref())]))
}

/// Records that a form can be about.
#[derive(Serialize, TS)]
#[ts(export, rename = "PublicFormObject")]
struct ObjectView {
    object: String,
    labels: Labels,
    /// The exact duplicate rules that can find one.
    rules: Vec<RuleView>,
    /// What can be asked, as it would be.
    fields: Vec<Offered>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "PublicFormRule")]
struct RuleView {
    key: String,
    labels: Labels,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "PublicFormField")]
struct Offered {
    #[serde(flatten)]
    asked: Asked,
    /// A new record needs it.
    needed: bool,
}

async fn objects(
    State(db): State<Db>,
    ctx: Context,
    Path(module): Path<String>,
) -> Result<Json<Vec<ObjectView>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let needs = needs_of(&mut tx, &module).await?;
    let records = tx.records().await?;
    let mut all = Vec::new();
    for record in records.iter() {
        let name = record.object.name;
        let is_known = record.object.properties.is_some();
        // Those of the program come after: most forms are about what the module brings.
        if !is_known || !store::is_in_reach(&module, &needs, name) {
            continue;
        }
        let Some(record) = Record::find(&mut tx, name).await? else {
            continue;
        };
        let record = record.within(&module, &needs);
        let rules = store::rules(&mut tx, &record).await?.into_iter();
        // A record can do without the rows that go with it.
        let fields = record
            .asked()
            .filter(|field| row_field(&field.key).is_none());
        let fields: Vec<Field> = fields.cloned().collect();
        let asked = asking::offered(&mut tx, &record).await?;
        let needed = |asked: &Asked| {
            let mut fields = fields.iter();
            let field = fields.find(|field| field.key == asked.field);
            // The program chooses one of its own.
            field.is_some_and(|field| field.required && field.kind != Kind::Choice)
        };
        all.push(ObjectView {
            object: name.to_owned(),
            labels: record.labels(),
            rules: rules
                .map(|(key, labels)| RuleView { key, labels })
                .collect(),
            fields: asked
                .into_iter()
                .map(|asked| Offered {
                    needed: needed(&asked),
                    asked,
                })
                .collect(),
        });
    }
    all.sort_by_key(|one| block_of(&one.object) != module);
    Ok(Json(all))
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct NewPublicForm {
    module: String,
    /// Made from its name. Neither ever changes.
    key: String,
    form: FormInput,
}

async fn create(
    State(db): State<Db>,
    Extension(tables): Extension<Tables>,
    ctx: Context,
    Json(input): Json<NewPublicForm>,
) -> Result<(StatusCode, Json<FormView>)> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    let made = store::create(&mut tx, tables, &input.module, &input.key, input.form);
    let made = made.await?;
    let view = view(&mut tx, made, Opening::default()).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(view)))
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct PublicFormUpdate {
    /// The one that was read.
    version: i32,
    form: FormInput,
}

async fn update(
    State(db): State<Db>,
    Extension(tables): Extension<Tables>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<PublicFormUpdate>,
) -> Result<Json<FormView>> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    let saved = store::update(&mut tx, tables, id, input.version, input.form).await?;
    let opening = store::opening(&mut tx, id).await?;
    let view = view(&mut tx, saved, opening).await?;
    tx.commit().await?;
    Ok(Json(view))
}

async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    store::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct PublicFormOpening {
    open: bool,
}

async fn open(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<PublicFormOpening>,
) -> Result<Json<FormView>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    if input.open {
        // Nobody could send it without what seals its pages.
        db.seal(id, "")?;
    }
    let before = store::opening(&mut tx, id).await?;
    let wanted = Opening {
        open: input.open,
        ..before
    };
    opened(tx, id, wanted).await
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct PublicFormSites {
    sites: Vec<String>,
}

async fn set_sites(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<PublicFormSites>,
) -> Result<Json<FormView>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let before = store::opening(&mut tx, id).await?;
    let wanted = Opening {
        sites: input.sites,
        ..before
    };
    opened(tx, id, wanted).await
}

async fn opened(mut tx: TenantTx, id: Uuid, wanted: Opening) -> Result<Json<FormView>> {
    let opening = store::set_opening(&mut tx, id, wanted).await?;
    let form = store::find(&mut tx, id).await?;
    let view = view(&mut tx, form, opening).await?;
    tx.commit().await?;
    Ok(Json(view))
}

/// Made the first time that someone looks at it: each environment has its own.
async fn address(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<ReceiverView>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let form = store::find(&mut tx, id).await?;
    drop(tx);
    Ok(Json(receivers::of_service(&db, &ctx, id, &form.key).await?))
}

/// As a visitor would see it, open or not.
async fn preview(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<PublicForm>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let form = store::find(&mut tx, id).await?;
    Ok(Json(PublicForm::of(&mut tx, &form, true).await?))
}

#[derive(Deserialize)]
struct Before {
    /// Id of the last one already read.
    before: Option<Uuid>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "PublicFormDeposits")]
struct Deposits {
    /// The last one first.
    items: Vec<Deposit>,
    /// Whether there are others after them.
    more: bool,
}

/// What became of the answers of someone.
#[derive(Serialize, TS)]
#[ts(export, rename = "PublicFormDeposit")]
struct Deposit {
    /// Of its message.
    id: Uuid,
    received_at: DateTime<Utc>,
    /// The first thing that they wrote, while it is kept.
    from: Option<String>,
    state: DepositState,
    /// The record, for whoever sees it.
    record: Option<DepositRecord>,
    /// How many empty fields were filled in, in one that was there.
    filled: i32,
    /// Archived records that are the same one, and others that look like it.
    #[ts(type = "number")]
    alike: i64,
    error: Option<IncomingError>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "PublicFormDepositState")]
enum DepositState {
    /// It waits for its turn.
    Coming,
    Created,
    Found,
    /// Someone has to do something: see `error`.
    Waiting,
    /// Nobody will do it any more.
    Abandoned,
    /// What it said is gone, and nothing tells what it made.
    Gone,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "PublicFormDepositRecord")]
struct DepositRecord {
    object: String,
    id: Uuid,
    name: String,
}

#[derive(sqlx::FromRow)]
struct Line {
    event_id: Uuid,
    received_at: DateTime<Utc>,
    answers: Option<Jsonb<Map<String, Value>>>,
    waits: bool,
    abandoned: bool,
    error: Option<Jsonb<IncomingError>>,
    done: Option<RetentionDone>,
    record_id: Option<Uuid>,
    created: Option<bool>,
    filled: Option<i32>,
    alike: i64,
}

async fn deposits(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(page): Query<Before>,
) -> Result<Json<Deposits>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let form = store::find(&mut tx, id).await?;
    let mut lines: Vec<Line> = sqlx::query_as(
        "SELECT i.event_id, i.received_at,
                CASE WHEN jsonb_typeof(i.content -> 'answers') = 'object'
                     THEN i.content -> 'answers' END AS answers,
                i.process_at IS NOT NULL OR i.replay_at IS NOT NULL AS waits,
                i.abandoned_at IS NOT NULL AS abandoned, i.error, r.done,
                d.record_id, d.created, d.filled,
                COALESCE(cardinality(d.archived) + cardinality(d.alike), 0)::bigint AS alike
         FROM kernel.incoming i
             LEFT JOIN public_forms.deposits d USING (event_id)
             LEFT JOIN kernel.incoming_retention r USING (event_id)
         WHERE i.service_id = $1 AND ($2::uuid IS NULL OR i.event_id < $2)
         ORDER BY i.event_id DESC LIMIT $3",
    )
    .bind(id)
    .bind(page.before)
    .bind(PAGE + 1)
    .fetch_all(tx.conn())
    .await?;
    let more = lines.len() > usize::try_from(PAGE).unwrap_or(usize::MAX);
    if more {
        lines.pop();
    }
    let ids: HashSet<Uuid> = lines.iter().filter_map(|line| line.record_id).collect();
    let names = match Record::find(&mut tx, &form.object).await? {
        Some(record) => {
            let ids: Vec<Uuid> = ids.into_iter().collect();
            crm_schemas::record_names(&mut tx, &record.record, &ids).await?
        }
        None => HashMap::new(),
    };
    let items = lines.into_iter().map(|line| {
        let record = line.record_id.and_then(|id| {
            Some(DepositRecord {
                object: form.object.clone(),
                id,
                name: names.get(&id)?.clone(),
            })
        });
        Deposit {
            id: line.event_id,
            received_at: line.received_at,
            from: line
                .answers
                .as_ref()
                .and_then(|all| first_words(&form, all)),
            state: state(&line),
            record,
            filled: line.filled.unwrap_or_default(),
            alike: line.alike,
            error: line.error.map(|error| error.0),
        }
    });
    Ok(Json(Deposits {
        items: items.collect(),
        more,
    }))
}

fn state(line: &Line) -> DepositState {
    match (line.created, &line.error) {
        (Some(true), _) => DepositState::Created,
        (Some(false), _) => DepositState::Found,
        _ if line.abandoned => DepositState::Abandoned,
        _ if line.done.is_some() => DepositState::Gone,
        _ if line.waits => DepositState::Coming,
        (None, Some(_)) => DepositState::Waiting,
        // The form was changed or brought back since: nothing tells what it made.
        (None, None) => DepositState::Gone,
    }
}

fn first_words(form: &Form, answers: &Map<String, Value>) -> Option<String> {
    let mut words = form.questions.iter().filter_map(|question| {
        let text = answers.get(&question.field)?.as_str()?;
        Some(text.chars().take(100).collect::<String>())
    });
    words.next()
}

use std::sync::Arc;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use crm_kernel::http::{Json, Path};
use crm_kernel::{Context, Db, Error, Permission, Reason as Common, Result};
use crm_schemas::Table;
use crm_webhooks::MAX_MESSAGE;
use serde::Deserialize;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::model::{Step, refusal, unknown_in};
use crate::review::{self, Review};
use crate::store::{self, TransactionInput, TransactionShown, TransactionUpdate};
use crate::trial::{self, Trial, TrialInput, Turns};

type Tables = Extension<&'static [Table]>;

pub fn routes(tables: &'static [Table]) -> Router<Db> {
    Router::new()
        .route("/", get(list))
        .route("/{module}", post(create))
        .route(
            "/{module}/trial",
            // A message takes more room once it is written in another one.
            post(try_out).layer(DefaultBodyLimit::max(4 * MAX_MESSAGE)),
        )
        // No module has such a key.
        .route("/to-review", get(reviews))
        .route("/{module}/{id}", put(update).delete(delete))
        .route("/{module}/{id}/checked", post(check))
        .layer(Extension(Arc::new(Turns::default())))
        .layer(Extension(tables))
}

/// Every member can read them, as the other settings.
async fn list(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<TransactionShown>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(store::all(&mut tx).await?))
}

/// What was copied to a new version of a contract, and whether someone has to look at it.
async fn reviews(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Review>>> {
    Ok(Json(review::all(&db, &ctx).await?))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "TransactionCheckInput")]
struct CheckInput {
    /// Of the transaction that was read.
    version: i32,
}

/// Someone looked at it, and it does what it has to.
async fn check(
    State(db): State<Db>,
    ctx: Context,
    Path((module, id)): Path<(String, Uuid)>,
    Json(input): Json<CheckInput>,
) -> Result<Json<TransactionShown>> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    let checked = store::check(&mut tx, &module, id, input.version).await?;
    tx.commit().await?;
    Ok(Json(checked))
}

/// Refuses a script that cannot work. No transaction is open meanwhile.
async fn check_scripts(db: &Db, ctx: &Context, steps: &[Step]) -> Result<()> {
    // Only for those who can save them: a script takes the turn of another one.
    let tenant = crm_schemas::begin_module(db, ctx).await?.tenant_id();
    for (rank, step) in steps.iter().enumerate().take(crate::model::MAX_STEPS) {
        let at = format!("steps[{rank}].script");
        if step.script.trim().is_empty() {
            return Err(Error::invalid(Common::Required).on(at));
        }
        let reads = match db.scripts().reads(tenant, &step.script).await {
            Ok(reads) => reads,
            Err(failure) => {
                let reason = refusal(failure).ok_or(Error::Unavailable)?;
                return Err(Error::invalid(reason).on(at));
            }
        };
        if let Some(name) = unknown_in(&reads, rank) {
            return Err(Error::invalid(Reason::TransactionReads { name }).on(at));
        }
    }
    Ok(())
}

async fn create(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(module): Path<String>,
    Json(input): Json<TransactionInput>,
) -> Result<(StatusCode, Json<TransactionShown>)> {
    check_scripts(&db, &ctx, &input.steps).await?;
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    let created = store::create(&mut tx, tables, module, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn update(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path((module, id)): Path<(String, Uuid)>,
    Json(input): Json<TransactionUpdate>,
) -> Result<Json<TransactionShown>> {
    check_scripts(&db, &ctx, &input.steps).await?;
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    let saved = store::update(&mut tx, tables, (&module, id), input).await?;
    tx.commit().await?;
    Ok(Json(saved))
}

/// What these steps would do with this message, saved or not. Nothing of it is kept.
async fn try_out(
    State(db): State<Db>,
    Extension(tables): Tables,
    Extension(turns): Extension<Arc<Turns>>,
    ctx: Context,
    Path(module): Path<String>,
    Json(input): Json<TrialInput>,
) -> Result<Json<Trial>> {
    // Only for those who can save them, where they can be saved.
    let tenant = crm_schemas::begin_module(&db, &ctx).await?.tenant_id();
    if input.message.len() > MAX_MESSAGE {
        let max = MAX_MESSAGE;
        return Err(Error::invalid(Reason::TransactionMessageTooLarge { max }).on("message"));
    }
    let _turn = turns.take(tenant).await?;
    check_scripts(&db, &ctx, &input.steps).await?;
    Ok(Json(trial::play(&db, &ctx, tables, &module, input).await?))
}

async fn delete(
    State(db): State<Db>,
    ctx: Context,
    Path((module, id)): Path<(String, Uuid)>,
) -> Result<StatusCode> {
    let mut tx = crm_schemas::begin_module(&db, &ctx).await?;
    store::delete(&mut tx, &module, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

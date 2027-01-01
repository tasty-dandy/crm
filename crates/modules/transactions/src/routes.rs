use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use crm_kernel::http::{Json, Path};
use crm_kernel::{Context, Db, Error, Permission, Reason as Common, Result};
use crm_schemas::Table;
use uuid::Uuid;

use crate::Reason;
use crate::model::{Step, refusal, unknown_in};
use crate::store::{self, TransactionInput, TransactionShown, TransactionUpdate};

type Tables = Extension<&'static [Table]>;

pub fn routes(tables: &'static [Table]) -> Router<Db> {
    Router::new()
        .route("/", get(list))
        .route("/{module}", post(create))
        .route("/{module}/{id}", put(update).delete(delete))
        .layer(Extension(tables))
}

/// Every member can read them, as the other settings.
async fn list(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<TransactionShown>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(store::all(&mut tx).await?))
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

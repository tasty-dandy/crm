//! For the administrators of a tenant: the journal, the catalogue of events, and those set
//! aside after too many failures.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

use super::catalogue::{Catalogue, ObjectView};
use super::dispatch::Listener;
use super::{blockages, coming, journal};
use crate::culture::{Labels, Names};
use crate::http::{Json, Path};
use crate::{Context, Db, Error, Permission, Result};

pub(super) struct Known {
    pub catalogue: Catalogue,
    pub listeners: Vec<Arc<dyn Listener>>,
}

pub(crate) fn routes(catalogue: Catalogue, listeners: Vec<Arc<dyn Listener>>) -> Router<Db> {
    Router::new()
        .route("/events", get(journal::list))
        .route("/events/{id}", get(journal::detail))
        .route("/events/authors", get(journal::authors))
        .route("/events/counts", get(journal::counts))
        .route("/events/incoming", get(journal::incoming))
        .route("/events/coming", get(coming::list))
        .route("/events/coming/choices", get(coming::choices))
        .route("/events/blockages", get(blockages::list))
        .route("/events/blockages/summary", get(blockages::summary))
        .route("/events/blockages/progress", get(blockages::progress))
        .route("/events/blockages/replay", post(blockages::replay))
        .route("/events/blockages/{id}", get(blockages::queue))
        .route("/events/blockages/{id}/abandon", post(blockages::abandon))
        .route("/events/catalogue", get(list))
        .route("/events/catalogue/{event}", get(journal::example))
        .route("/events/failures", get(failures))
        .route("/events/failures/{id}/retry", post(retry))
        .layer(Extension(Arc::new(Known {
            catalogue,
            listeners,
        })))
}

async fn list(
    State(db): State<Db>,
    Extension(known): Extension<Arc<Known>>,
    ctx: Context,
) -> Result<Json<Vec<ObjectView>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let catalogue = known.catalogue.of(&mut tx).await?;
    // Some have no event of their own: those of another record tell what happens to them.
    let objects = catalogue.objects().filter(|one| !one.events.is_empty());
    Ok(Json(objects.map(Into::into).collect()))
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    listener: String,
    kind: String,
    object_type: String,
    #[sqlx(json(nullable))]
    labels: Option<Labels>,
    object_id: Option<Uuid>,
    occurred_at: DateTime<Utc>,
    set_aside_at: DateTime<Utc>,
    error: Value,
    waiting: i64,
}

/// An event that a module could not handle.
#[derive(Serialize, TS)]
#[ts(export)]
struct EventFailure {
    id: Uuid,
    /// The part of the program that was to handle it. Its name only, if it is
    /// no longer installed.
    listener: String,
    listener_names: Option<Names>,
    event: String,
    event_names: Option<Names>,
    /// Its name when the tenant made it.
    event_labels: Option<Labels>,
    object_type: String,
    object_names: Option<Names>,
    /// The record, if there is one: the tenant can make events without.
    object_id: Option<Uuid>,
    occurred_at: DateTime<Utc>,
    set_aside_at: DateTime<Utc>,
    /// Same form as the `error` of an answer.
    error: Value,
    /// Events of the same object that wait behind this one.
    #[ts(type = "number")]
    waiting: i64,
}

/// The oldest first.
async fn failures(
    State(db): State<Db>,
    Extension(known): Extension<Arc<Known>>,
    ctx: Context,
) -> Result<Json<Vec<EventFailure>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT d.id, d.listener, e.kind,
                COALESCE(e.entity_type, e.object_type) AS object_type, e.entity_id AS object_id,
                CASE WHEN e.object_type = 'event' THEN e.payload -> 'labels' END AS labels,
                e.occurred_at,
                d.set_aside_at, d.error,
                (SELECT count(*) FROM kernel.deliveries w
                 WHERE w.listener = d.listener AND w.object_id = d.object_id
                     AND w.event_id > d.event_id) AS waiting
         FROM kernel.deliveries d JOIN kernel.events e ON e.id = d.event_id
         WHERE d.set_aside_at IS NOT NULL ORDER BY d.event_id LIMIT 100",
    )
    .fetch_all(tx.conn())
    .await?;
    let catalogue = known.catalogue.of(&mut tx).await?;
    let failures = rows.into_iter().map(|row| {
        let listener = known.listeners.iter().find(|l| l.name() == row.listener);
        EventFailure {
            id: row.id,
            listener_names: listener.map(|l| l.names()),
            listener: row.listener,
            event_names: catalogue.event(&row.kind).map(|e| e.names),
            event_labels: row.labels,
            event: row.kind,
            object_names: catalogue.object(&row.object_type).map(|o| o.names),
            object_type: row.object_type,
            object_id: row.object_id,
            occurred_at: row.occurred_at,
            set_aside_at: row.set_aside_at,
            error: row.error,
            waiting: row.waiting,
        }
    });
    Ok(Json(failures.collect()))
}

/// Has an event handled again, then those waiting behind it.
async fn retry(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let found = sqlx::query(
        "UPDATE kernel.deliveries
         SET set_aside_at = NULL, attempts = 0, next_attempt_at = now(), approved = true
         WHERE id = $1 AND set_aside_at IS NOT NULL",
    )
    .bind(id)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if found == 0 {
        return Err(Error::NotFound);
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

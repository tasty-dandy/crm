//! What addresses are used for: a list that each tenant makes its own.
//! Everyone reads it, only administrators change it.

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use chrono::{DateTime, Utc};
use crm_kernel::culture::{self, Labels};
use crm_kernel::http::{Json, Path};
use crm_kernel::{Context, Db, Error, Permission, Reason as Common, Result, TenantTx, events};
use serde::{Deserialize, Serialize};
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::{READ, Reason};

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(list).post(add))
        .route("/order", put(reorder))
        .route("/{id}", put(rename).delete(delete))
        .route("/{id}/archive", post(archive))
        .route("/{id}/restore", post(restore))
}

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct AddressType {
    id: Uuid,
    /// The `kind` of the addresses.
    key: String,
    #[sqlx(json)]
    labels: Labels,
    position: i32,
    archived_at: Option<DateTime<Utc>>,
    /// At least one address has it: it can only be archived.
    used: bool,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct AddressTypeInput {
    labels: Labels,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Order {
    types: Vec<Uuid>,
}

async fn all(tx: &mut TenantTx) -> Result<Vec<AddressType>> {
    Ok(sqlx::query_as(
        "SELECT t.id, t.key, t.labels, t.position, t.archived_at,
                EXISTS (SELECT FROM accounts.addresses a
                        WHERE a.tenant_id = t.tenant_id AND a.kind = t.key) AS used
         FROM accounts.address_types t ORDER BY t.position, t.id",
    )
    .fetch_all(tx.conn())
    .await?)
}

/// The list, that nobody else changes until the end of the transaction.
async fn all_locked(tx: &mut TenantTx) -> Result<Vec<AddressType>> {
    // Never empty: there is always an active type.
    sqlx::query("SELECT FROM accounts.address_types ORDER BY id FOR UPDATE")
        .execute(tx.conn())
        .await?;
    all(tx).await
}

fn find(types: &[AddressType], id: Uuid) -> Result<&AddressType> {
    types.iter().find(|t| t.id == id).ok_or(Error::NotFound)
}

fn check_not_last(types: &[AddressType], id: Uuid) -> Result<()> {
    if types.iter().any(|t| t.archived_at.is_none() && t.id != id) {
        return Ok(());
    }
    Err(Error::conflict(Reason::LastAddressType))
}

async fn check_labels(tx: &mut TenantTx, labels: &Labels, except: Option<Uuid>) -> Result<()> {
    let taken: Option<(String, String, bool)> = sqlx::query_as(
        "SELECT language, theirs.value, archived_at IS NOT NULL
         FROM accounts.address_types, jsonb_each_text(labels) theirs (language, value)
         JOIN jsonb_each_text($2) ours (language, value) USING (language)
         WHERE id IS DISTINCT FROM $1
             AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
         LIMIT 1",
    )
    .bind(except)
    .bind(Jsonb(labels))
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name, archived)) => {
            let reason = Reason::AddressTypeExists { name, archived };
            Err(Error::conflict(reason).on(format!("labels.{language}")))
        }
    }
}

async fn list(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<AddressType>>> {
    let mut tx = db.begin(&ctx, READ).await?;
    Ok(Json(all(&mut tx).await?))
}

async fn add(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<AddressTypeInput>,
) -> Result<(StatusCode, Json<Vec<AddressType>>)> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let language = culture::reference(&mut tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    let types = all_locked(&mut tx).await?;
    check_labels(&mut tx, &labels, None).await?;
    let base: String = sqlx::query_scalar(
        "SELECT COALESCE(NULLIF(btrim(regexp_replace(
             schemas.plain_label($1), '[^a-z0-9]+', '_', 'g'), '_'), ''), 'type')",
    )
    .bind(labels.get(language))
    .fetch_one(tx.conn())
    .await?;
    // Taken by a type renamed since.
    let mut key = base.clone();
    let mut n = 1;
    while types.iter().any(|t| t.key == key) {
        n += 1;
        key = format!("{base}_{n}");
    }
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO accounts.address_types (id, key, labels, position) VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(key)
    .bind(Jsonb(labels))
    .bind(types.iter().map(|t| t.position + 1).max().unwrap_or(0))
    .execute(tx.conn())
    .await?;
    events::record(&mut tx, "address_type.added", id).await?;
    let types = all(&mut tx).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(types)))
}

async fn rename(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<AddressTypeInput>,
) -> Result<Json<Vec<AddressType>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let language = culture::reference(&mut tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    find(&all_locked(&mut tx).await?, id)?;
    check_labels(&mut tx, &labels, Some(id)).await?;
    sqlx::query("UPDATE accounts.address_types SET labels = $2 WHERE id = $1")
        .bind(id)
        .bind(Jsonb(labels))
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, "address_type.renamed", id).await?;
    let types = all(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(types))
}

/// Puts the active types in the given order.
async fn reorder(
    State(db): State<Db>,
    ctx: Context,
    Json(order): Json<Order>,
) -> Result<Json<Vec<AddressType>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let types = all_locked(&mut tx).await?;
    let active = types.iter().filter(|t| t.archived_at.is_none());
    let mut expected: Vec<Uuid> = active.map(|t| t.id).collect();
    let mut given = order.types.clone();
    expected.sort();
    given.sort();
    if given != expected {
        return Err(Error::conflict(Common::ListChanged));
    }
    sqlx::query(
        "UPDATE accounts.address_types t SET position = o.position::int - 1
         FROM unnest($1::uuid[]) WITH ORDINALITY o (id, position)
         WHERE t.id = o.id AND t.position <> o.position - 1",
    )
    .bind(&order.types)
    .execute(tx.conn())
    .await?;
    let types = all(&mut tx).await?;
    if let Some(first) = types.first() {
        events::record(&mut tx, "address_type.reordered", first.id).await?;
    }
    tx.commit().await?;
    Ok(Json(types))
}

/// Deletes a type that no address has.
async fn delete(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<AddressType>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    // Read after the lock: nobody can use the type from now on.
    let types = all_locked(&mut tx).await?;
    if find(&types, id)?.used {
        return Err(Error::conflict(Reason::AddressTypeUsed));
    }
    check_not_last(&types, id)?;
    sqlx::query("DELETE FROM accounts.address_types WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, "address_type.deleted", id).await?;
    let types = all(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(types))
}

async fn archive(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<AddressType>>> {
    set_archived(db, ctx, id, true).await
}

async fn restore(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<AddressType>>> {
    set_archived(db, ctx, id, false).await
}

async fn set_archived(
    db: Db,
    ctx: Context,
    id: Uuid,
    archived: bool,
) -> Result<Json<Vec<AddressType>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let types = all_locked(&mut tx).await?;
    if find(&types, id)?.archived_at.is_some() != archived {
        if archived {
            check_not_last(&types, id)?;
        }
        sqlx::query(
            "UPDATE accounts.address_types SET archived_at = CASE WHEN $2 THEN now() END
             WHERE id = $1",
        )
        .bind(id)
        .bind(archived)
        .execute(tx.conn())
        .await?;
        let kind = if archived {
            "address_type.archived"
        } else {
            "address_type.restored"
        };
        events::record(&mut tx, kind, id).await?;
    }
    let types = all(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(types))
}

/// Checks that an address can get this type, which cannot go until the end of
/// the transaction. `current` is the one it has: accepted even archived.
pub async fn check(tx: &mut TenantTx, key: &str, current: Option<&str>) -> Result<()> {
    let archived: Option<bool> = sqlx::query_scalar(
        "SELECT archived_at IS NOT NULL FROM accounts.address_types WHERE key = $1 FOR SHARE",
    )
    .bind(key)
    .fetch_optional(tx.conn())
    .await?;
    match archived {
        Some(false) => Ok(()),
        Some(true) if current == Some(key) => Ok(()),
        Some(true) => Err(Error::invalid(Reason::AddressTypeArchived).on("kind")),
        None => Err(Error::invalid(Reason::UnknownAddressType).on("kind")),
    }
}

//! Name and address of a tenant, changed by its administrators.

use axum::extract::State;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::operator::slug_error;
use super::{Context, Permission};
use crate::http::Json;
use crate::text::required;
use crate::{Db, Error, Result, events};

/// Sent, then given back as saved.
#[derive(Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct TenantSettings {
    name: String,
    slug: String,
}

pub async fn update(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<TenantSettings>,
) -> Result<Json<TenantSettings>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let name = required("name", input.name)?;
    let slug = input.slug.trim().to_lowercase();
    let id = tx.tenant_id();
    let before: TenantSettings =
        sqlx::query_as("SELECT name, slug FROM kernel.tenants WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_one(tx.conn())
            .await?;
    let updated = sqlx::query_as(
        "UPDATE kernel.tenants SET name = $2, slug = $3 WHERE id = $1 RETURNING name, slug",
    )
    .bind(id)
    .bind(&name)
    .bind(&slug)
    .fetch_one(tx.conn())
    .await;
    let after: TenantSettings = match updated.map_err(slug_error) {
        Ok(after) => after,
        Err(Error::Conflict(reason)) => {
            drop(tx);
            let free: String = sqlx::query_scalar("SELECT kernel.free_slug($1)")
                .bind(&slug)
                .fetch_one(db.pool())
                .await?;
            return Err(Error::Conflict(format!(
                "{reason}. Essayez par exemple {free}"
            )));
        }
        Err(error) => return Err(error),
    };
    if after.name != before.name {
        events::record(&mut tx, "tenant.renamed", id).await?;
    }
    if after.slug != before.slug {
        events::record(&mut tx, "tenant.slug_changed", id).await?;
    }
    tx.commit().await?;
    Ok(Json(after))
}

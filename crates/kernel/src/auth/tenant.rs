//! Name, address and languages of a tenant, changed by its administrators.

use axum::extract::State;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::operator::slug_error;
use super::{Context, Permission, objects};
use crate::culture::Culture;
use crate::http::Json;
use crate::text::required;
use crate::{Db, Error, Reason, Result, events};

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
        Err(Error::Conflict(_)) => {
            drop(tx);
            let free: String = sqlx::query_scalar("SELECT kernel.free_slug($1)")
                .bind(&slug)
                .fetch_one(db.pool())
                .await?;
            let free = Some(free);
            return Err(Error::conflict(Reason::SlugTaken { free }).on("slug"));
        }
        Err(error) => return Err(error),
    };
    if after.name != before.name {
        events::record(&mut tx, objects::TENANT_RENAMED, id).await?;
    }
    if after.slug != before.slug {
        events::record(&mut tx, objects::TENANT_SLUG_CHANGED, id).await?;
    }
    tx.commit().await?;
    Ok(Json(after))
}

/// Sent, then given back as saved.
#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TenantCultures {
    /// Those that members can choose, in any order.
    cultures: Vec<Culture>,
    /// The names that the tenant gives always exist in its language.
    culture: Culture,
}

pub async fn update_cultures(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<TenantCultures>,
) -> Result<Json<TenantCultures>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    // Each one once, in the order of the program.
    let cultures: Vec<Culture> = Culture::ALL
        .iter()
        .copied()
        .filter(|culture| input.cultures.contains(culture))
        .collect();
    if cultures.is_empty() {
        return Err(Error::invalid(Reason::CultureRequired).on("cultures"));
    }
    if !cultures.contains(&input.culture) {
        return Err(Error::invalid(Reason::ClosedCulture).on("culture"));
    }
    let id = tx.tenant_id();
    let changed = sqlx::query(
        "UPDATE kernel.tenants SET cultures = $2, culture = $3
         WHERE id = $1 AND (cultures, culture) IS DISTINCT FROM ($2, $3)",
    )
    .bind(id)
    .bind(&cultures)
    .bind(input.culture)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if changed > 0 {
        events::record(&mut tx, objects::TENANT_CULTURES_CHANGED, id).await?;
    }
    tx.commit().await?;
    Ok(Json(TenantCultures {
        cultures,
        culture: input.culture,
    }))
}

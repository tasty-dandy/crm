//! Name, address, country, languages and time zone of a tenant, changed by its administrators.

use axum::extract::State;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::operator::slug_error;
use super::{Context, Permission, currencies, objects};
use crate::culture::{self, Culture};
use crate::http::Json;
use crate::text::required;
use crate::{Db, Error, Reason, Result, TenantTx, events, timezone};

/// Sent, then given back as saved.
#[derive(Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct TenantSettings {
    name: String,
    slug: String,
    /// ISO2 code of its country of reference. Unchanged if absent. Given back
    /// empty as long as nobody chose one: that of its culture is then used.
    #[serde(default)]
    country: Option<String>,
}

/// What a tenant is, for what is filled with it.
#[derive(Debug)]
pub struct Identity {
    pub name: String,
    /// ISO2 code of its country of reference: the one chosen, or that of its
    /// culture of reference.
    pub country: String,
}

pub async fn identity(tx: &mut TenantTx) -> Result<Identity> {
    let (name, country): (String, Option<String>) =
        sqlx::query_as("SELECT name, country FROM system.tenants WHERE id = $1")
            .bind(tx.tenant_id())
            .fetch_one(&tx.system)
            .await?;
    let country = match country {
        Some(country) => country,
        None => culture::reference(tx).await?.country().to_owned(),
    };
    Ok(Identity { name, country })
}

fn refusal(error: sqlx::Error) -> Error {
    match error.as_database_error().and_then(|e| e.constraint()) {
        Some("tenants_country_known") => Error::invalid(Reason::UnknownCountry).on("country"),
        _ => slug_error(error),
    }
}

pub async fn update(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<TenantSettings>,
) -> Result<Json<TenantSettings>> {
    let name = required("name", input.name)?;
    let slug = input.slug.trim().to_lowercase();
    let country = input
        .country
        .map(|country| country.trim().to_ascii_uppercase());
    // The one that it leaves may be that of its culture, which is in its own database.
    let left = match country {
        None => None,
        Some(_) => {
            let mut tx = db.begin(&ctx, Permission::Admin).await?;
            Some(identity(&mut tx).await?.country)
        }
    };
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let id = tx.tenant_id();
    let before: TenantSettings =
        sqlx::query_as("SELECT name, slug, country FROM system.tenants WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_one(tx.conn())
            .await?;
    let updated = sqlx::query_as(
        "UPDATE system.tenants
         SET name = $2, slug = $3, country = COALESCE($4, country),
             first_country = COALESCE(first_country, CASE WHEN $4 <> $5 THEN $5 END)
         WHERE id = $1 RETURNING name, slug, country",
    )
    .bind(id)
    .bind(&name)
    .bind(&slug)
    .bind(country)
    .bind(left)
    .fetch_one(tx.conn())
    .await;
    let after: TenantSettings = match updated.map_err(refusal) {
        Ok(after) => after,
        Err(Error::Conflict(_)) => {
            drop(tx);
            let free: String = sqlx::query_scalar("SELECT system.free_slug($1)")
                .bind(&slug)
                .fetch_one(db.system())
                .await?;
            let free = Some(free);
            return Err(Error::conflict(Reason::SlugTaken { free }).on("slug"));
        }
        Err(error) => return Err(error),
    };
    if after.name != before.name {
        events::record_system(&mut tx, objects::TENANT_RENAMED, id).await?;
    }
    if after.slug != before.slug {
        events::record_system(&mut tx, objects::TENANT_SLUG_CHANGED, id).await?;
    }
    if after.country != before.country {
        events::record_system(&mut tx, objects::TENANT_COUNTRY_CHANGED, id).await?;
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
    let currencies = currencies::accepted(&mut tx).await?;
    let changed = sqlx::query(
        "UPDATE kernel.settings SET cultures = $1, culture = $2
         WHERE (cultures, culture) IS DISTINCT FROM ($1, $2)",
    )
    .bind(&cultures)
    .bind(input.culture)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if changed > 0 {
        // Its country of reference may follow its language.
        currencies::stay(&mut tx, &currencies).await?;
        events::record(&mut tx, objects::SETTINGS_CULTURES_CHANGED, id).await?;
    }
    tx.commit().await?;
    Ok(Json(TenantCultures {
        cultures,
        culture: input.culture,
    }))
}

/// Sent, then given back as saved.
#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TenantTimezone {
    /// Its IANA name: `Europe/Paris`.
    timezone: String,
}

pub async fn update_timezone(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<TenantTimezone>,
) -> Result<Json<TenantTimezone>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let zone = timezone::named(input.timezone.trim()).map_err(|error| error.on("timezone"))?;
    let id = tx.tenant_id();
    let changed = sqlx::query("UPDATE kernel.settings SET timezone = $1 WHERE timezone <> $1")
        .bind(zone.name())
        .execute(tx.conn())
        .await?
        .rows_affected();
    if changed > 0 {
        events::record(&mut tx, objects::SETTINGS_TIMEZONE_CHANGED, id).await?;
    }
    tx.commit().await?;
    let timezone = zone.name().to_owned();
    Ok(Json(TenantTimezone { timezone }))
}

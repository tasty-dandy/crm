//! External sign-in providers declared by a tenant.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use axum::{Extension, Router};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::oidc::{Oidc, Provider, Service};
use super::{Context, Permission, objects};
use crate::db::SystemTx;
use crate::http::{Json, Path};
use crate::text::required;
use crate::{Db, Error, Reason, Result, events};

pub fn routes(oidc: Arc<Oidc>) -> Router<Db> {
    Router::new()
        .route("/oidc-providers", get(list).post(create))
        .route("/oidc-providers/{id}", put(update))
        .layer(Extension(oidc))
}

/// An active provider, ready to be used.
pub async fn find(tx: &mut SystemTx, service: &Service, id: Uuid) -> Result<Provider> {
    let (issuer, client_id, secret): (String, String, Vec<u8>) = sqlx::query_as(
        "SELECT p.issuer, p.client_id, s.client_secret
         FROM system.oidc_providers p JOIN system.oidc_provider_secrets s ON s.provider_id = p.id
         WHERE p.id = $1 AND p.active",
    )
    .bind(id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or_else(|| Error::invalid(Reason::UnknownProvider).on("provider_id"))?;
    Ok(Provider {
        id,
        issuer,
        client_id,
        client_secret: service.secret_key.decrypt(id, &secret)?,
    })
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    name: String,
    issuer: String,
    client_id: String,
    active: bool,
}

/// The client secret is never shown again.
#[derive(Serialize)]
struct View {
    id: Uuid,
    name: String,
    issuer: String,
    client_id: String,
    active: bool,
    /// To declare at the provider.
    redirect_url: String,
}

impl Row {
    fn view(self, service: &Service) -> View {
        View {
            redirect_url: service.redirect_url(self.id),
            id: self.id,
            name: self.name,
            issuer: self.issuer,
            client_id: self.client_id,
            active: self.active,
        }
    }
}

async fn list(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
) -> Result<Json<Vec<View>>> {
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let service = oidc.service()?;
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, name, issuer, client_id, active FROM system.oidc_providers
         ORDER BY lower(name), id",
    )
    .fetch_all(tx.conn())
    .await?;
    Ok(Json(
        rows.into_iter().map(|row| row.view(service)).collect(),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Creation {
    name: String,
    issuer: String,
    client_id: String,
    client_secret: String,
}

async fn create(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
    Json(input): Json<Creation>,
) -> Result<(StatusCode, Json<View>)> {
    ctx.require(Permission::Admin)?;
    let service = oidc.service()?;
    let name = required("name", input.name)?;
    let issuer = required("issuer", input.issuer)?;
    let client_id = required("client_id", input.client_id)?;
    let client_secret = required("client_secret", input.client_secret)?;
    // Before the transaction, which must not wait for another server.
    service.check_issuer(&issuer).await?;

    let id = Uuid::now_v7();
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let row: Row = sqlx::query_as(
        "INSERT INTO system.oidc_providers (id, name, issuer, client_id) VALUES ($1, $2, $3, $4)
         RETURNING id, name, issuer, client_id, active",
    )
    .bind(id)
    .bind(name)
    .bind(issuer)
    .bind(client_id)
    .fetch_one(tx.conn())
    .await
    .map_err(name_taken)?;
    store_secret(&mut tx, service, id, &client_secret).await?;
    events::record_system(&mut tx, objects::PROVIDER_CREATED, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(row.view(service))))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Update {
    name: String,
    client_id: String,
    /// Unchanged if absent.
    client_secret: Option<String>,
    active: bool,
}

async fn update(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<Update>,
) -> Result<Json<View>> {
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let service = oidc.service()?;
    let row: Row = sqlx::query_as(
        "UPDATE system.oidc_providers SET name = $2, client_id = $3, active = $4 WHERE id = $1
         RETURNING id, name, issuer, client_id, active",
    )
    .bind(id)
    .bind(required("name", input.name)?)
    .bind(required("client_id", input.client_id)?)
    .bind(input.active)
    .fetch_optional(tx.conn())
    .await
    .map_err(name_taken)?
    .ok_or(Error::NotFound)?;
    let new_secret = input.client_secret.is_some();
    if let Some(secret) = input.client_secret {
        let secret = required("client_secret", secret)?;
        store_secret(&mut tx, service, id, &secret).await?;
    }
    if !row.active {
        // People signed in with it lose access at once.
        for query in [
            "DELETE FROM system.sessions WHERE provider_id = $1",
            "DELETE FROM system.oidc_flows WHERE provider_id = $1",
        ] {
            sqlx::query(query).bind(id).execute(tx.conn()).await?;
        }
    }
    if new_secret {
        // No tracked table shows it.
        events::record_system_untracked(&mut tx, objects::PROVIDER_UPDATED, id).await?;
    } else {
        events::record_system(&mut tx, objects::PROVIDER_UPDATED, id).await?;
    }
    tx.commit().await?;
    Ok(Json(row.view(service)))
}

async fn store_secret(
    tx: &mut SystemTx,
    service: &Service,
    provider_id: Uuid,
    secret: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO system.oidc_provider_secrets (provider_id, client_secret) VALUES ($1, $2)
         ON CONFLICT (provider_id) DO UPDATE SET client_secret = EXCLUDED.client_secret",
    )
    .bind(provider_id)
    .bind(service.secret_key.encrypt(provider_id, secret)?)
    .execute(tx.conn())
    .await?;
    Ok(())
}

fn name_taken(error: sqlx::Error) -> Error {
    match error.as_database_error() {
        Some(database) if database.is_unique_violation() => {
            Error::conflict(Reason::ProviderNameTaken).on("name")
        }
        _ => error.into(),
    }
}

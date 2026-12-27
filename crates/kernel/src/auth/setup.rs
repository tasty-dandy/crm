//! First opening: the first visitor of an empty CRM creates their account from
//! the browser. Once signed in, they may create tenants.

use axum::Router;
use axum::extract::State;
use axum::routing::get;
use serde::{Deserialize, Serialize};
use sqlx::PgExecutor;
use ts_rs::TS;
use uuid::Uuid;

use super::password;
use super::sign_in::{NewSession, User, insert_user, open_session};
use crate::http::Json;
use crate::text::normalized_email;
use crate::text::required;
use crate::{Db, Error, Result};

pub fn routes(db: Db) -> Router {
    Router::new()
        .route("/setup", get(state).post(install))
        .with_state(db)
}

async fn is_needed(executor: impl PgExecutor<'_>) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT NOT EXISTS (SELECT FROM kernel.tenants)
            AND NOT EXISTS (SELECT FROM kernel.users)",
    )
    .fetch_one(executor)
    .await?)
}

fn already_installed() -> Error {
    Error::Conflict("le CRM est déjà installé : connectez-vous".to_owned())
}

#[derive(Serialize, TS)]
#[ts(export)]
struct SetupState {
    /// Nobody can sign in yet.
    needed: bool,
}

async fn state(State(db): State<Db>) -> Result<Json<SetupState>> {
    Ok(Json(SetupState {
        needed: is_needed(db.pool()).await?,
    }))
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct FirstAccount {
    name: String,
    email: String,
    password: String,
}

/// Creates the first account, allowed to create tenants, and signs it in.
async fn install(
    State(db): State<Db>,
    Json(input): Json<FirstAccount>,
) -> Result<Json<NewSession>> {
    if !is_needed(db.pool()).await? {
        return Err(already_installed());
    }
    let user = User {
        id: Uuid::now_v7(),
        name: required("name", input.name)?,
        email: normalized_email(&input.email)?,
    };
    password::check_strength(&input.password)?;
    let hash = password::hash(&input.password).await?;

    let mut tx = db.pool().begin().await?;
    // Two people may install at once, or one from the command line: nobody
    // else adds anything between the check and the end of this transaction.
    sqlx::query("LOCK TABLE kernel.tenants, kernel.users IN SHARE ROW EXCLUSIVE MODE")
        .execute(&mut *tx)
        .await?;
    if !is_needed(&mut *tx).await? {
        return Err(already_installed());
    }
    insert_user(&mut tx, &user, Some(hash)).await?;
    sqlx::query("UPDATE kernel.users SET can_create_tenants = true WHERE id = $1")
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(open_session(&db, user, None).await?))
}

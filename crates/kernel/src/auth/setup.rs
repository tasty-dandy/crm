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
use super::sign_in::{NewSession, User, Way, insert_user, open_session};
use crate::http::Json;
use crate::legal::{AcceptedTerms, Terms};
use crate::text::normalized_email;
use crate::text::required;
use crate::{Db, Error, Reason, Result};

pub fn routes(db: Db) -> Router {
    Router::new()
        .route("/setup", get(state).post(install))
        .with_state(db)
}

pub async fn is_needed(executor: impl PgExecutor<'_>) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT NOT EXISTS (SELECT FROM system.tenants)
            AND NOT EXISTS (SELECT FROM system.users)",
    )
    .fetch_one(executor)
    .await?)
}

fn already_installed() -> Error {
    Error::conflict(Reason::AlreadyInstalled)
}

#[derive(Serialize, TS)]
#[ts(export)]
struct SetupState {
    /// Nobody can sign in yet.
    needed: bool,
}

async fn state(State(db): State<Db>) -> Result<Json<SetupState>> {
    Ok(Json(SetupState {
        needed: is_needed(db.system()).await?,
    }))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct NewAccount {
    name: String,
    email: String,
    password: String,
    /// Asked once terms of use are published: never to the first account.
    terms: Option<AcceptedTerms>,
}

impl NewAccount {
    /// Returns the person, their password and the terms of use that they accepted.
    pub fn check(self) -> Result<(User, String, Option<AcceptedTerms>)> {
        let user = User {
            id: Uuid::now_v7(),
            name: required("name", self.name)?,
            email: normalized_email(&self.email)?,
        };
        password::check_strength(&self.password)?;
        Ok((user, self.password, self.terms))
    }
}

/// Creates the first account, that administers the CRM, and signs it in.
async fn install(State(db): State<Db>, Json(input): Json<NewAccount>) -> Result<Json<NewSession>> {
    if !is_needed(db.system()).await? {
        return Err(already_installed());
    }
    let (user, password, _) = input.check()?;
    let hash = password::hash(&password).await?;

    let mut tx = db.system().begin().await?;
    // Two people may install at once, or one from the command line: nobody
    // else adds anything between the check and the end of this transaction.
    sqlx::query("LOCK TABLE system.tenants, system.users IN SHARE ROW EXCLUSIVE MODE")
        .execute(&mut *tx)
        .await?;
    if !is_needed(&mut *tx).await? {
        return Err(already_installed());
    }
    // Nobody could publish any before this account.
    insert_user(&mut tx, &user, Some(hash), Terms::AtOpening).await?;
    sqlx::query("UPDATE system.users SET administers_crm = true WHERE id = $1")
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(open_session(&db, user, Way::new_password()).await?))
}

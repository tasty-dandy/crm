//! First opening: while the CRM holds no tenant, whoever reads the server logs
//! creates the first one and its administrator from the browser.

use std::sync::Arc;

use axum::Router;
use axum::extract::{FromRef, State};
use axum::routing::get;
use serde::{Deserialize, Serialize};
use sqlx::{PgExecutor, PgPool};
use ts_rs::TS;
use uuid::Uuid;

use super::sign_in::{NewSession, User, insert_user, open_session};
use super::{Context, Permission, normalized_email, operator, password};
use crate::http::Json;
use crate::text::required;
use crate::{Db, Error, Result, events};

/// Without letters and digits that look alike. 32 of them: no bias below.
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Proves that the person who installs the CRM also runs its server. The
/// address may be public: the first visitor must not become administrator.
#[derive(Clone)]
pub struct SetupCode(Arc<str>);

impl SetupCode {
    /// 60 random bits: too many to guess through the network.
    pub fn random() -> Self {
        let code = rand::random::<[u8; 12]>().map(|byte| ALPHABET[usize::from(byte % 32)]);
        Self(code.map(char::from).iter().collect::<String>().into())
    }

    /// Writes the code in the logs, provided it is useful.
    pub async fn announce(&self, pool: &PgPool) -> Result<()> {
        if is_needed(pool).await? {
            tracing::warn!("CRM à installer. Code d'installation : {self}");
        }
        Ok(())
    }

    fn matches(&self, given: &str) -> bool {
        let given: String = given
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_uppercase())
            .collect();
        // Hashes are compared: the time taken says nothing about the code.
        super::hash_secret(&given) == super::hash_secret(&self.0)
    }
}

/// In groups of four, easier to read and copy.
impl std::fmt::Display for SetupCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}-{}-{}", &self.0[..4], &self.0[4..8], &self.0[8..])
    }
}

#[derive(Clone, FromRef)]
struct Services {
    db: Db,
    code: SetupCode,
}

pub fn routes(db: Db, code: SetupCode) -> Router {
    Router::new()
        .route("/setup", get(state).post(install))
        .with_state(Services { db, code })
}

async fn is_needed(executor: impl PgExecutor<'_>) -> Result<bool> {
    Ok(
        sqlx::query_scalar("SELECT NOT EXISTS (SELECT FROM kernel.tenants)")
            .fetch_one(executor)
            .await?,
    )
}

fn already_installed() -> Error {
    Error::Conflict("le CRM est déjà installé : connectez-vous".to_owned())
}

#[derive(Serialize, TS)]
#[ts(export)]
struct SetupState {
    /// The CRM holds no tenant yet: nobody can sign in.
    needed: bool,
}

async fn state(State(db): State<Db>) -> Result<Json<SetupState>> {
    Ok(Json(SetupState {
        needed: is_needed(db.pool()).await?,
    }))
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct Setup {
    /// Written in the server logs.
    code: String,
    /// Name of the first tenant.
    company: String,
    /// Name of the person.
    name: String,
    email: String,
    password: String,
}

/// Creates the first tenant and its administrator as one operation, then
/// signs them in.
async fn install(
    State(Services { db, code }): State<Services>,
    Json(input): Json<Setup>,
) -> Result<Json<NewSession>> {
    if !is_needed(db.pool()).await? {
        return Err(already_installed());
    }
    if !code.matches(&input.code) {
        return Err(Error::invalid(
            "code : incorrect, copiez le dernier affiché dans les journaux du serveur",
        ));
    }
    let company = required("company", input.company)?;
    let user = User {
        id: Uuid::now_v7(),
        name: required("name", input.name)?,
        email: normalized_email(&input.email)?,
    };
    password::check_strength(&input.password)?;
    let hash = password::hash(&input.password).await?;

    let tenant_id = Uuid::now_v7();
    let context = Context::unrestricted(tenant_id, format!("user:{}", user.id));
    let mut tx = db.begin(&context, Permission::Admin).await?;
    // Two people may install at once, or one from the command line: nobody
    // else adds a tenant between the check and the end of this transaction.
    sqlx::query("LOCK TABLE kernel.tenants IN SHARE ROW EXCLUSIVE MODE")
        .execute(tx.conn())
        .await?;
    if !is_needed(tx.conn()).await? {
        return Err(already_installed());
    }
    let tenant = operator::insert_tenant(&mut tx, &company, None).await?;
    insert_user(tx.conn(), &user, Some(hash)).await?;
    sqlx::query("INSERT INTO kernel.memberships (id, user_id, role_id) VALUES ($1, $2, $3)")
        .bind(Uuid::now_v7())
        .bind(user.id)
        .bind(tenant.admin_role_id)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, "user.joined", user.id).await?;
    tx.commit().await?;
    Ok(Json(open_session(&db, user, None).await?))
}

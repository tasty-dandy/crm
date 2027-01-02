//! Going to the tool for reports, Superset, without signing in again. It runs next to the CRM,
//! at an address of its own, and may not be there: see `superset/` at the root of the project.
//!
//! 1. Someone who may make reports asks to go there. They get an address with a code that is
//!    good once, for a minute ([`open`]).
//! 2. The tool gives the code to the CRM, and learns who it is, for which tenant, and how to
//!    read its views ([`enter`]): see [`crate::report_readers`].
//! 3. It then asks about the visit every few seconds ([`check`]). The answer is no once the
//!    person signed out, left, or lost the right.
//!
//! The tool has no password for anyone, and proves who it is with what comes from the secret
//! that it shares with the CRM.

use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use openidconnect::reqwest;
use openidconnect::url::Url;
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use super::access::{bearer, role_of};
use super::entrance::{Opening, check_entrance};
use super::sign_in::{Services, SignedIn};
use super::{Context, Permission, hash_secret, new_secret};
use crate::actions::Action;
use crate::culture::{Language, Names};
use crate::http::Json;
use crate::report_readers::SCHEMA;
use crate::{Db, Error, Reason, Result};

/// Lets a person make reports there.
pub const CREATE_REPORTS: Permission = Permission::new("reports.create");

/// Longest wait to know whether the tool runs.
const PATIENCE: Duration = Duration::from_secs(3);

/// Where the tool is, and what it shares with the CRM.
#[derive(Clone)]
pub struct ReportTool {
    address: Url,
    /// Where the CRM finds it on its own network.
    internal: Url,
    secret: String,
}

#[derive(Debug, thiserror::Error)]
#[error("the secret shared with the tool for reports needs 32 characters or more")]
pub struct WeakSecret;

impl ReportTool {
    pub fn new(
        address: Url,
        internal: Url,
        secret: String,
    ) -> std::result::Result<Self, WeakSecret> {
        if secret.len() < 32 {
            return Err(WeakSecret);
        }
        Ok(Self {
            address,
            internal,
            secret,
        })
    }

    /// The secret itself is only there to make others, one for each use. The tool makes the
    /// same ones: `superset/crm.py`.
    pub(crate) fn secret_for(&self, purpose: &str) -> String {
        crate::secrets::sign(&self.secret, purpose)
    }

    /// What the passwords of those who read the views come from.
    pub fn for_readers(&self) -> String {
        self.secret_for("readers")
    }

    async fn runs(&self) -> bool {
        let Ok(health) = self.internal.join("/health") else {
            return false;
        };
        let client = reqwest::Client::builder().no_proxy().timeout(PATIENCE);
        let Ok(client) = client.build() else {
            return false;
        };
        let answer = client.get(health).send().await;
        answer.is_ok_and(|answer| answer.status().is_success())
    }
}

/// What someone does with the tool from the CRM.
#[derive(Clone, Copy, Debug, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
enum ReportToolAction {
    Open,
}

impl ReportToolAction {
    fn told(self, off: Option<&Error>) -> Action<Self> {
        let names = match self {
            Self::Open => Names::new(
                "Créer dans Superset",
                "Create in Superset",
                "Crear en Superset",
                "In Superset erstellen",
                "Crea in Superset",
            ),
        };
        Action::new(self, names, off)
    }
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ReportTool")]
struct Told {
    /// `null` when there is no such tool, or for who may not use it.
    open: Option<Action<ReportToolAction>>,
}

/// For who is in a tenant.
pub(super) fn routes() -> Router<Db> {
    Router::new().route(
        "/report-tool",
        get(async |State(db): State<Db>, ctx: Context| {
            let there = db.report_tool().is_some() && ctx.allows(CREATE_REPORTS);
            Json(Told {
                open: there.then(|| ReportToolAction::Open.told(None)),
            })
        }),
    )
}

/// For the tool itself.
pub(crate) fn incoming() -> Router<Db> {
    Router::new()
        .route("/enter", post(enter))
        .route("/check", post(check))
}

#[derive(Deserialize, TS)]
#[ts(export, rename = "ReportToolInput")]
pub(super) struct Going {
    tenant_id: Uuid,
    /// Of the screens that they come from.
    language: Language,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ReportToolEntry")]
pub(super) struct Way {
    /// To follow at once: it is only good for a minute.
    url: String,
}

pub(super) async fn open(
    State(Services { db, .. }): State<Services>,
    signed_in: SignedIn,
    Json(input): Json<Going>,
) -> Result<Json<Way>> {
    let tool = db.report_tool().ok_or(Error::NotFound)?;
    let (user, tenant) = (signed_in.user.id, input.tenant_id);
    check_visit(&db, signed_in.opening(), tenant, user).await?;
    if !tool.runs().await {
        return Err(Error::conflict(Reason::ReportToolStopped));
    }
    // The tool could not read anything.
    if db
        .report_entry(tenant, user, &tool.for_readers())
        .await?
        .is_none()
    {
        return Err(Error::conflict(Reason::NoReportReaders));
    }
    sqlx::query(
        "DELETE FROM system.report_visits WHERE code_hash IS NOT NULL AND expires_at <= now()",
    )
    .execute(db.system())
    .await?;
    let code = new_secret("rapport");
    sqlx::query(
        "INSERT INTO system.report_visits (id, session_id, tenant_id, code_hash, expires_at)
         VALUES ($1, $2, $3, $4, now() + interval '1 minute')",
    )
    .bind(Uuid::now_v7())
    .bind(signed_in.session_id)
    .bind(tenant)
    .bind(hash_secret(&code))
    .execute(db.system())
    .await?;
    let mut url = tool.address.clone();
    url.set_path("/login/");
    url.query_pairs_mut()
        .append_pair("code", &code)
        .append_pair("lang", input.language.code());
    Ok(Json(Way { url: url.into() }))
}

/// Refuses who may not be in the tool for this tenant, or not any more.
async fn check_visit(db: &Db, opening: &Opening, tenant: Uuid, user: Uuid) -> Result<()> {
    check_entrance(db, opening, tenant, user).await?;
    let mut tx = super::access::begin_reading(db, tenant).await?;
    let role = role_of(&mut tx, user).await?;
    let (_, rights, _) = role.ok_or_else(super::access::no_access)?;
    match rights.allows(CREATE_REPORTS) {
        true => Ok(()),
        false => Err(Error::forbidden(Reason::MissingPermission {
            permission: CREATE_REPORTS.name(),
        })),
    }
}

/// Only the tool may ask what follows.
fn check_tool(db: &Db, headers: &HeaderMap) -> Result<()> {
    let tool = db.report_tool().ok_or(Error::NotFound)?;
    // Compared by their hashes: how long it takes says nothing.
    match hash_secret(bearer(headers)?) == hash_secret(&tool.secret_for("calls")) {
        true => Ok(()),
        false => Err(Error::Unauthorized),
    }
}

#[derive(sqlx::FromRow)]
struct Visit {
    id: Uuid,
    tenant_id: Uuid,
    user_id: Uuid,
    #[sqlx(flatten)]
    opening: VisitOpening,
}

/// [`Opening`] has the name of a column that is that of the visit here.
#[derive(sqlx::FromRow)]
struct VisitOpening {
    group_id: Uuid,
    only_tenant_id: Option<Uuid>,
    provider_id: Option<Uuid>,
    code_given: bool,
}

impl Visit {
    /// The one that this condition finds, as long as it may go on.
    async fn find(db: &Db, condition: &'static str, value: &str) -> Result<Self> {
        let visit: Option<Self> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT v.id, v.tenant_id, s.user_id, s.group_id, s.tenant_id AS only_tenant_id,
                    s.provider_id, s.code_given
             FROM system.report_visits v JOIN system.sessions s ON s.id = v.session_id
             WHERE s.expires_at > now() AND {condition}"
        )))
        .bind(value)
        .fetch_optional(db.system())
        .await?;
        let visit = visit.ok_or(Error::Unauthorized)?;
        let opening = Opening {
            group_id: visit.opening.group_id,
            tenant_id: visit.opening.only_tenant_id,
            provider_id: visit.opening.provider_id,
            code_given: visit.opening.code_given,
        };
        check_visit(db, &opening, visit.tenant_id, visit.user_id).await?;
        Ok(visit)
    }
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

/// What the tool needs to let someone in.
#[derive(Serialize)]
struct Entered {
    visit: Uuid,
    tenant: Uuid,
    tenant_name: String,
    person: Uuid,
    person_name: String,
    host: String,
    port: u16,
    database: String,
    /// On another server than that of the CRM, what is said is always encrypted.
    encrypted: bool,
    tables: Vec<Table>,
}

#[derive(Serialize)]
struct Table {
    name: String,
    columns: Vec<Column>,
}

#[derive(Deserialize, Serialize)]
struct Column {
    name: String,
    /// As PostgreSQL has it.
    kind: String,
}

async fn enter(
    State(db): State<Db>,
    headers: HeaderMap,
    Json(Code { code }): Json<Code>,
) -> Result<Json<Entered>> {
    check_tool(&db, &headers)?;
    // At once: it is only good once, whatever follows.
    let found: Option<Uuid> = sqlx::query_scalar(
        "UPDATE system.report_visits SET code_hash = NULL
         WHERE code_hash = $1 AND expires_at > now() RETURNING id",
    )
    .bind(hash_secret(&code))
    .fetch_optional(db.system())
    .await?;
    let id = found.ok_or(Error::Unauthorized)?;
    let visit = Visit::find(&db, "v.id = $1::uuid", &id.to_string()).await?;
    let tool = db.report_tool().ok_or(Error::NotFound)?;
    let entry = db
        .report_entry(visit.tenant_id, visit.user_id, &tool.for_readers())
        .await?;
    let entry = entry.ok_or_else(|| Error::conflict(Reason::NoReportReaders))?;
    let (tenant_name, person_name): (String, String) = sqlx::query_as(
        "SELECT t.name, u.name FROM system.tenants t, system.users u WHERE t.id = $1 AND u.id = $2",
    )
    .bind(visit.tenant_id)
    .bind(visit.user_id)
    .fetch_one(db.system())
    .await?;
    let mut tx = super::access::begin_reading(&db, visit.tenant_id).await?;
    let tables: Vec<(String, sqlx::types::Json<Vec<Column>>)> =
        sqlx::query_as(AssertSqlSafe(format!(
            "SELECT c.relname::text,
                    jsonb_agg(jsonb_build_object(
                        'name', a.attname, 'kind', format_type(a.atttypid, a.atttypmod)
                    ) ORDER BY a.attnum)
             FROM pg_class c JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum > 0
             WHERE c.relnamespace = to_regnamespace('{SCHEMA}') AND c.relkind = 'v'
             GROUP BY c.relname ORDER BY c.relname"
        )))
        .fetch_all(tx.conn())
        .await?;
    drop(tx);
    let here = db.system().connect_options();
    Ok(Json(Entered {
        visit: visit.id,
        tenant: visit.tenant_id,
        tenant_name,
        person: visit.user_id,
        person_name,
        encrypted: entry.host.is_some(),
        host: entry.host.unwrap_or_else(|| here.get_host().to_owned()),
        port: entry.port.unwrap_or_else(|| here.get_port()),
        database: entry.database,
        tables: { tables.into_iter() }
            .map(|(name, sqlx::types::Json(columns))| Table { name, columns })
            .collect(),
    }))
}

#[derive(Deserialize)]
struct Asked {
    visit: Uuid,
}

async fn check(
    State(db): State<Db>,
    headers: HeaderMap,
    Json(Asked { visit }): Json<Asked>,
) -> Result<StatusCode> {
    check_tool(&db, &headers)?;
    let condition = "v.code_hash IS NULL AND v.id = $1::uuid";
    Visit::find(&db, condition, &visit.to_string()).await?;
    Ok(StatusCode::NO_CONTENT)
}

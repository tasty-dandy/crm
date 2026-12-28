//! Customer accounts, for whoever administers the CRM: what each one may use,
//! and what it uses.

use std::cmp::Reverse;

use axum::Router;
use axum::extract::State;
use axum::routing::{get, put};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::servers::check_space;
use super::sign_in::{Services, SignedIn};
use super::site::check_right;
use super::space::{self, SpaceLevel, TenantSize};
use crate::http::{Json, Path};
use crate::{Db, Error, Reason, Result};

/// Far more than any customer has.
const MAX_TENANTS: i64 = 1000;

pub fn routes() -> Router<Services> {
    Router::new()
        .route("/customers", get(list))
        .route("/customers/{id}", get(read))
        .route("/customers/{id}/resources", put(allocate))
        .route("/customers/{id}/use", get(read_use))
}

/// What a customer account may use for its tenants.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct Resources {
    server_id: Uuid,
    /// `None` without limit, and so is the space.
    tenants: Option<i32>,
    /// For all of them together, in billions of bytes.
    space_gb: Option<i32>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct CustomerAccount {
    id: Uuid,
    name: String,
    /// Who created it.
    creator: String,
    /// Nobody checked that it is theirs.
    creator_email: String,
    created_at: DateTime<Utc>,
    /// `None` as long as it waits for them.
    resources: Option<Resources>,
    tenants: usize,
    /// Size of its databases, in bytes. The last one known if a server does not
    /// answer, and `None` if there is none.
    #[ts(type = "number | null")]
    used: Option<i64>,
    /// `None` as long as there is room.
    space_level: Option<SpaceLevel>,
}

/// A server that can be chosen for a customer account.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct ServerChoice {
    id: Uuid,
    name: String,
    space_gb: Option<i32>,
    /// What the other customer accounts were given, in billions of bytes.
    #[ts(type = "number")]
    allocated_gb: i64,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct CustomerContent {
    customer: CustomerAccount,
    servers: Vec<ServerChoice>,
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct ResourcesInput {
    server_id: Uuid,
    /// `None` without limit.
    limits: Option<LimitsInput>,
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct LimitsInput {
    #[ts(type = "number")]
    tenants: i64,
    #[ts(type = "number")]
    space_gb: i64,
}

impl LimitsInput {
    fn check(&self) -> Result<(i32, i32)> {
        let tenants = Some(self.tenants).filter(|n| (1..=MAX_TENANTS).contains(n));
        let tenants = tenants.and_then(|n| i32::try_from(n).ok()).ok_or_else(|| {
            let max = MAX_TENANTS;
            Error::invalid(Reason::OutOfRange { min: 1, max }).on("tenants")
        })?;
        Ok((tenants, check_space(self.space_gb)?))
    }
}

/// What a customer account uses, for those who administer it.
#[derive(Serialize, TS)]
#[ts(export)]
struct CustomerUse {
    /// Size of its databases, in bytes. The last one known if a server does not
    /// answer, and `None` if there is none.
    #[ts(type = "number | null")]
    used: Option<i64>,
    /// `None` as long as there is room.
    level: Option<SpaceLevel>,
    /// The same for each tenant.
    tenants: Vec<TenantUse>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct TenantUse {
    id: Uuid,
    #[ts(type = "number | null")]
    used: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    name: String,
    creator: String,
    creator_email: String,
    created_at: DateTime<Utc>,
    server_id: Option<Uuid>,
    tenants: Option<i32>,
    space_gb: Option<i32>,
}

/// How many tenants, what they weigh together if it is known, and how near that
/// is to the space given.
fn total<'a>(
    sizes: impl Iterator<Item = &'a TenantSize> + Clone,
    space_gb: Option<i32>,
) -> (usize, Option<i64>, Option<SpaceLevel>) {
    let known = sizes.clone().filter_map(|tenant| tenant.bytes).sum();
    (
        sizes.clone().count(),
        sizes.map(|tenant| tenant.bytes).sum(),
        SpaceLevel::of(known, space_gb),
    )
}

/// Those that wait for resources first, then those that lack space, then the
/// latest.
async fn accounts(db: &Db, id: Option<Uuid>) -> Result<Vec<CustomerAccount>> {
    let sizes = space::measure(db, id).await?;
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT c.id, c.name, u.name AS creator, u.email AS creator_email, c.created_at,
                r.server_id, r.tenants, r.space_gb
         FROM system.customers c
             JOIN system.users u ON u.id = c.created_by
             LEFT JOIN system.customer_resources r ON r.customer_id = c.id
         WHERE $1 IS NULL OR c.id = $1
         ORDER BY r.customer_id IS NOT NULL, c.created_at DESC, c.id",
    )
    .bind(id)
    .fetch_all(db.system())
    .await?;
    let mut accounts: Vec<CustomerAccount> = rows
        .into_iter()
        .map(|row| {
            let its_own = sizes.iter().filter(|tenant| tenant.customer_id == row.id);
            let (tenants, used, space_level) = total(its_own, row.space_gb);
            CustomerAccount {
                id: row.id,
                name: row.name,
                creator: row.creator,
                creator_email: row.creator_email,
                created_at: row.created_at,
                resources: row.server_id.map(|server_id| Resources {
                    server_id,
                    tenants: row.tenants,
                    space_gb: row.space_gb,
                }),
                tenants,
                used,
                space_level,
            }
        })
        .collect();
    accounts.sort_by_key(|account| (account.resources.is_some(), Reverse(account.space_level)));
    Ok(accounts)
}

async fn content(db: &Db, id: Uuid) -> Result<CustomerContent> {
    let customer = accounts(db, Some(id)).await?.pop();
    Ok(CustomerContent {
        customer: customer.ok_or(Error::NotFound)?,
        servers: sqlx::query_as(
            "SELECT s.id, s.name, s.space_gb, COALESCE(sum(r.space_gb), 0) AS allocated_gb
             FROM system.servers s
                 LEFT JOIN system.customer_resources r
                     ON r.server_id = s.id AND r.customer_id <> $1
             GROUP BY s.id ORDER BY s.host IS NOT NULL, lower(s.name)",
        )
        .bind(id)
        .fetch_all(db.system())
        .await?,
    })
}

async fn list(State(db): State<Db>, signed_in: SignedIn) -> Result<Json<Vec<CustomerAccount>>> {
    check_right(&signed_in)?;
    Ok(Json(accounts(&db, None).await?))
}

async fn read(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Json<CustomerContent>> {
    check_right(&signed_in)?;
    Ok(Json(content(&db, id).await?))
}

/// Apart from the profile, which must not wait for any server.
async fn read_use(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Json<CustomerUse>> {
    signed_in.check_whole()?;
    if !space::administers(db.system(), id, signed_in.user.id).await? {
        return Err(Error::NotFound);
    }
    let sizes = space::measure(&db, Some(id)).await?;
    let space_gb = space::use_of(db.system(), id).await?.space_gb;
    let (_, used, level) = total(sizes.iter(), space_gb);
    let tenants = sizes.iter().map(|tenant| TenantUse {
        id: tenant.tenant_id,
        used: tenant.bytes,
    });
    Ok(Json(CustomerUse {
        used,
        level,
        tenants: tenants.collect(),
    }))
}

/// Accepts more than the room of the server, and less than what is used: the
/// screen warns, and the person decides.
async fn allocate(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path(id): Path<Uuid>,
    Json(input): Json<ResourcesInput>,
) -> Result<Json<CustomerContent>> {
    check_right(&signed_in)?;
    let limits = input.limits.map(|limits| limits.check()).transpose()?;
    let (tenants, space_gb) = limits.unzip();
    let allocated = sqlx::query(
        "INSERT INTO system.customer_resources (customer_id, server_id, tenants, space_gb)
         SELECT id, $2, $3, $4 FROM system.customers WHERE id = $1
         ON CONFLICT (customer_id) DO UPDATE
         SET server_id = excluded.server_id, tenants = excluded.tenants,
             space_gb = excluded.space_gb",
    )
    .bind(id)
    .bind(input.server_id)
    .bind(tenants)
    .bind(space_gb)
    .execute(db.system())
    .await
    .map_err(|error| match error.as_database_error() {
        Some(database) if database.is_foreign_key_violation() => {
            Error::conflict(Reason::ServerGone).on("server_id")
        }
        _ => error.into(),
    })?;
    if allocated.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    let user_id = signed_in.user.id;
    let server_id = input.server_id;
    tracing::info!(customer_id = %id, %user_id, %server_id, ?limits, "resources given");
    Ok(Json(content(&db, id).await?))
}

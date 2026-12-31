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
use super::space::{self, Share, SpaceLevel, TenantSize};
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

/// What a customer account may use for its copies.
#[derive(Deserialize, Serialize, TS)]
#[ts(export)]
struct CopyResources {
    /// Those where a copy can go.
    servers: Vec<Uuid>,
    /// `None` without limit, and so is the space.
    copies: Option<i32>,
    /// For all of them together, in billions of bytes.
    space_gb: Option<i32>,
}

/// What the copies of a customer account take.
#[derive(Serialize, TS)]
#[ts(export)]
struct CopyUse {
    count: usize,
    /// In bytes, as for the tenants.
    #[ts(type = "number | null")]
    used: Option<i64>,
    /// `None` as long as there is room.
    level: Option<SpaceLevel>,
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
    /// `None` if it may make no copy.
    copy_resources: Option<CopyResources>,
    copies: CopyUse,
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
    /// `None` if it may make no copy.
    #[serde(default)]
    #[ts(optional = nullable)]
    copies: Option<CopiesInput>,
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct CopiesInput {
    servers: Vec<Uuid>,
    /// `None` without limit.
    limits: Option<CopyLimitsInput>,
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct CopyLimitsInput {
    #[ts(type = "number")]
    copies: i64,
    #[ts(type = "number")]
    space_gb: i64,
}

impl CopiesInput {
    fn check(&self) -> Result<Option<(i32, i32)>> {
        if self.servers.is_empty() {
            return Err(Error::invalid(Reason::Required).on("copies.servers"));
        }
        let Some(limits) = &self.limits else {
            return Ok(None);
        };
        let space = check_space(limits.space_gb).map_err(|error| error.on("copies.space_gb"))?;
        Ok(Some((count(limits.copies, "copies.copies")?, space)))
    }
}

fn count(given: i64, field: &str) -> Result<i32> {
    let max = MAX_TENANTS;
    let count = Some(given).filter(|n| (1..=max).contains(n));
    let count = count.and_then(|n| i32::try_from(n).ok());
    count.ok_or_else(|| Error::invalid(Reason::OutOfRange { min: 1, max }).on(field))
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
        Ok((count(self.tenants, "tenants")?, check_space(self.space_gb)?))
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
    /// The same for each tenant, copies left out.
    tenants: Vec<TenantUse>,
    copies: CopyUse,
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
    #[sqlx(json(nullable))]
    copy_resources: Option<CopyResources>,
}

/// How many tenants, what they weigh together if it is known, and how near that
/// is to the space given.
fn total<'a>(
    sizes: impl Iterator<Item = &'a TenantSize> + Clone,
    share: Share,
    space_gb: Option<i32>,
) -> (usize, Option<i64>, Option<SpaceLevel>) {
    let sizes = sizes.filter(|tenant| tenant.share == share);
    let known = sizes.clone().filter_map(|tenant| tenant.bytes).sum();
    (
        sizes.clone().count(),
        sizes.map(|tenant| tenant.bytes).sum(),
        SpaceLevel::of(known, space_gb),
    )
}

fn copy_use<'a>(
    sizes: impl Iterator<Item = &'a TenantSize> + Clone,
    space_gb: Option<i32>,
) -> CopyUse {
    let (count, used, level) = total(sizes, Share::Copies, space_gb);
    CopyUse { count, used, level }
}

/// Those that wait for resources first, then those that lack space, then the
/// latest.
async fn accounts(db: &Db, id: Option<Uuid>) -> Result<Vec<CustomerAccount>> {
    let sizes = space::measure(db, id).await?;
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT c.id, c.name, u.name AS creator, u.email AS creator_email, c.created_at,
                r.server_id, r.tenants, r.space_gb,
                CASE WHEN k.customer_id IS NOT NULL
                     THEN jsonb_build_object('copies', k.copies, 'space_gb', k.space_gb,
                         'servers', (SELECT jsonb_agg(s.server_id ORDER BY s.server_id)
                                     FROM system.customer_copy_servers s
                                     WHERE s.customer_id = c.id))
                END AS copy_resources
         FROM system.customers c
             JOIN system.users u ON u.id = c.created_by
             LEFT JOIN system.customer_resources r ON r.customer_id = c.id
             LEFT JOIN system.customer_copies k ON k.customer_id = c.id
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
            let (tenants, used, space_level) = total(its_own.clone(), Share::Tenants, row.space_gb);
            let copy_space = row.copy_resources.as_ref().and_then(|given| given.space_gb);
            let copies = copy_use(its_own, copy_space);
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
                copy_resources: row.copy_resources,
                copies,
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
                 LEFT JOIN system.server_shares r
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
    let space_gb = space::use_of(db.system(), id, Share::Tenants)
        .await?
        .space_gb;
    let (_, used, level) = total(sizes.iter(), Share::Tenants, space_gb);
    let copy_space = space::use_of(db.system(), id, Share::Copies)
        .await?
        .space_gb;
    let tenants = sizes.iter().filter(|tenant| tenant.share == Share::Tenants);
    let tenants = tenants.map(|tenant| TenantUse {
        id: tenant.tenant_id,
        used: tenant.bytes,
    });
    Ok(Json(CustomerUse {
        used,
        level,
        tenants: tenants.collect(),
        copies: copy_use(sizes.iter(), copy_space),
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
    let copies = input.copies.as_ref().map(CopiesInput::check).transpose()?;
    let mut tx = db.system().begin().await?;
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
    .execute(&mut *tx)
    .await
    .map_err(|error| gone(error, "server_id"))?;
    if allocated.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    sqlx::query("DELETE FROM system.customer_copies WHERE customer_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if let (Some(limits), Some(given)) = (copies, &input.copies) {
        let (copies, space_gb) = limits.unzip();
        sqlx::query(
            "INSERT INTO system.customer_copies (customer_id, copies, space_gb)
             VALUES ($1, $2, $3)",
        )
        .bind(id)
        .bind(copies)
        .bind(space_gb)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO system.customer_copy_servers (customer_id, server_id)
             SELECT DISTINCT $1, server FROM unnest($2::uuid[]) server",
        )
        .bind(id)
        .bind(&given.servers)
        .execute(&mut *tx)
        .await
        .map_err(|error| gone(error, "copies.servers"))?;
    }
    tx.commit().await?;
    let user_id = signed_in.user.id;
    let server_id = input.server_id;
    tracing::info!(customer_id = %id, %user_id, %server_id, ?limits, ?copies, "resources given");
    Ok(Json(content(&db, id).await?))
}

/// The server was removed while it was being chosen.
fn gone(error: sqlx::Error, field: &str) -> Error {
    match error.as_database_error() {
        Some(database) if database.is_foreign_key_violation() => {
            Error::conflict(Reason::ServerGone).on(field)
        }
        _ => error.into(),
    }
}

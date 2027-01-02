//! Anyone may create their account, then a customer account. It gives access
//! to nothing: the administrator of the CRM decides what it may use.
//!
//! Nobody checks that the e-mail address is theirs, so it proves nothing.

use axum::extract::State;
use axum::{Extension, Router, routing::post};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use ts_rs::TS;
use uuid::Uuid;

use super::client_address::ClientAddress;
use super::password;
use super::setup::{self, NewAccount};
use super::sign_in::{
    NewSession, Profile, Services, SignedIn, Way, insert_user, open_session, profile,
};
use super::space::{Share, SpaceLevel, use_of};
use crate::http::Json;
use crate::legal::Terms;
use crate::text::required;
use crate::{Db, Error, Reason, Result};

/// Sign-ups allowed from the same place in a quarter of an hour.
const MAX_SIGN_UPS: i32 = 10;

pub fn routes() -> Router<Services> {
    Router::new()
        .route("/sign-up", post(sign_up))
        .route("/customers", post(create_customer))
}

/// Creates an account and signs it in.
async fn sign_up(
    State(db): State<Db>,
    address: Option<Extension<ClientAddress>>,
    Json(input): Json<NewAccount>,
) -> Result<Json<NewSession>> {
    // The first account is that of the administrator of the CRM.
    if setup::is_needed(db.system()).await? {
        return Err(Error::conflict(Reason::NotInstalled));
    }
    let (user, password, terms) = input.check()?;
    let address = address.map_or(ClientAddress::UNKNOWN, |Extension(address)| address);
    count(db.system(), &address.place(), MAX_SIGN_UPS).await?;
    let validate: bool = sqlx::query_scalar("SELECT validate_emails FROM system.site")
        .fetch_one(db.system())
        .await?;
    if validate {
        // Nothing sends the message yet: letting people in would ignore the setting.
        return Err(Error::Unavailable);
    }
    let hash = password::hash(&password).await?;
    let mut tx = db.system().begin().await?;
    insert_user(&mut tx, &user, Some(hash), Terms::Now(terms))
        .await
        .map_err(|error| match &error {
            // Without a field, unlike terms that another version replaced.
            Error::Conflict(_) if error.field().is_none() => {
                Error::conflict(Reason::EmailTaken).on("email")
            }
            _ => error,
        })?;
    tx.commit().await?;
    Ok(Json(open_session(&db, user, Way::new_password()).await?))
}

/// Counts an attempt before knowing its result, so that simultaneous ones
/// cannot exceed the limit.
pub async fn count(pool: &PgPool, place: &str, max: i32) -> Result<()> {
    sqlx::query("DELETE FROM system.sign_ups WHERE started_at < now() - interval '15 minutes'")
        .execute(pool)
        .await?;
    let attempts: i32 = sqlx::query_scalar(
        "INSERT INTO system.sign_ups AS s (address, attempts) VALUES ($1, 1)
         ON CONFLICT (address) DO UPDATE SET attempts = LEAST(s.attempts, 1000) + 1
         RETURNING attempts",
    )
    .bind(place)
    .fetch_one(pool)
    .await?;
    if attempts > max {
        return Err(Error::TooManyAttempts);
    }
    Ok(())
}

/// A customer account that someone administers.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Customer {
    id: Uuid,
    name: String,
    /// What it may use. `None` as long as it waits for it.
    #[sqlx(json(nullable))]
    limits: Option<Limits>,
    /// Those that it has, even if the person may not enter them.
    #[sqlx(json)]
    tenants: Vec<CustomerTenant>,
    /// `None` if it may make no copy.
    #[sqlx(json(nullable))]
    copies: Option<CopyLimits>,
    /// From the last measures. `None` as long as there is room.
    #[sqlx(skip)]
    space_level: Option<SpaceLevel>,
}

#[derive(Deserialize, Serialize, TS)]
#[ts(export)]
struct CustomerTenant {
    id: Uuid,
    name: String,
    /// Not as long as it is being created.
    open: bool,
}

/// Both `None` without limit.
#[derive(Deserialize, Serialize, TS)]
#[ts(export)]
struct CopyLimits {
    /// How many it has.
    count: i32,
    copies: Option<i32>,
    /// For all of them together, in billions of bytes.
    space_gb: Option<i32>,
}

/// Both `None` without limit.
#[derive(Deserialize, Serialize, TS)]
#[ts(export)]
struct Limits {
    tenants: Option<i32>,
    /// For all its tenants together, in billions of bytes.
    space_gb: Option<i32>,
}

pub async fn customers(db: &Db, user_id: Uuid) -> Result<Vec<Customer>> {
    let mut customers: Vec<Customer> = sqlx::query_as(
        "SELECT c.id, c.name,
                CASE WHEN r.customer_id IS NOT NULL
                     THEN jsonb_build_object('tenants', r.tenants, 'space_gb', r.space_gb)
                END AS limits,
                CASE WHEN k.customer_id IS NOT NULL
                     THEN jsonb_build_object('copies', k.copies, 'space_gb', k.space_gb,
                         'count', (SELECT count(*) FROM system.tenants t
                                   WHERE t.customer_id = c.id AND t.production_id IS NOT NULL))
                END AS copies,
                COALESCE((SELECT jsonb_agg(jsonb_build_object(
                                     'id', t.id, 'name', t.name, 'open', t.state = 'open')
                                     ORDER BY lower(t.name), t.id)
                          FROM system.tenants t
                          WHERE t.customer_id = c.id AND t.production_id IS NULL), '[]') AS tenants
         FROM system.customer_admins a
             JOIN system.customers c ON c.id = a.customer_id
             LEFT JOIN system.customer_resources r ON r.customer_id = c.id
             LEFT JOIN system.customer_copies k ON k.customer_id = c.id
         WHERE a.user_id = $1 ORDER BY lower(c.name), c.id",
    )
    .bind(user_id)
    .fetch_all(db.system())
    .await?;
    for customer in &mut customers {
        customer.space_level = use_of(db.system(), customer.id, Share::Tenants)
            .await?
            .level();
    }
    Ok(customers)
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct CustomerInput {
    name: String,
}

/// Creates the customer account of the person asking, who only gets one.
async fn create_customer(
    State(db): State<Db>,
    signed_in: SignedIn,
    Json(input): Json<CustomerInput>,
) -> Result<Json<Profile>> {
    signed_in.check_whole()?;
    let name = required("name", input.name)?;
    let user = signed_in.user;
    let mut tx = db.system().begin().await?;
    // Asking twice at once must not make two.
    sqlx::query("SELECT FROM system.users WHERE id = $1 FOR UPDATE")
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    let has_one: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM system.customer_admins WHERE user_id = $1)")
            .bind(user.id)
            .fetch_one(&mut *tx)
            .await?;
    if has_one {
        return Err(Error::conflict(Reason::CustomerExists));
    }
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO system.customers (id, name, created_by) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(&name)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO system.customer_admins (customer_id, user_id) VALUES ($1, $2)")
        .bind(id)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(profile(&db, user, None).await?))
}

//! Creating a tenant, from the screens or the command line: its row in the
//! system database, then its own database, then what opens it.
//!
//! No transaction covers all of it. The first step keeps all that the others
//! need, and each of those can be done again: whoever finds a creation
//! unfinished brings it to its end.

use std::panic::AssertUnwindSafe;
use std::time::Duration;

use axum::extract::State;
use futures_util::FutureExt;
use serde::{Deserialize, Serialize};
use sqlx::{Connection, PgConnection, PgPool};
use ts_rs::TS;
use uuid::Uuid;

use super::access::grant;
use super::operator::slug_error;
use super::profiles::{self, BuiltinProfile};
use super::sign_in::{Profile, SignedIn, User, insert_member, profile};
use super::space::{Share, SpaceLevel};
use super::{Context, Permission, objects, space, tenant_database};
use crate::culture::Culture;
use crate::db::{Address, SystemTx, reach};
use crate::http::{Json, Path};
use crate::text::required;
use crate::{Db, Error, Reason, RegistryError, Result, TenantTx, environments, events};

/// How long a screen waits for the end before showing that it goes on.
const PATIENCE: Duration = Duration::from_secs(2);
/// Longest a creation takes. Beyond, its server no longer answers.
pub(super) const LIMIT: Duration = Duration::from_secs(120);
/// The same for a copy, that reads the records of another tenant.
const COPY_LIMIT: Duration = Duration::from_secs(900);
/// Ends the name of the database of a tenant that is not a copy.
pub(super) const PRODUCTION: &str = "_production";
/// Between two looks for creations that nobody finishes.
const PAUSE: Duration = Duration::from_secs(5);

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct TenantInput {
    name: String,
    /// The customer account that it belongs to.
    customer_id: Uuid,
    /// Its culture of reference. French of France by default.
    culture: Option<Culture>,
}

/// A tenant that nobody can enter yet.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct UnfinishedTenant {
    pub id: Uuid,
    name: String,
    /// Nothing as long as its creation goes on.
    failure: Option<Failure>,
}

#[derive(Clone, Copy, Debug, Serialize, sqlx::Type, TS)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[ts(export)]
pub enum Failure {
    /// The server of its database did not answer.
    Unreachable,
    Unexpected,
}

impl Failure {
    pub(crate) fn of(error: &Error) -> Self {
        match error {
            Error::Unavailable
            | Error::Database(
                sqlx::Error::Io(_)
                | sqlx::Error::Tls(_)
                | sqlx::Error::PoolTimedOut
                | sqlx::Error::PoolClosed,
            ) => Self::Unreachable,
            Error::Database(sqlx::Error::Database(error)) => match error.code().as_deref() {
                // Lost connection, no more room for one, starting or stopping.
                Some(code) if ["08", "53300", "57P"].iter().any(|c| code.starts_with(c)) => {
                    Self::Unreachable
                }
                _ => Self::Unexpected,
            },
            _ => Self::Unexpected,
        }
    }
}

/// The tenants that someone is creating. Copies are followed in the tenant
/// that they are copies of.
pub async fn unfinished(db: &Db, founder: Uuid) -> Result<Vec<UnfinishedTenant>> {
    Ok(sqlx::query_as(
        "SELECT t.id, t.name, c.failure
         FROM system.creations c JOIN system.tenants t ON t.id = c.tenant_id
         WHERE c.founder_id = $1 AND t.production_id IS NULL ORDER BY lower(t.name), t.id",
    )
    .bind(founder)
    .fetch_all(db.system())
    .await?)
}

/// Creates a tenant administered by the person asking. The answer tells
/// whether it is open, still being made, or failed.
pub async fn from_screens(
    State(db): State<Db>,
    signed_in: SignedIn,
    Json(input): Json<TenantInput>,
) -> Result<Json<Profile>> {
    signed_in.check_whole()?;
    let creation = Creation {
        name: required("name", input.name)?,
        slug: None,
        culture: input.culture.unwrap_or(Culture::DEFAULT),
        founder: Some(signed_in.user.id),
        customer: Some(input.customer_id),
        copy: None,
    };
    let tenant = creation.reserve(&db).await?;
    see_to_it(&db, tenant.id).await;
    Ok(Json(profile(&db, signed_in.user, None).await?))
}

/// Tries again to create the same tenant.
pub async fn try_again(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Json<Profile>> {
    signed_in.check_whole()?;
    check_founder(&db, id, signed_in.user.id).await?;
    retry(&db, id).await?;
    Ok(Json(profile(&db, signed_in.user, None).await?))
}

/// Whoever creates a tenant is alone to see it. A copy is seen in its
/// production.
async fn check_founder(db: &Db, id: Uuid, person: Uuid) -> Result<()> {
    let creation = find(db, id).await?;
    match creation {
        Some(one) if one.founder_id == Some(person) && one.copy.is_none() => Ok(()),
        _ => Err(Error::NotFound),
    }
}

pub async fn retry(db: &Db, id: Uuid) -> Result<()> {
    let found = sqlx::query("UPDATE system.creations SET failure = NULL WHERE tenant_id = $1")
        .bind(id)
        .execute(db.system())
        .await?
        .rows_affected();
    if found == 0 {
        return Err(Error::NotFound);
    }
    see_to_it(db, id).await;
    Ok(())
}

/// Gives up a creation that failed.
pub async fn give_up(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Json<Profile>> {
    // A provider only vouches for its tenant.
    signed_in.check_tenant(&db, id).await?;
    check_founder(&db, id, signed_in.user.id).await?;
    abandon(&db, id, &context(id, Some(signed_in.user.id))).await?;
    Ok(Json(profile(&db, signed_in.user, None).await?))
}

/// Finishes the creation, even if the person closes the page meanwhile. Only
/// waits a little: how it ended is in the profile, then or later.
pub async fn see_to_it(db: &Db, id: Uuid) {
    let db = db.clone();
    let work = tokio::spawn(async move {
        // Already logged.
        let _ = finish(&db, id, Turn::Wait).await;
    });
    let _ = tokio::time::timeout(PATIENCE, work).await;
}

pub struct NewTenant {
    pub id: Uuid,
    /// Its short name in addresses.
    pub slug: String,
}

pub struct Creation {
    pub name: String,
    /// Without one, it is made from the name.
    pub slug: Option<String>,
    pub culture: Culture,
    /// Its first administrator, if any.
    pub founder: Option<Uuid>,
    /// The customer account that it counts for. Without one, nothing limits it,
    /// and it goes to the server of the system database.
    pub customer: Option<Uuid>,
    pub copy: Option<Copy>,
}

/// What a copy is made from, and where it goes.
#[derive(Clone)]
pub struct Copy {
    pub production: Uuid,
    /// The production itself, or another of its copies.
    pub source: Uuid,
    pub server: Uuid,
}

impl Creation {
    /// Creates it at once. Nothing remains after a failure.
    pub async fn run(self, db: &Db) -> Result<NewTenant> {
        let tenant = self.reserve(db).await?;
        if let Err(error) = finish(db, tenant.id, Turn::Wait).await {
            let context = context(tenant.id, self.founder);
            if let Err(error) = abandon(db, tenant.id, &context).await {
                tracing::error!(?error, tenant_id = %tenant.id, "a half-made tenant remains");
            }
            return Err(error);
        }
        Ok(tenant)
    }

    /// Takes the slug and the name of the database. Someone who asks again for
    /// a tenant that they are creating gets the same one.
    pub async fn reserve(&self, db: &Db) -> Result<NewTenant> {
        let id = Uuid::now_v7();
        let context = context(id, self.founder);
        let mut tx = db.begin_system(&context, Permission::Admin).await?;
        // From here on, one creation at a time.
        tenant_database::lock_names(&mut tx).await?;
        let production = self.copy.as_ref().map(|copy| copy.production);
        let known: Option<(Uuid, String)> = sqlx::query_as(
            "UPDATE system.creations c SET failure = NULL FROM system.tenants t
             WHERE t.id = c.tenant_id AND c.founder_id = $1 AND t.name = $2
               AND t.customer_id IS NOT DISTINCT FROM $3
               AND t.production_id IS NOT DISTINCT FROM $4
             RETURNING t.id, t.slug",
        )
        .bind(self.founder)
        .bind(&self.name)
        .bind(self.customer)
        .bind(production)
        .fetch_optional(tx.conn())
        .await?;
        if let Some((id, slug)) = known {
            tx.commit().await?;
            return Ok(NewTenant { id, slug });
        }
        let (server_id, main) = self.place(&mut tx).await?;
        // Another server is not asked now: it may be slow, and others wait.
        let taken = match main {
            true => tenant_database::names(tx.conn()).await?,
            false => Vec::new(),
        };
        let (full_name, ending) = full_name(&mut tx, &self.name, production).await?;
        let database =
            tenant_database::free_name(&mut tx, server_id, &full_name, ending, &taken).await?;
        let slug: String = sqlx::query_scalar(
            "INSERT INTO system.tenants (id, name, slug, server_id, database_name, customer_id,
                                         production_id, source_id, country,
                                         first_country)
             VALUES ($1, $2, COALESCE($3, system.free_slug($7)), $4, $5, $6, $8, $9,
                     (SELECT country FROM system.tenants WHERE id = $8),
                     (SELECT first_country FROM system.tenants WHERE id = $8))
             RETURNING slug",
        )
        .bind(id)
        .bind(&self.name)
        .bind(&self.slug)
        .bind(server_id)
        .bind(&database)
        .bind(self.customer)
        .bind(&full_name)
        .bind(production)
        .bind(self.copy.as_ref().map(|copy| copy.source))
        .fetch_one(tx.conn())
        .await
        .map_err(slug_error)?;
        if let Some(production) = production {
            environments::start_branch(tx.conn(), production, id, &slug).await?;
        }
        sqlx::query(
            "INSERT INTO system.creations (tenant_id, founder_id, culture) VALUES ($1, $2, $3)",
        )
        .bind(id)
        .bind(self.founder)
        .bind(self.culture)
        .execute(tx.conn())
        .await?;
        events::record_system(&mut tx, objects::TENANT_CREATED, id).await?;
        tx.commit().await?;
        Ok(NewTenant { id, slug })
    }

    /// The server where it goes, and whether that is the one of the system
    /// database. Refused if the customer account has no room for one more: the
    /// lock on names keeps another creation from taking the last place.
    async fn place(&self, tx: &mut SystemTx) -> Result<(Uuid, bool)> {
        if let Some(copy) = &self.copy {
            return environments::place(tx.conn(), self.customer, copy).await;
        }
        let Some(customer) = self.customer else {
            let id = sqlx::query_scalar("SELECT id FROM system.servers WHERE host IS NULL")
                .fetch_one(tx.conn())
                .await?;
            return Ok((id, true));
        };
        let administers = match self.founder {
            Some(founder) => space::administers(tx.conn(), customer, founder).await?,
            None => false,
        };
        if !administers {
            return Err(Error::NotFound);
        }
        if space::use_of(tx.conn(), customer, Share::Tenants)
            .await?
            .level()
            >= Some(SpaceLevel::Full)
        {
            return Err(Error::conflict(Reason::SpaceFull));
        }
        let given: Option<(Uuid, bool, Option<i32>, i64)> = sqlx::query_as(
            "SELECT s.id, s.host IS NULL, r.tenants,
                    (SELECT count(*) FROM system.tenants t
                     WHERE t.customer_id = r.customer_id AND t.production_id IS NULL)
             FROM system.customer_resources r JOIN system.servers s ON s.id = r.server_id
             WHERE r.customer_id = $1",
        )
        .bind(customer)
        .fetch_optional(tx.conn())
        .await?;
        match given {
            None => Err(Error::conflict(Reason::NoResources)),
            Some((_, _, Some(max), count)) if count >= i64::from(max) => {
                Err(Error::conflict(Reason::TenantLimitReached { max }))
            }
            Some((server_id, main, ..)) => Ok((server_id, main)),
        }
    }
}

/// What the slug and the name of the database are made from, and how the latter
/// ends. Those of a copy also tell which tenant it is a copy of.
async fn full_name(
    tx: &mut SystemTx,
    name: &str,
    production: Option<Uuid>,
) -> Result<(String, &'static str)> {
    let Some(production) = production else {
        return Ok((name.to_owned(), PRODUCTION));
    };
    let production: String = sqlx::query_scalar("SELECT name FROM system.tenants WHERE id = $1")
        .bind(production)
        .fetch_one(tx.conn())
        .await?;
    Ok((format!("{production} {name}"), ""))
}

fn context(tenant_id: Uuid, founder: Option<Uuid>) -> Context {
    let actor = match founder {
        Some(id) => format!("user:{id}"),
        None => "operator".to_owned(),
    };
    Context::unrestricted(tenant_id, actor)
}

/// Finishes, for as long as it runs, the creations that a program stopped
/// half-way.
pub async fn keep_finishing_creations(db: Db) {
    loop {
        if let Err(error) = finish_creations(&db).await {
            tracing::error!(?error, "creations of tenants cannot be looked for");
        }
        tokio::time::sleep(PAUSE).await;
    }
}

/// Finishes those that nobody is seeing to. The others are left alone, and so
/// are those that failed.
pub async fn finish_creations(db: &Db) -> Result<()> {
    let waiting: Vec<Uuid> =
        sqlx::query_scalar("SELECT tenant_id FROM system.creations WHERE failure IS NULL")
            .fetch_all(db.system())
            .await?;
    for id in waiting {
        // Already logged. The others have their chance.
        let _ = finish(db, id, Turn::Skip).await;
    }
    Ok(())
}

/// What to do when another is already seeing to the same creation.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    Wait,
    Skip,
}

/// A creation in progress, as its first step left it.
#[derive(sqlx::FromRow)]
struct Unfinished {
    #[sqlx(rename = "id")]
    tenant_id: Uuid,
    name: String,
    #[sqlx(flatten)]
    address: Address,
    culture: Culture,
    founder_id: Option<Uuid>,
    failure: Option<Failure>,
    #[sqlx(skip)]
    copy: Option<Copy>,
}

/// Whether a tenant is not open yet, for now or for good.
pub async fn is_being_made(db: &Db, id: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.tenants WHERE id = $1 AND state = 'creating')",
    )
    .bind(id)
    .fetch_one(db.system())
    .await?)
}

async fn find(db: &Db, id: Uuid) -> Result<Option<Unfinished>> {
    let found: Option<Unfinished> = sqlx::query_as(
        "SELECT t.id, t.name, t.server_id, s.host, s.port, s.username, s.password,
                t.database_name AS database, c.culture, c.founder_id, c.failure
         FROM system.creations c
             JOIN system.tenants t ON t.id = c.tenant_id
             JOIN system.servers s ON s.id = t.server_id
         WHERE c.tenant_id = $1",
    )
    .bind(id)
    .fetch_optional(db.system())
    .await?;
    let Some(mut found) = found else {
        return Ok(None);
    };
    let origin: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT production_id, source_id FROM system.tenants
         WHERE id = $1 AND production_id IS NOT NULL AND source_id IS NOT NULL",
    )
    .bind(id)
    .fetch_optional(db.system())
    .await?;
    found.copy = origin.map(|(production, source)| Copy {
        production,
        source,
        server: found.address.server.id,
    });
    Ok(Some(found))
}

/// Held as long as the transaction is open, so also until the program stops.
async fn lock(tx: &mut PgConnection, id: Uuid, turn: Turn) -> Result<bool> {
    let query = match turn {
        Turn::Wait => {
            "SELECT true FROM pg_advisory_xact_lock(hashtextextended('system.creations:' || $1, 0))"
        }
        Turn::Skip => {
            "SELECT pg_try_advisory_xact_lock(hashtextextended('system.creations:' || $1, 0))"
        }
    };
    Ok(sqlx::query_scalar(query)
        .bind(id.to_string())
        .fetch_one(tx)
        .await?)
}

/// Brings a creation to its end, from wherever it stopped.
async fn finish(db: &Db, id: Uuid, turn: Turn) -> Result<()> {
    let result = finish_or_fail(db, id, turn).await;
    if let Err(error) = &result {
        tracing::error!(?error, tenant_id = %id, "a tenant could not be created");
    }
    result
}

async fn finish_or_fail(db: &Db, id: Uuid, turn: Turn) -> Result<()> {
    let _place = db.creations().acquire().await.expect("never closed");
    let mut guard = db.system().begin().await?;
    if !lock(&mut guard, id, turn).await? {
        return Ok(());
    }
    // Read once alone: another may just have finished it.
    let Some(creation) = find(db, id).await? else {
        return Ok(());
    };
    if creation.failure.is_some() {
        return Err(Error::Unavailable);
    }
    let limit = match creation.copy {
        Some(_) => COPY_LIMIT,
        None => LIMIT,
    };
    let work = AssertUnwindSafe(creation.build(db)).catch_unwind();
    let error = match tokio::time::timeout(limit, work).await {
        Err(_) => Error::Unavailable,
        Ok(Ok(Ok(()))) => return Ok(()),
        Ok(Ok(Err(error))) => error,
        Ok(Err(_)) => Error::Internal("panic".to_owned()),
    };
    sqlx::query("UPDATE system.creations SET failure = $2 WHERE tenant_id = $1")
        .bind(id)
        .bind(Failure::of(&error))
        .execute(db.system())
        .await?;
    Err(error)
}

impl Unfinished {
    async fn build(mut self, db: &Db) -> Result<()> {
        let context = context(self.tenant_id, self.founder_id);
        let mark = tenant_database::mark(db.system(), self.tenant_id).await?;
        let mut server = db.enter(&self.address.server).await?;
        if self.copy.is_some() {
            // Half filled, nobody knows with what.
            tenant_database::drop(&mut server, &self.address.database, &mark).await?;
        }
        // Another program may have the name: that database is not ours.
        while !tenant_database::make(&mut server, &self.address.database, &mark).await? {
            let taken = tenant_database::names(&mut server).await?;
            let mut tx = db.begin_system(&context, Permission::Admin).await?;
            let production = self.copy.as_ref().map(|copy| copy.production);
            let (name, ending) = full_name(&mut tx, &self.name, production).await?;
            let server_id = self.address.server.id;
            self.address.database =
                tenant_database::free_name(&mut tx, server_id, &name, ending, &taken).await?;
            sqlx::query("UPDATE system.tenants SET database_name = $2 WHERE id = $1")
                .bind(self.tenant_id)
                .bind(&self.address.database)
                .execute(tx.conn())
                .await?;
            events::record_system(&mut tx, objects::TENANT_MOVED, self.tenant_id).await?;
            tx.commit().await?;
        }
        // It has answered: how it takes leave does not matter.
        let _ = server.close().await;
        let database = reach(&db.options(&self.address)?).await?;
        let _ = database.close().await;
        let pool = db.connect(&self.address)?;
        let filled = self.fill(db, &context, &pool).await;
        pool.close().await;
        let version = filled?;
        if let Some(copy) = &self.copy {
            environments::keep_locked(db, &context.of(copy.production)).await?;
        }

        let mut tx = db.begin_system(&context, Permission::Admin).await?;
        sqlx::query("UPDATE system.tenants SET state = 'open', version_id = $2 WHERE id = $1")
            .bind(self.tenant_id)
            .bind(version)
            .execute(tx.conn())
            .await?;
        if let Some(founder) = self.founder_id {
            grant(&mut tx, founder).await?;
        }
        sqlx::query("DELETE FROM system.creations WHERE tenant_id = $1")
            .bind(self.tenant_id)
            .execute(tx.conn())
            .await?;
        events::record_system(&mut tx, objects::TENANT_OPENED, self.tenant_id).await?;
        tx.commit().await
    }

    /// Drops its database, if it was made.
    async fn unmake(&self, db: &Db) -> Result<()> {
        let mark = tenant_database::mark(db.system(), self.tenant_id).await?;
        let work = async {
            let mut server = db.enter(&self.address.server).await?;
            tenant_database::drop(&mut server, &self.address.database, &mark).await
        };
        let done = tokio::time::timeout(LIMIT, work).await;
        done.unwrap_or(Err(Error::Unavailable))
    }

    /// Puts the tables in the new database, and its first administrator. Returns
    /// the version of its settings, if they have one.
    async fn fill(&self, db: &Db, context: &Context, pool: &PgPool) -> Result<Option<Uuid>> {
        let mut database = pool.acquire().await?;
        db.prepare(&mut database)
            .await
            .map_err(|error| match error {
                RegistryError::Database(error) => error.into(),
                error => Error::Internal(error.to_string()),
            })?;
        drop(database);
        let (mut tx, owner) = db.start(pool, context).await?;
        match owner {
            None => {}
            // Saved all at once, so there is nothing left to do.
            Some(owner) if owner == self.tenant_id => return Ok(None),
            Some(owner) => {
                return Err(Error::Internal(format!("the database is that of {owner}")));
            }
        }
        sqlx::query(
            "INSERT INTO kernel.settings (id, cultures, culture) VALUES ($1, ARRAY[$2], $2)",
        )
        .bind(self.tenant_id)
        .bind(self.culture)
        .execute(tx.conn())
        .await?;
        if let Some(copy) = &self.copy {
            events::record(&mut tx, objects::SETTINGS_CREATED, self.tenant_id).await?;
            tx.commit().await?;
            return self.fill_copy(db, context, pool, copy).await.map(Some);
        }
        let role_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO kernel.roles (id, name, is_admin) VALUES ($1, 'Administrateur', true)",
        )
        .bind(role_id)
        .execute(tx.conn())
        .await?;
        let profile_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO kernel.profiles (id, name, role_id, builtin)
             VALUES ($1, 'Administrateur', $2, 'admin')",
        )
        .bind(profile_id)
        .bind(role_id)
        .execute(tx.conn())
        .await?;
        events::record(&mut tx, objects::SETTINGS_CREATED, self.tenant_id).await?;
        self.let_founder_in(db, &mut tx, profile_id).await?;
        tx.commit().await?;
        Ok(None)
    }

    /// Puts the settings and the records of its source in a copy. Whoever makes
    /// it is its only member.
    async fn fill_copy(
        &self,
        db: &Db,
        context: &Context,
        pool: &PgPool,
        copy: &Copy,
    ) -> Result<Uuid> {
        let from = db.options(&address_of(db, copy.source).await?)?;
        let to = db.options(&self.address)?;
        let version = environments::fill(db, context, copy, (&from, &to)).await?;
        let (mut tx, _) = db.start(pool, context).await?;
        let profile_id = profiles::builtin(&mut tx, BuiltinProfile::Admin).await?;
        self.let_founder_in(db, &mut tx, profile_id).await?;
        // As everywhere, until it is time to change them.
        sqlx::query("UPDATE kernel.settings_lock SET locked = true")
            .execute(tx.conn())
            .await?;
        tx.commit().await?;
        Ok(version)
    }

    async fn let_founder_in(&self, db: &Db, tx: &mut TenantTx, profile_id: Uuid) -> Result<()> {
        let Some(founder) = self.founder_id else {
            return Ok(());
        };
        let founder: User =
            sqlx::query_as("SELECT id, email, name FROM system.users WHERE id = $1")
                .bind(founder)
                .fetch_one(db.system())
                .await?;
        insert_member(tx, &founder, profile_id).await
    }
}

/// Where the database of a tenant is.
pub(crate) async fn address_of(db: &Db, id: Uuid) -> Result<Address> {
    Ok(sqlx::query_as(
        "SELECT t.server_id, s.host, s.port, s.username, s.password, t.database_name AS database
         FROM system.tenants t JOIN system.servers s ON s.id = t.server_id WHERE t.id = $1",
    )
    .bind(id)
    .fetch_one(db.system())
    .await?)
}

/// Undoes a creation that failed, and frees its short name. The caller checks
/// who asks.
pub async fn abandon(db: &Db, id: Uuid, context: &Context) -> Result<()> {
    let failed = async || -> Result<Unfinished> {
        find(db, id)
            .await?
            .filter(|creation| creation.failure.is_some())
            .ok_or(Error::NotFound)
    };
    // Without waiting for the end of one that goes on.
    failed().await?;
    let mut guard = db.system().begin().await?;
    lock(&mut guard, id, Turn::Wait).await?;
    let creation = failed().await?;
    // The row goes last: stopped in between, it can be given up again.
    if let Err(error) = creation.unmake(db).await {
        if !matches!(Failure::of(&error), Failure::Unreachable) {
            return Err(error);
        }
        // The person is not held back by a silent server. Nobody ever entered
        // what may remain there.
        let database = &creation.address.database;
        tracing::error!(?error, tenant_id = %id, database, "a half-made database may remain");
    }
    let mut tx = db.begin_system(context, Permission::Admin).await?;
    if let Some(copy) = &creation.copy {
        // No other copy starts meanwhile.
        tenant_database::lock_names(&mut tx).await?;
        let alone: bool = sqlx::query_scalar(
            "SELECT NOT EXISTS (SELECT FROM system.tenants
                                WHERE production_id = $1 AND id <> $2)",
        )
        .bind(copy.production)
        .bind(id)
        .fetch_one(tx.conn())
        .await?;
        if alone {
            environments::unlock(db, &context.of(copy.production)).await?;
        }
    }
    sqlx::query("DELETE FROM system.tenants WHERE id = $1 AND state = 'creating'")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record_system(&mut tx, objects::TENANT_ABANDONED, id).await?;
    tx.commit().await
}

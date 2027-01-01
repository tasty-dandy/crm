//! Copies of a tenant, where its settings are tried. Each one is a tenant, with
//! a database of its own, made from the production or from another copy.

use std::collections::HashMap;
use std::sync::Arc;

use axum::Extension;
use axum::extract::State;
use chrono::{DateTime, Utc};
use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgConnectOptions;
use ts_rs::TS;
use uuid::Uuid;

use super::{batches, copied, deletions, repository, tools, updates, versions};
use crate::auth;
use crate::auth::{
    Copy, Creation, Failure, Oidc, Share, SpaceLevel, abandon, probe, retry, see_to_it,
    sizes_by_server, use_of,
};
use crate::culture::Culture;
use crate::http::{Json, Path};
use crate::text::required;
use crate::{Context, Db, Error, Permission, Reason, Result, TenantTx};

/// Names of the production on the screens, in each language.
const PRODUCTION: [&str; 4] = ["production", "producción", "produktion", "produzione"];

/// The tenant that this one is a copy of, if it is one.
pub(crate) async fn production_of(db: &Db, id: Uuid) -> Result<Option<Uuid>> {
    let found: Option<Option<Uuid>> =
        sqlx::query_scalar("SELECT production_id FROM system.tenants WHERE id = $1")
            .bind(id)
            .fetch_optional(db.system())
            .await?;
    Ok(found.flatten())
}

/// To read in the production of a copy what a change of the settings would touch there.
/// `None` if this tenant is no copy. Whoever calls checked the rights of the person here, and
/// tells them nothing of what the records hold: they may not see those.
pub async fn read_production(db: &Db, ctx: &Context) -> Result<Option<TenantTx>> {
    let Some(production) = production_of(db, ctx.tenant_id).await? else {
        return Ok(None);
    };
    let ctx = Context::unrestricted(production, "system");
    Ok(Some(db.begin(&ctx, Permission::Admin).await?))
}

/// Refuses in a copy what is only done in the production.
pub(crate) async fn check_production(db: &Db, id: Uuid) -> Result<()> {
    match production_of(db, id).await? {
        Some(_) => Err(Error::conflict(Reason::CopyRefuses)),
        None => Ok(()),
    }
}

/// What cannot be changed in a tenant, whatever the rights.
#[derive(sqlx::FromRow)]
pub(crate) struct Locks {
    pub settings: bool,
    pub records: bool,
    /// Only for a moment.
    pub updating: bool,
}

pub(crate) async fn locks(tx: &mut TenantTx) -> Result<Locks> {
    let query = "SELECT locked AS settings, batch IS NOT NULL AS records,
                        update_id IS NOT NULL AS updating
                 FROM kernel.settings_lock";
    Ok(sqlx::query_as(query).fetch_one(tx.conn()).await?)
}

/// Why nobody can change a record for now. `None` the rest of the time.
pub(crate) async fn pause(tx: &mut TenantTx) -> Result<Option<Reason>> {
    let locks = locks(tx).await?;
    Ok(match locks {
        Locks { updating: true, .. } => Some(Reason::RecordsPaused),
        Locks { records: true, .. } => Some(Reason::RecordsLocked),
        _ => None,
    })
}

#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct Environments {
    /// All of them, the production first. In a copy, only that one and the
    /// production.
    environments: Vec<Environment>,
    /// The latest one first.
    versions: Vec<versions::View>,
    repository: Option<repository::View>,
    /// The last time that the production got a version tried in a copy. In a
    /// copy, the last time that it took the last version.
    update: Option<updates::View>,
}

/// Where a tenant works, or tries its settings.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct Environment {
    id: Uuid,
    name: String,
    slug: String,
    /// `None` for the production.
    production_id: Option<Uuid>,
    /// The one that it was made from.
    source_id: Option<Uuid>,
    /// Name of the connection to the server that holds its database.
    connection: String,
    database: String,
    /// That it has in the git repository, if there is one.
    branch: Option<String>,
    created_at: DateTime<Utc>,
    /// Not as long as it is being made.
    open: bool,
    /// It is going away.
    deleting: bool,
    failure: Option<Failure>,
    /// Whether the person asking may enter it.
    member: bool,
    /// The one that its settings come from.
    #[sqlx(skip)]
    version: Option<versions::View>,
    /// Not `None` while its settings are being changed.
    #[sqlx(skip)]
    batch: Option<batches::Opening>,
    /// Size of its database. `None` if its server does not answer.
    #[sqlx(skip)]
    #[ts(type = "number | null")]
    bytes: Option<i64>,
    #[serde(skip)]
    server_id: Uuid,
    #[serde(skip)]
    version_id: Option<Uuid>,
}

pub(super) async fn find(db: &Db, ctx: &Context) -> Result<Environments> {
    ctx.require(Permission::Admin)?;
    let production = production_of(db, ctx.tenant_id).await?;
    let root = production.unwrap_or(ctx.tenant_id);
    // The versions belong to the production.
    let shared = ctx.of(root);
    // First: once it has ended, what is read below is what it left.
    let mut tx = db.begin_system(&shared, Permission::Admin).await?;
    let update = updates::latest(&mut tx, production.map(|_| ctx.tenant_id)).await?;
    drop(tx);

    let mut tx = db.system().begin().await?;
    if let Some(user_id) = ctx.user_id() {
        sqlx::query("SELECT set_config('app.signed_in_user', $1, true)")
            .bind(user_id.to_string())
            .execute(&mut *tx)
            .await?;
    }
    let mut environments: Vec<Environment> = sqlx::query_as(
        "SELECT t.id, t.name, t.slug, t.production_id, t.source_id, s.name AS connection,
                t.database_name AS database, b.name AS branch, t.created_at, t.state = 'open' AS open,
                t.state = 'deleting' AS deleting, c.failure,
                EXISTS (SELECT FROM system.accesses a
                        WHERE a.tenant_id = t.id AND a.user_id = $2) AS member,
                t.server_id, t.version_id
         FROM system.tenants t JOIN system.servers s ON s.id = t.server_id
             LEFT JOIN system.creations c ON c.tenant_id = t.id
             LEFT JOIN system.git_branches b ON b.environment_id = t.id
         WHERE t.id = $1 OR t.production_id = $1
         ORDER BY t.production_id IS NOT NULL, t.created_at, t.id",
    )
    .bind(root)
    .bind(ctx.user_id())
    .fetch_all(&mut *tx)
    .await?;
    drop(tx);
    if production.is_some() {
        // The others are not the business of a copy.
        environments.retain(|one| one.id == root || one.id == ctx.tenant_id);
    }

    let mut databases: HashMap<Uuid, Vec<String>> = HashMap::new();
    for one in &environments {
        let names = databases.entry(one.server_id).or_default();
        names.push(one.database.clone());
    }
    let sizes = sizes_by_server(db, databases).await?;
    let mut tx = db.begin_system(&shared, Permission::Admin).await?;
    let versions = versions::all(&mut tx).await?;
    let mut batches = batches::opened(&mut tx).await?;
    let repository = match production {
        None => repository::find(&mut tx).await?,
        Some(_) => None,
    };
    drop(tx);
    for one in &mut environments {
        let known = sizes.get(&one.server_id).and_then(Option::as_ref);
        one.bytes = known.and_then(|sizes| sizes.get(&one.database).copied());
        one.batch = batches.remove(&one.id);
        one.version = one.version_id.and_then(|id| versions.get(&id).cloned());
    }
    let mut versions: Vec<_> = versions.into_values().collect();
    versions.sort_by_key(|version| std::cmp::Reverse(version.number));
    Ok(Environments {
        environments,
        versions,
        repository,
        update,
    })
}

pub(super) async fn show(State(db): State<Db>, ctx: Context) -> Result<Json<Environments>> {
    Ok(Json(find(&db, &ctx).await?))
}

/// What a copy can be made with.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct CopyOffer {
    /// How many copies the customer account has, for all its tenants.
    #[ts(type = "number")]
    count: i64,
    /// `None` without limit, and so is the space.
    copies: Option<i32>,
    /// What they take together, in bytes.
    #[ts(type = "number")]
    used: i64,
    /// In billions of bytes.
    space_gb: Option<i32>,
    /// Why no copy can be made, if none can.
    #[ts(as = "Option<Reason>")]
    refusal: Option<Reason>,
    /// Where a copy can go.
    servers: Vec<CopyServer>,
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct CopyServer {
    id: Uuid,
    name: String,
    /// How many environments of this tenant are there, and whether the
    /// production is one of them.
    #[ts(type = "number")]
    environments: i64,
    production: bool,
    /// Why it cannot be chosen now.
    #[sqlx(skip)]
    #[ts(as = "Option<Reason>")]
    problem: Option<Reason>,
}

#[derive(sqlx::FromRow)]
struct Resources {
    copies: Option<i32>,
    space_gb: Option<i32>,
    count: i64,
}

async fn resources(
    tx: &mut sqlx::PgConnection,
    customer: Option<Uuid>,
) -> Result<Option<Resources>> {
    Ok(sqlx::query_as(
        "SELECT copies, space_gb,
                (SELECT count(*) FROM system.tenants t
                 WHERE t.customer_id = c.customer_id AND t.production_id IS NOT NULL) AS count
         FROM system.customer_copies c WHERE customer_id = $1",
    )
    .bind(customer)
    .fetch_optional(tx)
    .await?)
}

/// Why a customer account can have no more copies.
fn refusal(resources: Option<&Resources>, level: Option<SpaceLevel>) -> Option<Reason> {
    match resources {
        None => Some(Reason::NoCopyResources),
        Some(Resources {
            copies: Some(max),
            count,
            ..
        }) if *count >= i64::from(*max) => Some(Reason::CopyLimitReached { max: *max }),
        Some(_) if level >= Some(SpaceLevel::Full) => Some(Reason::CopySpaceFull),
        Some(_) => None,
    }
}

async fn customer_of(tx: &mut sqlx::PgConnection, production: Uuid) -> Result<Option<Uuid>> {
    Ok(
        sqlx::query_scalar("SELECT customer_id FROM system.tenants WHERE id = $1")
            .bind(production)
            .fetch_one(tx)
            .await?,
    )
}

pub(super) async fn offer(State(db): State<Db>, ctx: Context) -> Result<Json<CopyOffer>> {
    ctx.require(Permission::Admin)?;
    check_production(&db, ctx.tenant_id).await?;
    let mut system = db.system().acquire().await?;
    let customer = customer_of(&mut system, ctx.tenant_id).await?;
    let found = resources(&mut system, customer).await?;
    drop(system);
    let taken = match customer {
        Some(id) => Some(use_of(db.system(), id, Share::Copies).await?),
        None => None,
    };
    let level = taken.and_then(|taken| taken.level());
    let mut refusal = refusal(found.as_ref(), level);
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    if refusal.is_none() && repository::find(&mut tx).await?.is_none() {
        refusal = Some(Reason::NoRepository);
    }
    drop(tx);
    let servers: Vec<CopyServer> = sqlx::query_as(
        "SELECT s.id, s.name, count(t.id) AS environments,
                COALESCE(bool_or(t.id = $2), false) AS production
         FROM system.customer_copy_servers c JOIN system.servers s ON s.id = c.server_id
             LEFT JOIN system.tenants t
                 ON t.server_id = s.id AND (t.id = $2 OR t.production_id = $2)
         WHERE c.customer_id = $1
         GROUP BY s.id, s.name ORDER BY lower(s.name), s.id",
    )
    .bind(customer)
    .bind(ctx.tenant_id)
    .fetch_all(db.system())
    .await?;
    // At once: one that does not answer does not hold up the others.
    let looks = servers.into_iter().map(async |mut server| {
        server.problem = probe(&db, server.id).await?;
        Ok(server)
    });
    let servers: Result<Vec<_>> = join_all(looks).await.into_iter().collect();
    Ok(Json(CopyOffer {
        count: found.as_ref().map_or(0, |found| found.count),
        copies: found.as_ref().and_then(|found| found.copies),
        used: taken.map_or(0, |taken| taken.used),
        space_gb: found.as_ref().and_then(|found| found.space_gb),
        refusal,
        servers: servers?,
    }))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub(super) struct CopyInput {
    name: String,
    /// The environment to copy.
    source_id: Uuid,
    server_id: Uuid,
}

/// Asks for a copy. The answer tells whether it is open, still being made, or
/// failed.
pub(super) async fn create(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
    Json(input): Json<CopyInput>,
) -> Result<Json<Environments>> {
    ctx.require(Permission::Admin)?;
    check_production(&db, ctx.tenant_id).await?;
    let founder = ctx
        .user_id()
        .ok_or_else(|| Error::forbidden(Reason::PersonExpected))?;
    let name = required("name", input.name)?;
    if PRODUCTION.contains(&name.to_lowercase().as_str()) {
        return Err(Error::invalid(Reason::CopyNameTaken).on("name"));
    }
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    if repository::find(&mut tx).await?.is_none() {
        return Err(Error::conflict(Reason::NoRepository));
    }
    if batches::opened(&mut tx)
        .await?
        .contains_key(&input.source_id)
    {
        return Err(Error::conflict(Reason::BatchOpen));
    }
    if updates::is_running(&mut tx, input.source_id).await? {
        return Err(Error::conflict(Reason::UpdateInProgress));
    }
    let customer = customer_of(tx.conn(), ctx.tenant_id).await?;
    drop(tx);
    let creation = Creation {
        name,
        slug: None,
        culture: Culture::DEFAULT,
        founder: Some(founder),
        customer,
        copy: Some(Copy {
            production: ctx.tenant_id,
            source: input.source_id,
            server: input.server_id,
        }),
    };
    let copy = creation.reserve(&db).await?;
    // Making the copy starts with it too. Done here for the version to leave
    // for the git repository, that nothing waits for.
    if versions::settle(&db, &ctx).await.is_ok() {
        repository::send_soon(&db, &oidc, &ctx);
    }
    see_to_it(&db, copy.id).await;
    // Its own branch, if it is open already. Otherwise a little later.
    repository::send_soon(&db, &oidc, &ctx);
    Ok(Json(find(&db, &ctx).await?))
}

/// The copy of this tenant that is still to be made.
pub(super) async fn check_copy(db: &Db, ctx: &Context, id: Uuid) -> Result<()> {
    ctx.require(Permission::Admin)?;
    if production_of(db, id).await? == Some(ctx.tenant_id) {
        Ok(())
    } else {
        Err(Error::NotFound)
    }
}

/// Tries again to make the same copy.
pub(super) async fn try_again(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Environments>> {
    check_copy(&db, &ctx, id).await?;
    retry(&db, id).await?;
    Ok(Json(find(&db, &ctx).await?))
}

/// Deletes a copy, or gives it up if it could not be made.
pub(super) async fn delete(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Environments>> {
    check_copy(&db, &ctx, id).await?;
    if auth::is_being_made(&db, id).await? {
        abandon(&db, id, &ctx.of(id)).await?;
    } else {
        deletions::delete(&db, &ctx, id).await?;
        // Its branch goes too.
        repository::send_soon(&db, &oidc, &ctx);
    }
    Ok(Json(find(&db, &ctx).await?))
}

/// Where a new copy goes, and whether that is the server of the system
/// database. Refused if there is no room for one more: the caller holds the
/// lock on names, that keeps another from taking the last place.
pub(crate) async fn place(
    tx: &mut sqlx::PgConnection,
    customer: Option<Uuid>,
    copy: &Copy,
) -> Result<(Uuid, bool)> {
    let known: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.tenants
                        WHERE id = $1 AND (id = $2 OR production_id = $2) AND state = 'open')",
    )
    .bind(copy.source)
    .bind(copy.production)
    .fetch_one(&mut *tx)
    .await?;
    if !known {
        return Err(Error::NotFound);
    }
    let found = resources(tx, customer).await?;
    let level = match customer {
        Some(id) => use_of(&mut *tx, id, Share::Copies).await?.level(),
        None => None,
    };
    if let Some(reason) = refusal(found.as_ref(), level) {
        return Err(Error::conflict(reason));
    }
    sqlx::query_as(
        "SELECT s.id, s.host IS NULL
         FROM system.customer_copy_servers c JOIN system.servers s ON s.id = c.server_id
         WHERE c.customer_id = $1 AND s.id = $2",
    )
    .bind(customer)
    .bind(copy.server)
    .fetch_optional(tx)
    .await?
    .ok_or_else(|| Error::conflict(Reason::ServerGone).on("server_id"))
}

/// Puts in the database of a copy, that has its tables, the settings and a part
/// of the records of its source. Returns the version of these settings.
pub(crate) async fn fill(
    db: &Db,
    ctx: &Context,
    copy: &Copy,
    (from, to): (&PgConnectOptions, &PgConnectOptions),
) -> Result<Uuid> {
    let production = ctx.of(copy.production);
    // Nobody changes these settings from now on: the version is what the source
    // has.
    let version = if copy.source == copy.production {
        versions::settle(db, &production).await?
    } else {
        let query = "SELECT version_id FROM system.tenants WHERE id = $1";
        sqlx::query_scalar::<_, Option<Uuid>>(query)
            .bind(copy.source)
            .fetch_one(db.system())
            .await?
            .ok_or_else(|| Error::Internal("the source has no version".to_owned()))?
    };
    let mut tx = db.begin_system(&production, Permission::Admin).await?;
    if updates::is_running(&mut tx, copy.source).await? {
        // Its records are changing.
        return Err(Error::Unavailable);
    }
    let (files, state) = versions::files_up_to(&mut tx, db.settings(), version).await?;
    drop(tx);
    // Brings the tables of the source up to date with the program.
    drop(db.begin(&ctx.of(copy.source), Permission::Admin).await?);
    tools::apply(to, &[], &files).await?;
    let modules = db.settings().modules().iter();
    let mut tables: Vec<_> = (modules.clone())
        .flat_map(|module| module.copied(&state))
        .collect();
    let links = modules.flat_map(|module| module.copied_links(&state));
    copied::complete(&mut tables, links.collect());
    copied::follow(&mut tables);
    let objects = db.settings().objects().filter(|one| one.list.is_none());
    let objects: Vec<_> = objects.map(|one| (one.name, one.table)).collect();
    copied::with_followers(&mut tables, &objects);
    tools::copy(from, to, &tables).await?;
    Ok(version)
}

/// From the first copy that opens, the settings of the production stay locked
/// for good.
pub(crate) async fn keep_locked(db: &Db, ctx: &Context) -> Result<()> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    sqlx::query("UPDATE kernel.settings_lock SET locked = true, kept = true WHERE NOT kept")
        .execute(tx.conn())
        .await?;
    tx.commit().await
}

/// The settings can be changed again in the production if no copy ever opened.
pub(crate) async fn unlock(db: &Db, ctx: &Context) -> Result<()> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    sqlx::query("UPDATE kernel.settings_lock SET locked = false WHERE NOT kept")
        .execute(tx.conn())
        .await?;
    tx.commit().await
}

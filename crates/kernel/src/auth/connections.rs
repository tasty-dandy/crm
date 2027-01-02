//! Connections: the programs that work for a person in a tenant, with a key that the person
//! gave them or, for an [agent](super::agents), after they signed in. What one may do is what its [access profile](super::access_profiles) allows
//! and what its owner may do, both read at each request. It never has every right, even for
//! an administrator, and never reaches the accesses themselves.

use std::collections::HashSet;
use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::access::{Rights, Standing, begin_reading, has_access, no_access, role_of};
use super::access_profiles::{self, CONNECT_AGENT, CREATE_KEY, MANAGE_CONNECTIONS};
use super::calls;
use super::sight::Scopes;
use super::{Context, Permission, agents, hash_secret, new_secret, objects, reports};
use crate::http::{Json, Path, Query};
use crate::text::required;
use crate::{Db, Error, Reason, Result, TenantTx, events};

/// Start of the keys, not to be mistaken for that of the tokens, which have every right.
const PREFIX: &str = "crmkey";
/// Length of what follows it.
const RANDOM: usize = 64;

fn starts_with(secret: &str, prefix: &str) -> bool {
    let rest = secret.strip_prefix(prefix);
    rest.is_some_and(|rest| rest.starts_with('_'))
}

/// Whether this is what a connection presents, working or not.
pub fn is_program(secret: &str) -> bool {
    let all = [PREFIX, agents::ACCESS, agents::REFRESH];
    all.iter().any(|prefix| starts_with(secret, prefix))
}

/// Whether one of these is in there. An address ends up in the logs of every server on its
/// way.
pub fn has_key(address: &str) -> bool {
    let all = [PREFIX, agents::ACCESS, agents::REFRESH].into_iter();
    all.flat_map(|prefix| address.match_indices(prefix))
        .any(|(start, prefix)| {
            let rest = address[start + prefix.len()..].strip_prefix('_');
            let random = rest.and_then(|rest| rest.as_bytes().get(..RANDOM));
            random.is_some_and(|random| random.iter().all(u8::is_ascii_hexdigit))
        })
}

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/connections", get(list).post(create))
        .route("/connections/all", get(list_all))
        .route(
            "/connections/limit",
            get(calls::limit).put(calls::set_limit),
        )
        .route("/connections/{id}", get(detail).delete(cut))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export, rename = "ConnectionKind")]
pub(crate) enum Kind {
    Key,
    Agent,
}

impl Kind {
    /// What its owner must still have for it to work.
    const fn permission(self) -> Permission {
        match self {
            Self::Key => CREATE_KEY,
            Self::Agent => CONNECT_AGENT,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export, rename = "ConnectionState")]
enum Situation {
    Active,
    /// Its owner lost the right to have one. It works again once they have it.
    Suspended,
    /// Its last day is over.
    Ended,
    Cut,
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct Connection {
    id: Uuid,
    name: String,
    kind: Kind,
    state: Situation,
    /// Name of its access profile. None once this one is deleted.
    access_profile: Option<String>,
    last_day: Option<NaiveDate>,
    /// To the minute.
    last_used_at: Option<DateTime<Utc>>,
    /// Name of who cut it off, if this is known.
    cut_by: Option<String>,
    /// It made too many calls: they are refused until the end of the minute.
    blocked: bool,
}

/// Days after which a connection that did not read a view again is not told any more.
const LATELY: i32 = 30;

/// Today, where the tenant is.
pub(super) const TODAY: &str = "(now() AT TIME ZONE (SELECT timezone FROM kernel.settings))::date";

/// Whether a connection `c` may still work, if its owner may.
fn lasts() -> String {
    format!("(c.cut_at IS NULL AND COALESCE(c.last_day >= {TODAY}, true))")
}

/// Who asks, when it is a person by themselves: a program never reaches the accesses.
pub(super) fn by_themselves(ctx: &Context) -> Result<Uuid> {
    let person = ctx.user_id().filter(|_| ctx.connection.is_none());
    person.ok_or_else(|| Error::forbidden(Reason::AccessesForPeople))
}

/// In what situation a connection `c` is, from what its owner may do now.
pub(super) fn state() -> String {
    format!(
        "CASE WHEN c.cut_at IS NOT NULL THEN 'cut'
              WHEN c.last_day < {TODAY} THEN 'ended'
              WHEN EXISTS (
                  SELECT FROM kernel.members m JOIN kernel.profiles p ON p.id = m.profile_id
                       JOIN kernel.roles r ON r.id = p.role_id
                  WHERE m.user_id = c.user_id AND m.active
                    AND (r.is_admin OR r.permissions @> ARRAY[
                         CASE c.kind WHEN 'key' THEN '{}' ELSE '{}' END]))
              THEN 'active' ELSE 'suspended' END",
        Kind::Key.permission().name(),
        Kind::Agent.permission().name(),
    )
}

/// The connections, with what a [`Connection`] and its [details](ConnectionDetail) show.
fn connections() -> String {
    format!(
        "SELECT c.id, c.name, c.kind, {} AS state, a.name AS access_profile, c.last_day,
                u.last_at AS last_used_at, b.name AS cut_by, c.user_id, o.name AS owner,
                c.created_at, c.cut_at, a.permissions,
                c.cut_at IS NULL AND COALESCE(r.until > now(), false) AS blocked,
                CASE WHEN r.day = {TODAY} THEN r.count ELSE 0 END AS refused_today,
                r.last_at AS last_refused_at
         FROM kernel.connections c
              JOIN kernel.members o ON o.user_id = c.user_id
              LEFT JOIN kernel.access_profiles a ON a.id = c.access_profile_id
              LEFT JOIN kernel.connection_uses u ON u.connection_id = c.id
              LEFT JOIN kernel.connection_refusals r ON r.connection_id = c.id
              LEFT JOIN kernel.members b ON c.cut_by = 'user:' || b.user_id",
        state(),
    )
}

/// Those of a person, or one of them, the last made first.
async fn read(tx: &mut TenantTx, person: Uuid, only: Option<Uuid>) -> Result<Vec<Connection>> {
    let query = format!(
        "{} WHERE c.user_id = $1 AND ($2::uuid IS NULL OR c.id = $2) ORDER BY c.id DESC",
        connections(),
    );
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(person)
        .bind(only)
        .fetch_all(tx.conn())
        .await?)
}

/// Whoever lost the right to have some still sees theirs, and can cut them off.
async fn list(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Connection>>> {
    let person = by_themselves(&ctx)?;
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(read(&mut tx, person, None).await?))
}

#[derive(Deserialize)]
struct Filters {
    /// Part of its name, or of that of its owner.
    search: Option<String>,
    kind: Option<Kind>,
    state: Option<Situation>,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

/// Seen by whoever manages those of everyone.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct OwnedConnection {
    #[serde(flatten)]
    #[sqlx(flatten)]
    connection: Connection,
    /// Name of the person.
    owner: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct ConnectionPage {
    items: Vec<OwnedConnection>,
    total: i64,
    /// Whether the tenant has some, whatever is asked for.
    has_any: bool,
}

/// Those of everyone in the tenant, the last made first.
async fn list_all(
    State(db): State<Db>,
    ctx: Context,
    Query(filters): Query<Filters>,
) -> Result<Json<ConnectionPage>> {
    by_themselves(&ctx)?;
    let mut tx = db.begin(&ctx, MANAGE_CONNECTIONS).await?;
    let limit = filters.limit.unwrap_or(50);
    if !(1..=200).contains(&limit) || filters.offset < 0 {
        return Err(Error::invalid(Reason::OutOfRange { min: 1, max: 200 }).on("limit"));
    }
    let search = filters.search.map(|text| text.trim().to_owned());
    if search.as_ref().is_some_and(|text| text.contains('\0')) {
        return Err(Error::invalid(Reason::ForbiddenCharacter).on("search"));
    }
    let matches = format!(
        "FROM ({}) c
         WHERE ($1::text IS NULL OR strpos(lower(name), lower($1)) > 0
                OR strpos(lower(owner), lower($1)) > 0)
           AND ($2::text IS NULL OR kind = $2)
           AND ($3::text IS NULL OR state = $3)",
        connections(),
    );
    let counting = format!("SELECT count(*), EXISTS (SELECT FROM kernel.connections) {matches}");
    let (total, has_any) = sqlx::query_as(sqlx::AssertSqlSafe(counting))
        .bind(&search)
        .bind(filters.kind)
        .bind(filters.state)
        .fetch_one(tx.conn())
        .await?;
    let items = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT * {matches} ORDER BY id DESC LIMIT $4 OFFSET $5"
    )))
    .bind(&search)
    .bind(filters.kind)
    .bind(filters.state)
    .bind(limit)
    .bind(filters.offset)
    .fetch_all(tx.conn())
    .await?;
    Ok(Json(ConnectionPage {
        items,
        total,
        has_any,
    }))
}

#[derive(Serialize, TS)]
#[ts(export)]
struct ConnectionDetail {
    #[serde(flatten)]
    connection: OwnedConnection,
    created_at: DateTime<Utc>,
    cut_at: Option<DateTime<Utc>>,
    /// What its access profile allows and its owner may do now. Nothing once it is over.
    permissions: Vec<String>,
    /// Calls refused today because there were too many.
    #[ts(type = "number")]
    refused_today: i64,
    last_refused_at: Option<DateTime<Utc>>,
    /// Which records its owner is limited to, by permission. All of them without.
    scopes: Scopes,
}

#[derive(sqlx::FromRow)]
struct Row {
    #[sqlx(flatten)]
    connection: OwnedConnection,
    user_id: Uuid,
    created_at: DateTime<Utc>,
    cut_at: Option<DateTime<Utc>>,
    permissions: Option<Vec<String>>,
    refused_today: i64,
    last_refused_at: Option<DateTime<Utc>>,
}

/// One that the person has, or any for whoever manages those of everyone. The others are
/// not found.
async fn one(tx: &mut TenantTx, ctx: &Context, id: Uuid) -> Result<Row> {
    let person = by_themselves(ctx)?;
    let query = format!("{} WHERE c.id = $1", connections());
    let row: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(id)
        .fetch_optional(tx.conn())
        .await?;
    row.filter(|row| row.user_id == person || ctx.allows(MANAGE_CONNECTIONS))
        .ok_or(Error::NotFound)
}

async fn detail(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<ConnectionDetail>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let row = one(&mut tx, &ctx, id).await?;
    let is_over = matches!(
        row.connection.connection.state,
        Situation::Ended | Situation::Cut
    );
    let (mut permissions, mut scopes) = (Vec::new(), Scopes::new());
    if !is_over && let Some((_, owned, limits)) = role_of(&mut tx, row.user_id).await? {
        permissions = allowed(row.permissions.unwrap_or_default(), &owned);
        scopes = limits;
        scopes.retain(|name, _| permissions.contains(name));
    }
    Ok(Json(ConnectionDetail {
        connection: row.connection,
        created_at: row.created_at,
        cut_at: row.cut_at,
        permissions,
        refused_today: row.refused_today,
        last_refused_at: row.last_refused_at,
        scopes,
    }))
}

/// Whether a person has some, working or not.
pub async fn has_some(tx: &mut TenantTx, person: Uuid) -> Result<bool> {
    Ok(
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM kernel.connections WHERE user_id = $1)")
            .bind(person)
            .fetch_one(tx.conn())
            .await?,
    )
}

#[derive(Deserialize, TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
struct KeyInput {
    name: String,
    access_profile_id: Uuid,
    end: End,
}

/// Always said: nobody makes a key without end without knowing.
#[derive(Clone, Copy, Deserialize, TS)]
#[ts(export, rename = "KeyEnd")]
#[serde(rename_all = "snake_case")]
enum End {
    Never,
    /// It works until the end of that day, where the tenant is.
    LastDay(NaiveDate),
}

impl End {
    const fn last_day(self) -> Option<NaiveDate> {
        match self {
            Self::Never => None,
            Self::LastDay(day) => Some(day),
        }
    }
}

#[derive(Serialize, TS)]
#[ts(export)]
struct NewKey {
    connection: Connection,
    /// To give to the program. Shown once: only its hash is stored.
    key: String,
}

async fn add(
    tx: &mut TenantTx,
    person: Uuid,
    kind: Kind,
    name: &str,
    profile: Uuid,
    last_day: Option<NaiveDate>,
) -> Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO kernel.connections (id, user_id, kind, name, access_profile_id, last_day)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(person)
    .bind(kind)
    .bind(name)
    .bind(profile)
    .bind(last_day)
    .execute(tx.conn())
    .await?;
    events::record(tx, objects::CONNECTION_CREATED, id).await?;
    Ok(id)
}

/// That of an agent that a person accepted, with one of their access profiles.
pub async fn add_agent(tx: &mut TenantTx, person: Uuid, name: &str, profile: Uuid) -> Result<Uuid> {
    add(tx, person, Kind::Agent, name, profile, None).await
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<KeyInput>,
) -> Result<(StatusCode, Json<NewKey>)> {
    let person = by_themselves(&ctx)?;
    let mut tx = db.begin(&ctx, CREATE_KEY).await?;
    let name = required("name", input.name)?;
    access_profiles::check(
        &mut tx,
        person,
        input.access_profile_id,
        "access_profile_id",
    )
    .await?;
    let last_day = input.end.last_day();
    let query = format!("SELECT COALESCE($1 < {TODAY}, false)");
    let past: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .bind(last_day)
        .fetch_one(tx.conn())
        .await?;
    if past {
        return Err(Error::invalid(Reason::LastDayOver).on("end"));
    }
    reports::check_new(&mut tx, input.access_profile_id, last_day).await?;
    let key = new_secret(PREFIX);
    let profile = input.access_profile_id;
    let id = add(&mut tx, person, Kind::Key, &name, profile, last_day).await?;
    let row = read(&mut tx, person, Some(id)).await?.pop();
    let connection = row.ok_or(Error::NotFound)?;
    // First: alone, a hash opens nothing.
    let mut system = db.begin_system(&ctx, Permission::Member).await?;
    sqlx::query("INSERT INTO system.connection_keys (id, user_id, key_hash) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(person)
        .bind(hash_secret(&key))
        .execute(system.conn())
        .await?;
    system.commit().await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(NewKey { connection, key })))
}

/// For good, by its owner or by whoever manages those of everyone. Cutting it off again
/// changes nothing. Works even when the space is full.
async fn cut(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    one(&mut tx, &ctx, id).await?;
    drop(tx);
    cut_off(&db, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Cuts one off for good, whoever it belongs to.
pub async fn cut_off(db: &Db, ctx: &Context, id: Uuid) -> Result<()> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let done: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE kernel.connections SET cut_at = now(), cut_by = kernel.current_actor()
         WHERE id = $1 AND cut_at IS NULL RETURNING id",
    )
    .bind(id)
    .fetch_all(tx.conn())
    .await?;
    events::record_all(&mut tx, objects::CONNECTION_CUT, &done).await?;
    // First: whatever fails in between, it opens nothing any more.
    let mut system = db.begin_system(ctx, Permission::Member).await?;
    for query in [
        "DELETE FROM system.connection_keys WHERE id = $1",
        "DELETE FROM system.agent_grants WHERE id = $1",
    ] {
        sqlx::query(query).bind(id).execute(system.conn()).await?;
    }
    system.commit().await?;
    tx.commit().await
}

/// Shows as cut off those of a person who leaves. Their keys went with their access.
pub async fn cut_all(tx: &mut TenantTx, person: Uuid) -> Result<()> {
    let gone: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE kernel.connections SET cut_at = now(), cut_by = kernel.current_actor()
         WHERE user_id = $1 AND cut_at IS NULL RETURNING id",
    )
    .bind(person)
    .fetch_all(tx.conn())
    .await?;
    events::record_all(tx, objects::CONNECTION_CUT, &gone).await
}

/// Names of those that still work, or would if their owner could have one, by access
/// profile of a person.
pub async fn users_of(tx: &mut TenantTx, person: Uuid) -> Result<Vec<(Uuid, String)>> {
    let query = format!(
        "SELECT c.access_profile_id, c.name FROM kernel.connections c
         WHERE c.user_id = $1 AND c.access_profile_id IS NOT NULL AND {}
         ORDER BY lower(c.name), c.id",
        lasts(),
    );
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(person)
        .fetch_all(tx.conn())
        .await?)
}

/// Takes an access profile from all that have it, before it is deleted. Those that still
/// work get `successor`, already checked: refused without one.
pub async fn replace_profile(
    tx: &mut TenantTx,
    profile: Uuid,
    successor: Option<Uuid>,
) -> Result<()> {
    let query = format!(
        "SELECT c.id FROM kernel.connections c WHERE c.access_profile_id = $1 AND {}",
        lasts(),
    );
    let working: Vec<Uuid> = sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .bind(profile)
        .fetch_all(tx.conn())
        .await?;
    if !working.is_empty() && successor.is_none() {
        return Err(Error::invalid(Reason::Required).on("successor"));
    }
    sqlx::query(
        "UPDATE kernel.connections
         SET access_profile_id = CASE WHEN id = ANY ($2) THEN $3::uuid END
         WHERE access_profile_id = $1",
    )
    .bind(profile)
    .bind(&working)
    .bind(successor)
    .execute(tx.conn())
    .await?;
    events::record_all(tx, objects::CONNECTION_UPDATED, &working).await
}

/// What an access profile lets do in the name of its owner.
fn allowed(mut names: Vec<String>, owner: &Rights) -> Vec<String> {
    names.retain(|name| {
        let itself = access_profiles::PERMISSIONS.iter();
        !itself.map(Permission::name).any(|one| one == name) && owner.has(name)
    });
    names
}

/// What a connection may do. Never every right: what is for administrators has no name that
/// an access profile could hold.
fn rights(names: Vec<String>, owner: &Rights) -> Rights {
    let allowed = allowed(names, owner).into_iter();
    Rights::Granted(Arc::new(allowed.collect::<HashSet<_>>()))
}

/// Lets in a program with its key, or an agent with its token, which is only for the address
/// of the agents (`by_agents`). Whatever is wrong with it, the answer is the same: only its
/// owner learns why. But an agent that only waits for its owner to get their right back is
/// told so: it would ask them to sign in again.
pub async fn authenticate(
    db: &Db,
    key: &str,
    requested: Option<Uuid>,
    by_agents: bool,
) -> Result<Context> {
    let found = if starts_with(key, PREFIX) {
        "SELECT id, tenant_id, user_id FROM system.connection_keys WHERE key_hash = $1"
    } else if by_agents {
        "SELECT grant_id, tenant_id, NULL::uuid FROM system.agent_tokens
         WHERE token_hash = $1 AND kind = 'access' AND expires_at > now()"
    } else {
        return Err(Error::Unauthorized);
    };
    let hash = hash_secret(key);
    let mut tx = db.system().begin().await?;
    sqlx::query("SELECT set_config('app.presented_secret', $1, true)")
        .bind(&hash)
        .execute(&mut *tx)
        .await?;
    let (id, tenant_id, owner): (Uuid, Uuid, Option<Uuid>) = sqlx::query_as(found)
        .bind(&hash)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Error::Unauthorized)?;
    drop(tx);
    calls::check(db, tenant_id, id)?;
    let reading = Context::unrestricted(tenant_id, "sign-in");
    let mut system = db.begin_system(&reading, Permission::Member).await?;
    let owner = match owner {
        Some(owner) => owner,
        None => sqlx::query_scalar("SELECT user_id FROM system.agent_grants WHERE id = $1")
            .bind(id)
            .fetch_optional(system.conn())
            .await?
            .ok_or(Error::Unauthorized)?,
    };
    if !has_access(&mut system, owner).await? {
        return Err(Error::Unauthorized);
    }
    drop(system);

    let mut tx = begin_reading(db, tenant_id).await?;
    let (ctx, limit) = standing_of(&mut tx, id, owner).await?;
    calls::count(db, tenant_id, id, limit)?;
    if requested.is_some_and(|requested| requested != tenant_id) {
        return Err(Error::forbidden(Reason::OtherTenantToken));
    }
    if let Err(error) = note_use(tx, id).await {
        // Not worth refusing what it asks for.
        tracing::warn!(%error, %tenant_id, "the use of a connection was not noted");
    }
    Ok(ctx)
}

/// What a connection may do now for its owner, and how many calls it may make in a minute if
/// it has a limit of its own.
async fn standing_of(tx: &mut TenantTx, id: Uuid, owner: Uuid) -> Result<(Context, Option<i32>)> {
    let query = format!(
        "SELECT c.kind, a.permissions, {} FROM kernel.connections c
              JOIN kernel.access_profiles a ON a.id = c.access_profile_id
         WHERE c.id = $1 AND c.user_id = $2 AND {}",
        calls::CHOSEN,
        lasts(),
    );
    let (kind, permissions, limit): (Kind, Vec<String>, Option<i32>) =
        sqlx::query_as(sqlx::AssertSqlSafe(query))
            .bind(id)
            .bind(owner)
            .fetch_optional(tx.conn())
            .await?
            .ok_or(Error::Unauthorized)?;
    let standing = Standing::read(tx, owner).await?;
    let standing = standing.ok_or(Error::Unauthorized)?;
    if !standing.rights.allows(kind.permission()) {
        return Err(match kind {
            Kind::Key => Error::Unauthorized,
            Kind::Agent => Error::forbidden(Reason::MissingPermission {
                permission: kind.permission().name(),
            }),
        });
    }
    let ctx = Context {
        tenant_id: tx.tenant_id(),
        actor: format!("user:{owner}"),
        connection: Some(id),
        is_warned: false,
        is_asked: false,
        overrides: None,
        rights: rights(permissions, &standing.rights),
        role: standing.role,
        sight: standing.sight,
    };
    Ok((ctx, limit))
}

/// Who asked for a long work, as they are now, to go on with it once their request is over:
/// what they may do since applies at once. Refused when they no longer have access, or their
/// connection no longer works.
pub async fn come_back_as(db: &Db, tenant: Uuid, actor: &str, by: Option<Uuid>) -> Result<Context> {
    if let Some(label) = actor.strip_prefix("token:") {
        let system = Context::unrestricted(tenant, actor);
        let mut tx = db.begin_system(&system, Permission::Member).await?;
        let works: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM system.api_tokens
                            WHERE tenant_id = system.current_tenant() AND label = $1
                                AND revoked_at IS NULL)",
        )
        .bind(label)
        .fetch_one(tx.conn())
        .await?;
        return works.then_some(system).ok_or(Error::Unauthorized);
    }
    let person = Context::unrestricted(tenant, actor).user_id();
    let person = person.ok_or(Error::Unauthorized)?;
    let mut tx = begin_reading(db, tenant).await?;
    if let Some(connection) = by {
        return Ok(standing_of(&mut tx, connection, person).await?.0);
    }
    let standing = Standing::read(&mut tx, person).await?;
    let standing = standing.ok_or_else(no_access)?;
    Ok(Context {
        tenant_id: tenant,
        actor: actor.to_owned(),
        connection: None,
        is_warned: false,
        is_asked: false,
        overrides: None,
        rights: standing.rights,
        role: standing.role,
        sight: standing.sight,
    })
}

/// Once a minute at most: most requests write nothing, and wait for nobody.
async fn note_use(mut tx: TenantTx, id: Uuid) -> Result<()> {
    let noted: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel.connection_uses
                        WHERE connection_id = $1 AND last_at > now() - interval '1 minute')",
    )
    .bind(id)
    .fetch_one(tx.conn())
    .await?;
    if noted {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO kernel.connection_uses (connection_id, last_at) VALUES ($1, now())
         ON CONFLICT (connection_id) DO UPDATE SET last_at = EXCLUDED.last_at",
    )
    .bind(id)
    .execute(tx.conn())
    .await?;
    tx.commit().await
}

/// Notes that a connection read a view today.
pub async fn note_reading(db: &Db, tenant: Uuid, connection: Uuid, view: &str) -> Result<()> {
    let mut tx = begin_reading(db, tenant).await?;
    let query = format!(
        "INSERT INTO kernel.connection_views AS v (connection_id, view, last_day)
         VALUES ($1, $2, {TODAY})
         ON CONFLICT (connection_id, view) DO UPDATE SET last_day = EXCLUDED.last_day
         WHERE v.last_day <> EXCLUDED.last_day"
    );
    sqlx::query(sqlx::AssertSqlSafe(query))
        .bind(connection)
        .bind(view)
        .execute(tx.conn())
        .await?;
    tx.commit().await
}

/// A connection that read a view lately.
#[derive(Clone, Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "ViewReading")]
pub struct Reading {
    id: Uuid,
    name: String,
    kind: Kind,
    /// Name of the person.
    owner: String,
    /// How many days ago it last did.
    days: i32,
}

/// Those that read each of these views in the last days and may still work, the last one
/// that did first.
pub async fn readings(tx: &mut TenantTx, views: &[&str]) -> Result<Vec<(String, Reading)>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        view: String,
        #[sqlx(flatten)]
        reading: Reading,
    }
    let query = format!(
        "SELECT v.view, c.id, c.name, c.kind, o.name AS owner, {TODAY} - v.last_day AS days
         FROM kernel.connection_views v JOIN kernel.connections c ON c.id = v.connection_id
              JOIN kernel.members o ON o.user_id = c.user_id
         WHERE v.view = ANY ($1) AND v.last_day > {TODAY} - {LATELY} AND {}
         ORDER BY v.last_day DESC, lower(c.name), c.id",
        lasts(),
    );
    let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(views)
        .fetch_all(tx.conn())
        .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.view, row.reading))
        .collect())
}

/// What goes with the connections, each one after those it relies on.
const CARRIED: [&str; 5] = [
    "connections",
    "connection_uses",
    "connection_views",
    "connection_refusals",
    "api_limit",
];

/// Gives a database just filled with a backup the access profiles and the connections of
/// now, once it has the members of now: what was cut off or taken out of one since must not
/// come back.
pub async fn carry(former: &mut TenantTx, tx: &mut TenantTx) -> Result<()> {
    sqlx::query("LOCK TABLE kernel.connections IN SHARE MODE")
        .execute(former.conn())
        .await?;
    let mut kept: Vec<(&str, serde_json::Value)> = Vec::new();
    for table in CARRIED {
        let query = format!("SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]') FROM kernel.{table} t");
        let rows = sqlx::query_scalar(sqlx::AssertSqlSafe(query))
            .fetch_one(former.conn())
            .await?;
        kept.push((table, rows));
    }
    for table in CARRIED.iter().rev() {
        sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM kernel.{table}")))
            .execute(tx.conn())
            .await?;
    }
    access_profiles::carry(former, tx).await?;
    for (table, rows) in kept {
        let query = format!(
            "INSERT INTO kernel.{table}
             SELECT * FROM jsonb_populate_recordset(NULL::kernel.{table}, $1)"
        );
        sqlx::query(sqlx::AssertSqlSafe(query))
            .bind(rows)
            .execute(tx.conn())
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    #[test]
    fn a_connection_never_goes_beyond_its_owner_nor_its_profile() {
        const READ: Permission = Permission::new("sites.read");
        const WRITE: Permission = Permission::new("sites.write");
        const ARCHIVE: Permission = Permission::new("sites.archive");
        let profile = || names(&["sites.read", "sites.write", "api.create_key"]);
        let owner = names(&["sites.read", "sites.archive", "api.create_key"]);
        let owner = Rights::Granted(Arc::new(owner.into_iter().collect()));
        let limited = rights(profile(), &owner);
        assert!(limited.allows(READ));
        for refused in [WRITE, ARCHIVE, CREATE_KEY, Permission::Admin] {
            assert!(!limited.allows(refused), "{refused:?}");
        }
        // Not even that of an administrator who checked everything.
        let admin = rights(profile(), &Rights::Everything);
        assert!(admin.allows(READ) && admin.allows(WRITE));
        for refused in [ARCHIVE, CREATE_KEY, Permission::Admin] {
            assert!(!admin.allows(refused), "{refused:?}");
        }
    }

    #[test]
    fn a_key_is_told_from_anything_else() {
        let key = new_secret(PREFIX);
        assert!(is_program(&key) && is_program(&new_secret(agents::ACCESS)));
        assert!(!is_program(&new_secret("crm")) && !is_program(&new_secret("ses")));
        let token = new_secret(agents::ACCESS);
        assert!(has_key(&format!("/api/v1/mcp?access_token={token}")));
        assert!(has_key(&format!("/api/accounts?key={key}&page=2")));
        assert!(has_key(&format!("/api/accounts?q=crmkey_&key={key}")));
        assert!(!has_key("/api/accounts?q=crmkey_&page=2"));
        assert!(!has_key("/api/accounts?q=crmkey_é"));
    }
}

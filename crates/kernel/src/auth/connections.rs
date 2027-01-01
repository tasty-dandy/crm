//! Connections: the programs that work for a person in a tenant, with a key that the person
//! gave them. What one may do is what its [access profile](super::access_profiles) allows
//! and what its owner may do, both read at each request. It never has every right, even for
//! an administrator, and never reaches the accesses themselves.

use std::collections::HashSet;
use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{delete, get};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::access::{Rights, Standing, begin_reading, has_access};
use super::access_profiles::{self, CONNECT_AGENT, CREATE_KEY};
use super::{Context, Permission, hash_secret, new_secret, objects};
use crate::http::{Json, Path};
use crate::text::required;
use crate::{Db, Error, Reason, Result, TenantTx, events};

/// Start of the keys, not to be mistaken for that of the tokens, which have every right.
const PREFIX: &str = "crmkey";
/// Length of what follows it.
const RANDOM: usize = 64;

/// Whether this is the key of a connection, working or not.
pub fn is_key(secret: &str) -> bool {
    secret
        .strip_prefix(PREFIX)
        .is_some_and(|rest| rest.starts_with('_'))
}

/// Whether a key is in there. An address ends up in the logs of every server on its way.
pub fn has_key(address: &str) -> bool {
    address.match_indices(PREFIX).any(|(start, _)| {
        let rest = address[start + PREFIX.len()..].strip_prefix('_');
        let random = rest.and_then(|rest| rest.as_bytes().get(..RANDOM));
        random.is_some_and(|random| random.iter().all(u8::is_ascii_hexdigit))
    })
}

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/connections", get(list).post(create))
        .route("/connections/{id}", delete(cut))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export, rename = "ConnectionKind")]
enum Kind {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ConnectionState")]
enum Situation {
    Active,
    /// Its owner lost the right to have one. It works again once they have it.
    Suspended,
    /// Its last day is over.
    Ended,
    Cut,
}

#[derive(Serialize, TS)]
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
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    name: String,
    kind: Kind,
    access_profile: Option<String>,
    last_day: Option<NaiveDate>,
    last_used_at: Option<DateTime<Utc>>,
    is_cut: bool,
    is_over: bool,
}

impl Row {
    fn shown(self, ctx: &Context) -> Connection {
        let state = match (self.is_cut, self.is_over) {
            (true, _) => Situation::Cut,
            (_, true) => Situation::Ended,
            _ if ctx.allows(self.kind.permission()) => Situation::Active,
            _ => Situation::Suspended,
        };
        Connection {
            id: self.id,
            name: self.name,
            kind: self.kind,
            state,
            access_profile: self.access_profile,
            last_day: self.last_day,
            last_used_at: self.last_used_at,
        }
    }
}

/// Today, where the tenant is.
const TODAY: &str = "(now() AT TIME ZONE (SELECT timezone FROM kernel.settings))::date";

/// Whether a connection `c` may still work, if its owner may.
fn lasts() -> String {
    format!("(c.cut_at IS NULL AND COALESCE(c.last_day >= {TODAY}, true))")
}

/// Who asks, when it is a person by themselves: a program never reaches the accesses.
pub(super) fn by_themselves(ctx: &Context) -> Result<Uuid> {
    let person = ctx.user_id().filter(|_| ctx.connection.is_none());
    person.ok_or_else(|| Error::forbidden(Reason::AccessesForPeople))
}

/// Those of a person, or one of them, the last made first.
async fn read(tx: &mut TenantTx, person: Uuid, only: Option<Uuid>) -> Result<Vec<Row>> {
    let query = format!(
        "SELECT c.id, c.name, c.kind, a.name AS access_profile, c.last_day,
                u.last_at AS last_used_at, c.cut_at IS NOT NULL AS is_cut,
                NOT {} AS is_over
         FROM kernel.connections c
              LEFT JOIN kernel.access_profiles a ON a.id = c.access_profile_id
              LEFT JOIN kernel.connection_uses u ON u.connection_id = c.id
         WHERE c.user_id = $1 AND ($2::uuid IS NULL OR c.id = $2)
         ORDER BY c.id DESC",
        lasts(),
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
    let rows = read(&mut tx, person, None).await?;
    Ok(Json(rows.into_iter().map(|row| row.shown(&ctx)).collect()))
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
    let id = Uuid::now_v7();
    let key = new_secret(PREFIX);
    sqlx::query(
        "INSERT INTO kernel.connections (id, user_id, kind, name, access_profile_id, last_day)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(person)
    .bind(Kind::Key)
    .bind(name)
    .bind(input.access_profile_id)
    .bind(last_day)
    .execute(tx.conn())
    .await?;
    events::record(&mut tx, objects::CONNECTION_CREATED, id).await?;
    let row = read(&mut tx, person, Some(id)).await?.pop();
    let connection = row.ok_or(Error::NotFound)?.shown(&ctx);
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

/// For good. Cutting it off again changes nothing. Works even when the space is full.
async fn cut(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let person = by_themselves(&ctx)?;
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    if read(&mut tx, person, Some(id)).await?.is_empty() {
        return Err(Error::NotFound);
    }
    sqlx::query("UPDATE kernel.connections SET cut_at = now() WHERE id = $1 AND cut_at IS NULL")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, objects::CONNECTION_CUT, id).await?;
    // First: whatever fails in between, it opens nothing any more.
    let mut system = db.begin_system(&ctx, Permission::Member).await?;
    sqlx::query("DELETE FROM system.connection_keys WHERE id = $1")
        .bind(id)
        .execute(system.conn())
        .await?;
    system.commit().await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Shows as cut off those of a person who leaves. Their keys went with their access.
pub async fn cut_all(tx: &mut TenantTx, person: Uuid) -> Result<()> {
    let gone: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE kernel.connections SET cut_at = now()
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

/// What a connection may do. Never every right: what is for administrators has no name that
/// an access profile could hold.
fn rights(allowed: Vec<String>, owner: &Rights) -> Rights {
    let owned = allowed.into_iter().filter(|name| {
        let itself = access_profiles::PERMISSIONS.iter();
        !itself.map(Permission::name).any(|one| one == name) && owner.has(name)
    });
    Rights::Granted(Arc::new(owned.collect::<HashSet<_>>()))
}

/// Lets in a program with its key. Whatever is wrong with this one, the answer is the same:
/// only its owner learns why.
pub async fn authenticate(db: &Db, key: &str, requested: Option<Uuid>) -> Result<Context> {
    let hash = hash_secret(key);
    let mut tx = db.system().begin().await?;
    sqlx::query("SELECT set_config('app.presented_secret', $1, true)")
        .bind(&hash)
        .execute(&mut *tx)
        .await?;
    let (id, tenant_id, owner): (Uuid, Uuid, Uuid) = sqlx::query_as(
        "SELECT id, tenant_id, user_id FROM system.connection_keys WHERE key_hash = $1",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::Unauthorized)?;
    drop(tx);
    let reading = Context::unrestricted(tenant_id, "sign-in");
    let mut system = db.begin_system(&reading, Permission::Member).await?;
    if !has_access(&mut system, owner).await? {
        return Err(Error::Unauthorized);
    }
    drop(system);

    let mut tx = begin_reading(db, tenant_id).await?;
    let query = format!(
        "SELECT c.kind, a.permissions FROM kernel.connections c
              JOIN kernel.access_profiles a ON a.id = c.access_profile_id
         WHERE c.id = $1 AND c.user_id = $2 AND {}",
        lasts(),
    );
    let (kind, allowed): (Kind, Vec<String>) = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(id)
        .bind(owner)
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::Unauthorized)?;
    let standing = Standing::read(&mut tx, owner).await?;
    let standing = standing.ok_or(Error::Unauthorized)?;
    if !standing.rights.allows(kind.permission()) {
        return Err(Error::Unauthorized);
    }
    if requested.is_some_and(|requested| requested != tenant_id) {
        return Err(Error::forbidden(Reason::OtherTenantToken));
    }
    if let Err(error) = note_use(tx, id).await {
        // Not worth refusing what it asks for.
        tracing::warn!(%error, %tenant_id, "the use of a connection was not noted");
    }
    Ok(Context {
        tenant_id,
        actor: format!("user:{owner}"),
        connection: Some(id),
        rights: rights(allowed, &standing.rights),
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

/// Gives a database just filled with a backup the access profiles and the connections of
/// now, once it has the members of now: what was cut off or taken out of one since must not
/// come back.
pub async fn carry(former: &mut TenantTx, tx: &mut TenantTx) -> Result<()> {
    sqlx::query("LOCK TABLE kernel.connections IN SHARE MODE")
        .execute(former.conn())
        .await?;
    let (connections, uses): (serde_json::Value, serde_json::Value) = sqlx::query_as(
        "SELECT (SELECT COALESCE(jsonb_agg(to_jsonb(c)), '[]') FROM kernel.connections c),
                (SELECT COALESCE(jsonb_agg(to_jsonb(u)), '[]') FROM kernel.connection_uses u)",
    )
    .fetch_one(former.conn())
    .await?;
    for table in ["connection_uses", "connections"] {
        sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM kernel.{table}")))
            .execute(tx.conn())
            .await?;
    }
    access_profiles::carry(former, tx).await?;
    for (table, rows) in [("connections", connections), ("connection_uses", uses)] {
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
        assert!(is_key(&key));
        assert!(!is_key(&new_secret("crm")) && !is_key(&new_secret("ses")));
        assert!(has_key(&format!("/api/accounts?key={key}&page=2")));
        assert!(has_key(&format!("/api/accounts?q=crmkey_&key={key}")));
        assert!(!has_key("/api/accounts?q=crmkey_&page=2"));
        assert!(!has_key("/api/accounts?q=crmkey_é"));
    }
}

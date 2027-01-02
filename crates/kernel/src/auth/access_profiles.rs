//! Access profiles: what a person lets an application or an agent do for them in a
//! tenant. Made out of their own rights, and never more than these. Not to be mistaken
//! for the [profiles](super::profiles) of the members.

use std::collections::HashMap;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use axum::{Extension, Router};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::members::{Assignments, Permissions, grantable};
use super::report_tool::CREATE_REPORTS;
use super::{Context, Permission, connections, objects, reports};
use crate::http::{Json, Path, Query};
use crate::text::required;
use crate::{Db, Error, Reason, Result, TenantTx, events};

/// Lets a person connect an agent, that signs in by itself.
pub const CONNECT_AGENT: Permission = Permission::new("api.connect_agent");
/// Apart: a key is copied, handed over and lasts.
pub const CREATE_KEY: Permission = Permission::new("api.create_key");
/// Lets a person see the connections of everyone.
pub const MANAGE_CONNECTIONS: Permission = Permission::new("api.manage_connections");

/// Never in an access profile: an agent would make itself other accesses.
pub const PERMISSIONS: [Permission; 4] = [
    CONNECT_AGENT,
    CREATE_KEY,
    MANAGE_CONNECTIONS,
    // Only from a screen of the CRM.
    CREATE_REPORTS,
];

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/access-profiles", get(list).post(create))
        .route("/access-profiles/{id}", put(update).delete(remove))
}

#[derive(Serialize, TS)]
#[ts(export)]
struct AccessProfile {
    id: Uuid,
    name: String,
    /// Those that the person lost since are there too, without effect.
    permissions: Vec<String>,
    /// What the person may do since they last saved it, and did not choose.
    gained: Vec<String>,
    /// Names of the connections that have it, without those that no longer work.
    used_by: Vec<String>,
    /// Those of them that last too long to read the data for reports.
    too_long: Vec<String>,
}

/// Those of the person who asks, in one tenant.
#[derive(Serialize, TS)]
#[ts(export)]
struct AccessProfiles {
    /// What they may put in one now.
    available: Vec<&'static str>,
    profiles: Vec<AccessProfile>,
}

#[derive(Deserialize, TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
struct AccessProfileInput {
    name: String,
    permissions: Vec<String>,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    name: String,
    permissions: Vec<String>,
    offered: Vec<String>,
}

impl Row {
    fn shown(self, rights: &Offer, users: Users) -> AccessProfile {
        let gained = rights.available.iter().map(Permission::name);
        let gained = gained.filter(|name| {
            let has = |names: &[String]| names.iter().any(|one| one == name);
            !has(&self.offered) && !has(&self.permissions)
        });
        AccessProfile {
            gained: gained.map(str::to_owned).collect(),
            used_by: users.names,
            too_long: users.too_long,
            id: self.id,
            name: self.name,
            permissions: (self.permissions.into_iter())
                .filter(|name| rights.is_known(name))
                .collect(),
        }
    }
}

/// Names of the connections that have an access profile.
#[derive(Default)]
struct Users {
    names: Vec<String>,
    too_long: Vec<String>,
}

/// Those of a person, by access profile.
async fn users(tx: &mut TenantTx, person: Uuid) -> Result<HashMap<Uuid, Users>> {
    let mut users: HashMap<Uuid, Users> = HashMap::new();
    for (profile, name) in connections::users_of(tx, person).await? {
        users.entry(profile).or_default().names.push(name);
    }
    for (profile, name) in reports::too_long(tx, person).await? {
        users.entry(profile).or_default().too_long.push(name);
    }
    Ok(users)
}

/// What a person can put in their access profiles.
struct Offer {
    /// What exists, whoever may do it. Not what is archived: nobody can use it.
    known: Vec<Permission>,
    /// What they may do themselves.
    available: Vec<Permission>,
}

impl Offer {
    fn of(ctx: &Context, mut known: Vec<Permission>) -> Self {
        known.retain(|permission| !PERMISSIONS.contains(permission));
        let available = known.iter().copied().filter(|one| ctx.allows(*one));
        Self {
            available: available.collect(),
            known,
        }
    }

    fn is_known(&self, name: &str) -> bool {
        self.known.iter().any(|one| one.name() == name)
    }

    fn names(&self) -> Vec<&'static str> {
        self.available.iter().map(Permission::name).collect()
    }

    /// The permissions to keep out of those asked for, with those that they need.
    /// `before` are those that the profile has: what the person lost since can stay.
    fn check(&self, asked: Vec<String>, before: &[String]) -> Result<Vec<String>> {
        if asked.is_empty() {
            return Err(Error::invalid(Reason::NothingAllowed).on("permissions"));
        }
        let mut kept = asked;
        let needed = self
            .known
            .iter()
            .filter(|one| kept.contains(&one.name().to_owned()));
        let needed: Vec<_> = needed
            .filter_map(Permission::needs)
            .map(str::to_owned)
            .collect();
        kept.extend(needed);
        for name in &kept {
            let available = self.available.iter().any(|one| one.name() == name);
            if !available && !(before.contains(name) && self.is_known(name)) {
                let name = name.clone();
                return Err(Error::invalid(Reason::UnknownPermission { name }).on("permissions"));
            }
        }
        // Not shown to the person, and back with what is archived.
        kept.extend(before.iter().filter(|name| !self.is_known(name)).cloned());
        kept.sort();
        kept.dedup();
        Ok(kept)
    }
}

/// Opens the tenant for a person who may have access profiles, and says who.
async fn begin(db: &Db, ctx: &Context) -> Result<(TenantTx, Uuid)> {
    let person = connections::by_themselves(ctx)?;
    if !ctx.allows(CONNECT_AGENT) {
        ctx.require(CREATE_KEY)?;
    }
    Ok((db.begin(ctx, Permission::Member).await?, person))
}

async fn list(
    State(db): State<Db>,
    ctx: Context,
    Extension(known): Permissions,
    Extension(assignments): Assignments,
) -> Result<Json<AccessProfiles>> {
    let (mut tx, person) = begin(&db, &ctx).await?;
    let (known, _) = grantable(&mut tx, &known, &assignments).await?;
    let offer = Offer::of(&ctx, known);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, name, permissions, offered FROM kernel.access_profiles
         WHERE user_id = $1 ORDER BY lower(name), id",
    )
    .bind(person)
    .fetch_all(tx.conn())
    .await?;
    let mut users = users(&mut tx, person).await?;
    let profiles = rows.into_iter().map(|row| {
        let users = users.remove(&row.id).unwrap_or_default();
        row.shown(&offer, users)
    });
    Ok(Json(AccessProfiles {
        available: offer.names(),
        profiles: profiles.collect(),
    }))
}

/// Refuses one that is not theirs. Waits for the end of its deletion, if it is being deleted.
pub async fn check(tx: &mut TenantTx, person: Uuid, id: Uuid, field: &'static str) -> Result<()> {
    let found: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM kernel.access_profiles WHERE id = $1 AND user_id = $2 FOR KEY SHARE",
    )
    .bind(id)
    .bind(person)
    .fetch_optional(tx.conn())
    .await?;
    match found {
        Some(_) => Ok(()),
        None => Err(Error::invalid(Reason::UnknownAccessProfile).on(field)),
    }
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Extension(known): Permissions,
    Extension(assignments): Assignments,
    Json(input): Json<AccessProfileInput>,
) -> Result<(StatusCode, Json<AccessProfile>)> {
    let (mut tx, person) = begin(&db, &ctx).await?;
    let (known, _) = grantable(&mut tx, &known, &assignments).await?;
    let offer = Offer::of(&ctx, known);
    let name = required("name", input.name)?;
    let permissions = offer.check(input.permissions, &[])?;
    let row: Row = sqlx::query_as(
        "INSERT INTO kernel.access_profiles (id, user_id, name, permissions, offered)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id, name, permissions, offered",
    )
    .bind(Uuid::now_v7())
    .bind(person)
    .bind(name)
    .bind(permissions)
    .bind(offer.names())
    .fetch_one(tx.conn())
    .await
    .map_err(name_taken)?;
    events::record(&mut tx, objects::ACCESS_PROFILE_CREATED, row.id).await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(row.shown(&offer, Users::default())),
    ))
}

/// One of someone else is not found, even by an administrator.
async fn update(
    State(db): State<Db>,
    ctx: Context,
    Extension(known): Permissions,
    Extension(assignments): Assignments,
    Path(id): Path<Uuid>,
    Json(input): Json<AccessProfileInput>,
) -> Result<Json<AccessProfile>> {
    let (mut tx, person) = begin(&db, &ctx).await?;
    let (known, _) = grantable(&mut tx, &known, &assignments).await?;
    let offer = Offer::of(&ctx, known);
    let before: Vec<String> = sqlx::query_scalar(
        "SELECT permissions FROM kernel.access_profiles
         WHERE id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(person)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)?;
    let name = required("name", input.name)?;
    let permissions = offer.check(input.permissions, &before)?;
    let row: Row = sqlx::query_as(
        "UPDATE kernel.access_profiles SET name = $2, permissions = $3, offered = $4
         WHERE id = $1
         RETURNING id, name, permissions, offered",
    )
    .bind(id)
    .bind(name)
    .bind(permissions)
    .bind(offer.names())
    .fetch_one(tx.conn())
    .await
    .map_err(name_taken)?;
    events::record(&mut tx, objects::ACCESS_PROFILE_UPDATED, id).await?;
    let users = users(&mut tx, person).await?.remove(&id);
    tx.commit().await?;
    Ok(Json(row.shown(&offer, users.unwrap_or_default())))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replacement {
    /// The one that its connections get.
    successor: Option<Uuid>,
}

async fn remove(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(Replacement { successor }): Query<Replacement>,
) -> Result<StatusCode> {
    let (mut tx, person) = begin(&db, &ctx).await?;
    // All of them, in order: two of these at once must not leave a connection without any.
    let own: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM kernel.access_profiles WHERE user_id = $1 ORDER BY id FOR UPDATE",
    )
    .bind(person)
    .fetch_all(tx.conn())
    .await?;
    if !own.contains(&id) {
        return Err(Error::NotFound);
    }
    if successor.is_some_and(|successor| successor == id || !own.contains(&successor)) {
        return Err(Error::invalid(Reason::UnknownAccessProfile).on("successor"));
    }
    let users = connections::users_of(&mut tx, person).await?;
    if own.len() == 1 && users.iter().any(|(profile, _)| *profile == id) {
        return Err(Error::conflict(Reason::LastAccessProfile));
    }
    connections::replace_profile(&mut tx, id, successor).await?;
    sqlx::query("DELETE FROM kernel.access_profiles WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, objects::ACCESS_PROFILE_DELETED, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// See [`connections::carry`].
pub async fn carry(former: &mut TenantTx, tx: &mut TenantTx) -> Result<()> {
    sqlx::query("LOCK TABLE kernel.access_profiles IN SHARE MODE")
        .execute(former.conn())
        .await?;
    let profiles: serde_json::Value = sqlx::query_scalar(
        "SELECT COALESCE(jsonb_agg(to_jsonb(p)), '[]') FROM kernel.access_profiles p",
    )
    .fetch_one(former.conn())
    .await?;
    sqlx::query("DELETE FROM kernel.access_profiles")
        .execute(tx.conn())
        .await?;
    sqlx::query(
        "INSERT INTO kernel.access_profiles (id, user_id, name, permissions, offered)
         SELECT id, user_id, name, permissions, offered
         FROM jsonb_populate_recordset(NULL::kernel.access_profiles, $1)",
    )
    .bind(&profiles)
    .execute(tx.conn())
    .await?;
    Ok(())
}

fn name_taken(error: sqlx::Error) -> Error {
    match error.as_database_error() {
        Some(database) if database.is_unique_violation() => {
            Error::conflict(Reason::AccessProfileNameTaken).on("name")
        }
        _ => error.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const READ: Permission = Permission::new("sites.read");
    const WRITE: Permission = Permission::needing("sites.write", READ);
    const ARCHIVE: Permission = Permission::needing("sites.archive", READ);

    fn offer(available: &[Permission]) -> Offer {
        Offer {
            known: vec![READ, WRITE, ARCHIVE],
            available: available.to_vec(),
        }
    }

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    #[test]
    fn nobody_gives_more_than_their_own_rights() {
        let mine = offer(&[READ, WRITE]);
        let kept = mine.check(names(&["sites.write"]), &[]).unwrap();
        assert_eq!(kept, names(&["sites.read", "sites.write"]));
        for refused in ["sites.archive", "sites.unknown", "api.create_key"] {
            assert!(mine.check(names(&[refused]), &[]).is_err(), "{refused}");
        }
        assert!(mine.check(Vec::new(), &[]).is_err());
    }

    #[test]
    fn a_lost_right_stays_until_it_is_taken_out() {
        let mine = offer(&[READ]);
        let before = names(&["m_gone.read", "sites.archive", "sites.read"]);
        let same = mine.check(names(&["sites.read", "sites.archive"]), &before);
        assert_eq!(same.unwrap(), before);
        // What is archived is not shown, and is never taken out without a word.
        let less = mine.check(names(&["sites.read"]), &before);
        assert_eq!(less.unwrap(), names(&["m_gone.read", "sites.read"]));
    }

    #[test]
    fn an_administrator_never_gives_the_accesses_themselves() {
        let admin = Context::unrestricted(Uuid::nil(), "user:x");
        let known = [&[READ][..], &PERMISSIONS].concat();
        let all = Offer::of(&admin, known);
        assert_eq!(all.names(), ["sites.read"]);
    }
}

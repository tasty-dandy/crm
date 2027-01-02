//! Profiles: what a member gets in one go. A role, and maybe a team.

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::members::{
    check_admin_left, check_role, has_admin, is_active_member, lock_invitations, lock_members,
};
use super::teams::check_team;
use super::{Context, Permission, objects};
use crate::db::SystemTx;
use crate::http::{Json, Path, Query};
use crate::text::required;
use crate::{Db, Error, Reason, Result, TenantTx, events};

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/profiles", get(list_profiles).post(create_profile))
        .route("/profiles/{id}", put(update_profile).delete(delete_profile))
}

/// Profiles that every tenant has. The screens name them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, sqlx::Type, TS)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[ts(export)]
pub enum BuiltinProfile {
    /// Everything is allowed.
    Admin,
    /// That of the other members.
    Default,
}

/// Id of a profile that every tenant has.
pub async fn builtin(tx: &mut TenantTx, which: BuiltinProfile) -> Result<Uuid> {
    sqlx::query_scalar("SELECT id FROM kernel.profiles WHERE builtin = $1")
        .bind(which)
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct MemberProfile {
    id: Uuid,
    name: String,
    role_id: Uuid,
    team_id: Option<Uuid>,
    /// Cannot be changed nor deleted.
    builtin: Option<BuiltinProfile>,
}

#[derive(Deserialize, TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
struct ProfileInput {
    name: String,
    role_id: Uuid,
    team_id: Option<Uuid>,
}

async fn list_profiles(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<MemberProfile>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let profiles = sqlx::query_as(
        "SELECT id, name, role_id, team_id, builtin FROM kernel.profiles
         ORDER BY builtin NULLS LAST, lower(name), id",
    )
    .fetch_all(tx.conn())
    .await?;
    Ok(Json(profiles))
}

async fn create_profile(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<ProfileInput>,
) -> Result<(StatusCode, Json<MemberProfile>)> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let name = required("name", input.name)?;
    check_role(&mut tx, input.role_id, "role_id").await?;
    if let Some(team) = input.team_id {
        check_team(&mut tx, team, "team_id").await?;
    }
    let profile: MemberProfile = sqlx::query_as(
        "INSERT INTO kernel.profiles (id, name, role_id, team_id) VALUES ($1, $2, $3, $4)
         RETURNING id, name, role_id, team_id, builtin",
    )
    .bind(Uuid::now_v7())
    .bind(name)
    .bind(input.role_id)
    .bind(input.team_id)
    .fetch_one(tx.conn())
    .await
    .map_err(name_taken)?;
    events::record(&mut tx, objects::PROFILE_CREATED, profile.id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(profile)))
}

/// Applies at once to those who have it.
async fn update_profile(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<ProfileInput>,
) -> Result<Json<MemberProfile>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    lock_members(&mut tx).await?;
    let name = required("name", input.name)?;
    check_role(&mut tx, input.role_id, "role_id").await?;
    if let Some(team) = input.team_id {
        check_team(&mut tx, team, "team_id").await?;
    }
    let had_admin = has_admin(&mut tx).await?;
    let profile: MemberProfile = sqlx::query_as(
        "UPDATE kernel.profiles SET name = $2, role_id = $3, team_id = $4
         WHERE id = $1 AND builtin IS NULL
         RETURNING id, name, role_id, team_id, builtin",
    )
    .bind(id)
    .bind(name)
    .bind(input.role_id)
    .bind(input.team_id)
    .fetch_optional(tx.conn())
    .await
    .map_err(name_taken)?
    .ok_or(Error::NotFound)?;
    check_admin_left(&mut tx, had_admin).await?;
    events::record(&mut tx, objects::PROFILE_UPDATED, id).await?;
    tx.commit().await?;
    Ok(Json(profile))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replacement {
    /// Profile given to those who have the one deleted.
    successor: Option<Uuid>,
}

/// Deletes a profile. Those who have it get another one, along with those whose
/// access is withdrawn and the invitations that wait.
async fn delete_profile(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(Replacement { successor }): Query<Replacement>,
) -> Result<StatusCode> {
    let mut system = db.begin_system(&ctx, Permission::Admin).await?;
    lock_invitations(&mut system).await?;
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    lock_members(&mut tx).await?;
    // Before the members, whose new profile must not be this one.
    let own: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM kernel.profiles WHERE id = $1 AND builtin IS NULL FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(tx.conn())
    .await?;
    own.ok_or(Error::NotFound)?;
    if let Some(successor) = successor {
        if successor == id {
            return Err(Error::invalid(Reason::UnknownProfile).on("successor"));
        }
        check_profile(&mut tx, successor, "successor").await?;
    }
    let had_admin = has_admin(&mut tx).await?;
    let invitations = waiting_invitations(&mut system, id).await?;
    let members: Vec<Uuid> =
        sqlx::query_scalar("SELECT user_id FROM kernel.members WHERE profile_id = $1")
            .bind(id)
            .fetch_all(tx.conn())
            .await?;
    if invitations > 0 || !members.is_empty() {
        let successor =
            successor.ok_or_else(|| Error::invalid(Reason::Required).on("successor"))?;
        sqlx::query("UPDATE kernel.members SET profile_id = $2 WHERE profile_id = $1")
            .bind(id)
            .bind(successor)
            .execute(tx.conn())
            .await?;
        check_admin_left(&mut tx, had_admin).await?;
        events::record_all(&mut tx, objects::USER_UPDATED, &members).await?;
        move_invitations(&mut system, &[id], successor).await?;
    }
    sqlx::query("DELETE FROM kernel.profiles WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, objects::PROFILE_DELETED, id).await?;
    // If it stops in between, the invitations already have a profile that
    // exists, and asking again finishes the job.
    system.commit().await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Waits for the end of its deletion, if someone is deleting it.
pub async fn check_profile(tx: &mut TenantTx, id: Uuid, field: &'static str) -> Result<()> {
    let found: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM kernel.profiles WHERE id = $1 FOR KEY SHARE")
            .bind(id)
            .fetch_optional(tx.conn())
            .await?;
    match found {
        Some(_) => Ok(()),
        None => Err(Error::invalid(Reason::UnknownProfile).on(field)),
    }
}

/// The profile of whoever is calling. `None` for an access token.
pub async fn own_profile(tx: &mut TenantTx, ctx: &Context) -> Result<Option<Uuid>> {
    let profile = sqlx::query_scalar("SELECT profile_id FROM kernel.members WHERE user_id = $1");
    Ok(profile
        .bind(ctx.user_id())
        .fetch_optional(tx.conn())
        .await?)
}

/// Who is calling, for what is filled with it.
#[derive(Debug)]
pub struct Person {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    /// Name of the team of their profile.
    pub team: Option<String>,
    pub team_id: Option<Uuid>,
}

/// `None` for an access token.
pub async fn person(tx: &mut TenantTx, ctx: &Context) -> Result<Option<Person>> {
    named(tx, ctx.user_id()).await
}

/// The same for someone else, as long as they can come here. `None` once they left.
pub async fn member(tx: &mut TenantTx, id: Uuid) -> Result<Option<Person>> {
    match is_active_member(tx, id).await? {
        true => named(tx, Some(id)).await,
        false => Ok(None),
    }
}

/// Who does what this request asks: the person, even through an agent that acts for them.
/// `None` when a program does, with a key or a token: nobody is there.
pub async fn someone(tx: &mut TenantTx) -> Result<Option<Uuid>> {
    let (person, connection) = (tx.context().user_id(), tx.context().connection());
    let Some(connection) = connection else {
        return Ok(person);
    };
    let sql = "SELECT kind = 'agent' FROM kernel.connections WHERE id = $1";
    let is_agent: Option<bool> = sqlx::query_scalar(sql)
        .bind(connection)
        .fetch_optional(tx.conn())
        .await?;
    Ok(person.filter(|_| is_agent == Some(true)))
}

async fn named(tx: &mut TenantTx, id: Option<Uuid>) -> Result<Option<Person>> {
    let user: Option<(Uuid, String, String)> =
        sqlx::query_as("SELECT id, name, email FROM system.users WHERE id = $1")
            .bind(id)
            .fetch_optional(&tx.system)
            .await?;
    let Some((id, name, email)) = user else {
        return Ok(None);
    };
    let team: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT t.id, t.name FROM kernel.members m
         JOIN kernel.profiles p ON p.id = m.profile_id
         JOIN kernel.teams t ON t.id = p.team_id
         WHERE m.user_id = $1",
    )
    .bind(id)
    .fetch_optional(tx.conn())
    .await?;
    let (team_id, team) = team.unzip();
    Ok(Some(Person {
        id,
        name,
        email,
        team,
        team_id,
    }))
}

/// Name of who did something, as the events tell it. `None` if no person did.
pub async fn actor_name(tx: &mut TenantTx, actor: &str) -> Result<Option<String>> {
    let id = actor.strip_prefix("user:").and_then(|id| id.parse().ok());
    let Some(id): Option<Uuid> = id else {
        return Ok(None);
    };
    Ok(
        sqlx::query_scalar("SELECT name FROM system.users WHERE id = $1")
            .bind(id)
            .fetch_optional(&tx.system)
            .await?,
    )
}

/// Name of the program that works for the person, if it is not them.
pub async fn program_name(tx: &mut TenantTx) -> Result<Option<String>> {
    let connection = tx.context().connection;
    Ok(
        sqlx::query_scalar("SELECT name FROM kernel.connections WHERE id = $1")
            .bind(connection)
            .fetch_optional(tx.conn())
            .await?,
    )
}

/// How many invitations wait with a profile.
pub(crate) async fn waiting_invitations(tx: &mut SystemTx, profile: Uuid) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM system.invitations
         WHERE profile_id = $1 AND accepted_at IS NULL AND revoked_at IS NULL
             AND expires_at > now()",
    )
    .bind(profile)
    .fetch_one(tx.conn())
    .await?)
}

/// Gives another profile to the invitations that wait with one of those.
pub(crate) async fn move_invitations(
    tx: &mut SystemTx,
    profiles: &[Uuid],
    successor: Uuid,
) -> Result<()> {
    lock_invitations(tx).await?;
    let moved: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE system.invitations SET profile_id = $2
         WHERE profile_id = ANY ($1) AND accepted_at IS NULL AND revoked_at IS NULL
             AND expires_at > now()
         RETURNING id",
    )
    .bind(profiles)
    .bind(successor)
    .fetch_all(tx.conn())
    .await?;
    for invitation in moved {
        events::record_system(tx, objects::INVITATION_UPDATED, invitation).await?;
    }
    Ok(())
}

fn name_taken(error: sqlx::Error) -> Error {
    match error.as_database_error() {
        Some(database) if database.is_unique_violation() => {
            Error::conflict(Reason::ProfileNameTaken).on("name")
        }
        _ => error.into(),
    }
}

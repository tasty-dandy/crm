//! Teams of a tenant. People are in one through their profile.

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use super::members::TODAY;
use super::{Context, Permission, objects};
use crate::assignment::{self, Assigned, Named};
use crate::http::{Json, Path, Query};
use crate::text::required;
use crate::uses::{self, Setting};
use crate::{Db, Error, Reason, Result, TenantTx, events};

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/teams", get(list_teams).post(create_team))
        .route("/teams/{id}", put(update_team).delete(delete_team))
        .route("/teams/{id}/assigned", get(list_assigned))
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct Team {
    id: Uuid,
    name: String,
}

#[derive(Deserialize, TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
struct TeamInput {
    name: String,
}

async fn list_teams(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Team>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let teams = sqlx::query_as("SELECT id, name FROM kernel.teams ORDER BY lower(name), id")
        .fetch_all(tx.conn())
        .await?;
    Ok(Json(teams))
}

async fn create_team(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<TeamInput>,
) -> Result<(StatusCode, Json<Team>)> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let name = required("name", input.name)?;
    let team: Team =
        sqlx::query_as("INSERT INTO kernel.teams (id, name) VALUES ($1, $2) RETURNING id, name")
            .bind(Uuid::now_v7())
            .bind(name)
            .fetch_one(tx.conn())
            .await
            .map_err(name_taken)?;
    events::record(&mut tx, objects::TEAM_CREATED, team.id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(team)))
}

async fn update_team(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<TeamInput>,
) -> Result<Json<Team>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let name = required("name", input.name)?;
    let team: Team =
        sqlx::query_as("UPDATE kernel.teams SET name = $2 WHERE id = $1 RETURNING id, name")
            .bind(id)
            .bind(name)
            .fetch_optional(tx.conn())
            .await
            .map_err(name_taken)?
            .ok_or(Error::NotFound)?;
    events::record(&mut tx, objects::TEAM_UPDATED, id).await?;
    tx.commit().await?;
    Ok(Json(team))
}

/// The records with a field that names this team.
async fn list_assigned(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Assigned>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let all = assignment::count_named(&mut tx, Named::Team, id).await?;
    Ok(Json(all))
}

/// A team among the settings that others rely on.
pub const TEAM: &str = "team";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replacement {
    /// The one that takes its place on the records. Has to be told if some name it: empty
    /// for none.
    successor: Option<String>,
}

/// Deletes a team. The profiles that were in it are in none.
async fn delete_team(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(Replacement { successor }): Query<Replacement>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    // Before the profiles: nobody can choose it any more.
    let own: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM kernel.teams WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(tx.conn())
            .await?;
    own.ok_or(Error::NotFound)?;
    let team = Setting {
        kind: TEAM,
        within: "",
        key: &id.to_string(),
    };
    uses::check_none(&mut tx, team).await?;
    let unknown = || Error::invalid(Reason::UnknownTeam).on("successor");
    let successor = match successor.as_deref() {
        None => {
            let named = assignment::count_named(&mut tx, Named::Team, id).await?;
            if !named.is_empty() {
                return Err(Error::conflict(Reason::TeamNamed).on("successor"));
            }
            None
        }
        Some("") => None,
        Some(other) => {
            let other = other.parse().map_err(|_| unknown())?;
            if other == id {
                return Err(unknown());
            }
            check_team(&mut tx, other, "successor").await?;
            Some(other)
        }
    };
    assignment::give_named(&mut tx, Named::Team, id, |_| successor).await?;
    let profiles: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE kernel.profiles SET team_id = NULL WHERE team_id = $1 RETURNING id",
    )
    .bind(id)
    .fetch_all(tx.conn())
    .await?;
    events::record_all(&mut tx, objects::PROFILE_UPDATED, &profiles).await?;
    sqlx::query("DELETE FROM kernel.teams WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, objects::TEAM_DELETED, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Waits for the end of its deletion, if someone is deleting it.
pub async fn check_team(tx: &mut TenantTx, id: Uuid, field: &'static str) -> Result<()> {
    let found: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM kernel.teams WHERE id = $1 FOR KEY SHARE")
            .bind(id)
            .fetch_optional(tx.conn())
            .await?;
    match found {
        Some(_) => Ok(()),
        None => Err(Error::invalid(Reason::UnknownTeam).on(field)),
    }
}

/// Someone of a team who can come in, for what shares records out.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct TeamMember {
    pub id: Uuid,
    pub name: String,
    /// Last day when they receive no new record. None if they do.
    pub away_until: Option<NaiveDate>,
    /// Whether their role has the permission that was asked about.
    pub allowed: bool,
}

/// Those of a team, by name. Only `person` if there is one, whatever their team.
async fn members_of(
    tx: &mut TenantTx,
    (team, person): (Option<Uuid>, Option<Uuid>),
    permission: Permission,
) -> Result<Vec<TeamMember>> {
    let granted = match permission {
        Permission::Member => "true",
        Permission::Admin => "r.is_admin",
        Permission::Grantable { .. } => "(r.is_admin OR $3 = ANY (r.permissions))",
    };
    let sql = format!(
        "SELECT m.user_id AS id, m.name, {granted} AS allowed,
                CASE WHEN m.away_until >= {TODAY} THEN m.away_until END AS away_until
         FROM kernel.members m JOIN kernel.profiles p ON p.id = m.profile_id
             JOIN kernel.roles r ON r.id = p.role_id
         WHERE m.active AND (p.team_id = $1 OR m.user_id = $2) AND $3::text IS NOT NULL
         ORDER BY lower(m.name), m.user_id"
    );
    Ok(sqlx::query_as(AssertSqlSafe(sql))
        .bind(team)
        .bind(person)
        .bind(permission.name())
        .fetch_all(tx.conn())
        .await?)
}

/// Those who can come in, in this team, and whether each one has a permission.
pub async fn team_members(
    tx: &mut TenantTx,
    team: Uuid,
    permission: Permission,
) -> Result<Vec<TeamMember>> {
    members_of(tx, (Some(team), None), permission).await
}

/// The same for one person, in any team or in none. None once they left.
pub async fn team_member(
    tx: &mut TenantTx,
    person: Uuid,
    permission: Permission,
) -> Result<Option<TeamMember>> {
    let mut found = members_of(tx, (None, Some(person)), permission).await?;
    Ok(found.pop())
}

/// Every team, with its name.
pub async fn team_names(tx: &mut TenantTx) -> Result<Vec<(Uuid, String)>> {
    let sql = "SELECT id, name FROM kernel.teams ORDER BY lower(name), id";
    Ok(sqlx::query_as(sql).fetch_all(tx.conn()).await?)
}

/// Everyone who can come in, with their name.
pub async fn member_names(tx: &mut TenantTx) -> Result<Vec<(Uuid, String)>> {
    let sql = "SELECT user_id, name FROM kernel.members WHERE active ORDER BY lower(name), user_id";
    Ok(sqlx::query_as(sql).fetch_all(tx.conn()).await?)
}

fn name_taken(error: sqlx::Error) -> Error {
    match error.as_database_error() {
        Some(database) if database.is_unique_violation() => {
            Error::conflict(Reason::TeamNameTaken).on("name")
        }
        _ => error.into(),
    }
}

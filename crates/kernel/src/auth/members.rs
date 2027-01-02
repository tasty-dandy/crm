//! Members, invitations and roles of a tenant.

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{delete, get, post, put};
use axum::{Extension, Router};
use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use super::access::{grant, has_access, withdraw};
use super::oidc::Oidc;
use super::profiles::{self, actor_name, check_profile};
use super::sight::Scopes;
use super::sign_up::count as count_attempt;
use super::{
    Context, Permission, access_profiles, agents, connections, currencies, entrance, hash_secret,
    new_secret, objects, report_tool, teams, tenant,
};
use crate::actions::Action;
use crate::assignment::{self, Assigned, Assignment, Named};
use crate::culture::{self, Labels, Language, Names};
use crate::db::SystemTx;
use crate::emails::{self, Company, Message, Outgoing, SENDING, Sending, day};
use crate::environments::production_of;
use crate::http::{Json, Path, Query};
use crate::text::normalized_email;
use crate::text::required;
use crate::uses::{self, Setting};
use crate::{Db, Error, Reason, Result, TenantTx, events, own, timezone};

/// Kind of a role among the settings that others use. The key is its id.
pub const ROLE: &str = "role";

pub type Permissions = Extension<Arc<[Permission]>>;
pub type Assignments = Extension<Arc<[&'static Assignment]>>;

pub fn routes(
    permissions: Vec<Permission>,
    assignments: Vec<&'static Assignment>,
    oidc: Arc<Oidc>,
) -> Router<Db> {
    Router::new()
        .route("/users", get(list_members))
        .route("/users/{id}", put(update_member).delete(remove_member))
        .route("/users/{id}/assigned", get(list_assigned))
        .route("/users/{id}/restore", post(restore_member))
        .route("/users/{id}/absence", put(set_absence))
        .route(
            "/users/invitations",
            get(list_invitations).post(create_invitation),
        )
        .route("/users/invitations/{id}", delete(revoke_invitation))
        .route("/users/invitations/{id}/renew", post(renew_invitation))
        .route("/roles", get(list_roles).post(create_role))
        .route("/roles/{id}", put(update_role).delete(delete_role))
        .merge(profiles::routes())
        .merge(teams::routes())
        .merge(access_profiles::routes())
        .merge(connections::routes())
        .merge(agents::tenant_routes())
        .merge(report_tool::routes())
        .merge(entrance::routes())
        .merge(currencies::routes())
        .route("/permissions", get(list_permissions))
        .route("/tenant", put(tenant::update))
        .route("/tenant/cultures", put(tenant::update_cultures))
        .route("/tenant/timezone", put(tenant::update_timezone))
        .layer(Extension(Arc::<[Permission]>::from(permissions)))
        .layer(Extension(Arc::<[&'static Assignment]>::from(assignments)))
        .layer(Extension(oidc))
}

/// Whether a person currently has access to the tenant.
pub async fn is_active_member(tx: &mut TenantTx, user_id: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel.members WHERE user_id = $1 AND active)",
    )
    .bind(user_id)
    .fetch_one(tx.conn())
    .await?)
}

/// The active member with this e-mail, as the APIs can name someone.
pub async fn member_with_email(tx: &mut TenantTx, email: &str) -> Result<Option<Uuid>> {
    let Ok(email) = normalized_email(email) else {
        return Ok(None);
    };
    let person: Option<Uuid> = sqlx::query_scalar("SELECT id FROM system.users WHERE email = $1")
        .bind(email)
        .fetch_optional(tx.db().system())
        .await?;
    match person {
        Some(id) if is_active_member(tx, id).await? => Ok(Some(id)),
        _ => Ok(None),
    }
}

#[derive(Serialize, TS)]
#[ts(export)]
struct Member {
    /// Id of the person.
    id: Uuid,
    name: String,
    email: String,
    profile_id: Uuid,
    active: bool,
    /// Last day when they receive no new record from what shares them out. None if they do.
    away_until: Option<NaiveDate>,
    /// To say it. None for whoever cannot: it is for the person, or for who manages them.
    set_absence: Option<Action<MemberAction>>,
}

/// What can be done with a member.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
enum MemberAction {
    SetAbsence,
}

const RECEIVE_RECORDS: Names = Names::new(
    "Recevoir de nouvelles fiches",
    "Receive new records",
    "Recibir fichas nuevas",
    "Neue Einträge erhalten",
    "Ricevere nuove schede",
);

/// The day it is for the company, in SQL.
pub(super) const TODAY: &str =
    "(now() AT TIME ZONE (SELECT timezone FROM kernel.settings LIMIT 1))::date";

/// Members, sorted by name. One of them if `only` is given.
async fn members(db: &Db, tx: &mut TenantTx, only: Option<Uuid>) -> Result<Vec<Member>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        id: Uuid,
        name: String,
        profile_id: Uuid,
        active: bool,
        away_until: Option<NaiveDate>,
    }
    let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT user_id AS id, name, profile_id, active,
                CASE WHEN away_until >= {TODAY} THEN away_until END AS away_until
         FROM kernel.members
         WHERE $1::uuid IS NULL OR user_id = $1
         ORDER BY lower(name), user_id",
    )))
    .bind(only)
    .fetch_all(tx.conn())
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
    let emails: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, email FROM system.users WHERE id = ANY ($1)")
            .bind(ids)
            .fetch_all(db.system())
            .await?;
    let mut emails: HashMap<Uuid, String> = emails.into_iter().collect();
    let (own, manages) = (tx.context().user_id(), tx.allows(Permission::Admin));
    // Someone whose account is still being created has none yet.
    let members = rows.into_iter().filter_map(|row| {
        Some(Member {
            email: emails.remove(&row.id)?,
            id: row.id,
            name: row.name,
            profile_id: row.profile_id,
            active: row.active,
            away_until: row.away_until,
            set_absence: (row.active && (manages || own == Some(row.id)))
                .then(|| Action::new(MemberAction::SetAbsence, RECEIVE_RECORDS, None)),
        })
    });
    Ok(members.collect())
}

async fn list_members(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Member>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(members(&db, &mut tx, None).await?))
}

/// Who has access changes one at a time, or two administrators could remove each
/// other.
pub async fn lock_members(tx: &mut TenantTx) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('kernel.members', 0))")
        .execute(tx.conn())
        .await?;
    Ok(())
}

pub async fn check_admin_left(tx: &mut TenantTx, had_admin: bool) -> Result<()> {
    if had_admin && !has_admin(tx).await? {
        return Err(Error::conflict(Reason::LastAdministrator));
    }
    Ok(())
}

async fn one_member(db: &Db, tx: &mut TenantTx, id: Uuid) -> Result<Json<Member>> {
    let member = members(db, tx, Some(id)).await?.pop();
    Ok(Json(member.ok_or(Error::NotFound)?))
}

#[derive(Deserialize, TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
struct MemberUpdate {
    profile_id: Uuid,
}

async fn update_member(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<MemberUpdate>,
) -> Result<Json<Member>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    lock_members(&mut tx).await?;
    check_profile(&mut tx, input.profile_id, "profile_id").await?;
    let had_admin = has_admin(&mut tx).await?;
    sqlx::query("UPDATE kernel.members SET profile_id = $2 WHERE user_id = $1")
        .bind(id)
        .bind(input.profile_id)
        .execute(tx.conn())
        .await?;
    check_admin_left(&mut tx, had_admin).await?;
    events::record(&mut tx, objects::USER_UPDATED, id).await?;
    let member = one_member(&db, &mut tx, id).await?;
    tx.commit().await?;
    Ok(member)
}

#[derive(Deserialize, TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
struct AbsenceInput {
    /// The last day without new records. None to receive some again now.
    until: Option<NaiveDate>,
}

/// Says until when someone receives no new record: themselves, or who manages the members.
async fn set_absence(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<AbsenceInput>,
) -> Result<Json<Member>> {
    let needed = match ctx.user_id() == Some(id) {
        true => Permission::Member,
        false => Permission::Admin,
    };
    let mut tx = db.begin(&ctx, needed).await?;
    if let Some(until) = input.until {
        let sql = format!("SELECT $1 < {TODAY}");
        let is_past: bool = sqlx::query_scalar(AssertSqlSafe(sql))
            .bind(until)
            .fetch_one(tx.conn())
            .await?;
        if is_past {
            return Err(Error::invalid(Reason::AbsenceOver).on("until"));
        }
    }
    let changed = sqlx::query(
        "UPDATE kernel.members SET away_until = $2 WHERE user_id = $1 AND active
             AND away_until IS DISTINCT FROM $2",
    )
    .bind(id)
    .bind(input.until)
    .execute(tx.conn())
    .await?;
    if changed.rows_affected() > 0 {
        events::record(&mut tx, objects::USER_ABSENCE_CHANGED, id).await?;
    }
    let member = one_member(&db, &mut tx, id).await?;
    tx.commit().await?;
    Ok(member)
}

/// What the person is in charge of, to be given to someone else before they leave.
async fn list_assigned(
    State(db): State<Db>,
    ctx: Context,
    Extension(assignments): Assignments,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Assigned>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let assignments = assignment::all(&mut tx, &assignments).await?;
    let mut all = assignment::count(&mut tx, &assignments, id).await?;
    all.extend(assignment::count_named(&mut tx, Named::Member, id).await?);
    Ok(Json(all))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Departure {
    /// Who takes over what the person is in charge of. Nobody if missing.
    successor: Option<Uuid>,
    /// Who replaces them in the fields that name them: `<field>:<person>`, separated by
    /// commas. Nobody in the others.
    #[serde(default)]
    fields: String,
}

/// By the id of the field.
fn replacements(fields: &str) -> Result<HashMap<Uuid, Uuid>> {
    let all = fields.split(',').filter(|one| !one.is_empty()).map(|one| {
        let (field, person) = one.split_once(':')?;
        Some((field.parse().ok()?, person.parse().ok()?))
    });
    all.collect::<Option<_>>()
        .ok_or_else(|| Error::invalid(Reason::UnknownMember).on("fields"))
}

/// Withdraws the access of someone. Their name stays in the history. Unlike the
/// other changes, it works when the space is full.
async fn remove_member(
    State(db): State<Db>,
    ctx: Context,
    Extension(assignments): Assignments,
    Path(id): Path<Uuid>,
    Query(Departure { successor, fields }): Query<Departure>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    lock_members(&mut tx).await?;
    let had_admin = has_admin(&mut tx).await?;
    let removed = sqlx::query("UPDATE kernel.members SET active = false WHERE user_id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?
        .rows_affected();
    if removed == 0 {
        return Err(Error::NotFound);
    }
    check_admin_left(&mut tx, had_admin).await?;
    events::record(&mut tx, objects::USER_UPDATED, id).await?;
    connections::cut_all(&mut tx, id).await?;
    if let Some(successor) = successor
        && !is_active_member(&mut tx, successor).await?
    {
        return Err(Error::invalid(Reason::UnknownMember).on("successor"));
    }
    let replacements = replacements(&fields)?;
    for person in replacements.values() {
        if !is_active_member(&mut tx, *person).await? {
            return Err(Error::invalid(Reason::UnknownMember).on("fields"));
        }
    }
    let assignments = assignment::all(&mut tx, &assignments).await?;
    assignment::hand_over(&mut tx, &assignments, id, successor).await?;
    let to = |field| replacements.get(&field).copied();
    assignment::give_named(&mut tx, Named::Member, id, to).await?;
    // Whatever fails in between, nobody enters any more, and asking again
    // finishes the job.
    let mut system = db.begin_system(&ctx, Permission::Admin).await?;
    withdraw(&mut system, id).await?;
    system.commit().await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Gives someone their access back, with the profile they had.
async fn restore_member(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Member>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    lock_members(&mut tx).await?;
    sqlx::query("UPDATE kernel.members SET active = true WHERE user_id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, objects::USER_UPDATED, id).await?;
    let member = one_member(&db, &mut tx, id).await?;
    // Nobody enters without a profile: it comes first.
    let mut system = db.begin_system(&ctx, Permission::Admin).await?;
    tx.commit().await?;
    grant(&mut system, id).await?;
    system.commit().await?;
    Ok(member)
}

/// Those who administer the tenant.
pub async fn admins(tx: &mut TenantTx) -> Result<Vec<Uuid>> {
    Ok(sqlx::query_scalar(
        "SELECT m.user_id FROM kernel.members m
             JOIN kernel.profiles p ON p.id = m.profile_id
             JOIN kernel.roles r ON r.id = p.role_id
         WHERE m.active AND r.is_admin",
    )
    .fetch_all(tx.conn())
    .await?)
}

pub async fn has_admin(tx: &mut TenantTx) -> Result<bool> {
    Ok(!admins(tx).await?.is_empty())
}

/// Waits for the end of its deletion, if someone is deleting it.
pub async fn check_role(tx: &mut TenantTx, role_id: Uuid, field: &'static str) -> Result<()> {
    let found: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM kernel.roles WHERE id = $1 FOR KEY SHARE")
            .bind(role_id)
            .fetch_optional(tx.conn())
            .await?;
    match found {
        Some(_) => Ok(()),
        None => Err(Error::invalid(Reason::UnknownRole).on(field)),
    }
}

/// An invitation names a profile that is in another database. They are created
/// and accepted, and profiles deleted, one at a time: none is left with a
/// profile that is gone. Taken before anything in the database of the tenant.
pub async fn lock_invitations(tx: &mut SystemTx) -> Result<()> {
    sqlx::query(
        "SELECT pg_advisory_xact_lock(
             hashtextextended('system.invitations:' || system.current_tenant(), 0))",
    )
    .execute(tx.conn())
    .await?;
    Ok(())
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct NewInvitation {
    pub id: Uuid,
    /// To give to the person, when no e-mail does it. Shown once: only its hash is stored.
    pub token: Option<String>,
    pub expires_at: DateTime<Utc>,
}

/// A link that was just made. What becomes of it is for the caller.
pub struct Invited {
    id: Uuid,
    pub token: String,
    expires_at: DateTime<Utc>,
    sent: bool,
}

impl From<Invited> for NewInvitation {
    fn from(invited: Invited) -> Self {
        Self {
            id: invited.id,
            token: (!invited.sent).then_some(invited.token),
            expires_at: invited.expires_at,
        }
    }
}

/// An invitation that leaves by e-mail, in the language that its company chose or had.
pub struct ByEmail<'a> {
    origin: String,
    language: Language,
    zone: Tz,
    inviter: Option<String>,
    db: &'a Db,
}

impl<'a> ByEmail<'a> {
    /// `None` if the link has to be handed over: nothing sends it, or this is a copy.
    async fn ready(
        db: &'a Db,
        oidc: &Oidc,
        ctx: &Context,
        language: Option<Language>,
    ) -> Result<Option<Self>> {
        let mut tx = db.begin(ctx, Permission::Admin).await?;
        let open = culture::languages(&mut tx).await?;
        if language.is_some_and(|language| !open.contains(&language)) {
            return Err(Error::invalid(Reason::ClosedCulture).on("language"));
        }
        let Some(origin) = oidc.general_origin() else {
            return Ok(None);
        };
        if !emails::is_ready(db, oidc).await? || production_of(db, ctx.tenant_id).await?.is_some() {
            return Ok(None);
        }
        Ok(Some(Self {
            origin,
            language: language.unwrap_or(open[0]),
            zone: timezone::of_company(&mut tx).await?,
            inviter: actor_name(&mut tx, &ctx.actor).await?,
            db,
        }))
    }

    async fn queue(
        self,
        tx: &mut SystemTx,
        id: Uuid,
        email: &str,
        token: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<()> {
        let (message, language) = (Message::Invitation, self.language);
        let company = Company::find(tx, &self.origin, message, language).await?;
        let inviter = self.inviter.unwrap_or_else(|| company.name.clone());
        let letter = company.letter(
            message,
            language,
            inviter,
            day(expires_at, self.zone, language),
        );
        let outgoing = Outgoing {
            tenant_id: Some(tx.tenant_id()),
            about: Some(id),
            message,
            language,
            to: email,
            letter: &letter,
            link: &format!("{}/invitation#{token}", self.origin),
            useful_until: expires_at,
        };
        outgoing.queue(self.db, tx.conn()).await
    }
}

/// Invitations sent to the same address in a quarter of an hour, and by the same person.
const MAX_TO_SOMEONE: i32 = 5;
const MAX_BY_SOMEONE: i32 = 100;

/// Nobody must receive a flood of e-mails because someone else asks for them.
pub async fn count_invitation(db: &Db, by: &str, email: &str) -> Result<()> {
    let pool = db.system();
    count_attempt(pool, &format!("invited-by:{by}"), MAX_BY_SOMEONE).await?;
    count_attempt(pool, &format!("invited:{email}"), MAX_TO_SOMEONE).await
}

pub async fn invite(
    db: &Db,
    ctx: &Context,
    email: &str,
    profile_id: Uuid,
    by_email: Option<ByEmail<'_>>,
) -> Result<Invited> {
    let email = normalized_email(email)?;
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    lock_invitations(&mut tx).await?;
    let mut tenant = db.begin(ctx, Permission::Admin).await?;
    check_profile(&mut tenant, profile_id, "profile_id").await?;
    drop(tenant);
    let known: Option<Uuid> = sqlx::query_scalar("SELECT id FROM system.users WHERE email = $1")
        .bind(&email)
        .fetch_optional(tx.conn())
        .await?;
    if let Some(user_id) = known
        && has_access(&mut tx, user_id).await?
    {
        return Err(Error::conflict(Reason::AlreadyMember).on("email"));
    }
    let id = Uuid::now_v7();
    let token = new_secret("inv");
    let expires_at = sqlx::query_scalar(
        "INSERT INTO system.invitations (id, email, profile_id, token_hash, language, expires_at)
         VALUES ($1, $2, $3, $4, $5, now() + interval '7 days') RETURNING expires_at",
    )
    .bind(id)
    .bind(&email)
    .bind(profile_id)
    .bind(hash_secret(&token))
    .bind(by_email.as_ref().map(|by_email| by_email.language.code()))
    .fetch_one(tx.conn())
    .await?;
    let sent = by_email.is_some();
    if let Some(by_email) = by_email {
        count_invitation(db, &ctx.actor, &email).await?;
        by_email
            .queue(&mut tx, id, &email, &token, expires_at)
            .await?;
    }
    events::record_system(&mut tx, objects::INVITATION_CREATED, id).await?;
    tx.commit().await?;
    Ok(Invited {
        id,
        token,
        expires_at,
        sent,
    })
}

#[derive(Deserialize, TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
struct InvitationInput {
    email: String,
    profile_id: Uuid,
    /// Of the e-mail: one of those of the company, its own one if absent.
    language: Option<Language>,
}

async fn create_invitation(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
    Json(input): Json<InvitationInput>,
) -> Result<(StatusCode, Json<NewInvitation>)> {
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let invited: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.invitations
                        WHERE email = $1 AND accepted_at IS NULL AND revoked_at IS NULL
                          AND expires_at > now())",
    )
    .bind(normalized_email(&input.email)?)
    .fetch_one(tx.conn())
    .await?;
    drop(tx);
    if invited {
        return Err(Error::conflict(Reason::AlreadyInvited).on("email"));
    }
    let by_email = ByEmail::ready(&db, &oidc, &ctx, input.language).await?;
    let invited = invite(&db, &ctx, &input.email, input.profile_id, by_email).await?;
    Ok((StatusCode::CREATED, Json(invited.into())))
}

/// How a new link goes to someone who is already invited.
#[derive(Deserialize, TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
pub struct InvitationRenewal {
    /// Otherwise whoever asks hands it over themselves.
    pub by_email: bool,
}

/// Makes another link, good for 7 days again. The former one opens nothing any more.
async fn renew_invitation(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<InvitationRenewal>,
) -> Result<Json<NewInvitation>> {
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let token = new_secret("inv");
    let renewed: Option<(String, Option<String>, DateTime<Utc>)> = sqlx::query_as(
        "UPDATE system.invitations
         SET token_hash = $2, expires_at = now() + interval '7 days'
         WHERE id = $1 AND accepted_at IS NULL AND revoked_at IS NULL AND expires_at > now()
         RETURNING email, language, expires_at",
    )
    .bind(id)
    .bind(hash_secret(&token))
    .fetch_optional(tx.conn())
    .await?;
    let (email, language, expires_at) = renewed.ok_or(Error::NotFound)?;
    emails::forget(tx.conn(), id).await?;
    if input.by_email {
        // It may have been closed since.
        let language = language.and_then(|code| Language::coded(&code));
        let mut tenant = db.begin(&ctx, Permission::Admin).await?;
        let open = culture::languages(&mut tenant).await?;
        drop(tenant);
        let language = language.filter(|language| open.contains(language));
        let by_email = ByEmail::ready(&db, &oidc, &ctx, language).await?;
        let by_email = by_email.ok_or(Error::conflict(Reason::NoMailer))?;
        count_invitation(&db, &ctx.actor, &email).await?;
        by_email
            .queue(&mut tx, id, &email, &token, expires_at)
            .await?;
    }
    events::record_system(&mut tx, objects::INVITATION_UPDATED, id).await?;
    tx.commit().await?;
    Ok(Json(NewInvitation {
        id,
        token: (!input.by_email).then_some(token),
        expires_at,
    }))
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct PendingInvitation {
    id: Uuid,
    email: String,
    profile_id: Uuid,
    created_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    /// What became of its e-mail. Nothing if its link was handed over.
    #[sqlx(json(nullable))]
    sending: Option<Sending>,
}

async fn list_invitations(
    State(db): State<Db>,
    ctx: Context,
) -> Result<Json<Vec<PendingInvitation>>> {
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let invitations = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT i.id, i.email, i.profile_id, i.created_at, i.expires_at, {SENDING}
         FROM system.invitations i
         WHERE i.accepted_at IS NULL AND i.revoked_at IS NULL AND i.expires_at > now()
         ORDER BY i.id",
    )))
    .fetch_all(tx.conn())
    .await?;
    Ok(Json(invitations))
}

async fn revoke_invitation(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
    let revoked = sqlx::query(
        "UPDATE system.invitations SET revoked_at = now()
         WHERE id = $1 AND accepted_at IS NULL AND revoked_at IS NULL",
    )
    .bind(id)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if revoked == 0 {
        return Err(Error::NotFound);
    }
    emails::forget(tx.conn(), id).await?;
    events::record_system(&mut tx, objects::INVITATION_REVOKED, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct Role {
    id: Uuid,
    name: String,
    /// Everything is allowed.
    is_admin: bool,
    /// The one that every tenant has for its other members.
    is_default: bool,
    permissions: Vec<String>,
    /// Which records it lets see, by permission. All of them for those that are
    /// missing.
    #[sqlx(json)]
    scopes: Scopes,
}

fn is_known(known: &[Permission], name: &str) -> bool {
    known.iter().any(|permission| permission.name() == name)
}

impl Role {
    /// Without what it can do with what is archived: nobody can.
    fn keep_to(&mut self, known: &[Permission]) {
        self.permissions.retain(|name| is_known(known, name));
        self.scopes.retain(|name, _| is_known(known, name));
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoleInput {
    name: String,
    permissions: Vec<String>,
    #[serde(default)]
    scopes: Scopes,
}

impl RoleInput {
    fn validated(
        mut self,
        known: &[Permission],
        assignments: &[&'static Assignment],
    ) -> Result<Self> {
        self.name = required("name", self.name)?;
        // What one of them goes with may go with another.
        let mut needed = self.permissions.clone();
        self.permissions.clear();
        while let Some(name) = needed.pop() {
            let Some(permission) = known.iter().find(|one| one.name() == name) else {
                return Err(Error::invalid(Reason::UnknownPermission { name }).on("permissions"));
            };
            needed.extend(permission.needs().map(str::to_owned));
            self.permissions.push(name);
        }
        self.permissions.sort();
        self.permissions.dedup();
        for name in self.scopes.keys() {
            if !is_scoped(name, assignments) {
                let name = name.clone();
                return Err(Error::invalid(Reason::UnknownPermission { name }).on("scopes"));
            }
        }
        let given = &self.permissions;
        self.scopes.retain(|name, _| given.contains(name));
        Ok(self)
    }
}

async fn list_roles(
    State(db): State<Db>,
    ctx: Context,
    Extension(known): Permissions,
    Extension(assignments): Assignments,
) -> Result<Json<Vec<Role>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let (known, _) = grantable(&mut tx, &known, &assignments).await?;
    let mut roles: Vec<Role> = sqlx::query_as(
        "SELECT id, name, is_admin, is_default, permissions, scopes FROM kernel.roles
         ORDER BY is_admin DESC, is_default DESC, lower(name), id",
    )
    .fetch_all(tx.conn())
    .await?;
    roles.iter_mut().for_each(|role| role.keep_to(&known));
    Ok(Json(roles))
}

async fn create_role(
    State(db): State<Db>,
    ctx: Context,
    Extension(known): Permissions,
    Extension(assignments): Assignments,
    Json(input): Json<RoleInput>,
) -> Result<(StatusCode, Json<Role>)> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let (known, assignments) = grantable(&mut tx, &known, &assignments).await?;
    let input = input.validated(&known, &assignments)?;
    let role: Role = sqlx::query_as(
        "INSERT INTO kernel.roles (id, name, permissions, scopes) VALUES ($1, $2, $3, $4)
         RETURNING id, name, is_admin, is_default, permissions, scopes",
    )
    .bind(Uuid::now_v7())
    .bind(input.name)
    .bind(input.permissions)
    .bind(sqlx::types::Json(input.scopes))
    .fetch_one(tx.conn())
    .await
    .map_err(name_taken)?;
    events::record(&mut tx, objects::ROLE_CREATED, role.id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(role)))
}

async fn update_role(
    State(db): State<Db>,
    ctx: Context,
    Extension(known): Permissions,
    Extension(assignments): Assignments,
    Path(id): Path<Uuid>,
    Json(input): Json<RoleInput>,
) -> Result<Json<Role>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let (known, assignments) = grantable(&mut tx, &known, &assignments).await?;
    let mut input = input.validated(&known, &assignments)?;
    // What it could do with what is archived comes back with it.
    let hidden: Option<Role> = sqlx::query_as(
        "SELECT id, name, is_admin, is_default, permissions, scopes FROM kernel.roles
         WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(tx.conn())
    .await?;
    if let Some(Role {
        permissions,
        scopes,
        ..
    }) = hidden
    {
        let is_hidden = |name: &String| !is_known(&known, name);
        input
            .permissions
            .extend(permissions.into_iter().filter(is_hidden));
        input.permissions.sort();
        let scopes = scopes.into_iter();
        input
            .scopes
            .extend(scopes.filter(|(name, _)| is_hidden(name)));
    }
    let mut role: Role = sqlx::query_as(
        "UPDATE kernel.roles SET name = $2, permissions = $3, scopes = $4 WHERE id = $1 AND NOT is_admin
               AND NOT is_default
         RETURNING id, name, is_admin, is_default, permissions, scopes",
    )
    .bind(id)
    .bind(input.name)
    .bind(input.permissions)
    .bind(sqlx::types::Json(input.scopes))
    .fetch_optional(tx.conn())
    .await
    .map_err(name_taken)?
    .ok_or(Error::NotFound)?;
    events::record(&mut tx, objects::ROLE_UPDATED, id).await?;
    tx.commit().await?;
    role.keep_to(&known);
    Ok(Json(role))
}

/// The roles that have a permission, besides those that every tenant has: the
/// administrator has them all.
pub async fn roles_with(tx: &mut TenantTx, permission: &str) -> Result<Vec<Uuid>> {
    Ok(sqlx::query_scalar(
        "SELECT id FROM kernel.roles
         WHERE $1 = ANY (permissions) AND NOT is_admin AND NOT is_default ORDER BY id",
    )
    .bind(permission)
    .fetch_all(tx.conn())
    .await?)
}

/// A role, for a setting that names some.
#[derive(Debug, sqlx::FromRow)]
pub struct RoleName {
    pub id: Uuid,
    pub name: String,
    /// Everything is allowed.
    pub is_admin: bool,
    /// The one that every tenant has for its other members.
    pub is_default: bool,
}

impl RoleName {
    /// As the screens say it. Only a role that the tenant made has a name of its own.
    pub fn labels(&self) -> Labels {
        match (self.is_admin, self.is_default) {
            (true, _) => ADMINISTRATOR.into(),
            (_, true) => MEMBER.into(),
            _ => Labels::in_every_language(&self.name),
        }
    }
}

const ADMINISTRATOR: Names = Names::new(
    "Administrateur",
    "Administrator",
    "Administrador",
    "Administrator",
    "Amministratore",
);
const MEMBER: Names = Names::new("Membre", "Member", "Miembro", "Mitglied", "Membro");

/// All of them, in the order shown.
pub async fn role_names(tx: &mut TenantTx) -> Result<Vec<RoleName>> {
    Ok(sqlx::query_as(
        "SELECT id, name, is_admin, is_default FROM kernel.roles
         ORDER BY is_admin DESC, is_default DESC, lower(name), id",
    )
    .fetch_all(tx.conn())
    .await?)
}

/// The role of whoever asks, or of the person that a program works for. An administrator has
/// theirs. None for a token of the company and for the system, who are nobody.
pub async fn own_role(tx: &mut TenantTx) -> Result<Option<Uuid>> {
    let Some(person) = tx.context().user_id() else {
        return Ok(None);
    };
    Ok(sqlx::query_scalar(
        "SELECT p.role_id FROM kernel.members m JOIN kernel.profiles p ON p.id = m.profile_id
         WHERE m.user_id = $1 AND m.active",
    )
    .bind(person)
    .fetch_optional(tx.conn())
    .await?)
}

/// Refuses a role that is not there, for a setting that names some. To call once
/// [`uses::lock`] is held: none goes away before the setting is saved.
pub async fn check_roles(tx: &mut TenantTx, roles: &[Uuid]) -> Result<()> {
    if roles.is_empty() {
        return Ok(());
    }
    let known: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM kernel.roles WHERE id = ANY ($1)")
        .bind(roles)
        .fetch_all(tx.conn())
        .await?;
    match roles.iter().position(|role| !known.contains(role)) {
        None => Ok(()),
        Some(place) => Err(Error::invalid(Reason::UnknownRole).on(format!("roles[{place}]"))),
    }
}

/// Gives a permission to these roles, and takes it from the others. For one that
/// lets do nothing by itself: whoever makes a page says who opens it. The roles
/// that every tenant has never change.
pub async fn give(tx: &mut TenantTx, permission: Permission, roles: &[Uuid]) -> Result<()> {
    let known: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM kernel.roles
         WHERE id = ANY ($1) AND NOT is_admin AND NOT is_default",
    )
    .bind(roles)
    .fetch_one(tx.conn())
    .await?;
    if usize::try_from(known).ok() != Some(roles.len()) {
        return Err(Error::invalid(Reason::UnknownRole).on("roles"));
    }
    let changed: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE kernel.roles SET permissions = CASE WHEN id = ANY ($2)
             THEN (SELECT array_agg(p ORDER BY p COLLATE \"C\") FROM unnest(array_append(permissions, $1)) p)
             ELSE array_remove(permissions, $1) END
         WHERE NOT is_admin AND NOT is_default AND (id = ANY ($2)) <> ($1 = ANY (permissions))
         RETURNING id",
    )
    .bind(permission.name())
    .bind(roles)
    .fetch_all(tx.conn())
    .await?;
    events::record_all(tx, objects::ROLE_UPDATED, &changed).await
}

/// The permissions of a list once whoever has `like` has `name`, and nobody else does. Both
/// only hold what a name can.
fn followed(list: &str, name: &str, like: Option<&str>) -> String {
    match like {
        None => format!("array_remove({list}, '{name}')"),
        Some(like) => format!(
            "CASE WHEN '{like}' = ANY ({list})
                  THEN (SELECT array_agg(DISTINCT p COLLATE \"C\" ORDER BY p COLLATE \"C\")
                        FROM unnest(array_append({list}, '{name}')) p)
                  ELSE array_remove({list}, '{name}') END"
        ),
    }
}

/// The statement that does the same as [`follow`] to the access profiles, which never travel
/// with the settings.
pub fn profiles_follow(name: &str, like: Option<&str>) -> String {
    let [kept, offered] = ["permissions", "offered"].map(|list| followed(list, name, like));
    format!(
        "UPDATE kernel.access_profiles SET permissions = {kept}, offered = {offered}
         WHERE permissions <> {kept} OR offered <> {offered}"
    )
}

/// Gives a permission that is new to all the roles and the access profiles that have another
/// one, and to no other: nobody can do more than before, nor less. `like`: none to take it
/// away from all of them, as it no longer means anything.
pub async fn follow(tx: &mut TenantTx, permission: Permission, like: Option<&str>) -> Result<()> {
    let name = permission.name();
    let kept = followed("permissions", name, like);
    // Names only come from the code, or were checked when they were made.
    let roles: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
        "UPDATE kernel.roles SET permissions = {kept}
         WHERE NOT is_admin AND permissions <> {kept} RETURNING id"
    )))
    .fetch_all(tx.conn())
    .await?;
    events::record_all(tx, objects::ROLE_UPDATED, &roles).await?;
    let profiles = format!("{} RETURNING id", profiles_follow(name, like));
    let profiles: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(profiles))
        .fetch_all(tx.conn())
        .await?;
    events::record_all(tx, objects::ACCESS_PROFILE_UPDATED, &profiles).await
}

/// Those that have a permission, the administrator and those that every tenant has included,
/// in the order shown.
pub async fn named_with(tx: &mut TenantTx, permission: &str) -> Result<Vec<RoleName>> {
    Ok(sqlx::query_as(
        "SELECT id, name, is_admin, is_default FROM kernel.roles
         WHERE is_admin OR $1 = ANY (permissions)
         ORDER BY is_admin DESC, is_default DESC, lower(name), id",
    )
    .bind(permission)
    .fetch_all(tx.conn())
    .await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replacement {
    /// Role given to the profiles that have the one deleted.
    successor: Option<Uuid>,
}

/// Deletes a role. The profiles that have it get another one.
async fn delete_role(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(Replacement { successor }): Query<Replacement>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    // Before the profiles, whose new role must not be this one.
    let own: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM kernel.roles WHERE id = $1 AND NOT is_admin AND NOT is_default FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(tx.conn())
    .await?;
    own.ok_or(Error::NotFound)?;
    let role = Setting {
        kind: ROLE,
        within: "",
        key: &id.to_string(),
    };
    uses::check_none(&mut tx, role).await?;
    if let Some(successor) = successor {
        if successor == id {
            return Err(Error::invalid(Reason::UnknownRole).on("successor"));
        }
        check_role(&mut tx, successor, "successor").await?;
    }
    let profiles: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM kernel.profiles WHERE role_id = $1")
            .bind(id)
            .fetch_all(tx.conn())
            .await?;
    if !profiles.is_empty() {
        let successor =
            successor.ok_or_else(|| Error::invalid(Reason::Required).on("successor"))?;
        sqlx::query("UPDATE kernel.profiles SET role_id = $2 WHERE role_id = $1")
            .bind(id)
            .bind(successor)
            .execute(tx.conn())
            .await?;
        events::record_all(&mut tx, objects::PROFILE_UPDATED, &profiles).await?;
    }
    sqlx::query("DELETE FROM kernel.roles WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, objects::ROLE_DELETED, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

fn name_taken(error: sqlx::Error) -> Error {
    match error.as_database_error() {
        Some(database) if database.is_unique_violation() => {
            Error::conflict(Reason::RoleNameTaken).on("name")
        }
        _ => error.into(),
    }
}

/// What a role can grant.
#[derive(Serialize, TS)]
#[ts(export)]
struct Grant {
    /// `<module>.<action>`.
    name: &'static str,
    /// Another one that it goes with, added to the roles that lack it.
    needs: Option<&'static str>,
    /// Roles can limit it to the records of a team, or of the person.
    scoped: bool,
    /// Of what has rights of its own in a type of record: `needs` lets see the record.
    part: Option<Names>,
}

/// Whether the records it lets see have someone in charge.
fn is_scoped(permission: &str, assignments: &[&'static Assignment]) -> bool {
    assignments.iter().any(|one| one.read.name() == permission)
}

/// What roles can grant, and which records have someone in charge, with the
/// objects and the pages that the tenant made, and what it gives rights of its own.
pub async fn grantable(
    tx: &mut TenantTx,
    known: &[Permission],
    assignments: &[&'static Assignment],
) -> Result<(Vec<Permission>, Vec<&'static Assignment>)> {
    let own = own::all(tx).await?;
    let mut permissions = known.to_vec();
    permissions.extend(own.iter().flat_map(|own| own.permissions));
    permissions.extend(own::pages(tx).await?.iter().map(|page| page.read));
    let rights = own::parts(tx).await?.into_iter();
    let rights = rights.filter_map(|part| part.rights);
    permissions.extend(rights.flat_map(|rights| [rights.read, rights.write]));
    let mut all = assignments.to_vec();
    all.extend(own.iter().map(|own| &own.assignment));
    Ok((permissions, all))
}

async fn list_permissions(
    State(db): State<Db>,
    ctx: Context,
    Extension(known): Permissions,
    Extension(assignments): Assignments,
) -> Result<Json<Vec<Grant>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let (known, assignments) = grantable(&mut tx, &known, &assignments).await?;
    let parts = own::parts(&mut tx).await?.into_iter();
    let parts: HashMap<&str, Names> = parts
        .filter_map(|one| Some((one.rights?.read.name(), one.part.names)))
        .collect();
    let grants = known.iter().map(|permission| Grant {
        name: permission.name(),
        needs: permission.needs(),
        scoped: is_scoped(permission.name(), &assignments),
        part: parts.get(permission.name()).copied(),
    });
    Ok(Json(grants.collect()))
}

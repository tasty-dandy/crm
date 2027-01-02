use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};

use axum::extract::{FromRequestParts, Request, State};
use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::middleware::Next;
use axum::response::Response;
use sqlx::types::Json;
use uuid::Uuid;

use super::entrance::{Opening, check_entrance};
use super::sight::{Scopes, Sight};
use super::space::check_entry;
use super::{connections, hash_secret, objects, reports};
use crate::db::SystemTx;
use crate::{Db, Error, Reason, Result, TenantTx, events};

/// Header naming the tenant a signed-in person works on.
const TENANT_HEADER: &str = "x-tenant";

/// Header of whoever accepts what a change does to the views that programs read.
const ACCEPTS_HEADER: &str = "x-accept-broken-views";
/// Header of whoever says that what they save is not one of the records that look like it.
const ANOTHER_HEADER: &str = "x-accept-similar";
/// Why the person goes on in spite of a rule that refuses what they do, in the form of a part
/// of an address.
const OVERRIDE_HEADER: &str = "x-override-reason";
/// How its errors name it.
const OVERRIDE_REASON: &str = "override_reason";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    /// Granted to every member of the tenant.
    Member,
    /// Only granted to administrators.
    Admin,
    /// Granted by roles, and to administrators.
    Grantable {
        name: &'static str,
        /// Another one, without which it is of no use. Roles have both.
        needs: Option<&'static str>,
    },
}

impl Permission {
    /// `name` is `<module>.<action>`. Screens have a text for each.
    pub const fn new(name: &'static str) -> Self {
        Self::Grantable { name, needs: None }
    }

    /// The same, for what makes no sense without `needed`: nobody changes
    /// records that they do not see.
    pub const fn needing(name: &'static str, needed: Self) -> Self {
        Self::Grantable {
            name,
            needs: Some(needed.name()),
        }
    }

    pub const fn name(&self) -> &'static str {
        match self {
            Self::Member => "member",
            Self::Admin => "admin",
            Self::Grantable { name, .. } => name,
        }
    }

    pub const fn needs(&self) -> Option<&'static str> {
        match self {
            Self::Member | Self::Admin => None,
            Self::Grantable { needs, .. } => *needs,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Context {
    pub(crate) tenant_id: Uuid,
    /// Recorded in the history of every change.
    pub(crate) actor: String,
    /// The program that works for the person, if it is not them.
    pub(crate) connection: Option<Uuid>,
    /// Told before they take something from a view that programs read: see
    /// [`crate::view_reads`]. Only a person, until they accept it.
    pub(crate) is_warned: bool,
    /// Asked before a record that looks like another one is saved. Only a person, until they
    /// say that it is another one: see [`Module::ask`](crate::Module::ask).
    pub(crate) is_asked: bool,
    pub(crate) rights: Rights,
    /// That of the profile of the person. None for whoever has all of them, even through a
    /// program that has not every right.
    pub(crate) role: Option<Uuid>,
    pub(crate) sight: Sight,
    /// Why they go on in spite of a rule that refuses what they do: see
    /// [`Context::overriding`].
    pub(crate) overrides: Option<Arc<Override>>,
}

/// Why someone goes on in spite of a rule, for the first thing that they do and nothing else.
#[derive(Debug)]
pub(crate) struct Override {
    reason: String,
    /// The record and what was done to it, once it served.
    used: Mutex<Option<(Uuid, String)>>,
}

#[derive(Clone, Debug)]
pub(crate) enum Rights {
    Everything,
    Granted(Arc<HashSet<String>>),
}

impl Rights {
    pub fn allows(&self, permission: Permission) -> bool {
        match (self, permission) {
            (Self::Everything, _) | (_, Permission::Member) => true,
            (Self::Granted(_), Permission::Admin) => false,
            (Self::Granted(names), Permission::Grantable { name, .. }) => names.contains(name),
        }
    }

    /// The same for one that roles can give, by its name.
    pub fn has(&self, name: &str) -> bool {
        match self {
            Self::Everything => true,
            Self::Granted(names) => names.contains(name),
        }
    }
}

impl Context {
    /// Unrestricted access, for the kernel's own operations.
    pub(crate) fn unrestricted(tenant_id: Uuid, actor: impl Into<String>) -> Self {
        Self {
            tenant_id,
            actor: actor.into(),
            connection: None,
            is_warned: false,
            is_asked: false,
            rights: Rights::Everything,
            role: None,
            sight: Sight::default(),
            overrides: None,
        }
    }

    /// The same person or program, with every right here. Only to read.
    pub(crate) fn seeing_all(&self) -> Self {
        Self {
            rights: Rights::Everything,
            sight: Sight::default(),
            overrides: None,
            ..self.clone()
        }
    }

    /// The same, who goes on in spite of a rule that refuses what they do, and says why.
    /// For a single thing that they do. Whoever keeps the rule says if they can.
    pub fn overriding(self, reason: String) -> Result<Self> {
        let reason = crate::text::required(OVERRIDE_REASON, reason)?;
        Ok(Self {
            overrides: Some(Arc::new(Override {
                reason,
                used: Mutex::new(None),
            })),
            ..self
        })
    }

    /// Why they go on in spite of a rule that refuses this, if they asked to. It serves once:
    /// nothing else that the same request does goes through.
    pub fn overrides(&self, record: Uuid, act: &str) -> Option<&str> {
        let asked = self.overrides.as_deref()?;
        let mut used = asked.used.lock().unwrap_or_else(PoisonError::into_inner);
        let (of, what) = used.get_or_insert_with(|| (record, act.to_owned()));
        (*of == record && what == act).then_some(&asked.reason)
    }

    /// The same person or program, with every right in another tenant.
    pub(crate) fn of(&self, tenant_id: Uuid) -> Self {
        Self {
            connection: self.connection,
            ..Self::unrestricted(tenant_id, self.actor.clone())
        }
    }

    /// A program does it for the person: it never does what only people can.
    pub fn is_program(&self) -> bool {
        self.connection.is_some()
    }

    pub fn tenant_id(&self) -> Uuid {
        self.tenant_id
    }

    /// Who it is, as the events tell it: to come back as them later, with
    /// [`come_back_as`](super::come_back_as).
    pub fn actor(&self) -> &str {
        &self.actor
    }

    /// The connection that works for them, if one does.
    pub fn connection(&self) -> Option<Uuid> {
        self.connection
    }

    /// The person, even when a program works for them. `None` for an access token.
    pub fn user_id(&self) -> Option<Uuid> {
        self.actor.strip_prefix("user:")?.parse().ok()
    }

    pub fn allows(&self, permission: Permission) -> bool {
        self.rights.allows(permission)
    }

    /// Whether this is one of theirs. Whoever has every right has every role.
    pub fn has_role(&self, among: &[Uuid]) -> bool {
        match self.rights {
            Rights::Everything => true,
            Rights::Granted(_) => self.role.is_none_or(|role| among.contains(&role)),
        }
    }

    /// [`Db::begin`] already does it for one permission.
    pub fn require(&self, permission: Permission) -> Result<()> {
        if self.allows(permission) {
            Ok(())
        } else {
            Err(Error::forbidden(Reason::MissingPermission {
                permission: permission.name(),
            }))
        }
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Context {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self> {
        parts
            .extensions
            .get::<Context>()
            .cloned()
            .ok_or(Error::Unauthorized)
    }
}

pub(super) fn bearer(headers: &HeaderMap) -> Result<&str> {
    headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
        .map(|(_, token)| token.trim())
        .ok_or(Error::Unauthorized)
}

/// Where the calls made for programs are, under `/api`.
pub(crate) const PUBLISHED: &str = "/v1";

/// Where agents call them, by MCP: always with a POST, even to read. What changes something
/// there has to call [`check_entry`] itself.
pub(super) const BY_AGENTS: &str = "/v1/mcp";

const FOR_SCREENS: &str = "This address is for the screens of the CRM. Programs call those \
     under /api/v1, told in /api/v1/openapi.json.";

pub(crate) async fn authenticate(
    State(db): State<Db>,
    mut request: Request,
    next: Next,
) -> Result<Response> {
    if connections::has_key(&request.uri().to_string()) {
        return Err(Error::invalid(Reason::KeyInAddress));
    }
    let published = (request.uri().path().strip_prefix(PUBLISHED))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    let by_agents = request.uri().path() == BY_AGENTS;
    let for_reports = reports::is_for_reports(request.uri().path());
    let token = if for_reports {
        reports::presented(request.headers())?
    } else {
        Cow::Borrowed(bearer(request.headers())?)
    };
    let token = token.as_ref();
    let tenant_id = match request.headers().get(TENANT_HEADER) {
        None => None,
        Some(value) => Some(
            value
                .to_str()
                .ok()
                .and_then(|value| Uuid::parse_str(value).ok())
                .ok_or_else(|| Error::invalid(Reason::InvalidTenant).on("X-Tenant"))?,
        ),
    };
    let mut context = if token.starts_with("crm_") {
        api_token(&db, token, tenant_id).await?
    } else if connections::is_program(token) {
        let found = connections::authenticate(&db, token, tenant_id, by_agents).await;
        match found {
            // Nothing tells the key of another tenant from one that does not work.
            Err(Error::Forbidden(_)) if for_reports => return Err(Error::Unauthorized),
            found => found?,
        }
    } else {
        session(&db, token, tenant_id).await?
    };
    // What the screens call changes with them: no program can rely on it.
    if context.connection.is_some() && !published {
        return Err(Error::forbidden(Reason::ForScreens {
            message: FOR_SCREENS,
        }));
    }
    if request.headers().contains_key(ACCEPTS_HEADER) {
        context.is_warned = false;
    }
    if request.headers().contains_key(ANOTHER_HEADER) {
        context.is_asked = false;
    }
    if let Some(reason) = request.headers().get(OVERRIDE_HEADER) {
        // In the form of an address: a header only has plain letters.
        let reason = percent_encoding::percent_decode(reason.as_bytes()).decode_utf8_lossy();
        context = context.overriding(reason.into_owned())?;
    }
    if !by_agents {
        check_entry(&db, context.tenant_id, request.method()).await?;
    }
    request.extensions_mut().insert(context);
    Ok(next.run(request).await)
}

async fn api_token(db: &Db, token: &str, requested: Option<Uuid>) -> Result<Context> {
    let hash = hash_secret(token);
    let mut tx = db.system().begin().await?;
    sqlx::query("SELECT set_config('app.presented_secret', $1, true)")
        .bind(&hash)
        .execute(&mut *tx)
        .await?;
    let (tenant_id, label): (Uuid, String) = sqlx::query_as(
        "SELECT tenant_id, label FROM system.api_tokens
         WHERE token_hash = $1 AND revoked_at IS NULL",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::Unauthorized)?;
    if requested.is_some_and(|requested| requested != tenant_id) {
        return Err(Error::forbidden(Reason::OtherTenantToken));
    }
    Ok(Context::unrestricted(tenant_id, format!("token:{label}")))
}

/// What a member is in the tenant. Read at each request: a change of profile or a removal
/// applies at once.
pub(super) struct Standing {
    /// None for an administrator, who has all of them.
    pub role: Option<Uuid>,
    pub rights: Rights,
    pub sight: Sight,
}

impl Standing {
    /// `None` for whoever is no longer a member.
    pub async fn read(tx: &mut TenantTx, user_id: Uuid) -> Result<Option<Self>> {
        let Some((role, rights, scopes)) = role_of(tx, user_id).await? else {
            return Ok(None);
        };
        Ok(Some(Self {
            role,
            rights,
            sight: Sight::read(tx, user_id, scopes).await?,
        }))
    }
}

/// The role of a member, what it allows, and which records it limits them to. The role is
/// `None` for an administrator, and everything is `None` for whoever is no longer a member.
pub(super) async fn role_of(
    tx: &mut TenantTx,
    user_id: Uuid,
) -> Result<Option<(Option<Uuid>, Rights, Scopes)>> {
    type Role = (Uuid, bool, Vec<String>, Json<Scopes>);
    let role: Option<Role> = sqlx::query_as(
        "SELECT r.id, r.is_admin, r.permissions, r.scopes
         FROM kernel.members m JOIN kernel.profiles p ON p.id = m.profile_id
              JOIN kernel.roles r ON r.id = p.role_id
         WHERE m.user_id = $1 AND m.active",
    )
    .bind(user_id)
    .fetch_optional(tx.conn())
    .await?;
    Ok(role.map(|(role, is_admin, permissions, Json(scopes))| {
        if is_admin {
            return (None, Rights::Everything, Scopes::new());
        }
        let granted = Arc::new(permissions.into_iter().collect());
        (Some(role), Rights::Granted(granted), scopes)
    }))
}

async fn session(db: &Db, token: &str, tenant_id: Option<Uuid>) -> Result<Context> {
    let mut tx = db.system().begin().await?;
    let (user_id, group_id, only, provider_id, code_given, owes_terms) = sqlx::query_as(
        "SELECT user_id, group_id, tenant_id, provider_id, code_given,
                system.owes_terms(user_id)
         FROM system.sessions
         WHERE token_hash = $1 AND expires_at > now()",
    )
    .bind(hash_secret(token))
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::Unauthorized)?;
    let tenant_id =
        tenant_id.ok_or_else(|| Error::invalid(Reason::MissingTenant).on("X-Tenant"))?;
    drop(tx);
    if owes_terms {
        return Err(Error::forbidden(Reason::TermsToAccept));
    }
    let opening = Opening {
        group_id,
        tenant_id: only,
        provider_id,
        code_given,
    };
    check_entrance(db, &opening, tenant_id, user_id).await?;

    let mut tx = begin_reading(db, tenant_id).await?;
    let standing = Standing::read(&mut tx, user_id).await?;
    let Standing {
        role,
        rights,
        sight,
    } = standing.ok_or_else(no_access)?;
    Ok(Context {
        sight,
        tenant_id,
        actor: format!("user:{user_id}"),
        connection: None,
        is_warned: true,
        is_asked: true,
        role,
        rights,
        overrides: None,
    })
}

/// To read what is needed to let someone in.
pub(super) async fn begin_reading(db: &Db, tenant_id: Uuid) -> Result<TenantTx> {
    let context = Context::unrestricted(tenant_id, "sign-in");
    db.begin(&context, Permission::Member).await
}

pub(super) fn no_access() -> Error {
    Error::forbidden(Reason::NoAccess)
}

/// Whether a person may enter a tenant. Their role there is in its database.
pub(super) async fn check_access(db: &Db, tenant_id: Uuid, user_id: Uuid) -> Result<()> {
    let context = Context::unrestricted(tenant_id, "sign-in");
    let mut tx = db.begin_system(&context, Permission::Member).await?;
    if has_access(&mut tx, user_id).await? {
        Ok(())
    } else {
        Err(no_access())
    }
}

pub(super) async fn has_access(tx: &mut SystemTx, user_id: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM system.accesses
                        WHERE tenant_id = system.current_tenant() AND user_id = $1)",
    )
    .bind(user_id)
    .fetch_one(tx.conn())
    .await?)
}

/// Lets a person in. They must already be a member in the database of the
/// tenant: stopped in between, nobody enters without a role.
pub(super) async fn grant(tx: &mut SystemTx, user_id: Uuid) -> Result<()> {
    sqlx::query("INSERT INTO system.accesses (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(user_id)
        .execute(tx.conn())
        .await?;
    events::record_system(tx, objects::ACCESS_GRANTED, user_id).await
}

/// To do before anything in the database of the tenant.
pub(super) async fn withdraw(tx: &mut SystemTx, user_id: Uuid) -> Result<()> {
    sqlx::query(
        "DELETE FROM system.accesses WHERE tenant_id = system.current_tenant() AND user_id = $1",
    )
    .bind(user_id)
    .execute(tx.conn())
    .await?;
    // For good: those of the programs that worked for them do not come back with it.
    sqlx::query(
        "DELETE FROM system.connection_keys
         WHERE tenant_id = system.current_tenant() AND user_id = $1",
    )
    .bind(user_id)
    .execute(tx.conn())
    .await?;
    sqlx::query(
        "DELETE FROM system.agent_grants
         WHERE tenant_id = system.current_tenant() AND user_id = $1",
    )
    .bind(user_id)
    .execute(tx.conn())
    .await?;
    events::record_system(tx, objects::ACCESS_WITHDRAWN, user_id).await
}

//! Connecting an agent by signing in, without copying a key: OAuth 2.1, as MCP asks for.
//!
//! An agent given the address of the CRM finds [where to go](discovery), introduces itself
//! ([`register`]), and sends the person to the screen « Autoriser un agent ». There the
//! person chooses a tenant and an access profile ([`authorize`]). The agent comes back with
//! the code that this gives, and with a secret that only it has ([`token`]): this makes an
//! ordinary [connection](super::connections), of the kind `agent`.
//!
//! - All of it is at the general address: one for every tenant.
//! - The tokens only open the address of the agents. They are never stored, only their hash.
//! - A token that gets others is good once. Seen again later, someone else has it: the
//!   connection is cut off.

use std::sync::Arc;

use axum::extract::rejection::{FormRejection, JsonRejection};
use axum::extract::{Request, State};
use axum::http::header::{CACHE_CONTROL, WWW_AUTHENTICATE};
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Form, Router};
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use openidconnect::url::{Host, Url};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use ts_rs::TS;
use uuid::Uuid;

use super::access::{BY_AGENTS, begin_reading, has_access, role_of};
use super::access_profiles::{self, CONNECT_AGENT};
use super::sign_in::{Services, SignedIn, Tenant, profile};
use super::{
    ClientAddress, Context, Oidc, Permission, connections, count_attempt, hash_secret, new_secret,
    reports,
};
use crate::db::SystemTx;
use crate::http::Json;
use crate::{Db, Error, Reason, Result};

/// Start of what opens the CRM for an agent.
pub const ACCESS: &str = "crmagent";
/// Start of what gets a new one.
pub const REFRESH: &str = "crmrenew";
/// Start of what the person brings back to the agent.
const CODE: &str = "crmcode";

/// In seconds. Whatever it lasts, the rights are read at each call.
const ACCESS_LASTS: i32 = 3600;
/// From the same network address. An agent used by many people always comes from the same.
const MAX_REGISTRATIONS: i32 = 100;
const MAX_ADDRESSES: usize = 10;
const MAX_ADDRESS: usize = 2000;
const MAX_NAME: usize = 80;

/// The screen « Autoriser un agent ».
const SCREEN: &str = "/autoriser";
const RESOURCE: &str = "/.well-known/oauth-protected-resource";

/// Where agents learn how to sign in, before they have anything. Known to everyone.
pub fn discovery(oidc: Arc<Oidc>) -> Router {
    Router::new()
        .route(RESOURCE, get(resource))
        // Where an agent looks for it by itself.
        .route(&format!("{RESOURCE}/api{BY_AGENTS}"), get(resource))
        .route("/.well-known/oauth-authorization-server", get(server))
        .with_state(oidc)
}

/// What agents call by themselves, without anyone signed in.
pub fn routes(db: Db, oidc: Arc<Oidc>) -> Router {
    Router::new()
        .route("/register", post(register))
        .route("/token", post(token))
        .with_state(Services { db, oidc })
}

/// What the screen needs before a tenant is chosen.
pub fn screen_routes() -> Router<Services> {
    Router::new()
        .route("/agents/preview", post(preview))
        .route("/agents/tenants", get(tenants))
}

/// The same once it is.
pub fn tenant_routes() -> Router<Db> {
    Router::new().route("/agents/authorize", post(authorize))
}

fn origin(oidc: &Oidc) -> Result<String> {
    oidc.general_origin().ok_or(Error::NotFound)
}

/// What the tokens open, and nothing else.
fn address(origin: &str) -> String {
    format!("{origin}/api{BY_AGENTS}")
}

/// RFC 9728.
async fn resource(State(oidc): State<Arc<Oidc>>) -> Result<Json<Value>> {
    let origin = origin(&oidc)?;
    Ok(Json(json!({
        "resource": address(&origin),
        "authorization_servers": [origin],
        "bearer_methods_supported": ["header"],
        "resource_name": "CRM",
    })))
}

/// RFC 8414.
async fn server(State(oidc): State<Arc<Oidc>>) -> Result<Json<Value>> {
    let origin = origin(&oidc)?;
    Ok(Json(json!({
        "issuer": origin,
        "authorization_endpoint": format!("{origin}{SCREEN}"),
        "token_endpoint": format!("{origin}/api/oauth/token"),
        "registration_endpoint": format!("{origin}/api/oauth/register"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"],
        "authorization_response_iss_parameter_supported": true,
    })))
}

/// Tells an agent that is not let in where to start. Around what is under `/api`.
pub async fn tell_where(
    State(oidc): State<Arc<Oidc>>,
    mut request: Request,
    next: Next,
) -> Response {
    let by_agents = request.uri().path() == BY_AGENTS;
    let for_reports = reports::is_for_reports(request.uri().path());
    if for_reports {
        let called = reports::CalledAt::read(oidc.general_origin(), &request);
        request.extensions_mut().insert(called);
    }
    let mut response = next.run(request).await;
    if by_agents
        && response.status() == StatusCode::UNAUTHORIZED
        && let Ok(origin) = origin(&oidc)
    {
        let told = format!("Bearer resource_metadata=\"{origin}{RESOURCE}/api{BY_AGENTS}\"");
        if let Ok(told) = HeaderValue::from_str(&told) {
            response.headers_mut().insert(WWW_AUTHENTICATE, told);
        }
    }
    // A spreadsheet only asks for the key once it is told how.
    if for_reports && response.status() == StatusCode::UNAUTHORIZED {
        let told = HeaderValue::from_static("Basic realm=\"CRM\", charset=\"UTF-8\"");
        response.headers_mut().insert(WWW_AUTHENTICATE, told);
    }
    response
}

/// A refusal, in the words of the protocol.
#[derive(Debug)]
struct Refused {
    status: StatusCode,
    error: &'static str,
    /// For whoever writes the agent.
    description: &'static str,
}

fn refused(error: &'static str, description: &'static str) -> Refused {
    Refused {
        status: StatusCode::BAD_REQUEST,
        error,
        description,
    }
}

/// The same whatever is wrong with what the agent brings.
fn nothing_granted() -> Refused {
    refused("invalid_grant", "unknown, expired or already used")
}

impl From<Error> for Refused {
    fn from(error: Error) -> Self {
        let (status, error) = match error {
            Error::TooManyAttempts => (StatusCode::TOO_MANY_REQUESTS, "temporarily_unavailable"),
            other => match other.answer().0 {
                StatusCode::SERVICE_UNAVAILABLE => {
                    (StatusCode::SERVICE_UNAVAILABLE, "temporarily_unavailable")
                }
                _ => (StatusCode::INTERNAL_SERVER_ERROR, "server_error"),
            },
        };
        Self {
            status,
            error,
            description: "try again later",
        }
    }
}

impl From<sqlx::Error> for Refused {
    fn from(error: sqlx::Error) -> Self {
        Error::from(error).into()
    }
}

impl IntoResponse for Refused {
    fn into_response(self) -> Response {
        let body = json!({ "error": self.error, "error_description": self.description });
        private(self.status, body)
    }
}

/// What nobody on the way may keep.
fn private(status: StatusCode, body: Value) -> Response {
    (status, [(CACHE_CONTROL, "no-store")], axum::Json(body)).into_response()
}

/// RFC 7591. What is not here is not supported, and the answer says what is.
#[derive(Deserialize)]
struct Registration {
    client_name: Option<String>,
    #[serde(default)]
    redirect_uris: Vec<String>,
}

/// An agent introduces itself. Anyone can, under any name: the screen shows where it goes.
async fn register(
    State(Services { db, .. }): State<Services>,
    from: Option<Extension<ClientAddress>>,
    input: std::result::Result<axum::Json<Registration>, JsonRejection>,
) -> std::result::Result<Response, Refused> {
    let Ok(axum::Json(input)) = input else {
        return Err(refused("invalid_client_metadata", "not readable"));
    };
    let uris = input.redirect_uris;
    if uris.is_empty() || uris.len() > MAX_ADDRESSES || !uris.iter().all(|uri| is_safe(uri)) {
        let expected = "1 to 10 addresses, in https or on this machine";
        return Err(refused("invalid_redirect_uri", expected));
    }
    let name = shown_name(input.client_name.as_deref().unwrap_or_default());
    let from = from.map_or(ClientAddress::UNKNOWN, |Extension(address)| address);
    let place = format!("agent {}", from.place());
    count_attempt(db.system(), &place, MAX_REGISTRATIONS).await?;
    sqlx::query(
        "DELETE FROM system.agent_clients
         WHERE let_in_at IS NULL AND created_at < now() - interval '30 days'",
    )
    .execute(db.system())
    .await?;
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO system.agent_clients (id, name, redirect_uris) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(&name)
        .bind(&uris)
        .execute(db.system())
        .await?;
    let body = json!({
        "client_id": id,
        "client_name": name,
        "redirect_uris": uris,
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
    });
    Ok(private(StatusCode::CREATED, body))
}

/// The name that an agent gives itself, without what would hide or turn around the text.
fn shown_name(given: &str) -> String {
    let hidden = |letter: &char| {
        letter.is_control()
            || matches!(letter, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}' | '\u{FEFF}')
    };
    let plain: String = given.chars().filter(|letter| !hidden(letter)).collect();
    let name: String = plain.trim().chars().take(MAX_NAME).collect();
    if name.is_empty() {
        "Agent".to_owned()
    } else {
        name
    }
}

/// Whether the address is on the machine of the person, as for an agent in a terminal.
fn is_local(url: &Url) -> bool {
    url.scheme() == "http"
        && match url.host() {
            Some(Host::Domain(name)) => name == "localhost",
            Some(Host::Ipv4(address)) => address.is_loopback(),
            Some(Host::Ipv6(address)) => address.is_loopback(),
            None => false,
        }
}

/// Whether a person may be sent there with a code: never in clear on a network.
fn is_safe(uri: &str) -> bool {
    uri.len() <= MAX_ADDRESS
        && Url::parse(uri).is_ok_and(|url| {
            (url.scheme() == "https" || is_local(&url))
                && url.fragment().is_none()
                && url.username().is_empty()
                && url.password().is_none()
        })
}

/// Whether `asked` is the address that the agent declared. On the machine of the person,
/// the port is another one each time (RFC 8252).
fn is_declared(declared: &str, asked: &str) -> bool {
    if declared == asked {
        return true;
    }
    let (Ok(mut declared), Ok(mut asked)) = (Url::parse(declared), Url::parse(asked)) else {
        return false;
    };
    is_local(&declared)
        && is_local(&asked)
        && declared.set_port(None).is_ok()
        && asked.set_port(None).is_ok()
        && declared == asked
}

/// What an agent writes in the address where it sends the person.
#[derive(Deserialize, TS)]
#[ts(export)]
struct AgentRequest {
    response_type: Option<String>,
    client_id: Option<String>,
    redirect_uri: Option<String>,
    state: Option<String>,
    code_challenge: Option<String>,
    code_challenge_method: Option<String>,
    /// What it wants to open.
    resource: Option<String>,
}

/// A request that can be accepted.
struct Checked {
    client: Uuid,
    /// As it calls itself.
    name: String,
    redirect_uri: String,
    /// The same, to write what goes with it.
    back: Url,
    state: Option<String>,
    challenge: String,
}

impl AgentRequest {
    /// Whatever is wrong, nobody is sent anywhere: the address may be that of someone else.
    async fn check(self, db: &Db, origin: &str) -> Result<Checked> {
        let invalid = || Error::invalid(Reason::InvalidAgentRequest);
        let client = self.client_id.and_then(|id| Uuid::parse_str(&id).ok());
        let client = client.ok_or_else(invalid)?;
        let (name, declared): (String, Vec<String>) =
            sqlx::query_as("SELECT name, redirect_uris FROM system.agent_clients WHERE id = $1")
                .bind(client)
                .fetch_optional(db.system())
                .await?
                .ok_or_else(invalid)?;
        let redirect_uri = self.redirect_uri.ok_or_else(invalid)?;
        let challenge = self.code_challenge.ok_or_else(invalid)?;
        let is_expected = declared.iter().any(|one| is_declared(one, &redirect_uri))
            && self.response_type.as_deref() == Some("code")
            && self.code_challenge_method.as_deref() == Some("S256")
            && is_challenge(&challenge)
            && self.resource.is_none_or(|asked| opens(&asked, origin));
        if !is_expected {
            return Err(invalid());
        }
        Ok(Checked {
            client,
            name,
            back: Url::parse(&redirect_uri).map_err(|_| invalid())?,
            redirect_uri,
            state: self.state,
            challenge,
        })
    }
}

impl Checked {
    /// Where to send the person back, with an answer for the agent.
    fn answer(&self, origin: &str, name: &str, value: &str) -> String {
        let mut back = self.back.clone();
        let mut query = back.query_pairs_mut();
        query.append_pair(name, value);
        if let Some(state) = &self.state {
            query.append_pair("state", state);
        }
        // RFC 9207: tells the agent who answers.
        query.append_pair("iss", origin);
        drop(query);
        back.into()
    }
}

/// A SHA-256, as it is written there.
fn is_challenge(text: &str) -> bool {
    let bytes = BASE64_URL_SAFE_NO_PAD.decode(text);
    bytes.is_ok_and(|bytes| bytes.len() == 32)
}

/// Whether what an agent wants to open is the only thing that it can.
fn opens(asked: &str, origin: &str) -> bool {
    let plain = |text: &str| Url::parse(text.trim_end_matches('/')).ok();
    plain(asked).is_some_and(|asked| Some(asked) == plain(&address(origin)))
}

/// Who asks, for the person who decides.
#[derive(Serialize, TS)]
#[ts(export)]
struct AskingAgent {
    /// As it calls itself: nobody checked it.
    name: String,
    /// The site where the person goes back. This one is checked.
    returns_to: String,
    /// Where to send the person who refuses.
    refusal: String,
}

/// Before signing in: a request that is not valid is told at once.
async fn preview(
    State(Services { db, oidc }): State<Services>,
    Json(input): Json<AgentRequest>,
) -> Result<Json<AskingAgent>> {
    let origin = origin(&oidc)?;
    let asked = input.check(&db, &origin).await?;
    Ok(Json(AskingAgent {
        returns_to: asked.back.host_str().unwrap_or_default().to_owned(),
        refusal: asked.answer(&origin, "error", "access_denied"),
        name: asked.name,
    }))
}

/// A tenant that the person may enter.
#[derive(Serialize, TS)]
#[ts(export)]
struct AgentTenant {
    #[serde(flatten)]
    tenant: Tenant,
    /// Whether their role there lets them connect an agent.
    allowed: bool,
}

/// How the person signed in is checked later, in the tenant that they choose: it then says
/// what is missing.
async fn tenants(
    State(Services { db, .. }): State<Services>,
    signed_in: SignedIn,
) -> Result<Json<Vec<AgentTenant>>> {
    let person = signed_in.user.id;
    let only = signed_in.only_tenant();
    let all = profile(&db, signed_in.user, only).await?.tenants;
    let (mut shown, mut out_of_reach) = (Vec::new(), None);
    for tenant in all {
        let role = async {
            let mut tx = begin_reading(&db, tenant.id).await?;
            role_of(&mut tx, person).await
        };
        match role.await {
            Ok(role) => shown.push(AgentTenant {
                allowed: role.is_some_and(|(_, rights, _)| rights.allows(CONNECT_AGENT)),
                tenant,
            }),
            // The others still work.
            Err(error) => out_of_reach = Some(error),
        }
    }
    match out_of_reach {
        // It may be the one where the person has the right.
        Some(error) if !shown.iter().any(|one| one.allowed) => Err(error),
        _ => Ok(Json(shown)),
    }
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct AgentAuthorization {
    request: AgentRequest,
    access_profile_id: Uuid,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct AuthorizedAgent {
    /// Where to send the person, with the code that the agent waits for.
    address: String,
}

/// The person accepts, in the tenant that they chose. Nothing works yet: the connection is
/// made when the agent comes for it.
async fn authorize(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
    Json(input): Json<AgentAuthorization>,
) -> Result<Json<AuthorizedAgent>> {
    let person = connections::by_themselves(&ctx)?;
    let mut tx = db.begin(&ctx, CONNECT_AGENT).await?;
    let origin = origin(&oidc)?;
    let asked = input.request.check(&db, &origin).await?;
    let profile = input.access_profile_id;
    access_profiles::check(&mut tx, person, profile, "access_profile_id").await?;
    drop(tx);
    let code = new_secret(CODE);
    let mut system = db.begin_system(&ctx, Permission::Member).await?;
    sqlx::query("DELETE FROM system.agent_codes WHERE expires_at <= now()")
        .execute(system.conn())
        .await?;
    sqlx::query(
        "INSERT INTO system.agent_codes (code_hash, user_id, client_id, redirect_uri, challenge,
                                         access_profile_id, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, now() + interval '1 minute')",
    )
    .bind(hash_secret(&code))
    .bind(person)
    .bind(asked.client)
    .bind(&asked.redirect_uri)
    .bind(&asked.challenge)
    .bind(profile)
    .execute(system.conn())
    .await?;
    sqlx::query("UPDATE system.agent_clients SET let_in_at = now() WHERE id = $1")
        .bind(asked.client)
        .execute(system.conn())
        .await?;
    system.commit().await?;
    Ok(Json(AuthorizedAgent {
        address: asked.answer(&origin, "code", &code),
    }))
}

#[derive(Deserialize)]
struct TokenInput {
    grant_type: Option<String>,
    client_id: Option<Uuid>,
    code: Option<String>,
    redirect_uri: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
    resource: Option<String>,
}

/// What an agent is given, in exchange for a code or for what gets new ones.
struct Given {
    access: String,
    refresh: String,
}

impl Given {
    fn new() -> Self {
        Self {
            access: new_secret(ACCESS),
            refresh: new_secret(REFRESH),
        }
    }

    async fn keep(&self, system: &mut SystemTx, grant: Uuid) -> Result<()> {
        sqlx::query(
            "INSERT INTO system.agent_tokens (token_hash, grant_id, kind, expires_at)
             VALUES ($1, $3, 'access', now() + make_interval(secs => $4)),
                    ($2, $3, 'refresh', NULL)",
        )
        .bind(hash_secret(&self.access))
        .bind(hash_secret(&self.refresh))
        .bind(grant)
        .bind(ACCESS_LASTS)
        .execute(system.conn())
        .await?;
        Ok(())
    }
}

/// The agent comes by itself: the person is not there any more.
async fn token(
    State(Services { db, oidc }): State<Services>,
    input: std::result::Result<Form<TokenInput>, FormRejection>,
) -> std::result::Result<Response, Refused> {
    let Ok(Form(input)) = input else {
        return Err(refused("invalid_request", "not readable"));
    };
    let origin = origin(&oidc)?;
    if (input.resource.as_deref()).is_some_and(|asked| !opens(asked, &origin)) {
        return Err(refused("invalid_target", "not an address of the CRM"));
    }
    let Some(client) = input.client_id else {
        return Err(refused("invalid_request", "client_id is missing"));
    };
    let missing = |what| refused("invalid_request", what);
    let given = match input.grant_type.as_deref() {
        Some("authorization_code") => {
            let code = input.code.ok_or_else(|| missing("code is missing"))?;
            let redirect_uri = input.redirect_uri;
            let redirect_uri = redirect_uri.ok_or_else(|| missing("redirect_uri is missing"))?;
            let verifier = input.code_verifier;
            let verifier = verifier.ok_or_else(|| missing("code_verifier is missing"))?;
            exchange(&db, client, &code, &redirect_uri, &verifier).await?
        }
        Some("refresh_token") => {
            let old = input.refresh_token;
            let old = old.ok_or_else(|| missing("refresh_token is missing"))?;
            renew(&db, client, &old).await?
        }
        _ => {
            let known = "authorization_code or refresh_token";
            return Err(refused("unsupported_grant_type", known));
        }
    };
    let body = json!({
        "access_token": given.access,
        "token_type": "Bearer",
        "expires_in": ACCESS_LASTS,
        "refresh_token": given.refresh,
    });
    Ok(private(StatusCode::OK, body))
}

/// The tenant of a code or of a token, for whoever has it.
async fn tenant_of(db: &Db, query: &'static str, hash: &str) -> Result<Option<Uuid>> {
    let mut tx = db.system().begin().await?;
    sqlx::query("SELECT set_config('app.presented_secret', $1, true)")
        .bind(hash)
        .execute(&mut *tx)
        .await?;
    let found = sqlx::query_scalar(query).bind(hash);
    Ok(found.fetch_optional(&mut *tx).await?)
}

/// Makes the connection that the person accepted.
async fn exchange(
    db: &Db,
    client: Uuid,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> std::result::Result<Given, Refused> {
    #[derive(sqlx::FromRow)]
    struct Accepted {
        user_id: Uuid,
        client_id: Uuid,
        redirect_uri: String,
        challenge: String,
        access_profile_id: Uuid,
        name: String,
    }
    let hash = hash_secret(code);
    let found = "SELECT tenant_id FROM system.agent_codes WHERE code_hash = $1";
    let tenant = tenant_of(db, found, &hash).await?;
    let tenant = tenant.ok_or_else(nothing_granted)?;
    let reading = Context::unrestricted(tenant, "sign-in");
    let mut system = db.begin_system(&reading, Permission::Member).await?;
    // Deleted whatever follows: a code is only good once.
    let accepted: Option<Accepted> = sqlx::query_as(
        "DELETE FROM system.agent_codes o USING system.agent_clients c
         WHERE o.code_hash = $1 AND c.id = o.client_id AND o.expires_at > now()
         RETURNING o.user_id, o.client_id, o.redirect_uri, o.challenge, o.access_profile_id,
                   c.name",
    )
    .bind(&hash)
    .fetch_optional(system.conn())
    .await?;
    system.commit().await?;
    let proof = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(verifier));
    let accepted = accepted
        .filter(|one| one.client_id == client && one.redirect_uri == redirect_uri)
        .filter(|one| one.challenge == proof)
        .ok_or_else(nothing_granted)?;

    // As if the person did it now: they may have lost the right meanwhile.
    let person = accepted.user_id;
    let ctx = Context::unrestricted(tenant, format!("user:{person}"));
    let mut system = db.begin_system(&ctx, Permission::Member).await?;
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let may = role_of(&mut tx, person).await?;
    let may = may.is_some_and(|(_, rights, _)| rights.allows(CONNECT_AGENT));
    if !may || !has_access(&mut system, person).await? {
        return Err(nothing_granted());
    }
    let profile = accepted.access_profile_id;
    match access_profiles::check(&mut tx, person, profile, "access_profile_id").await {
        // Deleted meanwhile.
        Err(Error::Invalid(_)) => return Err(nothing_granted()),
        other => other?,
    }
    let id = connections::add_agent(&mut tx, person, &accepted.name, profile).await?;
    sqlx::query("INSERT INTO system.agent_grants (id, user_id, client_id) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(person)
        .bind(client)
        .execute(system.conn())
        .await?;
    let given = Given::new();
    given.keep(&mut system, id).await?;
    // First: alone, a hash opens nothing.
    system.commit().await?;
    tx.commit().await?;
    Ok(given)
}

/// Gives new tokens for the one that is for this. It does not look at the rights: whoever
/// gets theirs back does not connect their agent again.
async fn renew(db: &Db, client: Uuid, old: &str) -> std::result::Result<Given, Refused> {
    let hash = hash_secret(old);
    let found = "SELECT tenant_id FROM system.agent_tokens WHERE token_hash = $1";
    let tenant = tenant_of(db, found, &hash).await?;
    let tenant = tenant.ok_or_else(nothing_granted)?;
    let ctx = Context::unrestricted(tenant, "system:agents");
    let mut system = db.begin_system(&ctx, Permission::Member).await?;
    // Locked: once it is cut off, no token is added.
    let grant: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, client_id FROM system.agent_grants
         WHERE id = (SELECT grant_id FROM system.agent_tokens
                     WHERE token_hash = $1 AND kind = 'refresh') FOR UPDATE",
    )
    .bind(&hash)
    .fetch_optional(system.conn())
    .await?;
    let (grant, owner) = grant.ok_or_else(nothing_granted)?;
    if owner != client {
        return Err(nothing_granted());
    }
    // An agent whose answer got lost, or that runs twice, may ask again at once.
    let stolen: Option<bool> = sqlx::query_scalar(
        "UPDATE system.agent_tokens SET replaced_at = COALESCE(replaced_at, now())
         WHERE token_hash = $1 RETURNING replaced_at < now() - interval '1 minute'",
    )
    .bind(&hash)
    .fetch_optional(system.conn())
    .await?;
    if stolen.ok_or_else(nothing_granted)? {
        drop(system);
        tracing::warn!(%tenant, connection = %grant, "a token of an agent was used twice");
        connections::cut_off(db, &ctx, grant).await?;
        return Err(nothing_granted());
    }
    sqlx::query(
        "DELETE FROM system.agent_tokens
         WHERE grant_id = $1 AND (expires_at <= now() OR replaced_at < now() - interval '30 days')",
    )
    .bind(grant)
    .execute(system.conn())
    .await?;
    let given = Given::new();
    given.keep(&mut system, grant).await?;
    system.commit().await?;
    Ok(given)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_is_sent_to_an_address_in_clear() {
        for safe in [
            "https://claude.ai/api/mcp/auth_callback",
            "http://localhost:3118/callback",
            "http://127.0.0.1/callback",
            "http://[::1]:80/callback",
        ] {
            assert!(is_safe(safe), "{safe}");
        }
        for unsafe_one in [
            "http://claude.ai/callback",
            "http://localhost.example.com/callback",
            "javascript:alert(1)",
            "https://claude.ai/callback#here",
            "https://claude.ai@example.com/",
            "/callback",
            "",
        ] {
            assert!(!is_safe(unsafe_one), "{unsafe_one}");
        }
    }

    #[test]
    fn only_the_port_of_the_machine_may_change() {
        let declared = "http://localhost/callback";
        assert!(is_declared(declared, declared));
        assert!(is_declared(declared, "http://localhost:3118/callback"));
        for other in [
            "http://127.0.0.1:3118/callback",
            "http://localhost:3118/other",
            "http://localhost:3118/callback?a=b",
            "https://localhost/callback",
        ] {
            assert!(!is_declared(declared, other), "{other}");
        }
        let site = "https://claude.ai/callback";
        for other in [
            "https://claude.ai:444/callback",
            "https://claude.ai/callback/",
        ] {
            assert!(!is_declared(site, other), "{other}");
        }
    }

    #[test]
    fn a_name_shows_what_it_is() {
        assert_eq!(shown_name("  Claude\u{202E}\n "), "Claude");
        assert_eq!(shown_name("\u{200B}"), "Agent");
        assert_eq!(shown_name(&"a".repeat(200)).len(), MAX_NAME);
    }

    #[test]
    fn a_token_is_only_for_the_address_of_the_agents() {
        let origin = "https://crm.example.com";
        assert!(opens("https://crm.example.com/api/v1/mcp", origin));
        assert!(opens("https://CRM.example.com/api/v1/mcp/", origin));
        for other in [
            "https://crm.example.com",
            "https://other.example.com/api/v1/mcp",
            "",
        ] {
            assert!(!opens(other, origin), "{other}");
        }
    }

    #[test]
    fn the_answer_goes_with_what_the_agent_wrote() {
        let asked = Checked {
            client: Uuid::nil(),
            name: "Claude".to_owned(),
            redirect_uri: String::new(),
            back: Url::parse("https://claude.ai/callback?a=b").unwrap(),
            state: Some("x&y".to_owned()),
            challenge: String::new(),
        };
        assert_eq!(
            asked.answer("https://crm.example.com", "error", "access_denied"),
            "https://claude.ai/callback?a=b&error=access_denied&state=x%26y\
             &iss=https%3A%2F%2Fcrm.example.com"
        );
    }
}

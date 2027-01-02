//! Address of the CRM, and of each tenant under the host common to all.
//!
//! The general address (`CRM_PUBLIC_URL`) always works, whatever the host, so
//! that a wrong setting can be put right.

use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::routing::get;
use axum::{Extension, Router};
use openidconnect::reqwest;
use openidconnect::url::{Host, Url};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use ts_rs::TS;
use uuid::Uuid;

use super::oidc::Oidc;
use super::sign_in::SignedIn;
use super::{Context, Permission};
use crate::http::Json;
use crate::outside::PublicOnly;
use crate::{Db, Error, Reason, Result, emails};

const MAX_ANSWER_BYTES: usize = 4096;
const MAX_NAMES: usize = 200;
/// Between two looks at a host that is not ready.
const PAUSE: Duration = Duration::from_secs(60);

/// Settings given when the server starts.
pub(super) struct GeneralAddress<'a> {
    pub url: &'a Url,
    pub allow_private_network: bool,
}

/// What any page needs to know, before signing in.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Site {
    /// Tells this CRM from another one.
    id: Uuid,
    /// Each tenant is at `<slug>.<host>`, or at `/<slug>` without a host.
    host: Option<String>,
    /// Origin of the general address, such as `https://crm.example.com`.
    #[sqlx(skip)]
    general: Option<String>,
    /// Whether invitations and forgotten passwords leave by e-mail.
    #[sqlx(skip)]
    sends_emails: bool,
}

pub async fn site(State(db): State<Db>, State(oidc): State<Arc<Oidc>>) -> Result<Json<Site>> {
    let mut site = find(&db, &oidc).await?;
    site.sends_emails = emails::is_ready(&db, &oidc).await?;
    Ok(Json(site))
}

async fn find(db: &Db, oidc: &Oidc) -> Result<Site> {
    let mut site: Site = sqlx::query_as("SELECT id, host FROM system.site")
        .fetch_one(db.system())
        .await?;
    match oidc.general_address() {
        Some(general) => site.general = Some(general.url.origin().ascii_serialization()),
        // Without it, nobody could go from one address to another.
        None => site.host = None,
    }
    Ok(site)
}

/// Origin of a tenant, unless all of them are at the general address.
pub async fn tenant_origin(db: &Db, oidc: &Oidc, slug: &str) -> Result<Option<String>> {
    let host = find(db, oidc).await?.host;
    Ok(host
        .zip(oidc.general_address())
        .map(|(host, general)| origin_under(general.url, slug, &host)))
}

/// Same scheme and port as the general address.
fn origin_under(general: &Url, name: &str, host: &str) -> String {
    let port = general.port().map(|port| format!(":{port}"));
    format!(
        "{}://{name}.{host}{}",
        general.scheme(),
        port.unwrap_or_default()
    )
}

/// What keeps the host from being used.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export)]
pub enum Obstacle {
    /// Not known yet.
    Checking,
    Unreachable,
    /// Another site is already there.
    Elsewhere,
    /// Browsers only have what the handoff of sessions needs on safe pages.
    Insecure,
    NoPublicAddress,
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct SiteSettings {
    /// The one in use.
    host: Option<String>,
    /// Replaces it as soon as its addresses lead to this CRM.
    waiting_host: Option<String>,
    obstacle: Option<Obstacle>,
    reserved_names: Vec<String>,
    /// Whether people who sign up must prove that their e-mail is theirs.
    validate_emails: bool,
}

pub(crate) fn check_right(signed_in: &SignedIn) -> Result<()> {
    if signed_in.administers_crm {
        Ok(())
    } else {
        Err(Error::forbidden(Reason::MissingPermission {
            permission: "manage_site",
        }))
    }
}

pub async fn settings(State(db): State<Db>, signed_in: SignedIn) -> Result<Json<SiteSettings>> {
    check_right(&signed_in)?;
    Ok(Json(current(db.system()).await?))
}

async fn current(pool: &PgPool) -> Result<SiteSettings> {
    Ok(sqlx::query_as(
        "SELECT host, waiting_host, obstacle, reserved_names, validate_emails
             FROM system.site",
    )
    .fetch_one(pool)
    .await?)
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct SiteInput {
    /// Empty to put tenants back at `/<slug>`.
    host: String,
    reserved_names: Vec<String>,
}

pub async fn update_settings(
    State(db): State<Db>,
    State(oidc): State<Arc<Oidc>>,
    signed_in: SignedIn,
    Json(input): Json<SiteInput>,
) -> Result<Json<SiteSettings>> {
    check_right(&signed_in)?;
    let host = normalized_host(&input.host)?;
    let mut names = normalized_names(input.reserved_names)?;
    // The general address is not that of a tenant.
    let general = oidc.general_address();
    let general = general.as_ref().and_then(|general| general.url.host_str());
    let own = host.as_deref().and_then(|host| {
        let name = general?.strip_suffix(host)?.strip_suffix('.')?;
        Some(name.to_owned())
    });
    names.extend(own);
    names.sort();
    names.dedup();
    let saved = save(db.system(), host, names, false).await?;
    if saved.obstacle == Some(Obstacle::Checking) {
        // The person sees the outcome on the page, which may take a while.
        tokio::spawn(async move { log(check_waiting_host(&db, &oidc).await) });
    }
    Ok(Json(saved))
}

fn log(checked: Result<()>) {
    if let Err(error) = checked {
        tracing::error!(?error, "the host cannot be checked");
    }
}

/// What a tenant sees of it.
pub fn routes(oidc: Arc<Oidc>) -> Router<Db> {
    Router::new()
        .route("/tenant/address", get(tenant_address))
        .route("/tenant/address/test", get(test_tenant_address))
        .layer(Extension(oidc))
}

/// Address of a tenant under the common host.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct TenantAddress {
    /// Nothing as long as there is no host.
    url: Option<String>,
    /// Whether the tenant is there already.
    in_use: bool,
}

pub async fn tenant_address(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
) -> Result<Json<TenantAddress>> {
    let found = chosen_address(&db, &ctx).await?;
    let general = oidc.general_address();
    Ok(Json(TenantAddress {
        in_use: found.waiting_host.is_none() && found.host.is_some() && general.is_some(),
        url: found
            .chosen_host()
            .zip(general)
            .map(|(host, general)| origin_under(general.url, &found.slug, host)),
    }))
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct AddressTest {
    /// Nothing if the address leads to this CRM.
    obstacle: Option<Obstacle>,
}

/// Calls the address of the tenant, whether its host is in use or not.
pub async fn test_tenant_address(
    State(db): State<Db>,
    Extension(oidc): Extension<Arc<Oidc>>,
    ctx: Context,
) -> Result<Json<AddressTest>> {
    let found = chosen_address(&db, &ctx).await?;
    let host = found.chosen_host().ok_or(Error::NotFound)?;
    let obstacle = obstacle(&oidc, found.site_id, &found.slug, host).await;
    Ok(Json(AddressTest { obstacle }))
}

#[derive(sqlx::FromRow)]
struct ChosenAddress {
    site_id: Uuid,
    slug: String,
    host: Option<String>,
    waiting_host: Option<String>,
}

impl ChosenAddress {
    fn chosen_host(&self) -> Option<&str> {
        self.waiting_host.as_deref().or(self.host.as_deref())
    }
}

/// For the administrators of the tenant.
async fn chosen_address(db: &Db, ctx: &Context) -> Result<ChosenAddress> {
    let mut tx = db.begin_system(ctx, Permission::Admin).await?;
    let id = tx.tenant_id();
    Ok(sqlx::query_as(
        "SELECT s.id AS site_id, t.slug, s.host, s.waiting_host
         FROM system.tenants t CROSS JOIN system.site s WHERE t.id = $1",
    )
    .bind(id)
    .fetch_one(tx.conn())
    .await?)
}

/// Unless told to use it as it is, a new host waits until it has been checked.
async fn save(
    pool: &PgPool,
    host: Option<String>,
    names: Vec<String>,
    unchecked: bool,
) -> Result<SiteSettings> {
    let mut tx = pool.begin().await?;
    // Nobody takes one of these names between the check and the end.
    sqlx::query("LOCK TABLE system.tenants IN SHARE ROW EXCLUSIVE MODE")
        .execute(&mut *tx)
        .await?;
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT a.slug, t.name
         FROM (SELECT slug, id FROM system.tenants
               UNION ALL SELECT slug, tenant_id FROM system.former_slugs) a
         JOIN system.tenants t ON t.id = a.id
         WHERE a.slug = ANY ($1) ORDER BY a.slug LIMIT 1",
    )
    .bind(&names)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some((slug, tenant)) = taken {
        return Err(
            Error::conflict(Reason::SiteNameUsed { name: slug, tenant }).on("reserved_names")
        );
    }
    let saved = sqlx::query_as(
        "UPDATE system.site SET
             host = CASE WHEN $3 OR $1::text IS NULL THEN $1 ELSE host END,
             waiting_host = CASE WHEN $3 OR $1 = host THEN NULL ELSE $1 END,
             obstacle = CASE
                 WHEN $3 OR $1 IS NULL OR $1 = host THEN NULL
                 WHEN $1 = waiting_host THEN obstacle
                 ELSE 'checking'
             END,
             reserved_names = $2
         RETURNING host, waiting_host, obstacle, reserved_names, validate_emails",
    )
    .bind(host)
    .bind(names)
    .bind(unchecked)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(saved)
}

/// For whoever runs the server: sets the host without checking that its
/// addresses reach the CRM, or removes it.
pub async fn set_host(db: &Db, host: &str) -> Result<()> {
    let names = current(db.system()).await?.reserved_names;
    save(db.system(), normalized_host(host)?, names, true).await?;
    Ok(())
}

fn is_label(name: &str) -> bool {
    (1..=63).contains(&name.len())
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn normalized_host(host: &str) -> Result<Option<String>> {
    let host = host.trim().to_lowercase();
    if host.is_empty() {
        return Ok(None);
    }
    // Leaves room for the name of a tenant.
    if host.len() <= 190 && (is_domain(&host) || host == "localhost") {
        Ok(Some(host))
    } else {
        Err(Error::invalid(Reason::HostFormat).on("host"))
    }
}

/// A name in lowercase, and not a network address.
pub(super) fn is_domain(name: &str) -> bool {
    name.len() <= 253
        && name.contains('.')
        && name.split('.').all(is_label)
        && matches!(Host::parse(name), Ok(Host::Domain(_)))
}

fn normalized_names(names: Vec<String>) -> Result<Vec<String>> {
    let names: Vec<String> = names
        .iter()
        .map(|name| name.trim().to_lowercase())
        .filter(|name| !name.is_empty())
        .collect();
    match names.iter().find(|name| !name.split('.').all(is_label)) {
        Some(name) => {
            Err(Error::invalid(Reason::SiteNameFormat { name: name.clone() }).on("reserved_names"))
        }
        None if names.len() > MAX_NAMES => {
            Err(Error::invalid(Reason::TooManyNames { max: MAX_NAMES }).on("reserved_names"))
        }
        None => Ok(names),
    }
}

/// Looks at the host that waits, for as long as it runs: what it needs is
/// done elsewhere, and nobody tells the CRM.
pub async fn keep_checking_host(db: Db, oidc: Arc<Oidc>) {
    loop {
        log(check_waiting_host(&db, &oidc).await);
        tokio::time::sleep(PAUSE).await;
    }
}

/// Uses the host that waits, if there is one and its addresses lead here.
pub async fn check_waiting_host(db: &Db, oidc: &Oidc) -> Result<()> {
    let waiting: Option<(Uuid, String, Obstacle)> = sqlx::query_as(
        "SELECT id, waiting_host, obstacle FROM system.site WHERE waiting_host IS NOT NULL",
    )
    .fetch_optional(db.system())
    .await?;
    let Some((id, host, before)) = waiting else {
        return Ok(());
    };
    // At a name that nobody uses: any other one leads here too.
    let name = format!("verification-{:08x}", rand::random::<u32>());
    let found = obstacle(oidc, id, &name, &host).await;
    // Unless another one was chosen meanwhile.
    let kept = sqlx::query(
        "UPDATE system.site SET
             host = CASE WHEN $2::text IS NULL THEN $1 ELSE host END,
             waiting_host = CASE WHEN $2::text IS NULL THEN NULL ELSE $1 END,
             obstacle = $2
         WHERE waiting_host = $1",
    )
    .bind(&host)
    .bind(found)
    .execute(db.system())
    .await?
    .rows_affected();
    if kept > 0 && found != Some(before) {
        tracing::info!(host, obstacle = ?found, "host checked");
    }
    Ok(())
}

/// Checks that a name under the host leads to this CRM, by calling it there.
async fn obstacle(oidc: &Oidc, id: Uuid, name: &str, host: &str) -> Option<Obstacle> {
    let Some(general) = oidc.general_address() else {
        return Some(Obstacle::NoPublicAddress);
    };
    let local = host == "localhost" || host.ends_with(".localhost");
    if general.url.scheme() != "https" && !local {
        return Some(Obstacle::Insecure);
    }
    let origin = origin_under(general.url, name, host);
    match ask_id(&general, &format!("{name}.{host}"), &origin).await {
        Ok(Some(found)) if found == id => None,
        Ok(_) => Some(Obstacle::Elsewhere),
        Err(error) => {
            tracing::debug!(host, ?error, "nothing answers under the host");
            Some(Obstacle::Unreachable)
        }
    }
}

/// Returns `None` if what answers is not a CRM, an error if nothing does.
async fn ask_id(
    general: &GeneralAddress<'_>,
    name: &str,
    origin: &str,
) -> std::result::Result<Option<Uuid>, Box<dyn std::error::Error + Send + Sync>> {
    let mut client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10));
    if name.ends_with(".localhost") {
        // Browsers know that these names are this machine; not all systems do.
        client = client.no_proxy().resolve(name, ([127, 0, 0, 1], 0).into());
    } else if !general.allow_private_network {
        client = client.no_proxy().dns_resolver(Arc::new(PublicOnly));
    }
    let url = format!("{origin}/api/auth/site");
    let mut response = client.build()?.get(url).send().await?;
    // What stands in front of a stopped site answers so.
    if response.status().is_server_error() {
        return Err(response.status().to_string().into());
    }
    if !response.status().is_success() {
        return Ok(None);
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if body.len() + chunk.len() > MAX_ANSWER_BYTES {
            return Ok(None);
        }
        body.extend_from_slice(&chunk);
    }
    #[derive(Deserialize)]
    struct Answer {
        id: Uuid,
    }
    let answer = serde_json::from_slice::<Answer>(&body);
    Ok(answer.ok().map(|answer| answer.id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_are_plain_domain_names() {
        for (given, expected) in [
            (" Yoops.ORG ", Some("yoops.org")),
            ("crm.yoops.org", Some("crm.yoops.org")),
            ("localhost", Some("localhost")),
            ("", None),
        ] {
            assert_eq!(normalized_host(given).unwrap().as_deref(), expected);
        }
        for refused in [
            "https://yoops.org",
            "yoops.org/crm",
            "yoops.org:8080",
            "*.yoops.org",
            "yoops",
            "yoops..org",
            "-yoops.org",
            "192.168.1.1",
            "a@yoops.org",
        ] {
            assert!(normalized_host(refused).is_err(), "{refused}");
        }
    }

    #[test]
    fn tenants_keep_the_scheme_and_port() {
        for (general, expected) in [
            ("https://crm.yoops.org/", "https://norelia.yoops.org"),
            ("http://localhost:3000/", "http://norelia.yoops.org:3000"),
        ] {
            let general = Url::parse(general).unwrap();
            assert_eq!(origin_under(&general, "norelia", "yoops.org"), expected);
        }
    }
}

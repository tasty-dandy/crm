//! Address of the CRM, and of each tenant under the host common to all.
//!
//! The general address (`CRM_PUBLIC_URL`) always works, whatever the host, so
//! that a wrong setting can be put right.

use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use openidconnect::reqwest;
use openidconnect::url::{Host, Url};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use ts_rs::TS;
use uuid::Uuid;

use super::oidc::{Oidc, PublicOnly};
use super::sign_in::SignedIn;
use crate::http::Json;
use crate::{Db, Error, Reason, Result};

const MAX_ANSWER_BYTES: usize = 4096;
const MAX_NAMES: usize = 200;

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
}

pub async fn site(State(db): State<Db>, State(oidc): State<Arc<Oidc>>) -> Result<Json<Site>> {
    Ok(Json(find(&db, &oidc).await?))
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

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct SiteSettings {
    host: Option<String>,
    reserved_names: Vec<String>,
}

fn check_right(signed_in: &SignedIn) -> Result<()> {
    if signed_in.can_create_tenants {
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
    Ok(
        sqlx::query_as("SELECT host, reserved_names FROM system.site")
            .fetch_one(pool)
            .await?,
    )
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
    if let Some(host) = &host {
        let general = oidc
            .general_address()
            .ok_or_else(|| Error::invalid(Reason::NoPublicAddress).on("host"))?;
        // Browsers only have what the handoff of sessions needs on safe pages.
        let local = host == "localhost" || host.ends_with(".localhost");
        if general.url.scheme() != "https" && !local {
            return Err(Error::invalid(Reason::InsecurePublicAddress).on("host"));
        }
        // The general address is not that of a tenant.
        let own = general
            .url
            .host_str()
            .and_then(|name| name.strip_suffix(host.as_str()));
        if let Some(own) = own.and_then(|name| name.strip_suffix('.')) {
            names.push(own.to_owned());
        }
        if current(db.system()).await?.host.as_ref() != Some(host) {
            check_host(&db, &general, host).await?;
        }
    }
    names.sort();
    names.dedup();
    Ok(Json(save(db.system(), host, names).await?))
}

async fn save(pool: &PgPool, host: Option<String>, names: Vec<String>) -> Result<SiteSettings> {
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
        "UPDATE system.site SET host = $1, reserved_names = $2 RETURNING host, reserved_names",
    )
    .bind(host)
    .bind(names)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(saved)
}

/// For whoever runs the server: sets the host without checking that its
/// addresses reach the CRM, or removes it.
pub async fn set_host(db: &Db, host: &str) -> Result<()> {
    let names = current(db.system()).await?.reserved_names;
    save(db.system(), normalized_host(host)?, names).await?;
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
    let well_formed = host.len() <= 190
        && host.split('.').all(is_label)
        && (host.contains('.') || host == "localhost")
        && matches!(Host::parse(&host), Ok(Host::Domain(_)));
    if well_formed {
        Ok(Some(host))
    } else {
        Err(Error::invalid(Reason::HostFormat).on("host"))
    }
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

/// Checks that any name under the host leads to this CRM, by calling itself
/// at a name that nobody uses.
async fn check_host(db: &Db, general: &GeneralAddress<'_>, host: &str) -> Result<()> {
    let id: Uuid = sqlx::query_scalar("SELECT id FROM system.site")
        .fetch_one(db.system())
        .await?;
    let name = format!("verification-{:08x}", rand::random::<u32>());
    let origin = origin_under(general.url, &name, host);
    let found = ask_id(general, &format!("{name}.{host}"), &origin).await;
    if matches!(found, Ok(Some(found)) if found == id) {
        return Ok(());
    }
    tracing::info!(host, ?found, "host refused");
    let host = host.to_owned();
    let reason = match found {
        Ok(_) => Reason::HostElsewhere { host },
        Err(_) => Reason::HostUnreachable { host },
    };
    Err(Error::invalid(reason).on("host"))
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

//! The outside services that the modules of tenants call: the way out, and what each
//! environment has of its own for them. What a service is, and who may use it, is
//! for the module that has them.
//!
//! - Only the server calls, over `https`, and only public addresses: see
//!   [`crate::outside`]. Time, size and number of calls are limited.
//! - The key to a service is encrypted in the system database, for one environment.
//!   It is neither in the settings, nor in the history, nor in any answer.
//! - Nothing here keeps a transaction open while a site is waited for.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::http::{Request, Response, header};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use ts_rs::TS;
use uuid::Uuid;

pub use openidconnect::url::Url;

use crate::auth::Oidc;
use crate::culture::Labels;
use crate::db::SystemTx;
use crate::environments::{
    SERVICE_CHANGED, SERVICE_FORGOTTEN, SERVICE_KEY_GIVEN, SITE_APPROVED, SITE_WITHDRAWN,
};
use crate::events::Fault;
use crate::outside::{Http, Unanswered};
use crate::{Context, Db, Error, Permission, Reason, Result, events};

/// Of the calls of the same person, and of all those of a tenant.
const WINDOW: Duration = Duration::from_secs(60);
const PER_PERSON: usize = 120;
const PER_TENANT: usize = 600;
/// Calls of a tenant that wait at the same time.
const AT_ONCE: usize = 10;
/// Times that a file that is read can have moved.
const MAX_MOVES: usize = 5;
/// Of a key. Some are signed texts.
const MAX_KEY: usize = 4096;

/// Why a call gives nothing. None of them says anything of the key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export)]
pub enum ServiceFailure {
    /// Nothing came, or not in time.
    ServiceSilent,
    /// The address leads to an internal network.
    ServiceNotPublic,
    /// A program added its contract, and no person approved this site here yet.
    ServiceSiteToApprove {
        site: String,
        /// Where a person does it.
        contract: Uuid,
    },
    /// Nobody gave this environment a key for this site.
    ServiceKeyMissing,
    /// The site does not recognise the key.
    ServiceKeyRefused,
    /// The site says no, or that it fails: the code of its answer.
    ServiceRefuses {
        status: u16,
    },
    ServiceTooLarge,
    /// The answer is not what the service says that it is.
    ServiceUnreadable,
    /// Someone, or the tenant, calls too often.
    ServiceTooManyCalls,
    /// One of its scripts gives nothing. The words of the engine are not here: they may
    /// quote what it was given.
    ServiceScript {
        script: ServiceScript,
        why: ScriptTrouble,
        line: Option<usize>,
        column: Option<usize>,
    },
    /// What its scripts give is not what the method expects: nothing was sent.
    ServiceUnfit {
        faults: Vec<Fault>,
    },
    /// Its contract does not have this method any more, or is not there.
    ServiceMethodGone {
        method: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ServiceScriptTrouble")]
pub enum ScriptTrouble {
    /// It is badly written, or can never work.
    Script,
    /// It does not work with what it was given.
    Data,
    /// It takes too long, or too much room.
    TooHeavy,
}

/// A script of a service.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ServiceScript")]
pub enum ServiceScript {
    /// What goes in the address and the headers.
    Parameters,
    Body,
    /// What is kept of the answer.
    Keep,
}

impl From<ServiceFailure> for Error {
    fn from(failure: ServiceFailure) -> Self {
        Self::conflict(failure)
    }
}

/// The only way out for the modules.
#[derive(Clone)]
pub struct Caller {
    http: Option<Http>,
    /// For what takes time.
    patient: Option<Http>,
    /// For the registries of services, that have their own rule about internal networks.
    registries: Option<Http>,
    translator: Option<Url>,
    address_finder: Option<Url>,
    turns: Arc<Mutex<Turns>>,
}

#[derive(Default)]
struct Turns {
    people: HashMap<(Uuid, String), VecDeque<Instant>>,
    tenants: HashMap<Uuid, (VecDeque<Instant>, Arc<Semaphore>)>,
}

impl Turns {
    /// Counts a call, unless there are too many. The place is given back once the
    /// call is over.
    fn take(&mut self, tenant: Uuid, actor: &str, now: Instant) -> Option<OwnedSemaphorePermit> {
        let old = |times: &mut VecDeque<Instant>| {
            while times.front().is_some_and(|at| now - *at >= WINDOW) {
                times.pop_front();
            }
            !times.is_empty()
        };
        self.people.retain(|_, times| old(times));
        self.tenants.retain(|_, (times, _)| old(times));
        let person = self.people.entry((tenant, actor.to_owned())).or_default();
        let (all, places) = self
            .tenants
            .entry(tenant)
            .or_insert_with(|| (VecDeque::new(), Arc::new(Semaphore::new(AT_ONCE))));
        if person.len() >= PER_PERSON || all.len() >= PER_TENANT {
            return None;
        }
        let place = places.clone().try_acquire_owned().ok()?;
        person.push_back(now);
        all.push_back(now);
        Some(place)
    }
}

impl From<Unanswered> for ServiceFailure {
    fn from(error: Unanswered) -> Self {
        match error {
            Unanswered::NotPublic => Self::ServiceNotPublic,
            Unanswered::TooLarge => Self::ServiceTooLarge,
            // Its text has the whole address, maybe with the key: it is not logged.
            Unanswered::Other(_) => Self::ServiceSilent,
        }
    }
}

pub(crate) fn accepted(
    answer: Response<Vec<u8>>,
) -> std::result::Result<Response<Vec<u8>>, ServiceFailure> {
    match answer.status().as_u16() {
        200..=299 => Ok(answer),
        401 | 403 => Err(ServiceFailure::ServiceKeyRefused),
        status => Err(ServiceFailure::ServiceRefuses { status }),
    }
}

impl Caller {
    pub(crate) fn new(oidc: &Oidc) -> Self {
        let http = oidc.outside_services();
        if let Err(error) = &http {
            tracing::error!(?error, "outside services cannot be called");
        }
        Self {
            http: http.ok(),
            patient: oidc.patient().ok(),
            registries: oidc.registries().ok(),
            translator: oidc.translator().cloned(),
            address_finder: oidc.address_finder().cloned(),
            turns: Arc::default(),
        }
    }

    /// Whether the form of this address is one that may be called. Its name is
    /// checked once more at each call, on the addresses that it really leads to.
    pub fn allows(&self, url: &Url) -> bool {
        self.http.as_ref().is_none_or(|http| http.allows(url))
    }

    /// That of a service that someone types, in the field `address`.
    pub(crate) fn address(&self, typed: String) -> crate::Result<Url> {
        let typed = crate::text::required("address", typed)?;
        let refused = || Error::invalid(crate::Reason::InvalidAddress).on("address");
        let url = Url::parse(&typed).map_err(|_| refused())?;
        let plain = url.query().is_none() && url.fragment().is_none() && url.username().is_empty();
        if plain && url.password().is_none() && self.allows(&url) {
            Ok(url)
        } else {
            Err(refused())
        }
    }

    /// Whether its name leads out of internal networks. Told early, for whoever
    /// types it: nothing relies on it.
    pub async fn is_public(&self, url: &Url) -> bool {
        match (&self.http, url.host_str()) {
            (Some(http), Some(name)) => http.is_public(name).await,
            _ => true,
        }
    }

    /// Calls a site. Whoever asks has no transaction open. Redirections are not
    /// followed: they are refusals.
    pub async fn call(
        &self,
        ctx: &Context,
        request: Request<Vec<u8>>,
    ) -> std::result::Result<Response<Vec<u8>>, ServiceFailure> {
        let _place = self.take_place(ctx)?;
        self.ask(request).await
    }

    /// The same for the CRM itself, when the answer takes time: more than a minute. Any
    /// answer is given back, refusals too: they tell why.
    pub(crate) async fn ask_patiently(
        &self,
        request: Request<Vec<u8>>,
    ) -> std::result::Result<Response<Vec<u8>>, ServiceFailure> {
        let http = self.patient.as_ref().ok_or(ServiceFailure::ServiceSilent)?;
        Ok(http.ask(request).await?)
    }

    /// Where addresses are found.
    pub fn address_finder(&self) -> Option<&Url> {
        self.address_finder.as_ref()
    }

    /// Where names are translated, if it is not at the usual place.
    pub(crate) fn translator(&self) -> Option<&Url> {
        self.translator.as_ref()
    }

    /// The same for the CRM itself: nobody's calls are counted.
    pub(crate) async fn ask(
        &self,
        request: Request<Vec<u8>>,
    ) -> std::result::Result<Response<Vec<u8>>, ServiceFailure> {
        let http = self.http.as_ref().ok_or(ServiceFailure::ServiceSilent)?;
        accepted(http.ask(request).await?)
    }

    pub(crate) fn registries(&self) -> Option<&Http> {
        self.registries.as_ref()
    }

    pub(crate) fn take_place(
        &self,
        ctx: &Context,
    ) -> std::result::Result<OwnedSemaphorePermit, ServiceFailure> {
        let mut turns = self.turns.lock().expect("never poisoned");
        let place = turns.take(ctx.tenant_id, &ctx.actor, Instant::now());
        place.ok_or(ServiceFailure::ServiceTooManyCalls)
    }

    /// Reads a file that someone published, of `max_size` bytes at most, and says where
    /// it is in the end. Nothing is sent but the address, so unlike a call, this goes
    /// where the site leads: a few times, and only to addresses that may be called.
    pub async fn read(
        &self,
        ctx: &Context,
        mut address: Url,
        max_size: usize,
    ) -> std::result::Result<(Url, Vec<u8>), ServiceFailure> {
        let http = self.http.as_ref().ok_or(ServiceFailure::ServiceSilent)?;
        for _ in 0..=MAX_MOVES {
            // Told apart from a site that is silent: nobody is asked.
            if !http.allows(&address) {
                return Err(ServiceFailure::ServiceNotPublic);
            }
            let _place = self.take_place(ctx)?;
            let request = Request::get(address.as_str()).body(Vec::new());
            let request = request.map_err(|_| ServiceFailure::ServiceSilent)?;
            let answer = http.ask_up_to(request, max_size).await?;
            if !matches!(answer.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
                return Ok((address, accepted(answer)?.into_body()));
            }
            let moved = answer.headers().get(header::LOCATION);
            let moved = moved.and_then(|place| address.join(place.to_str().ok()?).ok());
            address = moved.ok_or(ServiceFailure::ServiceUnreadable)?;
        }
        Err(ServiceFailure::ServiceSilent)
    }
}

/// The key to a service. It cannot be shown by accident.
#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    pub fn new(field: &str, typed: &str) -> Result<Self> {
        let typed = typed.trim();
        let refused = if typed.is_empty() {
            Reason::Required
        } else if typed.len() > MAX_KEY {
            Reason::TooLong { max: MAX_KEY }
        } else if typed.chars().any(char::is_control) {
            Reason::ForbiddenCharacter
        } else {
            return Ok(Self(typed.to_owned()));
        };
        Err(Error::invalid(refused).on(field))
    }

    /// As it was kept: it was checked then.
    pub(crate) fn stored(secret: String) -> Self {
        Self(secret)
    }

    /// To put it in a request, or to check one, and nowhere else.
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret")
    }
}

/// What an environment has for a service, as people may see it.
#[derive(Clone, Debug, Default, Serialize, TS)]
#[ts(export)]
pub struct ServiceAccess {
    /// The site that the key was given for.
    pub site: Option<String>,
    pub key_at: Option<DateTime<Utc>>,
    /// In a copy: it is really called, even if it changes something elsewhere.
    pub live: bool,
    pub failure: Option<ServiceFailure>,
    pub failing_since: Option<DateTime<Utc>>,
}

/// The same for all the services of an environment, by their ids.
#[derive(Debug)]
pub struct ServiceAccesses {
    /// It is not a production.
    pub copy: bool,
    pub all: HashMap<Uuid, ServiceAccess>,
}

async fn is_copy(tx: &mut SystemTx) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT production_id IS NOT NULL FROM system.tenants WHERE id = system.current_tenant()",
    )
    .fetch_one(tx.conn())
    .await?)
}

/// `(service, site, key_at, live, failure, since)`
type Row = (
    Uuid,
    Option<String>,
    Option<DateTime<Utc>>,
    bool,
    Option<Json<ServiceFailure>>,
    Option<DateTime<Utc>>,
);

async fn read(tx: &mut SystemTx, only: Option<Uuid>) -> Result<ServiceAccesses> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT service_id, a.site, a.key_at, COALESCE(a.live, false), f.failure, f.since
         FROM (SELECT * FROM system.service_access) a
             FULL JOIN (SELECT * FROM system.service_failures) f USING (service_id)
         WHERE $1 IS NULL OR service_id = $1",
    )
    .bind(only)
    .fetch_all(tx.conn())
    .await?;
    let access = |(id, site, key_at, live, failure, failing_since): Row| {
        let access = ServiceAccess {
            site,
            key_at,
            live,
            failure: failure.map(|failure| failure.0),
            failing_since,
        };
        (id, access)
    };
    Ok(ServiceAccesses {
        copy: is_copy(tx).await?,
        all: rows.into_iter().map(access).collect(),
    })
}

pub async fn accesses(db: &Db, ctx: &Context) -> Result<ServiceAccesses> {
    let mut tx = db.begin_system(ctx, Permission::Member).await?;
    read(&mut tx, None).await
}

/// What it takes to call a service.
#[derive(Debug)]
pub struct Opened {
    pub copy: bool,
    pub access: ServiceAccess,
    /// Only if it was given for this very site.
    pub key: Option<Secret>,
}

pub async fn open(db: &Db, ctx: &Context, service: Uuid, site: &str) -> Result<Opened> {
    let mut tx = db.begin_system(ctx, Permission::Member).await?;
    let ServiceAccesses { copy, mut all } = read(&mut tx, Some(service)).await?;
    let access = all.remove(&service).unwrap_or_default();
    let key: Option<(Uuid, Vec<u8>)> = sqlx::query_as(
        "SELECT a.id, k.access_key FROM system.service_access a
         JOIN system.service_keys k ON k.access_id = a.id
         WHERE a.service_id = $1 AND a.site = $2",
    )
    .bind(service)
    .bind(site)
    .fetch_optional(tx.conn())
    .await?;
    let key = match key {
        Some((id, key)) => Some(Secret::stored(db.secret_key()?.decrypt(id, &key)?)),
        None => None,
    };
    Ok(Opened { copy, access, key })
}

/// In a production, only an administrator decides what goes out. In a copy, whoever
/// asks was already found to be able to make modules.
async fn begin(db: &Db, ctx: &Context) -> Result<(SystemTx, bool)> {
    let mut tx = db.begin_system(ctx, Permission::Member).await?;
    let copy = is_copy(&mut tx).await?;
    if !copy {
        ctx.require(Permission::Admin)?;
    }
    Ok((tx, copy))
}

/// Gives this environment the key to a service, for one site only.
pub async fn set_key(
    db: &Db,
    ctx: &Context,
    service: Uuid,
    labels: &Labels,
    site: &str,
    key: &Secret,
) -> Result<()> {
    let (mut tx, _) = begin(db, ctx).await?;
    keep_key(db, &mut tx, service, labels, site, key).await?;
    tx.commit().await
}

pub(crate) async fn keep_key(
    db: &Db,
    tx: &mut SystemTx,
    service: Uuid,
    labels: &Labels,
    site: &str,
    key: &Secret,
) -> Result<()> {
    let secret_key = db.secret_key()?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO system.service_access (id, service_id, labels, site, key_at)
         VALUES ($1, $2, $3, $4, now())
         ON CONFLICT (tenant_id, service_id) DO UPDATE
             SET labels = EXCLUDED.labels, site = EXCLUDED.site, key_at = now()
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(service)
    .bind(Json(labels))
    .bind(site)
    .fetch_one(tx.conn())
    .await?;
    sqlx::query(
        "INSERT INTO system.service_keys (access_id, access_key) VALUES ($1, $2)
         ON CONFLICT (access_id) DO UPDATE SET access_key = EXCLUDED.access_key",
    )
    .bind(id)
    .bind(secret_key.encrypt(id, key.reveal())?)
    .execute(tx.conn())
    .await?;
    // What was wrong was with the former one.
    note(tx, service, None).await?;
    events::record_system(tx, SERVICE_KEY_GIVEN, id).await
}

/// Whether a copy really calls a service that changes something elsewhere.
pub async fn set_live(
    db: &Db,
    ctx: &Context,
    service: Uuid,
    labels: &Labels,
    live: bool,
) -> Result<()> {
    let (mut tx, copy) = begin(db, ctx).await?;
    if !copy {
        return Err(Error::conflict(Reason::OnlyInCopy));
    }
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO system.service_access (id, service_id, labels, live)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (tenant_id, service_id) DO UPDATE
             SET labels = EXCLUDED.labels, live = EXCLUDED.live
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(service)
    .bind(Json(labels))
    .bind(live)
    .fetch_one(tx.conn())
    .await?;
    events::record_system(&mut tx, SERVICE_CHANGED, id).await?;
    tx.commit().await
}

/// Keeps how the last call went, with the time of the first one that failed so.
pub async fn note_call(
    db: &Db,
    ctx: &Context,
    service: Uuid,
    failure: Option<&ServiceFailure>,
) -> Result<()> {
    let mut tx = db.begin_system(ctx, Permission::Member).await?;
    note(&mut tx, service, failure).await?;
    tx.commit().await
}

async fn note(tx: &mut SystemTx, service: Uuid, failure: Option<&ServiceFailure>) -> Result<()> {
    let query = match failure {
        None => sqlx::query("DELETE FROM system.service_failures WHERE service_id = $1"),
        Some(_) => sqlx::query(
            "INSERT INTO system.service_failures AS f (service_id, failure) VALUES ($1, $2)
             ON CONFLICT (tenant_id, service_id) DO UPDATE
                 SET failure = EXCLUDED.failure, since = now()
                 WHERE f.failure <> EXCLUDED.failure",
        ),
    };
    let query = query.bind(service);
    let query = match failure {
        None => query,
        Some(failure) => query.bind(Json(failure)),
    };
    query.execute(tx.conn()).await?;
    Ok(())
}

/// These services are gone from this environment: so is what it had for them.
pub async fn forget(db: &Db, ctx: &Context, services: &[Uuid]) -> Result<()> {
    if services.is_empty() {
        return Ok(());
    }
    let mut tx = db.begin_system(ctx, Permission::Member).await?;
    sqlx::query("DELETE FROM system.service_failures WHERE service_id = ANY ($1)")
        .bind(services)
        .execute(tx.conn())
        .await?;
    let gone: Vec<Uuid> = sqlx::query_scalar(
        "DELETE FROM system.service_access WHERE service_id = ANY ($1) RETURNING id",
    )
    .bind(services)
    .fetch_all(tx.conn())
    .await?;
    for id in gone {
        events::record_system(&mut tx, SERVICE_FORGOTTEN, id).await?;
    }
    tx.commit().await
}

/// A site that a person approved here for a contract.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct ApprovedSite {
    #[sqlx(rename = "contract_id")]
    pub contract: Uuid,
    /// `https://api.example.com`
    pub site: String,
    #[sqlx(rename = "approved_by")]
    pub by: String,
    #[sqlx(rename = "approved_at")]
    pub at: DateTime<Utc>,
}

/// Those of an environment.
#[derive(Debug)]
pub struct ApprovedSites {
    /// It is not a production. There, an administrator accepts what each service sends, and
    /// its site with it: nothing else is asked.
    pub copy: bool,
    pub all: Vec<ApprovedSite>,
}

impl ApprovedSites {
    /// Whether a service of this contract, that a program added, can call this site.
    pub fn allows(&self, contract: Uuid, site: &str) -> bool {
        let mut all = self.all.iter();
        !self.copy || all.any(|one| one.contract == contract && one.site == site)
    }
}

/// `contract`: only its own.
pub async fn approved_sites(
    db: &Db,
    ctx: &Context,
    contract: Option<Uuid>,
) -> Result<ApprovedSites> {
    let mut tx = db.begin_system(ctx, Permission::Member).await?;
    let all = sqlx::query_as(
        "SELECT contract_id, site, approved_by, approved_at FROM system.approved_sites
         WHERE $1 IS NULL OR contract_id = $1 ORDER BY approved_at, site",
    )
    .bind(contract)
    .fetch_all(tx.conn())
    .await?;
    Ok(ApprovedSites {
        copy: is_copy(&mut tx).await?,
        all,
    })
}

/// The same in the middle of a transaction of the company.
pub async fn approved_sites_in(tx: &mut crate::TenantTx, contract: Uuid) -> Result<ApprovedSites> {
    approved_sites(tx.db(), tx.context(), Some(contract)).await
}

/// Lets the services of a contract call these sites from this copy. Whoever asks was already
/// found to be able to make modules, and is a person: no program does it, whatever they can.
pub async fn approve_sites(
    db: &Db,
    ctx: &Context,
    contract: Uuid,
    labels: &Labels,
    sites: &[String],
) -> Result<()> {
    if ctx.is_program() {
        return Err(Error::forbidden(Reason::OnlyPeople));
    }
    let mut tx = db.begin_system(ctx, Permission::Member).await?;
    if !is_copy(&mut tx).await? {
        return Err(Error::conflict(Reason::OnlyInCopy));
    }
    for site in sites {
        let id: Option<Uuid> = sqlx::query_scalar(
            "INSERT INTO system.approved_sites (id, contract_id, labels, site)
             VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING RETURNING id",
        )
        .bind(Uuid::now_v7())
        .bind(contract)
        .bind(Json(labels))
        .bind(site)
        .fetch_optional(tx.conn())
        .await?;
        if let Some(id) = id {
            events::record_system(&mut tx, SITE_APPROVED, id).await?;
        }
    }
    tx.commit().await
}

/// None of the sites of this contract is called any more from here. Also once the contract is
/// gone.
pub async fn withdraw_sites(db: &Db, ctx: &Context, contract: Uuid) -> Result<()> {
    let mut tx = db.begin_system(ctx, Permission::Member).await?;
    let gone: Vec<Uuid> =
        sqlx::query_scalar("DELETE FROM system.approved_sites WHERE contract_id = $1 RETURNING id")
            .bind(contract)
            .fetch_all(tx.conn())
            .await?;
    for id in gone {
        events::record_system(&mut tx, SITE_WITHDRAWN, id).await?;
    }
    tx.commit().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_are_counted_by_person_and_by_tenant() {
        let (tenant, other) = (Uuid::now_v7(), Uuid::now_v7());
        let start = Instant::now();
        let mut turns = Turns::default();
        for _ in 0..PER_PERSON {
            assert!(turns.take(tenant, "claire", start).is_some());
        }
        assert!(turns.take(tenant, "claire", start).is_none());
        // Neither someone else, nor another tenant, nor the next minute.
        assert!(turns.take(tenant, "hugo", start).is_some());
        assert!(turns.take(other, "claire", start).is_some());
        assert!(turns.take(tenant, "claire", start + WINDOW).is_some());
        assert_eq!(turns.people.len(), 1);

        // Those that wait take all the places.
        let later = start + WINDOW * 2;
        let waiting: Vec<_> = (0..AT_ONCE)
            .map(|_| turns.take(tenant, "claire", later).unwrap())
            .collect();
        assert!(turns.take(tenant, "claire", later).is_none());
        drop(waiting);
        assert!(turns.take(tenant, "claire", later).is_some());
    }

    #[test]
    fn a_secret_is_never_shown() {
        let secret = Secret::new("key", " s3cret ").unwrap();
        assert_eq!(secret.reveal(), "s3cret");
        assert_eq!(format!("{secret:?}"), "Secret");
        assert!(Secret::new("key", "a\nb").is_err());
        assert!(Secret::new("key", "  ").is_err());
    }
}

use std::collections::HashSet;

use crm_kernel::culture::Labels;
use crm_kernel::events::{self, EventType, Keeping, MessageEnd};
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Error, Result, SettingsState, TenantTx};
pub use crm_openapi::personal::Marks;
use crm_openapi::reading::{self, File};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::identifiers::Identifiers;
use crate::retention::{self, Above, Judging, LIMIT};
use crate::versions::Policy;
use crate::{
    CONTRACT, Contract, METHOD, Proof, Reason, SERVICE, SERVICES, VERSIONS, keys, objects,
};

/// In a list.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "WebhookServiceRow")]
pub struct ServiceRow {
    id: Uuid,
    name: String,
    /// The versions of its contract that it takes, the oldest first.
    versions: Vec<String>,
    /// Where the newest one is published…
    url: Option<String>,
    /// … or the file of « Contrats entrants » that it is.
    file: Option<String>,
    exposed: i32,
}

/// A file of « Contrats entrants ».
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "WebhookContractRow")]
pub struct ContractRow {
    id: Uuid,
    name: String,
    /// Names of the services that have it.
    services: Vec<String>,
}

#[derive(sqlx::FromRow)]
pub struct Service {
    pub name: String,
    pub sender: String,
    pub contract_key: String,
    pub method_source: MethodSource,
    pub method_name: String,
    /// Where the messages say which version of the contract they follow, if they do.
    pub version_source: Option<MethodSource>,
    pub version_name: Option<String>,
    pub unknown_version: Policy,
    pub proof: Json<Proof>,
    pub retention_days: i32,
    pub retention_action: MessageEnd,
    pub version: i32,
    /// The oldest first, with the last one removed.
    #[sqlx(skip)]
    pub versions: Vec<Version>,
}

/// A version of the contract of a service.
#[derive(Clone, sqlx::FromRow)]
pub struct Version {
    pub id: Uuid,
    /// `v1`
    pub name: String,
    pub contract_id: Uuid,
    pub exposed: Json<Vec<String>>,
    pub personal: Json<Marks>,
    pub identifiers: Json<Identifiers>,
    pub removed: bool,
    /// The service whose transactions are still to be copied here. It may be gone.
    pub transactions_from: Option<Uuid>,
    /// What the contract said where its transactions were copied from, when it is not the
    /// same.
    pub copied_contract: Option<Uuid>,
}

impl Version {
    /// Its exposed methods that a contract has too, in the order of this one.
    pub fn left(&self, contract: &Contract) -> Vec<String> {
        let names = contract.methods.iter().map(|method| &method.name);
        let left = names.filter(|name| self.exposed.contains(name));
        left.cloned().collect()
    }
}

/// The most that a service takes at once.
const MAX_VERSIONS: usize = 2;

impl Service {
    pub fn keeping(&self) -> Keeping {
        Keeping {
            days: self.retention_days,
            action: self.retention_action,
        }
    }

    /// Those whose messages are taken. There is always one.
    pub fn taken(&self) -> impl DoubleEndedIterator<Item = &Version> {
        self.versions.iter().filter(|version| !version.removed)
    }

    /// `None`: the newest one.
    pub fn taken_one(&self, name: Option<&str>) -> Result<&Version> {
        let found = match name {
            Some(name) => self.taken().find(|version| version.name == name),
            None => self.taken().next_back(),
        };
        found.ok_or(Error::NotFound)
    }

    /// Why no other version can be added.
    pub fn check_room(&self) -> Result<()> {
        if self.taken().count() < MAX_VERSIONS {
            return Ok(());
        }
        let max = MAX_VERSIONS;
        Err(Error::conflict(Reason::WebhookVersionsFull { max }))
    }

    /// Why none can be removed.
    pub fn check_other(&self) -> Result<()> {
        match self.taken().count() {
            0 | 1 => Err(Error::conflict(Reason::WebhookLastVersion)),
            _ => Ok(()),
        }
    }
}

/// Of a name that the database checks. They are never given twice: in order, too.
fn rank(name: &str) -> u32 {
    name.trim_start_matches('v').parse().unwrap_or_default()
}

/// Names a version of a service, in [`Setting::within`] of its methods.
pub fn version_within(service: Uuid, version: &str) -> String {
    format!("{service}/{version}")
}

/// Where the messages of a service say which method they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export, rename = "WebhookMethodSource")]
pub enum MethodSource {
    /// A field at the top of the message.
    Field,
    /// A header of the request.
    Header,
}

#[derive(sqlx::FromRow)]
pub struct Stored {
    pub id: Uuid,
    pub name: Option<String>,
    pub url: Option<String>,
    pub files: Json<Vec<File>>,
}

/// What a module sees of a service.
#[derive(Serialize, TS)]
#[ts(export, rename = "WebhookExposed")]
pub struct Exposed {
    pub id: Uuid,
    pub name: String,
    /// Names the contract in each message, with its version.
    pub contract_key: String,
    pub contract_version: String,
    /// With the exposed methods only.
    pub contract: Contract,
    #[ts(type = "Record<string, Array<string>>")]
    pub personal: Marks,
    /// How the identifier of what its messages are about is worked out, by method. One
    /// that is not there has none.
    pub identifiers: Identifiers,
    /// The field of its messages that says which method they are. `null`: a header does.
    pub method_field: Option<String>,
}

/// Which contract a service has.
#[derive(Deserialize, TS)]
#[serde(tag = "from", rename_all = "snake_case")]
#[ts(export, rename = "WebhookSource")]
pub enum Source {
    /// A file of « Contrats entrants ».
    Space { contract_id: Uuid },
    /// The one that is published there, with its files as they were shown when it was
    /// read: what is saved is what was seen. Without them, the copy that the service
    /// has stays.
    Address {
        url: String,
        files: Option<Vec<File>>,
    },
}

pub struct Wanted {
    pub name: String,
    /// What is not said stays, or is the usual for a new one.
    pub sender: Option<String>,
    pub reception: Option<Reception>,
    pub versioning: Option<Versioning>,
    pub keeping: Option<Keeping>,
    pub contract: WantedVersion,
}

/// A version of its contract.
pub struct WantedVersion {
    pub contract: Uuid,
    pub exposed: Vec<String>,
    pub personal: Marks,
    pub identifiers: Identifiers,
}

/// How a service tells the versions of its messages.
#[derive(Clone)]
pub struct Versioning {
    /// Where they say it, with the name of the field or of the header.
    pub said: Option<(MethodSource, String)>,
    pub unknown: Policy,
}

/// How the messages of a service say what they are, and who sends them.
pub struct Reception {
    pub method_source: MethodSource,
    pub method_name: String,
    pub proof: Proof,
}

impl Default for Reception {
    fn default() -> Self {
        Self {
            method_source: MethodSource::Field,
            method_name: "_type".to_owned(),
            proof: Proof::default(),
        }
    }
}

pub async fn services(tx: &mut TenantTx) -> Result<Vec<ServiceRow>> {
    Ok(sqlx::query_as(
        "SELECT s.id, s.name, c.url, c.name AS file, jsonb_array_length(v.exposed) AS exposed,
                ARRAY(SELECT name FROM webhooks.versions
                      WHERE service_id = s.id AND NOT removed
                      ORDER BY length(name), name) AS versions
         FROM webhooks.services s
         JOIN LATERAL (SELECT contract_id, exposed FROM webhooks.versions
                       WHERE service_id = s.id AND NOT removed
                       ORDER BY length(name) DESC, name DESC LIMIT 1) v ON true
         JOIN webhooks.contracts c ON c.id = v.contract_id
         ORDER BY lower(s.name), s.id",
    )
    .fetch_all(tx.conn())
    .await?)
}

pub async fn contracts(tx: &mut TenantTx) -> Result<Vec<ContractRow>> {
    Ok(sqlx::query_as(
        "SELECT c.id, c.name, ARRAY(
             SELECT s.name FROM webhooks.services s
             WHERE EXISTS (SELECT FROM webhooks.versions v
                           WHERE v.service_id = s.id AND c.id IN (v.contract_id, v.copied_contract))
             ORDER BY lower(s.name)
         ) AS services
         FROM webhooks.contracts c WHERE c.name IS NOT NULL ORDER BY lower(c.name), c.id",
    )
    .fetch_all(tx.conn())
    .await?)
}

pub async fn service(tx: &mut TenantTx, id: Uuid) -> Result<Service> {
    let found: Option<Service> = sqlx::query_as(
        "SELECT name, sender, contract_key, method_source, method_name, version_source,
                version_name, unknown_version, proof, retention_days, retention_action, version
         FROM webhooks.services WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(tx.conn())
    .await?;
    let mut found = found.ok_or(Error::NotFound)?;
    found.versions = sqlx::query_as(
        "SELECT id, name, contract_id, exposed, personal, identifiers, removed,
                transactions_from, copied_contract
         FROM webhooks.versions WHERE service_id = $1 ORDER BY length(name), name",
    )
    .bind(id)
    .fetch_all(tx.conn())
    .await?;
    Ok(found)
}

pub async fn contract(tx: &mut TenantTx, id: Uuid) -> Result<Stored> {
    sqlx::query_as("SELECT id, name, url, files FROM webhooks.contracts WHERE id = $1")
        .bind(id)
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)
}

/// One of « Contrats entrants », for a service. Nobody deletes it meanwhile.
pub async fn of_space(tx: &mut TenantTx, id: Uuid) -> Result<Stored> {
    uses::lock(tx).await?;
    let found = match contract(tx, id).await {
        Err(Error::NotFound) => None,
        found => Some(found?).filter(|contract| contract.name.is_some()),
    };
    found.ok_or_else(|| Error::invalid(Reason::UnknownContract).on("contract_id"))
}

pub async fn add_contract(
    tx: &mut TenantTx,
    name: Option<&str>,
    url: Option<&str>,
    files: &[File],
) -> Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO webhooks.contracts (id, name, url, files) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(name)
        .bind(url)
        .bind(Json(files))
        .execute(tx.conn())
        .await
        .map_err(|error| taken(error, Reason::ContractNameTaken))?;
    events::record(tx, objects::CONTRACT_CREATED, id).await?;
    Ok(id)
}

/// Whoever calls checked that nothing has it.
async fn remove_contract(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    sqlx::query("DELETE FROM webhooks.contracts WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(tx, objects::CONTRACT_DELETED, id).await
}

pub async fn delete_contract(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    let found = contract(tx, id).await?;
    if found.name.is_none() {
        // It goes with its service.
        return Err(Error::NotFound);
    }
    let used_by = relied_on(tx, CONTRACT, id).await?;
    if !used_by.is_empty() {
        return Err(Error::conflict(Reason::ContractUsed { used_by }));
    }
    remove_contract(tx, id).await
}

async fn relied_on(tx: &mut TenantTx, kind: &str, id: Uuid) -> Result<Vec<Usage>> {
    uses::lock(tx).await?;
    let setting = Setting {
        kind,
        within: "",
        key: &id.to_string(),
    };
    uses::of(tx, setting).await
}

/// What a key names.
#[derive(Clone, Copy)]
enum Named {
    Sender,
    Contract,
}

impl Named {
    /// As it is in the database, with the column of the services that has it.
    fn told(self) -> (&'static str, &'static str) {
        match self {
            Self::Sender => ("sender", "sender"),
            Self::Contract => ("contract", "contract_key"),
        }
    }
}

/// The keys that a service cannot have: those of the others, even long ago.
async fn taken_keys(tx: &mut TenantTx, named: Named, service: Uuid) -> Result<HashSet<String>> {
    let (kind, column) = named.told();
    let query = format!(
        "SELECT {column} FROM webhooks.services WHERE id <> $1
         UNION SELECT key FROM webhooks.former_keys WHERE kind = $2 AND service_id <> $1"
    );
    let keys: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .bind(service)
        .bind(kind)
        .fetch_all(tx.conn())
        .await?;
    Ok(keys.into_iter().collect())
}

/// A service no longer has this key: nobody else ever gets it.
async fn put_aside(tx: &mut TenantTx, named: Named, key: &str, service: Uuid) -> Result<()> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO webhooks.former_keys (id, kind, key, service_id) VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(named.told().0)
    .bind(key)
    .bind(service)
    .execute(tx.conn())
    .await?;
    record(tx, objects::KEY_KEPT, id).await
}

/// A service has again a key that it had.
async fn take_back(tx: &mut TenantTx, named: Named, key: &str) -> Result<()> {
    let had: Option<Uuid> = sqlx::query_scalar(
        "DELETE FROM webhooks.former_keys WHERE kind = $1 AND key = $2 RETURNING id",
    )
    .bind(named.told().0)
    .bind(key)
    .fetch_optional(tx.conn())
    .await?;
    match had {
        Some(id) => record(tx, objects::KEY_GIVEN_BACK, id).await,
        None => Ok(()),
    }
}

/// The key that someone chose, if this service can have it.
async fn sender(tx: &mut TenantTx, typed: &str, service: Uuid) -> Result<String> {
    let key = keys::sender(typed)?;
    if taken_keys(tx, Named::Sender, service).await?.contains(&key) {
        return Err(Error::conflict(Reason::SenderTaken).on("sender"));
    }
    Ok(key)
}

pub async fn create(tx: &mut TenantTx, wanted: Wanted) -> Result<Uuid> {
    let id = Uuid::now_v7();
    // Two services made at the same time do not get the same keys.
    uses::lock(tx).await?;
    let contracts = taken_keys(tx, Named::Contract, id).await?;
    let sender = match &wanted.sender {
        Some(typed) => sender(tx, typed, id).await?,
        None => keys::free(&wanted.name, &taken_keys(tx, Named::Sender, id).await?),
    };
    let reception = wanted.reception.unwrap_or_default();
    let (version_source, version_name, unknown) = told(wanted.versioning, None);
    let max = max_days(tx).await?;
    let usual = || retention::usual(max);
    let keeping = retention::within(wanted.keeping.unwrap_or_else(usual), max)?;
    sqlx::query(
        "INSERT INTO webhooks.services (id, name, sender, contract_key, method_source,
                                        method_name, proof, version_source, version_name,
                                        unknown_version, retention_days,
                                        retention_action, version)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, 1)",
    )
    .bind(id)
    .bind(&wanted.name)
    .bind(sender)
    .bind(keys::free(&wanted.name, &contracts))
    .bind(reception.method_source)
    .bind(reception.method_name)
    .bind(Json(reception.proof))
    .bind(version_source)
    .bind(version_name)
    .bind(unknown)
    .bind(keeping.days)
    .bind(keeping.action)
    .execute(tx.conn())
    .await
    .map_err(|error| taken(error, Reason::WebhookNameTaken))?;
    record(tx, objects::SERVICE_CREATED, id).await?;
    insert_version(tx, id, FIRST, &wanted.contract).await?;
    Ok(id)
}

/// The version of the contract that a new service has.
const FIRST: &str = "v1";

/// As the database has it: what is not asked for stays as it is.
fn told(
    wanted: Option<Versioning>,
    before: Option<&Service>,
) -> (Option<MethodSource>, Option<String>, Policy) {
    match (wanted, before) {
        (Some(Versioning { said, unknown }), _) => {
            let (source, name) = said.unzip();
            (source, name, unknown)
        }
        (None, Some(before)) => (
            before.version_source,
            before.version_name.clone(),
            before.unknown_version,
        ),
        (None, None) => (None, None, Policy::Error),
    }
}

async fn insert_version(
    tx: &mut TenantTx,
    service: Uuid,
    name: &str,
    wanted: &WantedVersion,
) -> Result<()> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO webhooks.versions (id, service_id, name, contract_id, exposed, personal,
                                        identifiers)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(service)
    .bind(name)
    .bind(wanted.contract)
    .bind(Json(&wanted.exposed))
    .bind(Json(&wanted.personal))
    .bind(Json(&wanted.identifiers))
    .execute(tx.conn())
    .await?;
    record(tx, objects::VERSION_CREATED, id).await
}

/// Nothing if it is the same.
async fn update_version(tx: &mut TenantTx, before: &Version, wanted: &WantedVersion) -> Result<()> {
    let done = sqlx::query(
        "UPDATE webhooks.versions
         SET contract_id = $2, exposed = $3, personal = $4, identifiers = $5
         WHERE id = $1
             AND (contract_id, exposed, personal, identifiers) IS DISTINCT FROM ($2, $3, $4, $5)",
    )
    .bind(before.id)
    .bind(wanted.contract)
    .bind(Json(&wanted.exposed))
    .bind(Json(&wanted.personal))
    .bind(Json(&wanted.identifiers))
    .execute(tx.conn())
    .await?;
    if done.rows_affected() == 0 {
        return Ok(());
    }
    record(tx, objects::VERSION_UPDATED, before.id).await?;
    if before.contract_id != wanted.contract {
        forget_its_own(tx, before.contract_id).await?;
    }
    Ok(())
}

/// Refuses that these methods are no longer exposed while something is done with them.
async fn check_unused(
    tx: &mut TenantTx,
    service: Uuid,
    version: &str,
    methods: impl Iterator<Item = &String>,
) -> Result<()> {
    for method in methods {
        let setting = Setting {
            kind: METHOD,
            within: &version_within(service, version),
            key: method,
        };
        let used_by = uses::of(tx, setting).await?;
        if !used_by.is_empty() {
            let method = method.clone();
            let reason = Reason::WebhookMethodUsed { method, used_by };
            return Err(Error::conflict(reason).on("exposed"));
        }
    }
    Ok(())
}

/// `version`: the one that was read. `of`: the version of the contract that changes, or
/// else the newest one.
pub async fn update(
    tx: &mut TenantTx,
    id: Uuid,
    version: i32,
    of: Option<&str>,
    wanted: Wanted,
) -> Result<()> {
    uses::lock(tx).await?;
    let before = service(tx, id).await?;
    let changed = before.taken_one(of)?;
    let exposed = &wanted.contract.exposed;
    let gone = changed.exposed.iter().filter(|one| !exposed.contains(one));
    check_unused(tx, id, &changed.name, gone).await?;
    let sender = match &wanted.sender {
        Some(typed) => sender(tx, typed, id).await?,
        None => before.sender.clone(),
    };
    let (version_source, version_name, unknown) = told(wanted.versioning, Some(&before));
    let keeping = match wanted.keeping {
        Some(wanted) => retention::within(wanted, max_days(tx).await?)?,
        None => before.keeping(),
    };
    let reception = wanted.reception.unwrap_or(Reception {
        method_source: before.method_source,
        method_name: before.method_name.clone(),
        proof: before.proof.0.clone(),
    });
    let done = sqlx::query(
        "UPDATE webhooks.services
         SET name = $3, sender = $4, method_source = $5, method_name = $6, proof = $7,
             version_source = $8, version_name = $9, unknown_version = $10,
             retention_days = $11, retention_action = $12,
             version = version + 1
         WHERE id = $1 AND version = $2",
    )
    .bind(id)
    .bind(version)
    .bind(&wanted.name)
    .bind(&sender)
    .bind(reception.method_source)
    .bind(reception.method_name)
    .bind(Json(reception.proof))
    .bind(version_source)
    .bind(version_name)
    .bind(unknown)
    .bind(keeping.days)
    .bind(keeping.action)
    .execute(tx.conn())
    .await
    .map_err(|error| taken(error, Reason::WebhookNameTaken))?;
    if done.rows_affected() == 0 {
        return Err(Error::conflict(Reason::WebhookServiceChanged));
    }
    record(tx, objects::SERVICE_UPDATED, id).await?;
    if before.sender != sender {
        put_aside(tx, Named::Sender, &before.sender, id).await?;
        take_back(tx, Named::Sender, &sender).await?;
    }
    update_version(tx, changed, &wanted.contract).await
}

/// What tells what becomes of the messages of each service.
pub async fn kept(tx: &mut TenantTx) -> Result<Vec<Judging>> {
    let ids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM webhooks.services ORDER BY id")
        .fetch_all(tx.conn())
        .await?;
    let mut all = Vec::with_capacity(ids.len());
    for id in ids {
        all.push(Judging::of(id, &service(tx, id).await?));
    }
    Ok(all)
}

/// The identifiers of a version, by method.
pub async fn identifiers(tx: &mut TenantTx, service: Uuid, version: &str) -> Result<Identifiers> {
    let Json(found) = sqlx::query_scalar(
        "SELECT identifiers FROM webhooks.versions WHERE service_id = $1 AND name = $2",
    )
    .bind(service)
    .bind(version)
    .fetch_one(tx.conn())
    .await?;
    Ok(found)
}

/// The longest that the tenant lets its services keep their messages.
pub async fn max_days(tx: &mut TenantTx) -> Result<Option<i32>> {
    Ok(sqlx::query_scalar("SELECT max_days FROM webhooks.limits")
        .fetch_optional(tx.conn())
        .await?)
}

pub async fn set_max_days(tx: &mut TenantTx, max: Option<i32>) -> Result<()> {
    let Some(event) = retention::limit_event(max_days(tx).await?, max) else {
        return Ok(());
    };
    let query = match max {
        Some(_) => {
            "INSERT INTO webhooks.limits (id, max_days) VALUES ($1, $2)
             ON CONFLICT (id) DO UPDATE SET max_days = excluded.max_days"
        }
        None => "DELETE FROM webhooks.limits WHERE id = $1 AND $2::int IS NULL",
    };
    sqlx::query(query)
        .bind(LIMIT)
        .bind(max)
        .execute(tx.conn())
        .await?;
    record(tx, event, LIMIT).await
}

/// No service keeps its messages longer. Returns those that did, as they were.
pub async fn bring_to(tx: &mut TenantTx, max: i32) -> Result<Vec<Above>> {
    let above: Vec<(Uuid, String, i32)> = sqlx::query_as(
        "SELECT id, name, retention_days FROM webhooks.services
         WHERE retention_days > $1 ORDER BY lower(name), id",
    )
    .bind(max)
    .fetch_all(tx.conn())
    .await?;
    for (id, ..) in &above {
        sqlx::query(
            "UPDATE webhooks.services SET retention_days = $2, version = version + 1
             WHERE id = $1",
        )
        .bind(id)
        .bind(max)
        .execute(tx.conn())
        .await?;
        record(tx, objects::SERVICE_UPDATED, *id).await?;
    }
    let told = |(id, name, days)| Above { id, name, days };
    Ok(above.into_iter().map(told).collect())
}

/// Someone who reads the service before this can no longer save it.
async fn move_on(tx: &mut TenantTx, id: Uuid, read: i32) -> Result<()> {
    let done = sqlx::query(
        "UPDATE webhooks.services SET version = version + 1 WHERE id = $1 AND version = $2",
    )
    .bind(id)
    .bind(read)
    .execute(tx.conn())
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::conflict(Reason::WebhookServiceChanged));
    }
    record(tx, objects::SERVICE_UPDATED, id).await
}

/// Takes the messages of another version too. Returns its name.
pub async fn add_version(
    tx: &mut TenantTx,
    id: Uuid,
    read: i32,
    wanted: &WantedVersion,
) -> Result<String> {
    uses::lock(tx).await?;
    let before = service(tx, id).await?;
    before.check_room()?;
    move_on(tx, id, read).await?;
    let last = before
        .versions
        .last()
        .map_or(0, |version| rank(&version.name));
    let name = format!("v{}", last + 1);
    // What comes now is told from the one that is there.
    for gone in before.versions.iter().filter(|version| version.removed) {
        delete_version(tx, gone).await?;
    }
    insert_version(tx, id, &name, wanted).await?;
    Ok(name)
}

/// Its messages are not taken any more. What is done with them goes first.
pub async fn remove_version(tx: &mut TenantTx, id: Uuid, read: i32, name: &str) -> Result<()> {
    let before = service(tx, id).await?;
    let gone = before.taken_one(Some(name))?;
    before.check_other()?;
    check_unused(tx, id, name, gone.exposed.iter()).await?;
    move_on(tx, id, read).await?;
    sqlx::query(
        "UPDATE webhooks.versions
         SET removed = true, exposed = '[]', personal = '{}', identifiers = '{}',
             transactions_from = NULL
         WHERE id = $1",
    )
    .bind(gone.id)
    .execute(tx.conn())
    .await?;
    record(tx, objects::VERSION_REMOVED, gone.id).await
}

/// Nothing is left of it but the messages that came.
async fn delete_version(tx: &mut TenantTx, version: &Version) -> Result<()> {
    sqlx::query("DELETE FROM webhooks.versions WHERE id = $1")
        .bind(version.id)
        .execute(tx.conn())
        .await?;
    record(tx, objects::VERSION_DELETED, version.id).await?;
    if let Some(copied) = version.copied_contract {
        forget_its_own(tx, copied).await?;
    }
    forget_its_own(tx, version.contract_id).await
}

/// In the order of their names.
pub async fn ids(tx: &mut TenantTx) -> Result<Vec<Uuid>> {
    let all = "SELECT id FROM webhooks.services ORDER BY lower(name), id";
    Ok(sqlx::query_scalar(all).fetch_all(tx.conn()).await?)
}

/// Those that wait for the transactions of another one, in the same order.
pub async fn waiting(tx: &mut TenantTx) -> Result<Vec<Uuid>> {
    Ok(sqlx::query_scalar(
        "SELECT id FROM webhooks.services s
         WHERE EXISTS (SELECT FROM webhooks.versions
                       WHERE service_id = s.id AND NOT removed AND transactions_from IS NOT NULL)
         ORDER BY lower(name), id",
    )
    .fetch_all(tx.conn())
    .await?)
}

/// Refuses a service that someone saved since it was read, and keeps it as it is.
pub async fn check_read(tx: &mut TenantTx, id: Uuid, read: i32) -> Result<()> {
    let now: Option<i32> =
        sqlx::query_scalar("SELECT version FROM webhooks.services WHERE id = $1 FOR SHARE")
            .bind(id)
            .fetch_optional(tx.conn())
            .await?;
    match now {
        None => Err(Error::NotFound),
        Some(now) if now != read => Err(Error::conflict(Reason::WebhookServiceChanged)),
        Some(_) => Ok(()),
    }
}

/// The newest version of a service waits for the transactions of another one.
pub async fn wait_for(tx: &mut TenantTx, id: Uuid, from: Uuid) -> Result<()> {
    let version = service(tx, id).await?.taken_one(None)?.id;
    sqlx::query("UPDATE webhooks.versions SET transactions_from = $2 WHERE id = $1")
        .bind(version)
        .bind(from)
        .execute(tx.conn())
        .await?;
    record(tx, objects::VERSION_UPDATED, version).await
}

/// A version waits for no transactions any more. `from`: the contract that they were
/// written for, when it says something else: one that is only for a service is copied.
pub async fn copied(tx: &mut TenantTx, version: &Version, from: Option<Uuid>) -> Result<()> {
    let kept = match from {
        None => None,
        Some(id) => {
            let found = contract(tx, id).await?;
            match &found.url {
                Some(url) => Some(add_contract(tx, None, Some(url), &found.files.0).await?),
                None => Some(id),
            }
        }
    };
    let done = sqlx::query(
        "UPDATE webhooks.versions SET transactions_from = NULL, copied_contract = $2
         WHERE id = $1 AND (transactions_from, copied_contract) IS DISTINCT FROM (NULL, $2)",
    )
    .bind(version.id)
    .bind(kept)
    .execute(tx.conn())
    .await?;
    if done.rows_affected() == 0 {
        return Ok(());
    }
    if let Some(before) = version.copied_contract {
        forget_its_own(tx, before).await?;
    }
    record(tx, objects::VERSION_UPDATED, version.id).await
}

/// Exposes a method of a version, with this identifier unless it has one.
pub async fn expose(
    tx: &mut TenantTx,
    id: Uuid,
    read: i32,
    version: &Version,
    wanted: &WantedVersion,
) -> Result<()> {
    move_on(tx, id, read).await?;
    update_version(tx, version, wanted).await
}

pub async fn delete(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    let service = service(tx, id).await?;
    let used_by = relied_on(tx, SERVICE, id).await?;
    if !used_by.is_empty() {
        return Err(Error::conflict(Reason::WebhookServiceUsed { used_by }));
    }
    for version in &service.versions {
        delete_version(tx, version).await?;
    }
    sqlx::query("DELETE FROM webhooks.services WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    record(tx, objects::SERVICE_DELETED, id).await?;
    put_aside(tx, Named::Sender, &service.sender, id).await?;
    put_aside(tx, Named::Contract, &service.contract_key, id).await
}

/// The copy of what is published elsewhere only was for its service. A file of
/// « Contrats entrants » stays there.
async fn forget_its_own(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    match contract(tx, id).await?.url {
        Some(_) => remove_contract(tx, id).await,
        None => Ok(()),
    }
}

async fn record(tx: &mut TenantTx, event: EventType, id: Uuid) -> Result<()> {
    events::record(tx, event, id).await
}

fn taken(error: sqlx::Error, reason: Reason) -> Error {
    match error.as_database_error() {
        Some(database) if database.is_unique_violation() => Error::conflict(reason).on("name"),
        _ => error.into(),
    }
}

/// `(id, name, contract_key, version, exposed, personal, identifiers, files, method field)`
type ExposedRow = (
    Uuid,
    String,
    String,
    String,
    Json<Vec<String>>,
    Json<Marks>,
    Json<Identifiers>,
    Json<Vec<File>>,
    Option<String>,
);

/// What the modules of the tenant can use: of each version of a service, its exposed
/// methods.
pub async fn exposed(tx: &mut TenantTx) -> Result<Vec<Exposed>> {
    let rows: Vec<ExposedRow> = sqlx::query_as(
        "SELECT s.id, s.name, s.contract_key, v.name, v.exposed, v.personal, v.identifiers,
                c.files, CASE WHEN s.method_source = 'field' THEN s.method_name END
         FROM webhooks.services s JOIN webhooks.versions v ON v.service_id = s.id
              JOIN webhooks.contracts c ON c.id = v.contract_id
         WHERE v.exposed <> '[]' ORDER BY lower(s.name), s.id, length(v.name), v.name",
    )
    .fetch_all(tx.conn())
    .await?;
    let mut all = Vec::with_capacity(rows.len());
    for row in rows {
        let (id, name, contract_key, version, Json(exposed), personal, identifiers, files, method) =
            row;
        let (Json(mut personal), Json(mut identifiers), Json(files)) =
            (personal, identifiers, files);
        let (_, contract): (_, Contract) = reading::again(files).await?;
        let contract = contract.only(&exposed);
        personal.retain(|key, _| contract.models.iter().any(|model| model.key == *key));
        identifiers.retain(|method, _| exposed.contains(method));
        all.push(Exposed {
            id,
            name,
            contract_key,
            contract_version: version,
            contract,
            personal,
            identifiers,
            method_field: method,
        });
    }
    Ok(all)
}

/// A version of a service, with the names of its exposed methods.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Methods {
    /// Of the service.
    pub id: Uuid,
    pub name: String,
    pub version: String,
    #[sqlx(json)]
    pub exposed: Vec<String>,
}

/// The same without what their contracts say, for whoever only needs their names.
pub async fn methods(tx: &mut TenantTx) -> Result<Vec<Methods>> {
    let all = "SELECT s.id, s.name, v.name AS version, v.exposed
               FROM webhooks.services s JOIN webhooks.versions v ON v.service_id = s.id
               WHERE NOT v.removed ORDER BY lower(s.name), s.id, length(v.name), v.name";
    Ok(sqlx::query_as(all).fetch_all(tx.conn()).await?)
}

/// The same among settings that go to another environment.
pub fn methods_in(settings: &SettingsState) -> Result<Vec<Methods>> {
    let rows = |table: &str| settings.get(table).map(Vec::as_slice).unwrap_or_default();
    let methods = |row: &serde_json::Value| {
        let mut services = rows(SERVICES).iter();
        let service = services.find(|service| service["id"] == row["service_id"]);
        let name = service.map(|service| service["name"].clone());
        Ok(Methods {
            id: serde_json::from_value(row["service_id"].clone())?,
            name: serde_json::from_value(name.unwrap_or_default())?,
            version: serde_json::from_value(row["name"].clone())?,
            exposed: serde_json::from_value(row["exposed"].clone())?,
        })
    };
    let taken = rows(VERSIONS).iter().filter(|row| row["removed"] != true);
    taken.map(methods).collect()
}

/// What a version of a service was made from, and what it says: to tell what becomes of
/// what was copied from one to the other.
pub struct Successive {
    pub service: Uuid,
    pub version: String,
    before: Vec<File>,
    after: Vec<File>,
}

impl Successive {
    /// The contract of the version before, and its own.
    pub async fn read(self) -> Result<(Contract, Contract)> {
        let (_, before) = reading::again::<Contract>(self.before).await?;
        let (_, after) = reading::again::<Contract>(self.after).await?;
        Ok((before, after))
    }
}

/// Those that come after another one, even one that was removed since, and those that were
/// copied from another service with another contract.
pub async fn successive(tx: &mut TenantTx) -> Result<Vec<Successive>> {
    type Files = Json<Vec<File>>;
    let copied: Vec<(Uuid, String, Files, Files)> = sqlx::query_as(
        "SELECT v.service_id, v.name, b.files, c.files
         FROM webhooks.versions v JOIN webhooks.contracts b ON b.id = v.copied_contract
              JOIN webhooks.contracts c ON c.id = v.contract_id
         WHERE NOT v.removed",
    )
    .fetch_all(tx.conn())
    .await?;
    let copied = copied
        .into_iter()
        .map(|(service, version, before, after)| Successive {
            service,
            version,
            before: before.0,
            after: after.0,
        });
    let rows: Vec<(Uuid, String, bool, Files)> = sqlx::query_as(
        "SELECT v.service_id, v.name, v.removed, c.files
         FROM webhooks.versions v JOIN webhooks.contracts c ON c.id = v.contract_id
         WHERE (SELECT count(*) FROM webhooks.versions o WHERE o.service_id = v.service_id) > 1
         ORDER BY v.service_id, length(v.name), v.name",
    )
    .fetch_all(tx.conn())
    .await?;
    let pairs = rows.windows(2).filter_map(|pair| {
        let [(of, _, _, before), (service, version, removed, after)] = pair else {
            return None;
        };
        (of == service && !removed).then(|| Successive {
            service: *service,
            version: version.clone(),
            before: before.0.clone(),
            after: after.0.clone(),
        })
    });
    Ok(pairs.chain(copied).collect())
}

/// The services that have this contract.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    let Some(id) = (setting.kind == CONTRACT)
        .then(|| Uuid::parse_str(setting.key).ok())
        .flatten()
    else {
        return Ok(Vec::new());
    };
    let found: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, name FROM webhooks.services s
         WHERE EXISTS (SELECT FROM webhooks.versions v
                       WHERE v.service_id = s.id AND $1 IN (v.contract_id, v.copied_contract))
         ORDER BY lower(name)",
    )
    .bind(id)
    .fetch_all(tx.conn())
    .await?;
    let usage = |(id, name): (Uuid, String)| Usage {
        object: SERVICE,
        id,
        labels: Labels::in_every_language(&name),
    };
    Ok(found.into_iter().map(usage).collect())
}

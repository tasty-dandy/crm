use std::collections::{BTreeMap, BTreeSet};

use crm_kernel::culture::Language;
use crm_kernel::events::{self, EventType};
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Error, Result, TenantTx};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::reading::File;
use crate::{CONTRACT, Contract, Reason, SERVICE, objects};

/// What is about people: the properties, by the key of their model. Without any, the
/// whole model is.
pub type Marks = BTreeMap<String, BTreeSet<String>>;

/// In a list.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "WebhookServiceRow")]
pub struct ServiceRow {
    id: Uuid,
    name: String,
    /// Where its contract is published…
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
    pub contract_id: Uuid,
    pub exposed: Json<Vec<String>>,
    pub personal: Json<Marks>,
    pub version: i32,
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
    /// With the exposed methods only.
    pub contract: Contract,
    #[ts(type = "Record<string, Array<string>>")]
    pub personal: Marks,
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
    pub contract: Uuid,
    pub exposed: Vec<String>,
    pub personal: Marks,
}

pub async fn services(tx: &mut TenantTx) -> Result<Vec<ServiceRow>> {
    Ok(sqlx::query_as(
        "SELECT s.id, s.name, c.url, c.name AS file, jsonb_array_length(s.exposed) AS exposed
         FROM webhooks.services s JOIN webhooks.contracts c ON c.id = s.contract_id
         ORDER BY lower(s.name), s.id",
    )
    .fetch_all(tx.conn())
    .await?)
}

pub async fn contracts(tx: &mut TenantTx) -> Result<Vec<ContractRow>> {
    Ok(sqlx::query_as(
        "SELECT c.id, c.name, ARRAY(
             SELECT s.name FROM webhooks.services s WHERE s.contract_id = c.id
             ORDER BY lower(s.name)
         ) AS services
         FROM webhooks.contracts c WHERE c.name IS NOT NULL ORDER BY lower(c.name), c.id",
    )
    .fetch_all(tx.conn())
    .await?)
}

pub async fn service(tx: &mut TenantTx, id: Uuid) -> Result<Service> {
    sqlx::query_as(
        "SELECT name, contract_id, exposed, personal, version
         FROM webhooks.services WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)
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

pub async fn create(tx: &mut TenantTx, wanted: &Wanted) -> Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO webhooks.services (id, name, contract_id, exposed, personal, version)
         VALUES ($1, $2, $3, $4, $5, 1)",
    )
    .bind(id)
    .bind(&wanted.name)
    .bind(wanted.contract)
    .bind(Json(&wanted.exposed))
    .bind(Json(&wanted.personal))
    .execute(tx.conn())
    .await
    .map_err(|error| taken(error, Reason::WebhookNameTaken))?;
    record(tx, objects::SERVICE_CREATED, id).await?;
    Ok(id)
}

/// `version`: the one that was read.
pub async fn update(tx: &mut TenantTx, id: Uuid, version: i32, wanted: &Wanted) -> Result<()> {
    let before = service(tx, id).await?;
    let done = sqlx::query(
        "UPDATE webhooks.services
         SET name = $3, contract_id = $4, exposed = $5, personal = $6, version = version + 1
         WHERE id = $1 AND version = $2",
    )
    .bind(id)
    .bind(version)
    .bind(&wanted.name)
    .bind(wanted.contract)
    .bind(Json(&wanted.exposed))
    .bind(Json(&wanted.personal))
    .execute(tx.conn())
    .await
    .map_err(|error| taken(error, Reason::WebhookNameTaken))?;
    if done.rows_affected() == 0 {
        return Err(Error::conflict(Reason::WebhookServiceChanged));
    }
    record(tx, objects::SERVICE_UPDATED, id).await?;
    if before.contract_id != wanted.contract {
        forget_its_own(tx, before.contract_id).await?;
    }
    Ok(())
}

pub async fn delete(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    let service = service(tx, id).await?;
    let used_by = relied_on(tx, SERVICE, id).await?;
    if !used_by.is_empty() {
        return Err(Error::conflict(Reason::WebhookServiceUsed { used_by }));
    }
    sqlx::query("DELETE FROM webhooks.services WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    record(tx, objects::SERVICE_DELETED, id).await?;
    forget_its_own(tx, service.contract_id).await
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

/// `(id, name, exposed, personal, files)`
type ExposedRow = (
    Uuid,
    String,
    Json<Vec<String>>,
    Json<Marks>,
    Json<Vec<File>>,
);

/// What the modules of the tenant can use: of each service, its exposed methods.
pub async fn exposed(tx: &mut TenantTx) -> Result<Vec<Exposed>> {
    let rows: Vec<ExposedRow> = sqlx::query_as(
        "SELECT s.id, s.name, s.exposed, s.personal, c.files
             FROM webhooks.services s JOIN webhooks.contracts c ON c.id = s.contract_id
             WHERE s.exposed <> '[]' ORDER BY lower(s.name), s.id",
    )
    .fetch_all(tx.conn())
    .await?;
    let mut all = Vec::with_capacity(rows.len());
    for (id, name, Json(exposed), Json(mut personal), Json(files)) in rows {
        let (_, contract) = crate::reading::again(files).await?;
        let contract = contract.only(&exposed);
        personal.retain(|key, _| contract.models.iter().any(|model| model.key == *key));
        all.push(Exposed {
            id,
            name,
            contract,
            personal,
        });
    }
    Ok(all)
}

const LANGUAGES: [Language; 5] = [
    Language::Fr,
    Language::En,
    Language::Es,
    Language::De,
    Language::It,
];

/// The services that have this contract.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    let Some(id) = (setting.kind == CONTRACT)
        .then(|| Uuid::parse_str(setting.key).ok())
        .flatten()
    else {
        return Ok(Vec::new());
    };
    let found: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, name FROM webhooks.services WHERE contract_id = $1 ORDER BY lower(name)",
    )
    .bind(id)
    .fetch_all(tx.conn())
    .await?;
    let usage = |(id, name): (Uuid, String)| Usage {
        object: SERVICE,
        id,
        // The same in every language: someone typed it.
        labels: LANGUAGES
            .map(|one| (one, name.clone()))
            .into_iter()
            .collect(),
    };
    Ok(found.into_iter().map(usage).collect())
}

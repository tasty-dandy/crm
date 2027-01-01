use std::collections::{BTreeMap, BTreeSet, HashSet};

use crm_kernel::culture::{Labels, Language};
use crm_kernel::events::{self, EventType};
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Error, Result, SettingsState, TenantTx};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::identifiers::Identifiers;
use crate::reading::File;
use crate::{CONTRACT, Contract, METHOD, Proof, Reason, SERVICE, SERVICES, keys, objects};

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
    pub sender: String,
    pub contract_key: String,
    pub method_source: MethodSource,
    pub method_name: String,
    pub proof: Json<Proof>,
    pub identifiers: Json<Identifiers>,
    pub version: i32,
}

/// A contract has a single version for now.
pub const VERSION: &str = "v1";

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
    pub contract_version: &'static str,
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
    pub contract: Uuid,
    pub exposed: Vec<String>,
    pub personal: Marks,
    /// What is not said stays, or is the usual for a new one.
    pub sender: Option<String>,
    pub reception: Option<Reception>,
    pub identifiers: Identifiers,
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
        "SELECT name, contract_id, exposed, personal, sender, contract_key, method_source,
                method_name, proof, identifiers, version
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
    sqlx::query(
        "INSERT INTO webhooks.services (id, name, contract_id, exposed, personal, sender,
                                        contract_key, method_source, method_name, proof, identifiers,
                                        version)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 1)",
    )
    .bind(id)
    .bind(&wanted.name)
    .bind(wanted.contract)
    .bind(Json(&wanted.exposed))
    .bind(Json(&wanted.personal))
    .bind(sender)
    .bind(keys::free(&wanted.name, &contracts))
    .bind(reception.method_source)
    .bind(reception.method_name)
    .bind(Json(reception.proof))
    .bind(Json(&wanted.identifiers))
    .execute(tx.conn())
    .await
    .map_err(|error| taken(error, Reason::WebhookNameTaken))?;
    record(tx, objects::SERVICE_CREATED, id).await?;
    Ok(id)
}

/// `version`: the one that was read.
pub async fn update(tx: &mut TenantTx, id: Uuid, version: i32, wanted: Wanted) -> Result<()> {
    uses::lock(tx).await?;
    let before = service(tx, id).await?;
    for method in before
        .exposed
        .iter()
        .filter(|one| !wanted.exposed.contains(one))
    {
        let setting = Setting {
            kind: METHOD,
            within: &id.to_string(),
            key: method,
        };
        let used_by = uses::of(tx, setting).await?;
        if !used_by.is_empty() {
            let method = method.clone();
            let reason = Reason::WebhookMethodUsed { method, used_by };
            return Err(Error::conflict(reason).on("exposed"));
        }
    }
    let sender = match &wanted.sender {
        Some(typed) => sender(tx, typed, id).await?,
        None => before.sender.clone(),
    };
    let reception = wanted.reception.unwrap_or(Reception {
        method_source: before.method_source,
        method_name: before.method_name,
        proof: before.proof.0,
    });
    let done = sqlx::query(
        "UPDATE webhooks.services
         SET name = $3, contract_id = $4, exposed = $5, personal = $6, sender = $7,
             method_source = $8, method_name = $9, proof = $10, identifiers = $11,
             version = version + 1
         WHERE id = $1 AND version = $2",
    )
    .bind(id)
    .bind(version)
    .bind(&wanted.name)
    .bind(wanted.contract)
    .bind(Json(&wanted.exposed))
    .bind(Json(&wanted.personal))
    .bind(&sender)
    .bind(reception.method_source)
    .bind(reception.method_name)
    .bind(Json(reception.proof))
    .bind(Json(&wanted.identifiers))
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
    put_aside(tx, Named::Sender, &service.sender, id).await?;
    put_aside(tx, Named::Contract, &service.contract_key, id).await?;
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

/// `(id, name, contract_key, exposed, personal, identifiers, files)`
type ExposedRow = (
    Uuid,
    String,
    String,
    Json<Vec<String>>,
    Json<Marks>,
    Json<Identifiers>,
    Json<Vec<File>>,
    Option<String>,
);

/// What the modules of the tenant can use: of each service, its exposed methods.
pub async fn exposed(tx: &mut TenantTx) -> Result<Vec<Exposed>> {
    let rows: Vec<ExposedRow> = sqlx::query_as(
        "SELECT s.id, s.name, s.contract_key, s.exposed, s.personal, s.identifiers, c.files,
                    CASE WHEN s.method_source = 'field' THEN s.method_name END
             FROM webhooks.services s JOIN webhooks.contracts c ON c.id = s.contract_id
             WHERE s.exposed <> '[]' ORDER BY lower(s.name), s.id",
    )
    .fetch_all(tx.conn())
    .await?;
    let mut all = Vec::with_capacity(rows.len());
    for row in rows {
        let (id, name, contract_key, Json(exposed), personal, identifiers, files, method) = row;
        let (Json(mut personal), Json(mut identifiers), Json(files)) =
            (personal, identifiers, files);
        let (_, contract) = crate::reading::again(files).await?;
        let contract = contract.only(&exposed);
        personal.retain(|key, _| contract.models.iter().any(|model| model.key == *key));
        identifiers.retain(|method, _| exposed.contains(method));
        all.push(Exposed {
            id,
            name,
            contract_key,
            contract_version: VERSION,
            contract,
            personal,
            identifiers,
            method_field: method,
        });
    }
    Ok(all)
}

/// A service, with the names of its exposed methods.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Methods {
    pub id: Uuid,
    pub name: String,
    #[sqlx(json)]
    pub exposed: Vec<String>,
}

/// The same without what their contracts say, for whoever only needs their names.
pub async fn methods(tx: &mut TenantTx) -> Result<Vec<Methods>> {
    let all = "SELECT id, name, exposed FROM webhooks.services ORDER BY lower(name), id";
    Ok(sqlx::query_as(all).fetch_all(tx.conn()).await?)
}

/// The same among settings that go to another environment.
pub fn methods_in(settings: &SettingsState) -> Result<Vec<Methods>> {
    let rows = settings.get(SERVICES).into_iter().flatten();
    let methods = |row: &serde_json::Value| {
        Ok(Methods {
            id: serde_json::from_value(row["id"].clone())?,
            name: serde_json::from_value(row["name"].clone())?,
            exposed: serde_json::from_value(row["exposed"].clone())?,
        })
    };
    rows.map(methods).collect()
}

/// The names of something that someone typed: the same in every language.
pub fn in_every_language(name: &str) -> Labels {
    let names = LANGUAGES.map(|one| (one, name.to_owned()));
    names.into_iter().collect()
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
        labels: in_every_language(&name),
    };
    Ok(found.into_iter().map(usage).collect())
}

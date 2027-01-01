use std::collections::HashMap;

use crm_kernel::culture::{self, Labels, Language};
use crm_kernel::services::{Caller, ServiceAccesses};
use crm_kernel::structure::MODULE;
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Code, Context, Db, Error, Result, SettingsState, TenantTx, check_code, events};
use crm_schemas::Table;
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use uuid::Uuid;

use crate::model::{
    Definition, Service, ServiceInput, ServiceView, check_service_key, name_of, site,
};
use crate::{Reason, SERVICE, SERVICES, fills, objects};

const COLUMNS: &str = "id, module, key, labels, definition";
const THERE: &str = "NOT schemas.is_archived('m_' || module || '.')";

/// Not those of what is archived.
pub async fn all(tx: &mut TenantTx) -> Result<Vec<Service>> {
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM services.services WHERE {THERE} ORDER BY module, id"
    )))
    .fetch_all(tx.conn())
    .await?)
}

pub async fn get(tx: &mut TenantTx, id: Uuid) -> Result<Service> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM services.services WHERE id = $1 AND {THERE}"
    )))
    .bind(id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)
}

/// The one with this full name.
pub async fn named(tx: &mut TenantTx, name: &str) -> Result<Option<Service>> {
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM services.services
         WHERE 'm_' || module || ':' || key = $1 AND {THERE}"
    )))
    .bind(name)
    .fetch_optional(tx.conn())
    .await?)
}

pub async fn version(tx: &mut TenantTx, id: Uuid) -> Result<String> {
    Ok(sqlx::query_scalar(
        "SELECT md5(concat_ws(' ', labels, definition)) FROM services.services WHERE id = $1",
    )
    .bind(id)
    .fetch_one(tx.conn())
    .await?)
}

fn setting<'a>(module: &'a str, key: &'a str) -> Setting<'a> {
    Setting {
        kind: SERVICE,
        within: module,
        key,
    }
}

/// What a screen shows of one, besides what its environment has for it.
pub struct Shown {
    pub service: Service,
    version: String,
    used_by: Vec<Usage>,
}

pub async fn shown(tx: &mut TenantTx, service: Service) -> Result<Shown> {
    Ok(Shown {
        version: version(tx, service.id).await?,
        used_by: uses::of(tx, setting(&service.module, &service.key)).await?,
        service,
    })
}

pub async fn view(
    db: &Db,
    ctx: &Context,
    accesses: &mut ServiceAccesses,
    shown: Shown,
) -> Result<ServiceView> {
    let Shown {
        service,
        version,
        used_by,
    } = shown;
    let site = site(&service.definition.url()?);
    let access = accesses.all.remove(&service.id).unwrap_or_default();
    let stopped = match check_code(db, ctx, &service.code(Labels::default(), true)?).await {
        Ok(()) => false,
        Err(Error::Conflict(_)) => true,
        Err(error) => return Err(error),
    };
    Ok(ServiceView {
        has_key: service.definition.access.is_none() || access.site.as_ref() == Some(&site),
        service,
        version,
        site,
        access,
        stopped,
        used_by,
    })
}

/// A service that is about to be saved, checked and cleaned up. Its address is looked
/// up: to call without any transaction open.
pub async fn checked(
    caller: &Caller,
    language: Language,
    input: ServiceInput,
) -> Result<ServiceInput> {
    check_service_key(&input.key)?;
    let labels = input.labels.validated("labels", language)?;
    let definition = input.definition.complete(language)?;
    definition.check_address(caller).await?;
    Ok(ServiceInput {
        labels,
        definition,
        ..input
    })
}

/// Refuses norms that do not exist. They are not deleted until the end of the transaction
/// if [`uses::lock`] was called.
pub async fn check_norms(tx: &mut TenantTx, definition: &Definition) -> Result<()> {
    for (i, input) in definition.inputs.iter().enumerate() {
        let checked = crm_schemas::check_norm(tx, input.norm.as_deref()).await;
        checked.map_err(|error| error.within(&format!("definition.inputs[{i}]")))?;
    }
    Ok(())
}

fn usage(service: Service) -> Usage {
    Usage {
        object: SERVICE,
        id: service.id,
        labels: service.labels,
    }
}

/// Every one of them, archived ones included.
async fn whole(tx: &mut TenantTx) -> Result<Vec<Service>> {
    let sql = format!("SELECT {COLUMNS} FROM services.services ORDER BY module, id");
    Ok(sqlx::query_as(AssertSqlSafe(sql))
        .fetch_all(tx.conn())
        .await?)
}

/// Those that ask a text to respect this norm.
pub async fn with_norm(tx: &mut TenantTx, norm: &str) -> Result<Vec<Usage>> {
    let services = whole(tx).await?.into_iter();
    let has = |service: &Service| service.definition.norms().iter().any(|key| key == norm);
    Ok(services.filter(has).map(usage).collect())
}

/// Those that lost a norm.
pub async fn unsound(tx: &mut TenantTx) -> Result<Vec<Usage>> {
    let mut unsound = Vec::new();
    for service in all(tx).await? {
        let keys = service.definition.norms();
        if keys.is_empty() {
            continue;
        }
        let known = crm_schemas::norms(tx, &keys).await?;
        if !keys
            .iter()
            .all(|key| known.iter().any(|norm| norm.key == *key))
        {
            unsound.push(usage(service));
        }
    }
    Ok(unsound)
}

/// `input` is checked.
pub async fn create(tx: &mut TenantTx, input: ServiceInput) -> Result<Service> {
    crm_schemas::check_module(tx, &input.module).await?;
    uses::lock(tx).await?;
    check_norms(tx, &input.definition).await?;
    let service: Option<Service> = sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO services.services (id, module, key, labels, definition)
         VALUES ($1, $2, $3, $4, $5) ON CONFLICT (module, key) DO NOTHING RETURNING {COLUMNS}"
    )))
    .bind(Uuid::now_v7())
    .bind(&input.module)
    .bind(&input.key)
    .bind(Json(&input.labels))
    .bind(Json(&input.definition))
    .fetch_optional(tx.conn())
    .await?;
    let Some(service) = service else {
        let key = input.key;
        return Err(Error::conflict(Reason::ServiceKeyTaken { key }).on("key"));
    };
    events::record(tx, objects::SERVICE_CREATED, service.id).await?;
    Ok(service)
}

/// `input` is checked. Its module and its key stay as they are.
pub async fn update(
    tx: &mut TenantTx,
    tables: &'static [Table],
    id: Uuid,
    known: &str,
    input: ServiceInput,
) -> Result<Service> {
    uses::lock(tx).await?;
    let before = get(tx, id).await?;
    if version(tx, id).await? != known {
        return Err(Error::conflict(Reason::ServiceChanged));
    }
    if before.module != input.module || before.key != input.key {
        return Err(Error::NotFound);
    }
    check_norms(tx, &input.definition).await?;
    let used_by = fills::unsuited(tx, tables, &before.name(), &input.definition).await?;
    if !used_by.is_empty() {
        return Err(Error::conflict(Reason::ServiceNeeded { used_by }));
    }
    if before.definition.0 != input.definition && !input.confirmed {
        let used_by = uses::of(tx, setting(&before.module, &before.key)).await?;
        if !used_by.is_empty() {
            return Err(Error::conflict(Reason::ServiceInUse { used_by }));
        }
    }
    let service = sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE services.services SET labels = $2, definition = $3 WHERE id = $1
         RETURNING {COLUMNS}"
    )))
    .bind(id)
    .bind(Json(&input.labels))
    .bind(Json(&input.definition))
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, objects::SERVICE_UPDATED, id).await?;
    Ok(service)
}

pub async fn delete(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    let service = get(tx, id).await?;
    uses::check_none(tx, setting(&service.module, &service.key)).await?;
    sqlx::query("DELETE FROM services.services WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(tx, objects::SERVICE_DELETED, id).await
}

pub fn kept(settings: &SettingsState) -> Result<Vec<Service>> {
    let rows = settings.get(SERVICES).cloned().unwrap_or_default();
    Ok(serde_json::from_value(Value::Array(rows))?)
}

/// Names of the modules by key, and whether each one is archived.
pub fn modules(settings: &SettingsState) -> HashMap<String, (Labels, bool)> {
    let rows = settings.get(crm_schemas::MODULES).into_iter().flatten();
    rows.filter_map(|row| {
        let labels = serde_json::from_value(row["labels"].clone()).ok()?;
        let archived = !row["archived_at"].is_null();
        Some((row["key"].as_str()?.to_owned(), (labels, archived)))
    })
    .collect()
}

/// Each one is accepted like the code of a form: see [`crm_kernel::Sends`].
pub fn code(settings: &SettingsState) -> Result<Vec<Code>> {
    let modules = modules(settings);
    let code = kept(settings)?.into_iter().map(|service| {
        let (module, archived) = modules.get(&service.module).cloned().unwrap_or_default();
        service.code(module, !archived)
    });
    code.collect()
}

/// Refuses services that could not be what someone saved here.
pub fn check_settings(settings: &SettingsState) -> Result<()> {
    let modules = modules(settings);
    for service in kept(settings)? {
        if !modules.contains_key(&service.module) {
            return Err(Error::conflict(crm_schemas::Reason::NeededModuleMissing {
                name: service.labels,
                needed: service.module,
            }));
        }
        check_service_key(&service.key)?;
        let definition = &service.definition.0;
        // Nobody knows here the language that its names were asked for in.
        let mut languages = service.labels.iter().map(|(language, _)| language);
        let sound = |language| {
            let checked = definition.clone().complete(language);
            checked.is_ok_and(|checked| checked == *definition)
        };
        if !languages.any(sound) {
            let name = name_of(&service.module, &service.key);
            return Err(Error::Internal(format!("service {name} was altered")));
        }
    }
    Ok(())
}

/// Whether a use of a service from there is why a module needs another one.
pub fn relies(object: &str, service: &str, need: &Setting<'_>) -> bool {
    need.kind == MODULE && crm_schemas::link(object, service) == Some((need.within, need.key))
}

/// Refuses a service that is out of reach from there.
pub async fn check_reach(tx: &mut TenantTx, object: &str, service: &str) -> Result<()> {
    let Some((by, module)) = crm_schemas::link(object, service) else {
        return Ok(());
    };
    let needs = crm_schemas::needs_of(tx, by).await?;
    if needs.iter().any(|key| key == module) {
        return Ok(());
    }
    Err(out_of_reach(by, module))
}

pub fn out_of_reach(by: &str, module: &str) -> Error {
    let (by, module) = (by.to_owned(), module.to_owned());
    Error::invalid(Reason::ServiceOutOfReach { by, module }).on("service")
}

pub async fn language(tx: &mut TenantTx) -> Result<Language> {
    Ok(culture::reference(tx).await?.language())
}

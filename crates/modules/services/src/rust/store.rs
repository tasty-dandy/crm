use std::collections::{BTreeSet, HashSet};

use crm_kernel::culture::Labels;
use crm_kernel::registries::{self, PackageUse};
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Error, Result, SettingsState, TenantTx, events};
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use uuid::Uuid;

use super::changes::told;
use super::{RUST, RUST_SERVICES, RustDefinition, RustService};
use crate::model::{MAX_KEY, check_service_key};
use crate::store::{THERE, modules};
use crate::{Reason, objects};

const COLUMNS: &str = "id, module, key, labels, definition";

/// Not those of what is archived.
pub async fn all(tx: &mut TenantTx) -> Result<Vec<RustService>> {
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM services.rust_services WHERE {THERE} ORDER BY module, id"
    )))
    .fetch_all(tx.conn())
    .await?)
}

pub async fn get(tx: &mut TenantTx, id: Uuid) -> Result<RustService> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM services.rust_services WHERE id = $1 AND {THERE}"
    )))
    .bind(id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)
}

/// The one with this full name.
pub async fn named(tx: &mut TenantTx, name: &str) -> Result<Option<RustService>> {
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM services.rust_services
         WHERE 'm_' || module || '.rust:' || key = $1 AND {THERE}"
    )))
    .bind(name)
    .fetch_optional(tx.conn())
    .await?)
}

pub fn setting<'a>(module: &'a str, key: &'a str) -> Setting<'a> {
    Setting {
        kind: RUST,
        within: module,
        key,
    }
}

/// The key that it has in its module.
fn key_of(service: &str) -> String {
    let mut key = service.to_owned();
    key.truncate(MAX_KEY);
    key.trim_end_matches('_').to_owned()
}

/// `definition` comes from its file, that is kept.
pub async fn create(
    tx: &mut TenantTx,
    module: &str,
    labels: &Labels,
    definition: &RustDefinition,
) -> Result<Uuid> {
    crm_schemas::check_module(tx, module).await?;
    uses::lock(tx).await?;
    let key = key_of(&definition.content.service);
    let id: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO services.rust_services (id, module, key, labels, definition)
         VALUES ($1, $2, $3, $4, $5) ON CONFLICT (module, key) DO NOTHING RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(module)
    .bind(&key)
    .bind(Json(labels))
    .bind(Json(definition))
    .fetch_optional(tx.conn())
    .await?;
    let taken = || Error::conflict(Reason::ServiceKeyTaken { key }).on("service");
    let id = id.ok_or_else(taken)?;
    events::record(tx, objects::RUST_CREATED, id).await?;
    Ok(id)
}

/// Another version. `known`: the digest of the file that whoever asks compared with. Refused as
/// long as something uses what the new one does not have any more.
pub async fn update(
    tx: &mut TenantTx,
    id: Uuid,
    known: &str,
    (labels, definition): (&Labels, &RustDefinition),
) -> Result<()> {
    uses::lock(tx).await?;
    let before = get(tx, id).await?;
    if before.definition.digest != known {
        return Err(Error::conflict(Reason::ServiceChanged));
    }
    let mut used_by: Vec<Usage> = Vec::new();
    for change in told(tx, &before, &definition.content).await? {
        for usage in change.used_by {
            if !used_by.contains(&usage) {
                used_by.push(usage);
            }
        }
    }
    if !used_by.is_empty() {
        return Err(Error::conflict(Reason::RustChangeUsed { used_by }).on("version"));
    }
    sqlx::query("UPDATE services.rust_services SET labels = $2, definition = $3 WHERE id = $1")
        .bind(id)
        .bind(Json(labels))
        .bind(Json(definition))
        .execute(tx.conn())
        .await?;
    events::record(tx, objects::RUST_UPDATED, id).await
}

pub async fn delete(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    let service = get(tx, id).await?;
    uses::check_none(tx, setting(&service.module, &service.key)).await?;
    sqlx::query("DELETE FROM services.rust_services WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(tx, objects::RUST_DELETED, id).await
}

/// Those whose file is not here: their settings came from another CRM.
pub async fn unsound(tx: &mut TenantTx) -> Result<Vec<Usage>> {
    let services = all(tx).await?;
    if services.is_empty() {
        return Ok(Vec::new());
    }
    let digests: BTreeSet<_> = services.iter().map(|one| &one.definition.digest).collect();
    let digests: Vec<String> = digests.into_iter().cloned().collect();
    let missing = registries::missing(tx, &digests).await?;
    let lost = services.into_iter();
    let lost = lost.filter(|one| missing.contains(&one.definition.digest));
    Ok(lost
        .map(|one| Usage {
            object: RUST,
            id: one.id,
            labels: one.labels,
        })
        .collect())
}

/// What the modules have from the registries, archived or not.
pub async fn packages(tx: &mut TenantTx) -> Result<Vec<PackageUse>> {
    let sql = format!("SELECT {COLUMNS} FROM services.rust_services ORDER BY module, id");
    let services: Vec<RustService> = sqlx::query_as(AssertSqlSafe(sql))
        .fetch_all(tx.conn())
        .await?;
    if services.is_empty() {
        return Ok(Vec::new());
    }
    let modules = crm_schemas::every_module(tx).await?;
    let uses = services.into_iter().map(|one| {
        let module = modules.iter().find(|it| it.key == one.module);
        PackageUse {
            registry: one.definition.0.registry,
            module: module.map_or_else(
                || Labels::in_every_language(&one.module),
                |it| it.labels.clone(),
            ),
            service: one.labels,
        }
    });
    Ok(uses.collect())
}

pub fn kept(settings: &SettingsState) -> Result<Vec<RustService>> {
    let rows = settings.get(RUST_SERVICES).cloned().unwrap_or_default();
    Ok(serde_json::from_value(Value::Array(rows))?)
}

/// Refuses services that could not be what someone saved here.
pub fn check_settings(settings: &SettingsState) -> Result<()> {
    let services = kept(settings)?;
    if services.is_empty() {
        return Ok(());
    }
    let modules = modules(settings);
    for service in services {
        if !modules.contains_key(&service.module) {
            return Err(Error::conflict(crm_schemas::Reason::NeededModuleMissing {
                name: service.labels,
                needed: service.module,
            }));
        }
        check_service_key(&service.key)?;
        let definition = &service.definition.0;
        let digest = &definition.digest;
        let is_digest = digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit());
        let outputs = definition.content.outputs.iter();
        let keys: HashSet<_> = outputs.map(|one| &one.key).collect();
        if !is_digest || keys.len() != definition.content.outputs.len() {
            let name = service.name();
            return Err(Error::Internal(format!("service {name} was altered")));
        }
    }
    Ok(())
}

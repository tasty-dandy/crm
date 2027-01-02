use std::collections::{HashMap, HashSet};

use crm_kernel::culture::{self, Labels, Language};
use crm_kernel::services::{self, Caller, ServiceScript};
use crm_kernel::structure::MODULE;
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{
    Code, Context, Db, Error, Permission, Reason as Common, Result, SettingsState, TenantTx,
    check_code, events,
};
use crm_openapi::{Source, reading};
use crm_schemas::{CREATE_MODULES, Table, WRITE, block_of, module_lock};
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use uuid::Uuid;

use crate::model::{
    Definition, Input as ServiceInputPart, Service, ServiceAction, ServiceInput, ServiceView,
    check_service_key, name_of,
};
use crate::way::{self, Opening, Way};
use crate::{
    CONTRACT, FILLS, Reason, SERVICE, SERVICES, contracts, fills, objects, records, scripts,
};

const COLUMNS: &str = "id, module, key, labels, definition";
pub(crate) const THERE: &str = "NOT schemas.is_archived('m_' || module || '.')";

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

pub fn setting<'a>(module: &'a str, key: &'a str) -> Setting<'a> {
    Setting {
        kind: SERVICE,
        within: module,
        key,
    }
}

/// What a service asks, as its contract says it now. `None` if the contract or the method is
/// not there any more. To call without any transaction open.
pub async fn opening(db: &Db, ctx: &Context, definition: &Definition) -> Result<Option<Opening>> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let stored = contracts::named(&mut tx, &definition.contract).await?;
    drop(tx);
    let Some(stored) = stored else {
        return Ok(None);
    };
    let by_program = stored.program.is_some().then_some(stored.id);
    let opening = way::open(stored.site, stored.files.0, definition.method.clone()).await?;
    Ok(opening.map(|opening| Opening {
        by_program,
        ..opening
    }))
}

/// Everything there is of one for a screen.
pub async fn view(db: &Db, ctx: &Context, id: Uuid) -> Result<ServiceView> {
    let mut tx = db.begin(ctx, WRITE).await?;
    let service = get(&mut tx, id).await?;
    let version = version(&mut tx, id).await?;
    let used_by = uses::of(&mut tx, setting(&service.module, &service.key)).await?;
    let lock = module_lock(&mut tx).await?;
    drop(tx);
    let way = opening(db, ctx, &service.definition).await?;
    let way = way.map(|opening| opening.way);
    let mut accesses = services::accesses(db, ctx).await?;
    let access = accesses.all.remove(&id).unwrap_or_default();
    let code = service.code(way.as_ref(), Labels::default(), true)?;
    let stopped = match check_code(db, ctx, &code).await {
        Ok(()) => false,
        Err(Error::Conflict(_)) => true,
        Err(error) => return Err(error),
    };
    let site = way.as_ref().map(Way::origin);
    let needs_key = way.as_ref().is_some_and(Way::needs_key);
    let used = (!used_by.is_empty()).then(|| {
        let used_by = used_by.clone();
        Error::conflict(Common::SettingUsed { used_by })
    });
    let refused = may_set(ctx, accesses.copy).err();
    let only_copy = Error::conflict(Common::OnlyInCopy);
    let only_copy = (!accesses.copy).then_some(&only_copy);
    let actions = [
        (ServiceAction::Change, lock.as_ref()),
        (ServiceAction::Delete, lock.as_ref().or(used.as_ref())),
        (ServiceAction::Try, refused.as_ref()),
        (ServiceAction::SetLive, refused.as_ref().or(only_copy)),
    ];
    Ok(ServiceView {
        takes_key: way.as_ref().is_some_and(|way| way.key_place().is_some()),
        has_key: !needs_key || access.site == site,
        service,
        version,
        site,
        access,
        stopped,
        used_by,
        actions: actions.map(|(action, off)| action.told(off)).into(),
    })
}

/// Who sets what an environment has for its services: who makes modules in a copy, an
/// administrator in a production.
pub fn may_set(ctx: &Context, copy: bool) -> Result<()> {
    ctx.require(WRITE)?;
    ctx.require(match copy {
        true => CREATE_MODULES,
        false => Permission::Admin,
    })
}

/// A service that is about to be saved, checked and cleaned up. Its contract is read, and
/// its site is looked up: to call without any transaction open.
pub async fn checked(
    db: &Db,
    ctx: &Context,
    caller: &Caller,
    language: Language,
    input: ServiceInput,
) -> Result<ServiceInput> {
    check_service_key(&input.key)?;
    let labels = input.labels.validated("labels", language)?;
    let definition = input.definition.checked(language)?;
    let mut tx = db.begin(ctx, WRITE).await?;
    check_parts(&mut tx, &input.module, &definition).await?;
    drop(tx);
    let opening = opening(db, ctx, &definition).await?;
    let unknown = || Error::invalid(Reason::ExternalMethodUnknown).on("definition.method");
    let way = opening.ok_or_else(unknown)?.way;
    way.check(caller).await?;
    Ok(ServiceInput {
        labels,
        definition: scripts::check(db, ctx, definition, &way).await?,
        ..input
    })
}

/// Refuses norms, a contract or types of record that do not exist, or that are out of reach
/// from the module. They are not deleted until the end of the transaction if
/// [`uses::lock`] was called.
pub async fn check_parts(tx: &mut TenantTx, module: &str, definition: &Definition) -> Result<()> {
    for (i, input) in definition.inputs.iter().enumerate() {
        let checked = crm_schemas::check_norm(tx, input.norm.as_deref()).await;
        checked.map_err(|error| error.within(&format!("definition.inputs[{i}]")))?;
    }
    let needs = crm_schemas::needs_of(tx, module).await?;
    let near = |name: &str, field: &str| match records::is_near(module, &needs, name) {
        true => Ok(()),
        false => {
            let module = block_of(name).to_owned();
            Err(Error::invalid(Reason::PartOutOfReach { module }).on(field))
        }
    };
    if contracts::named(tx, &definition.contract).await?.is_none() {
        return Err(Error::invalid(Reason::ExternalContractUnknown).on("definition.contract"));
    }
    near(&definition.contract, "definition.contract")?;
    if let Some(object) = &definition.object {
        let keys = records::keys(tx, object).await?;
        let unknown = || Error::invalid(Reason::UnknownObject).on("definition.object");
        let keys = keys.ok_or_else(unknown)?;
        near(object, "definition.object")?;
        let taken = |(_, input): &(usize, &ServiceInputPart)| keys.contains(&input.key);
        if let Some((i, input)) = definition.inputs.iter().enumerate().find(taken) {
            let key = input.key.clone();
            let error = Error::invalid(Reason::InputTaken { key });
            return Err(error.on(format!("definition.inputs[{i}].key")));
        }
    }
    let script = match definition.body.is_empty() {
        true => ServiceScript::Parameters,
        false => ServiceScript::Body,
    };
    let read = records::check(tx, module, &definition.reads).await;
    read.map_err(|error| error.on(scripts::field(script)))
}

pub fn usage(service: Service) -> Usage {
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

/// Those that call a method of this contract, by its full name.
pub async fn calling(tx: &mut TenantTx, contract: &str) -> Result<Vec<Service>> {
    let mut services = whole(tx).await?;
    services.retain(|service| service.definition.contract == contract);
    Ok(services)
}

/// Those that rely on a setting.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    let mut services = whole(tx).await?;
    let contract = name_of(setting.within, setting.key);
    services.retain(|service| match setting.kind {
        crm_schemas::NORM => service
            .definition
            .norms()
            .iter()
            .any(|key| key == setting.key),
        CONTRACT => service.definition.contract == contract,
        MODULE => {
            let mut all = service.definition.relies_on();
            service.module == setting.within && all.any(|name| block_of(name) == setting.key)
        }
        _ => false,
    });
    Ok(services.into_iter().map(usage).collect())
}

/// Those that lost a norm, the method that they call, or a type of record.
pub async fn unsound(tx: &mut TenantTx) -> Result<Vec<Usage>> {
    let services = all(tx).await?;
    if services.is_empty() {
        return Ok(Vec::new());
    }
    let keys: Vec<String> = (services.iter())
        .flat_map(|service| service.definition.norms())
        .collect();
    let norms = crm_schemas::norms(tx, &keys).await?;
    let records = tx.records().await?;
    let mut methods: HashMap<String, Vec<String>> = HashMap::new();
    for service in &services {
        let contract = &service.definition.contract;
        if !methods.contains_key(contract) {
            let known = contracts::methods(tx, contract).await?;
            methods.insert(contract.clone(), known);
        }
    }
    let is_sound = |service: &Service| {
        let definition = &service.definition.0;
        let mut objects = definition.object.iter().chain(&definition.reads);
        let norms = |key: &String| norms.iter().any(|norm| norm.key == *key);
        definition.norms().iter().all(norms)
            && methods[&definition.contract].contains(&definition.method)
            && objects.all(|name| records.iter().any(|record| record.object.name == name))
    };
    let lost = services.into_iter().filter(|service| !is_sound(service));
    Ok(lost.map(usage).collect())
}

/// `input` is checked.
pub async fn create(tx: &mut TenantTx, input: ServiceInput) -> Result<Service> {
    crm_schemas::check_module(tx, &input.module).await?;
    uses::lock(tx).await?;
    check_parts(tx, &input.module, &input.definition).await?;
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
    check_parts(tx, &input.module, &input.definition).await?;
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
    let services = kept(settings)?;
    if services.is_empty() {
        return Ok(Vec::new());
    }
    let modules = modules(settings);
    let contracts = contracts::kept(settings)?;
    // Read once each, and only those that are called.
    let mut read: HashMap<&str, Option<(String, Vec<Source>)>> = HashMap::new();
    for service in &services {
        let name = service.definition.contract.as_str();
        read.entry(name).or_insert_with(|| {
            let mut contracts = contracts.iter();
            let contract = contracts.find(|one| name_of(&one.module, &one.key) == name)?;
            let sources = reading::sources_of(&contract.files).ok()?;
            Some((contract.site.clone(), sources))
        });
    }
    let code = services.iter().map(|service| {
        let (module, archived) = modules.get(&service.module).cloned().unwrap_or_default();
        let definition = &service.definition.0;
        let way = match &read[definition.contract.as_str()] {
            Some((site, sources)) => way::of(site, sources, &definition.method)?,
            None => None,
        };
        service.code(way.as_ref(), module, !archived)
    });
    code.collect()
}

/// Those that were described by hand, before there were contracts, are gone, with what they
/// filled.
pub fn upgrade(settings: &mut SettingsState) {
    let mut gone = HashSet::new();
    if let Some(rows) = settings.get_mut(SERVICES) {
        rows.retain(|row| {
            let is_ours = row["definition"]["contract"].is_string();
            if let (false, Some(module), Some(key)) =
                (is_ours, row["module"].as_str(), row["key"].as_str())
            {
                gone.insert(name_of(module, key));
            }
            is_ours
        });
    }
    if let Some(rows) = settings.get_mut(FILLS) {
        rows.retain(|row| {
            !row["service"]
                .as_str()
                .is_some_and(|name| gone.contains(name))
        });
    }
}

/// Refuses services that could not be what someone saved here.
pub fn check_settings(settings: &SettingsState) -> Result<()> {
    let services = kept(settings)?;
    if services.is_empty() {
        return Ok(());
    }
    let modules = modules(settings);
    let needs = crm_schemas::needs_in(settings)?;
    let contracts: HashSet<String> = (contracts::kept(settings)?.iter())
        .map(|one| name_of(&one.module, &one.key))
        .collect();
    for service in services {
        if !modules.contains_key(&service.module) {
            return Err(Error::conflict(crm_schemas::Reason::NeededModuleMissing {
                name: service.labels,
                needed: service.module,
            }));
        }
        check_service_key(&service.key)?;
        let definition = &service.definition.0;
        if !contracts.contains(&definition.contract) {
            return Err(Error::conflict(Reason::ExternalContractUnknown));
        }
        let needed = needs.get(&service.module).map(Vec::as_slice);
        let near =
            |name: &&str| records::is_near(&service.module, needed.unwrap_or_default(), name);
        if let Some(name) = definition.relies_on().find(|name| !near(name)) {
            let module = block_of(name).to_owned();
            return Err(Error::conflict(Reason::PartOutOfReach { module }));
        }
        // Nobody knows here the language that its names were asked for in.
        let mut languages = service.labels.iter().map(|(language, _)| language);
        let sound = |language| {
            let checked = definition.clone().checked(language);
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

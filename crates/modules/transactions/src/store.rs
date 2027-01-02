use std::collections::BTreeSet;

use crm_kernel::culture::Labels;
use crm_kernel::events::Expected;
use crm_kernel::structure::MODULE;
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Error, Reason as Common, Result, SettingsState, TenantTx, Whole, events};
use crm_schemas::{BASE, Definition, Table, TableIn};
use crm_webhooks::{METHOD, Methods, SERVICE, version_within};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::base::Base;
use crate::model::{Action, MAX_STEPS, Missing, Step, object_of};
use crate::objects::{TRANSACTION_CREATED, TRANSACTION_DELETED, TRANSACTION_UPDATED};
use crate::{Reason, TRANSACTION, TRANSACTIONS};

const COLUMNS: &str =
    "id, module, service_id, contract_version, method, version, steps, copied_from";

/// Those of an archived module do nothing until it comes back. No object nor table that
/// a step writes in can be put aside alone.
const SHOWN: &str = "NOT schemas.is_archived('m_' || module || '.')";

/// Kind of a property among the settings that others use.
const PROPERTY: &str = "schema.field";

/// The name that every record of an object has.
pub const NAME: &str = "name";

#[derive(Clone, Debug, sqlx::FromRow, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Transaction {
    pub id: Uuid,
    /// Key of its module.
    pub module: String,
    /// The message that it is for: it never changes.
    pub service_id: Uuid,
    pub contract_version: String,
    pub method: String,
    /// One more each time that it is saved.
    pub version: i32,
    #[sqlx(json)]
    pub steps: Vec<Step>,
    /// The method of the version before that it was copied from, if it was.
    #[serde(default)]
    pub copied_from: Option<String>,
}

impl Transaction {
    /// Whether it is for a method of this version of a service.
    fn is_of(&self, service: &Methods) -> bool {
        service.id == self.service_id && service.version == self.contract_version
    }
}

/// With what people know of its service.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct TransactionShown {
    #[serde(flatten)]
    transaction: Transaction,
    /// Name of the service. None if it is no longer there.
    service: Option<String>,
    /// The service still exposes this method.
    exposed: bool,
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TransactionInput {
    pub service_id: Uuid,
    pub contract_version: String,
    pub method: String,
    pub steps: Vec<Step>,
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TransactionUpdate {
    /// The one that was read.
    pub version: i32,
    pub steps: Vec<Step>,
}

fn with_service(transaction: Transaction, services: &[Methods]) -> TransactionShown {
    let mut of_service = services.iter();
    let service = of_service.find(|service| service.id == transaction.service_id);
    let mut services = services.iter();
    let version = services.find(|service| transaction.is_of(service));
    TransactionShown {
        exposed: version.is_some_and(|one| one.exposed.contains(&transaction.method)),
        service: service.map(|one| one.name.clone()),
        transaction,
    }
}

pub async fn all(tx: &mut TenantTx) -> Result<Vec<TransactionShown>> {
    let sql = format!("SELECT {COLUMNS} FROM transactions.transactions WHERE {SHOWN} ORDER BY id");
    let all: Vec<Transaction> = sqlx::query_as(AssertSqlSafe(sql))
        .fetch_all(tx.conn())
        .await?;
    let services = crm_webhooks::methods(tx).await?;
    let all = all.into_iter().map(|one| with_service(one, &services));
    Ok(all.collect())
}

/// The same, even in archived modules.
pub async fn every(tx: &mut TenantTx) -> Result<Vec<Transaction>> {
    let sql = format!("SELECT {COLUMNS} FROM transactions.transactions ORDER BY id");
    let all = sqlx::query_as(AssertSqlSafe(sql));
    Ok(all.fetch_all(tx.conn()).await?)
}

/// Those that were copied to a new version of a contract.
pub async fn copies(tx: &mut TenantTx) -> Result<Vec<Transaction>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM transactions.transactions
         WHERE copied_from IS NOT NULL AND {SHOWN} ORDER BY id"
    );
    let all = sqlx::query_as(AssertSqlSafe(sql));
    Ok(all.fetch_all(tx.conn()).await?)
}

/// What is done with such a message, if anything is.
pub async fn of_method(
    tx: &mut TenantTx,
    service: Uuid,
    version: &str,
    method: &str,
) -> Result<Option<Transaction>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM transactions.transactions
         WHERE service_id = $1 AND contract_version = $2 AND method = $3 AND {SHOWN}"
    );
    let found = sqlx::query_as(AssertSqlSafe(sql))
        .bind(service)
        .bind(version)
        .bind(method);
    Ok(found.fetch_optional(tx.conn()).await?)
}

/// The messages that something is done with, with what the first step of each writes.
pub async fn expected(tx: &mut TenantTx) -> Result<Vec<Expected>> {
    let sql = format!(
        "SELECT service_id, contract_version, method, steps -> 0 ->> 'table'
         FROM transactions.transactions WHERE {SHOWN}"
    );
    let all: Vec<(Uuid, String, String, String)> = sqlx::query_as(AssertSqlSafe(sql))
        .fetch_all(tx.conn())
        .await?;
    let all = all.into_iter();
    Ok(all
        .map(|(service, version, method, table)| Expected {
            service,
            version,
            method,
            object: object_of(&table),
        })
        .collect())
}

/// Whether it is still as it was read. It then stays so until the end of the transaction.
pub async fn is_same(tx: &mut TenantTx, read: &Transaction) -> Result<bool> {
    let version: Option<i32> =
        sqlx::query_scalar("SELECT version FROM transactions.transactions WHERE id = $1 FOR SHARE")
            .bind(read.id)
            .fetch_optional(tx.conn())
            .await?;
    Ok(version == Some(read.version))
}

async fn find(tx: &mut TenantTx, module: &str, id: Uuid) -> Result<Transaction> {
    let sql = format!(
        "SELECT {COLUMNS} FROM transactions.transactions
         WHERE module = $1 AND id = $2 AND {SHOWN} FOR UPDATE"
    );
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(module).bind(id);
    let found = found.fetch_optional(tx.conn()).await?;
    found.ok_or(Error::NotFound)
}

pub async fn create(
    tx: &mut TenantTx,
    tables: &'static [Table],
    module: String,
    input: TransactionInput,
) -> Result<TransactionShown> {
    // Neither the method nor the tables go away meanwhile.
    uses::lock(tx).await?;
    crm_schemas::check_module(tx, &module).await?;
    let TransactionInput {
        service_id,
        contract_version,
        method,
        steps,
    } = input;
    let services = check_method(tx, service_id, &contract_version, &method).await?;
    check_free(tx, service_id, &contract_version, &method).await?;
    let mut steps = checked(tx, tables, &module, steps).await?;
    steps.iter_mut().for_each(|step| step.copied = false);
    let created = Transaction {
        id: Uuid::now_v7(),
        module,
        service_id,
        contract_version,
        method,
        version: 1,
        steps,
        copied_from: None,
    };
    insert(tx, &created).await?;
    Ok(with_service(created, &services))
}

/// Refuses a method that already has a transaction, even in an archived module.
pub async fn check_free(
    tx: &mut TenantTx,
    service: Uuid,
    version: &str,
    method: &str,
) -> Result<()> {
    let taken: Option<String> = sqlx::query_scalar(
        "SELECT module FROM transactions.transactions
         WHERE service_id = $1 AND contract_version = $2 AND method = $3",
    )
    .bind(service)
    .bind(version)
    .bind(method)
    .fetch_optional(tx.conn())
    .await?;
    let Some(taken) = taken else {
        return Ok(());
    };
    let module = crm_schemas::module_names(tx).await?.remove(&taken);
    Err(Error::conflict(Reason::TransactionExists { module }).on("method"))
}

pub async fn insert(tx: &mut TenantTx, new: &Transaction) -> Result<()> {
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO transactions.transactions ({COLUMNS}) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)"
    )))
    .bind(new.id)
    .bind(&new.module)
    .bind(new.service_id)
    .bind(&new.contract_version)
    .bind(&new.method)
    .bind(new.version)
    .bind(Json(&new.steps))
    .bind(&new.copied_from)
    .execute(tx.conn())
    .await?;
    events::record(tx, TRANSACTION_CREATED, new.id).await
}

/// What a version of a service has for some methods is copied for those of another one.
/// Nobody has looked at these copies yet.
pub async fn copy(
    tx: &mut TenantTx,
    service: Uuid,
    (from, to): (&str, &str),
    methods: &[(String, String)],
) -> Result<()> {
    let all = every(tx).await?;
    let of = |version: &str, method: &str| {
        let is = |one: &&Transaction| {
            one.service_id == service && one.contract_version == version && one.method == method
        };
        all.iter().find(is)
    };
    for (before, after) in methods {
        let Some(copied) = of(from, before) else {
            continue;
        };
        if let Some(taken) = of(to, after) {
            let module = crm_schemas::module_names(tx).await?.remove(&taken.module);
            return Err(Error::conflict(Reason::TransactionExists { module }).on("to"));
        }
        let mut steps = copied.steps.clone();
        steps.iter_mut().for_each(|step| step.copied = true);
        let new = Transaction {
            id: Uuid::now_v7(),
            contract_version: to.to_owned(),
            method: after.clone(),
            version: 1,
            steps,
            copied_from: Some(before.clone()),
            ..copied.clone()
        };
        insert(tx, &new).await?;
    }
    Ok(())
}

/// Those of a version of a service go away with it.
pub async fn forget(tx: &mut TenantTx, service: Uuid, version: &str) -> Result<()> {
    let gone: Vec<Uuid> = sqlx::query_scalar(
        "DELETE FROM transactions.transactions
         WHERE service_id = $1 AND contract_version = $2 RETURNING id",
    )
    .bind(service)
    .bind(version)
    .fetch_all(tx.conn())
    .await?;
    for id in gone {
        events::record(tx, TRANSACTION_DELETED, id).await?;
    }
    Ok(())
}

/// Refuses a method that no message comes for. Gives back those of all the services.
pub async fn check_method(
    tx: &mut TenantTx,
    service: Uuid,
    version: &str,
    method: &str,
) -> Result<Vec<Methods>> {
    let services = crm_webhooks::methods(tx).await?;
    let of_version = |one: &&Methods| one.id == service && one.version == version;
    let mut of_version = services.iter().filter(of_version);
    if !of_version.any(|one| one.exposed.iter().any(|name| name == method)) {
        return Err(Error::invalid(Reason::TransactionMethod).on("method"));
    }
    Ok(services)
}

/// One that someone read, and that nobody saved since.
async fn read(tx: &mut TenantTx, module: &str, id: Uuid, version: i32) -> Result<Transaction> {
    uses::lock(tx).await?;
    let found = find(tx, module, id).await?;
    if found.version != version {
        let last = events::history(tx, id, None, 1).await?;
        let by = last.into_iter().next().and_then(|event| event.actor_name);
        return Err(Error::conflict(Reason::TransactionChanged { by }));
    }
    Ok(found)
}

/// Nothing if it is the same.
pub async fn update(
    tx: &mut TenantTx,
    tables: &'static [Table],
    (module, id): (&str, Uuid),
    input: TransactionUpdate,
) -> Result<TransactionShown> {
    let before = read(tx, module, id, input.version).await?;
    let mut steps = checked(tx, tables, module, input.steps).await?;
    for step in &mut steps {
        // Whoever changed a script looked at it.
        let is = |known: &Step| known.copied && known.script == step.script;
        step.copied = before.steps.iter().any(is);
    }
    save(tx, before, steps).await
}

/// Someone looked at what was copied: it does what it has to.
pub async fn check(
    tx: &mut TenantTx,
    module: &str,
    id: Uuid,
    version: i32,
) -> Result<TransactionShown> {
    let before = read(tx, module, id, version).await?;
    let mut steps = before.steps.clone();
    steps.iter_mut().for_each(|step| step.copied = false);
    save(tx, before, steps).await
}

async fn save(
    tx: &mut TenantTx,
    before: Transaction,
    steps: Vec<Step>,
) -> Result<TransactionShown> {
    let services = crm_webhooks::methods(tx).await?;
    if steps == before.steps {
        return Ok(with_service(before, &services));
    }
    let saved: Transaction = sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE transactions.transactions SET steps = $2, version = version + 1
         WHERE id = $1 RETURNING {COLUMNS}"
    )))
    .bind(before.id)
    .bind(Json(steps))
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, TRANSACTION_UPDATED, before.id).await?;
    Ok(with_service(saved, &services))
}

/// The messages that came stay in the journal.
pub async fn delete(tx: &mut TenantTx, module: &str, id: Uuid) -> Result<()> {
    let found = find(tx, module, id).await?;
    sqlx::query("DELETE FROM transactions.transactions WHERE id = $1")
        .bind(found.id)
        .execute(tx.conn())
        .await?;
    events::record(tx, TRANSACTION_DELETED, found.id).await
}

/// A table that a step can write in.
struct Writable {
    table: &'static Table,
    /// Name in the schemas of the object that it is linked to, and what people call it.
    object: Option<(String, Labels)>,
}

/// Those of a module of the tenant and, if it needs them, those of the program that have
/// people and companies.
async fn writable(
    tx: &mut TenantTx,
    tables: &'static [Table],
    module: &str,
) -> Result<Vec<Writable>> {
    let objects = crm_schemas::own_objects(tx).await?;
    let linked = crm_schemas::linked_tables(tx, tables).await?;
    let objects: Vec<_> = objects.into_iter().map(|own| (own, &own.table)).collect();
    let linked = linked
        .into_iter()
        .filter(|own| own.part.module == module && own.kind == crm_schemas::LinkedKind::Lines);
    let linked = linked.map(|own| {
        // The names of the program are in the code.
        let known = tables.iter().chain(objects.iter().map(|(_, table)| *table));
        let mut known = known.filter(|table| table.name == own.table.object);
        let object = known
            .next()
            .map(|object| (object.target.to_owned(), object.one.into()));
        Writable {
            table: &own.table,
            object: Some(object.unwrap_or_default()),
        }
    });
    let linked: Vec<_> = linked.collect();
    let own = objects
        .into_iter()
        .filter(|(own, _)| own.object.module == module);
    let own = own.map(|(_, table)| Writable {
        table,
        object: None,
    });
    let needs = crm_schemas::needs_of(tx, module).await?;
    let base = Base::ALL.into_iter().filter(|_| needs_base(&needs));
    let base = base.map(|one| Writable {
        table: one.table(),
        object: one.parent().map(|parent| {
            let object = parent.table();
            (object.target.to_owned(), object.one.into())
        }),
    });
    Ok(own.chain(linked).chain(base).collect())
}

fn needs_base(needs: &[String]) -> bool {
    needs.iter().any(|needed| needed == BASE)
}

/// The steps as they are saved: each one can be done. Their scripts are checked before.
pub async fn checked(
    tx: &mut TenantTx,
    tables: &'static [Table],
    module: &str,
    mut steps: Vec<Step>,
) -> Result<Vec<Step>> {
    if steps.is_empty() {
        return Err(Error::invalid(Reason::TransactionWithoutStep).on("steps"));
    }
    if steps.len() > MAX_STEPS {
        let max = MAX_STEPS;
        return Err(Error::invalid(Reason::TransactionTooLong { max }).on("steps"));
    }
    let writable = writable(tx, tables, module).await?;
    for rank in 0..steps.len() {
        let (before, after) = steps.split_at_mut(rank);
        let Some(step) = after.first_mut() else {
            break;
        };
        let at = |what: &str| format!("steps[{rank}].{what}");
        let mut found = writable.iter();
        let Some(found) = found.find(|one| one.table.target == step.table) else {
            let refused = match Base::of(&step.table) {
                Some(_) => {
                    let module = BASE.to_owned();
                    Error::invalid(crm_schemas::Reason::ObjectOutOfReach { module })
                }
                None => Error::invalid(Reason::TransactionTable),
            };
            return Err(refused.on(at("table")));
        };
        match &found.object {
            // A record that was just archived gets no row.
            Some((parent, object))
                if !(before.iter())
                    .any(|one| one.table == *parent && one.action != Action::Delete) =>
            {
                let object = object.clone();
                return Err(Error::invalid(Reason::TransactionParent { object }).on(at("table")));
            }
            None if step.missing == Missing::Delete => {
                return Err(Error::invalid(Reason::TransactionMissing).on(at("missing")));
            }
            _ => {}
        }
        if step.action == Action::Delete {
            step.missing = Missing::Keep;
        }
        check_key(tx, found.table, step)
            .await
            .map_err(|error| error.on(at("key")))?;
    }
    Ok(steps)
}

async fn check_key(tx: &mut TenantTx, table: &'static Table, step: &mut Step) -> Result<()> {
    if step.action == Action::Add {
        step.key.clear();
        return Ok(());
    }
    let base = Base::of(table.target);
    if step.key.is_empty() {
        // The duplicate rules of an account or of a contact find it, if there are any.
        let rules = match base.filter(|base| base.parent().is_none()) {
            Some(_) => crm_schemas::duplicate_rules_of(tx, table.target).await?,
            None => Vec::new(),
        };
        return match rules.is_empty() {
            true => Err(Error::invalid(Common::Required)),
            false => Ok(()),
        };
    }
    let definition = table.definition(tx).await?;
    let mut known = BTreeSet::new();
    step.key.retain(|key| known.insert(key.clone()));
    let is_known = |key: &String| {
        let own = match base {
            Some(base) => base.is_key(key),
            None => key == NAME && table.owner.is_none(),
        };
        let fields = definition.iter().flat_map(Definition::active_fields);
        let mut fields = fields.filter(|field| Definition::is_key(field));
        // There is one link with each account: nothing else tells it.
        own || base != Some(Base::Link) && fields.any(|field| field.key == *key)
    };
    match step.key.iter().all(is_known) {
        true => Ok(()),
        false => Err(Error::invalid(Reason::TransactionKey)),
    }
}

/// As people know them: « commande.creee · Boutique en ligne v2 », without the version when
/// the service has only one.
pub async fn usages(tx: &mut TenantTx, found: Vec<Transaction>) -> Result<Vec<Usage>> {
    if found.is_empty() {
        return Ok(Vec::new());
    }
    let services = crm_webhooks::methods(tx).await?;
    let usage = |one: Transaction| {
        let of_service = services
            .iter()
            .filter(|service| service.id == one.service_id);
        let names: Vec<&String> = of_service.map(|service| &service.name).collect();
        let name = match names[..] {
            [] => one.method,
            [name] => format!("{} · {name}", one.method),
            [name, ..] => format!("{} · {name} {}", one.method, one.contract_version),
        };
        Usage {
            object: TRANSACTION,
            id: one.id,
            labels: Labels::in_every_language(&name),
        }
    };
    Ok(found.into_iter().map(usage).collect())
}

/// Those that are for a service or one of its methods, that write in a field, or that have a
/// module need the accounts and the contacts.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    let Setting { kind, within, key } = *setting;
    if !matches!(kind, SERVICE | METHOD | PROPERTY | MODULE) {
        return Ok(Vec::new());
    }
    let relies = |one: &Transaction| match kind {
        SERVICE => one.service_id.to_string() == key,
        METHOD => {
            version_within(one.service_id, &one.contract_version) == within && one.method == key
        }
        MODULE => {
            let mut steps = one.steps.iter();
            one.module == within && key == BASE && steps.any(|step| Base::of(&step.table).is_some())
        }
        _ => {
            let mut steps = one.steps.iter().filter(|step| step.table == within);
            steps.any(|step| step.has_field(key))
        }
    };
    let mut found = every(tx).await?;
    found.retain(relies);
    usages(tx, found).await
}

/// Those that lost a table that they write in.
pub async fn unsound(tx: &mut TenantTx, tables: &'static [Table]) -> Result<Vec<Usage>> {
    let sql = format!("SELECT {COLUMNS} FROM transactions.transactions WHERE {SHOWN} ORDER BY id");
    let mut all: Vec<Transaction> = sqlx::query_as(AssertSqlSafe(sql))
        .fetch_all(tx.conn())
        .await?;
    let modules: BTreeSet<String> = all.iter().map(|one| one.module.clone()).collect();
    let mut known = BTreeSet::new();
    for module in &modules {
        let writable = writable(tx, tables, module).await?;
        known.extend(writable.into_iter().map(|one| one.table.target));
    }
    all.retain(|one| {
        !one.steps
            .iter()
            .all(|step| known.contains(step.table.as_str()))
    });
    usages(tx, all).await
}

/// Refuses settings where a transaction lacks its module, its method, or a table.
pub fn check_settings(settings: &SettingsState) -> Result<()> {
    let rows = settings.get(TRANSACTIONS).cloned().unwrap_or_default();
    let all: Vec<Transaction> = serde_json::from_value(Value::Array(rows))?;
    if all.is_empty() {
        return Ok(());
    }
    let needs = crm_schemas::needs_in(settings)?;
    let services = crm_webhooks::methods_in(settings)?;
    let tables = crm_schemas::tables_in(settings);
    let is_there = |module: &str, table: &str| {
        let is = |one: &TableIn| one.module == module && one.name == table;
        tables.iter().any(is)
    };
    for one in all {
        if !needs.contains_key(&one.module) {
            return Err(Error::conflict(crm_schemas::Reason::NeededModuleMissing {
                name: Labels::in_every_language(&one.method),
                needed: one.module,
            }));
        }
        let mut of_version = services.iter().filter(|service| one.is_of(service));
        if !of_version.any(|service| service.exposed.contains(&one.method)) {
            return Err(Error::conflict(Reason::TransactionMethod));
        }
        let has_base = needs
            .get(&one.module)
            .is_some_and(|needs| needs_base(needs));
        let is_there = |step: &Step| match Base::of(&step.table) {
            Some(_) => has_base,
            None => is_there(&one.module, &step.table),
        };
        if !one.steps.iter().all(is_there) {
            return Err(Error::conflict(Reason::TransactionTable));
        }
    }
    Ok(())
}

/// What a former version of the settings did not say.
pub fn upgrade(state: &mut SettingsState) {
    let rows = state.get_mut(TRANSACTIONS).into_iter().flatten();
    for row in rows.filter_map(Value::as_object_mut) {
        row.entry("copied_from").or_insert(Value::Null);
    }
}

/// Those of a module go away with it.
pub fn take_away(state: &mut SettingsState, whole: &Whole) {
    if let Some(rows) = state.get_mut(TRANSACTIONS) {
        rows.retain(|row| {
            !row["module"]
                .as_str()
                .is_some_and(|key| whole.is_module(key))
        });
    }
}

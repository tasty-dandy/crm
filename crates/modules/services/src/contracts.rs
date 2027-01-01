//! « Contrats externes »: what other programs can be asked, as they tell it in OpenAPI.
//!
//! A contract belongs to a module. Whoever adds it chooses which of its sites is called,
//! the same in every environment. All its methods can be used: each service chooses its
//! own. Nothing is called here, and no key is ever in a contract.

use std::collections::HashSet;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use crm_kernel::actions::Action;
use crm_kernel::culture::{Labels, Names};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::services::{Caller, Url};
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Context, Db, Error, Result, SettingsState, TenantTx, events, text};
use crm_openapi::reading::{self, File};
use crm_openapi::{Access, Calls, Change, Model, Operation, Reason as Unread, Told, calls};
use crm_schemas::{WRITE, begin_module, module_lock};
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::model::name_of;
use crate::{CONTRACT, CONTRACTS, Reason, categories, objects, store};

/// Of a request: a contract inside JSON takes more room. What it says is measured
/// afterwards.
const MAX_BODY: usize = 3 * Calls::MAX_SIZE;
/// Of a key made from a name: there is room for a number after it.
const MAX_KEY: usize = 36;

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(all).post(create))
        .route("/read", post(read))
        .route("/{id}", get(detail).put(update).delete(delete))
        .route("/{id}/method", get(method))
        .route("/{id}/read", post(read_again))
        .layer(DefaultBodyLimit::max(MAX_BODY))
}

/// In a list.
#[derive(Clone, Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "ExternalContract")]
pub struct Row {
    id: Uuid,
    /// Key of its module.
    module: String,
    key: String,
    name: String,
    /// Key of its category, if it has one.
    category: Option<String>,
}

/// What can be done with the contracts: the buttons of the screens, and what a program
/// is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ExternalContractAction")]
enum ContractAction {
    Add,
    /// Its name, the site that is called, or the contract itself once it is read again.
    Change,
    Delete,
}

impl ContractAction {
    /// `off`: what would refuse it now.
    fn told(self, off: Option<&Error>) -> Action<Self> {
        let names = match self {
            Self::Add => Names::new(
                "Ajouter le contrat",
                "Add the contract",
                "Añadir el contrato",
                "Vertrag hinzufügen",
                "Aggiungere il contratto",
            ),
            Self::Change => Names::new(
                "Modifier le contrat",
                "Change the contract",
                "Modificar el contrato",
                "Vertrag ändern",
                "Modificare il contratto",
            ),
            Self::Delete => Names::new(
                "Supprimer le contrat",
                "Delete the contract",
                "Eliminar el contrato",
                "Vertrag löschen",
                "Eliminare il contratto",
            ),
        };
        Action::new(self, names, off)
    }
}

/// Those of all the modules.
#[derive(Serialize, TS)]
#[ts(export, rename = "ExternalContracts")]
struct All {
    contracts: Vec<Row>,
    add: Action<ContractAction>,
}

#[derive(Debug, Deserialize, sqlx::FromRow)]
pub struct Stored {
    pub module: String,
    pub key: String,
    pub name: String,
    pub category: Option<String>,
    pub url: Option<String>,
    pub site: String,
    pub files: Jsonb<Vec<File>>,
    pub read_at: DateTime<Utc>,
}

const COLUMNS: &str = "module, key, name, category, url, site, files, read_at";
const THERE: &str = "NOT schemas.is_archived('m_' || module || '.')";

async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<All>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let contracts = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT id, module, key, name, category FROM services.contracts WHERE {THERE}
         ORDER BY module, lower(name)"
    )))
    .fetch_all(tx.conn())
    .await?;
    let add = ContractAction::Add.told(module_lock(&mut tx).await?.as_ref());
    Ok(Json(All { contracts, add }))
}

pub async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Stored> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM services.contracts WHERE id = $1 AND {THERE}"
    )))
    .bind(id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)
}

/// The one with this full name.
pub async fn named(tx: &mut TenantTx, name: &str) -> Result<Option<Stored>> {
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM services.contracts
         WHERE 'm_' || module || ':' || key = $1 AND {THERE}"
    )))
    .bind(name)
    .fetch_optional(tx.conn())
    .await?)
}

/// Keys of the methods that it has now. None if it is not there.
pub async fn methods(tx: &mut TenantTx, name: &str) -> Result<Vec<String>> {
    let Some(stored) = named(tx, name).await? else {
        return Ok(Vec::new());
    };
    let calls = told(stored.files.0, calls::names).await?;
    Ok(calls.methods.into_iter().map(|method| method.key).collect())
}

async fn version(tx: &mut TenantTx, id: Uuid) -> Result<String> {
    Ok(sqlx::query_scalar(
        "SELECT md5(concat_ws(' ', name, COALESCE(category, ''), site, read_at, files)) FROM services.contracts
         WHERE id = $1",
    )
    .bind(id)
    .fetch_one(tx.conn())
    .await?)
}

/// What is told of files that were read before, without keeping everyone waiting.
pub async fn told<T: Send + 'static>(
    files: Vec<File>,
    what: impl FnOnce(&[crm_openapi::Source]) -> std::result::Result<T, crm_openapi::Stop>
    + Send
    + 'static,
) -> Result<T> {
    let sources = reading::sources(files).await?;
    let told = tokio::task::spawn_blocking(move || what(&sources)).await;
    let told = told.map_err(|error| Error::Internal(error.to_string()))?;
    told.map_err(|stop| Error::Internal(format!("a contract that was read before: {stop:?}")))
}

/// A contract that someone wants to read: its address, or the text of its file.
#[derive(Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ExternalContractOrigin")]
enum Origin {
    Url(String),
    Text(String),
}

/// One that is read and not kept yet.
#[derive(Serialize, TS)]
#[ts(export, rename = "ExternalContractReading")]
struct Reading {
    url: Option<String>,
    title: Option<String>,
    version: Option<String>,
    methods: usize,
    /// Those that can be called: someone chooses one.
    sites: Vec<String>,
    /// To give back when it is saved.
    files: Vec<File>,
}

async fn fetched(
    ctx: &Context,
    caller: &Caller,
    origin: Origin,
) -> Result<(Option<String>, Vec<File>, Calls)> {
    let (url, (files, calls)) = match origin {
        Origin::Url(url) => {
            let url = reading::address(caller, &url)?;
            let read = reading::fetch::<Calls>(ctx, caller, &url).await?;
            (Some(url.into()), read)
        }
        Origin::Text(text) => (None, reading::given(ctx, caller, text).await?),
    };
    let field = if url.is_some() { "url" } else { "file" };
    let calls = callable(caller, calls).map_err(|error| error.on(field))?;
    Ok((url, files, calls))
}

/// With the sites that the CRM may call only.
fn callable(caller: &Caller, mut calls: Calls) -> Result<Calls> {
    let allowed = |site: &String| Url::parse(site).is_ok_and(|url| caller.allows(&url));
    calls.sites.retain(allowed);
    if calls.sites.is_empty() {
        return Err(Error::invalid(Unread::ContractWithoutSite));
    }
    Ok(calls)
}

async fn read(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Json(origin): Json<Origin>,
) -> Result<Json<Reading>> {
    // Nothing is kept waiting while the site answers.
    drop(begin_module(&db, &ctx).await?);
    let (url, files, calls) = fetched(&ctx, &caller, origin).await?;
    Ok(Json(Reading {
        url,
        title: calls.title,
        version: calls.version,
        methods: calls.methods.len(),
        sites: calls.sites,
        files,
    }))
}

/// One that was read.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ExternalContractInput")]
struct Input {
    /// Never changes.
    module: String,
    name: String,
    /// Key of one.
    category: Option<String>,
    url: Option<String>,
    site: String,
    files: Vec<File>,
}

/// The name, and the site that someone chose among those of the contract. Its name is
/// looked up: to call without any transaction open.
async fn checked(
    caller: &Caller,
    name: String,
    site: &str,
    files: Vec<File>,
) -> Result<(String, Vec<File>)> {
    let name = text::required("name", name)?;
    let (files, calls) = reading::again::<Calls>(files).await?;
    let calls = callable(caller, calls)?;
    if !calls.sites.iter().any(|known| known == site) {
        return Err(Error::invalid(Reason::SiteUnknown).on("site"));
    }
    let url = Url::parse(site).map_err(|_| Error::invalid(Reason::AddressUnreadable))?;
    if !caller.is_public(&url).await {
        return Err(Error::invalid(Reason::AddressNotPublic).on("site"));
    }
    Ok((name, files))
}

fn taken(error: sqlx::Error) -> Error {
    match &error {
        sqlx::Error::Database(database) if database.is_unique_violation() => {
            Error::conflict(Reason::ExternalContractNameTaken).on("name")
        }
        _ => error.into(),
    }
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Json(input): Json<Input>,
) -> Result<(StatusCode, Json<View>)> {
    drop(begin_module(&db, &ctx).await?);
    let url = match &input.url {
        Some(url) => Some(String::from(reading::address(&caller, url)?)),
        None => None,
    };
    let (name, files) = checked(&caller, input.name, &input.site, input.files).await?;
    let mut tx = begin_module(&db, &ctx).await?;
    crm_schemas::check_module(&mut tx, &input.module).await?;
    uses::lock(&mut tx).await?;
    categories::check(&mut tx, input.category.as_deref()).await?;
    let keys: Vec<String> =
        sqlx::query_scalar("SELECT key FROM services.contracts WHERE module = $1")
            .bind(&input.module)
            .fetch_all(tx.conn())
            .await?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO services.contracts (id, module, key, name, url, site, files, category, read_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, now())",
    )
    .bind(id)
    .bind(&input.module)
    .bind(free_key(&name, &keys.into_iter().collect()))
    .bind(&name)
    .bind(url)
    .bind(&input.site)
    .bind(Jsonb(&files))
    .bind(input.category)
    .execute(tx.conn())
    .await
    .map_err(taken)?;
    events::record(&mut tx, objects::CONTRACT_CREATED, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(view(&db, &ctx, id).await?)))
}

/// « 3CX » gives `contract_3cx`: a key starts with a letter.
fn free_key(name: &str, taken: &HashSet<String>) -> String {
    let key = match text::key_of(name, '_', MAX_KEY - "contract_".len()) {
        Some(key) if key.starts_with(|first: char| first.is_ascii_lowercase()) => key,
        Some(key) => format!("contract_{key}"),
        None => "contract".to_owned(),
    };
    let others = (2..).map(|number| format!("{key}_{number}"));
    std::iter::once(key.clone())
        .chain(others)
        .find(|key| !taken.contains(key))
        .expect("numbers have no end")
}

/// What a list shows of a method.
#[derive(Serialize, TS)]
#[ts(export, rename = "ExternalMethodRow")]
struct MethodRow {
    /// `POST /messages`
    key: String,
    verb: String,
    path: String,
    summary: Option<String>,
    deprecated: bool,
    /// The services that call it.
    used_by: Vec<Usage>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ExternalContractView")]
struct View {
    #[serde(flatten)]
    contract: Row,
    /// Where it is published. `null`: someone gave its file.
    url: Option<String>,
    /// The one that is called.
    site: String,
    /// Those that it names and that can be called.
    sites: Vec<String>,
    read_at: DateTime<Utc>,
    title: Option<String>,
    /// As the contract says it.
    contract_version: Option<String>,
    /// What its methods ask to let someone in, each way once.
    access: Vec<Access>,
    methods: Vec<MethodRow>,
    /// The services that call it.
    used_by: Vec<Usage>,
    change: Action<ContractAction>,
    delete: Action<ContractAction>,
    /// What it is now, to give back when it is saved.
    version: String,
}

fn setting<'a>(module: &'a str, key: &'a str) -> Setting<'a> {
    Setting {
        kind: CONTRACT,
        within: module,
        key,
    }
}

async fn view(db: &Db, ctx: &Context, id: Uuid) -> Result<View> {
    let mut tx = db.begin(ctx, WRITE).await?;
    let stored = find(&mut tx, id).await?;
    let version = version(&mut tx, id).await?;
    let used_by = uses::of(&mut tx, setting(&stored.module, &stored.key)).await?;
    let calling = store::calling(&mut tx, &name_of(&stored.module, &stored.key)).await?;
    let lock = module_lock(&mut tx).await?;
    drop(tx);
    let used = (!used_by.is_empty()).then(|| {
        let used_by = used_by.clone();
        Error::conflict(crm_kernel::Reason::SettingUsed { used_by })
    });
    let calls = told(stored.files.0, calls::names).await?;
    let mut access: Vec<Access> = Vec::new();
    for asked in calls.methods.iter().filter_map(|one| one.access.as_ref()) {
        if !access.contains(asked) {
            access.push(asked.clone());
        }
    }
    let callers = |method: &str| {
        let callers = (calling.iter()).filter(|one| one.definition.method == method);
        callers.cloned().map(store::usage).collect()
    };
    let row = |method: Operation| MethodRow {
        used_by: callers(&method.key),
        key: method.key,
        verb: method.verb,
        path: method.path,
        summary: method.summary.or(method.documentation),
        deprecated: method.deprecated,
    };
    Ok(View {
        contract: Row {
            id,
            module: stored.module,
            key: stored.key,
            name: stored.name,
            category: stored.category,
        },
        url: stored.url,
        site: stored.site,
        sites: calls.sites,
        read_at: stored.read_at,
        title: calls.title,
        contract_version: calls.version,
        access,
        methods: calls.methods.into_iter().map(row).collect(),
        used_by,
        change: ContractAction::Change.told(lock.as_ref()),
        delete: ContractAction::Delete.told(lock.as_ref().or(used.as_ref())),
        version,
    })
}

async fn detail(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<Json<View>> {
    Ok(Json(view(&db, &ctx, id).await?))
}

#[derive(Deserialize)]
struct Which {
    /// `POST /messages`
    key: String,
}

/// What a method asks for, and what it answers.
#[derive(Serialize, TS)]
#[ts(export, rename = "ExternalMethodView")]
struct MethodView {
    method: Operation,
    /// Those that it leads to.
    models: Vec<Model>,
}

async fn method(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(Which { key }): Query<Which>,
) -> Result<Json<MethodView>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let stored = find(&mut tx, id).await?;
    drop(tx);
    let calls = told(stored.files.0, move |sources| calls::one(sources, &key)).await?;
    let mut methods = calls.methods;
    Ok(Json(MethodView {
        method: methods.pop().ok_or(Error::NotFound)?,
        models: calls.models,
    }))
}

/// The file that takes its place. None: it is read again where it is published.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ExternalContractAgain")]
struct Again {
    text: Option<String>,
}

/// What the other program says now. Nothing is changed here until it is saved.
#[derive(Serialize, TS)]
#[ts(export, rename = "ExternalContractReread")]
struct Reread {
    /// Nothing changed at all.
    same: bool,
    contract_version: Option<String>,
    methods: usize,
    sites: Vec<String>,
    /// Methods that are new, gone, or that ask for or answer something else.
    changes: Vec<Change>,
    /// To give back if it is the one to use from now on.
    files: Vec<File>,
}

async fn read_again(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Path(id): Path<Uuid>,
    Json(Again { text }): Json<Again>,
) -> Result<Json<Reread>> {
    let mut tx = begin_module(&db, &ctx).await?;
    let stored = find(&mut tx, id).await?;
    drop(tx);
    let origin = match (text, stored.url) {
        (Some(text), _) => Origin::Text(text),
        (None, Some(url)) => Origin::Url(url),
        // Nobody knows where it is.
        (None, None) => return Err(Error::invalid(crm_kernel::Reason::Required).on("text")),
    };
    let (_, files, now) = fetched(&ctx, &caller, origin).await?;
    let texts =
        |files: &[File]| -> Vec<String> { files.iter().map(|file| file.text.clone()).collect() };
    let same = texts(&files) == texts(&stored.files);
    let changes = if same {
        Vec::new()
    } else {
        let (_, before) = reading::again::<Calls>(stored.files.0).await?;
        before.changes(&now)
    };
    Ok(Json(Reread {
        same,
        contract_version: now.version,
        methods: now.methods.len(),
        sites: now.sites,
        changes,
        files,
    }))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ExternalContractUpdate")]
struct Update {
    name: String,
    /// Key of one.
    category: Option<String>,
    site: String,
    /// As they were read again. None: those that it has stay.
    files: Option<Vec<File>>,
    /// Of the one that was read.
    version: String,
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Path(id): Path<Uuid>,
    Json(input): Json<Update>,
) -> Result<Json<View>> {
    let mut tx = begin_module(&db, &ctx).await?;
    let stored = find(&mut tx, id).await?;
    drop(tx);
    let is_new = input.files.is_some();
    let files = input.files.unwrap_or(stored.files.0);
    let (name, files) = checked(&caller, input.name, &input.site, files).await?;
    let mut tx = begin_module(&db, &ctx).await?;
    uses::lock(&mut tx).await?;
    find(&mut tx, id).await?;
    if version(&mut tx, id).await? != input.version {
        return Err(Error::conflict(Reason::ExternalContractChanged));
    }
    categories::check(&mut tx, input.category.as_deref()).await?;
    sqlx::query(
        "UPDATE services.contracts SET name = $2, site = $3, category = $6,
             files = CASE WHEN $5 THEN $4 ELSE files END,
             read_at = CASE WHEN $5 THEN now() ELSE read_at END
         WHERE id = $1",
    )
    .bind(id)
    .bind(&name)
    .bind(&input.site)
    .bind(Jsonb(&files))
    .bind(is_new)
    .bind(input.category)
    .execute(tx.conn())
    .await
    .map_err(taken)?;
    events::record(&mut tx, objects::CONTRACT_UPDATED, id).await?;
    tx.commit().await?;
    Ok(Json(view(&db, &ctx, id).await?))
}

async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = begin_module(&db, &ctx).await?;
    let stored = find(&mut tx, id).await?;
    uses::check_none(&mut tx, setting(&stored.module, &stored.key)).await?;
    sqlx::query("DELETE FROM services.contracts WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, objects::CONTRACT_DELETED, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub fn kept(settings: &SettingsState) -> Result<Vec<Stored>> {
    let rows = settings.get(CONTRACTS).cloned().unwrap_or_default();
    Ok(serde_json::from_value(serde_json::Value::Array(rows))?)
}

/// Refuses contracts that could not be what someone saved here.
pub fn check_settings(settings: &SettingsState) -> Result<()> {
    let modules = store::modules(settings);
    let categories = categories::kept(settings);
    for contract in kept(settings)? {
        let Stored { module, key, .. } = &contract;
        if !modules.contains_key(module) {
            return Err(Error::conflict(crm_schemas::Reason::NeededModuleMissing {
                name: Labels::in_every_language(&contract.name),
                needed: module.clone(),
            }));
        }
        if let Some(category) = &contract.category
            && !categories.contains(category.as_str())
        {
            return Err(Error::conflict(Reason::UnknownCategory));
        }
        if contract.files.is_empty() || Url::parse(&contract.site).is_err() {
            let name = format!("{module}:{key}");
            return Err(Error::Internal(format!("contract {name} was altered")));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_gives_a_key_that_nobody_has() {
        let taken = HashSet::from(["messagerie".to_owned()]);
        assert_eq!(free_key("Messagerie", &taken), "messagerie_2");
        assert_eq!(free_key("Messagerie", &HashSet::new()), "messagerie");
        assert_eq!(free_key("API d'été", &taken), "api_d_ete");
        assert_eq!(free_key("3CX", &taken), "contract_3cx");
        assert_eq!(free_key("日本", &taken), "contract");
    }
}

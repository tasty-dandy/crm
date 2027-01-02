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
use crm_kernel::events::ByProgram;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::services::{self, ApprovedSites, Caller, Url};
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{
    Context, Db, Error, Result, Sends, SettingsState, TenantTx, actor_name, events, program_name,
    text,
};
use crm_openapi::reading::{self, File};
use crm_openapi::{Access, Calls, Change, Model, Operation, Reason as Unread, Told, calls};
use crm_schemas::{CREATE_MODULES, WRITE, begin_module, module_lock};
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::model::{Service, name_of};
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
        .route("/{id}/approval", post(approve).delete(withdraw))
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
    /// A program added it, and a person has to approve where it leads, here.
    #[sqlx(default)]
    to_approve: bool,
}

/// What can be done with the contracts: the buttons of the screens, and what a program
/// is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ExternalContractAction")]
pub enum ContractAction {
    Add,
    /// Its name, the site that is called, or the contract itself once it is read again.
    Change,
    Delete,
    /// Lets its services call its sites here, when a program added it. Only for people: no
    /// program is ever offered it, nor the next one.
    Approve,
    Withdraw,
}

impl ContractAction {
    /// `off`: what would refuse it now.
    pub fn told(self, off: Option<&Error>) -> Action<Self> {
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
            Self::Approve => Names::new(
                "Valider ce site",
                "Approve this site",
                "Validar este sitio",
                "Diese Website freigeben",
                "Convalidare questo sito",
            ),
            Self::Withdraw => Names::new(
                "Retirer la validation",
                "Withdraw the approval",
                "Retirar la validación",
                "Freigabe zurückziehen",
                "Ritirare la convalida",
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
    #[serde(default)]
    pub id: Uuid,
    pub module: String,
    pub key: String,
    pub name: String,
    pub category: Option<String>,
    pub url: Option<String>,
    pub site: String,
    pub files: Jsonb<Vec<File>>,
    pub read_at: DateTime<Utc>,
    /// Name of the one that added it, or that changed where it leads.
    pub program: Option<String>,
}

const COLUMNS: &str = "id, module, key, name, category, url, site, files, read_at, program";
const THERE: &str = "NOT schemas.is_archived('m_' || module || '.')";

async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<All>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let mut contracts: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT id, module, key, name, category FROM services.contracts WHERE {THERE}
         ORDER BY module, lower(name)"
    )))
    .fetch_all(tx.conn())
    .await?;
    let add = ContractAction::Add.told(module_lock(&mut tx).await?.as_ref());
    let by_programs = by_programs(&mut tx).await?;
    drop(tx);
    if !by_programs.is_empty() {
        let approved = services::approved_sites(&db, &ctx, None).await?;
        for (id, site, files) in by_programs {
            let waits = !waiting(&approved, id, &origins_of(files.0, site).await?).is_empty();
            if let Some(row) = contracts.iter_mut().find(|row| row.id == id) {
                row.to_approve = waits;
            }
        }
    }
    Ok(Json(All { contracts, add }))
}

/// Those that a program added, with where they lead.
async fn by_programs(tx: &mut TenantTx) -> Result<Vec<(Uuid, String, Jsonb<Vec<File>>)>> {
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT id, site, files FROM services.contracts WHERE program IS NOT NULL AND {THERE}"
    )))
    .fetch_all(tx.conn())
    .await?)
}

/// What its methods call: the site that was chosen, and those of the methods that say their
/// own. As `https://api.example.com`, each once.
pub async fn origins_of(files: Vec<File>, site: String) -> Result<Vec<String>> {
    Ok(origins(&told(files, calls::names).await?, &site))
}

pub fn origins(calls: &Calls, site: &str) -> Vec<String> {
    let own = (calls.methods.iter()).filter_map(|method| method.site.as_deref());
    let mut all = Vec::new();
    for site in std::iter::once(site).chain(own) {
        if let Ok(url) = Url::parse(site) {
            let origin = url.origin().ascii_serialization();
            if !all.contains(&origin) {
                all.push(origin);
            }
        }
    }
    all
}

/// Those that a person still has to approve here.
pub fn waiting(approved: &ApprovedSites, id: Uuid, origins: &[String]) -> Vec<String> {
    let waits = origins.iter().filter(|site| !approved.allows(id, site));
    waits.cloned().collect()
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

/// Full name and name of each one.
pub async fn choices(tx: &mut TenantTx) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT 'm_' || module || ':' || key, name FROM services.contracts WHERE {THERE}
         ORDER BY lower(name)"
    )))
    .fetch_all(tx.conn())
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

pub async fn version(tx: &mut TenantTx, id: Uuid) -> Result<String> {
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
pub enum Origin {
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

pub async fn fetched(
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
pub struct Input {
    /// Never changes.
    pub module: String,
    pub name: String,
    /// Key of one.
    pub category: Option<String>,
    pub url: Option<String>,
    pub site: String,
    pub files: Vec<File>,
}

/// The name, and the site that someone chose among those of the contract. Its name is
/// looked up: to call without any transaction open.
pub async fn checked(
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
    let input = Input {
        name,
        files,
        url,
        ..input
    };
    let id = insert(&mut tx, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(view(&db, &ctx, id).await?)))
}

/// `input` is checked.
pub async fn insert(tx: &mut TenantTx, input: Input) -> Result<Uuid> {
    crm_schemas::check_module(tx, &input.module).await?;
    uses::lock(tx).await?;
    categories::check(tx, input.category.as_deref()).await?;
    let keys: Vec<String> =
        sqlx::query_scalar("SELECT key FROM services.contracts WHERE module = $1")
            .bind(&input.module)
            .fetch_all(tx.conn())
            .await?;
    let program = program_name(tx).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO services.contracts
             (id, module, key, name, url, site, files, category, program, read_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, now())",
    )
    .bind(id)
    .bind(&input.module)
    .bind(free_key(&input.name, &keys.into_iter().collect()))
    .bind(&input.name)
    .bind(input.url)
    .bind(&input.site)
    .bind(Jsonb(&input.files))
    .bind(input.category)
    .bind(program)
    .execute(tx.conn())
    .await
    .map_err(taken)?;
    events::record(tx, objects::CONTRACT_CREATED, id).await?;
    Ok(id)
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
    /// `null` if only people wrote it, or in a production: an administrator accepts there what
    /// each service sends.
    approval: Option<Approval>,
}

/// Where a program makes it lead, and what a person said of it here.
#[derive(Serialize, TS)]
#[ts(export, rename = "ContractApproval")]
struct Approval {
    /// Name of the program.
    program: String,
    /// Who it did it for. `null` if it was in another environment.
    by: Option<ByProgram>,
    /// What nobody approved yet.
    waiting: Vec<String>,
    /// It led elsewhere before: to a site that is approved, or one that a person chose.
    moved: bool,
    approved: Vec<ApprovedBy>,
    /// What calls it, and what would leave.
    services: Vec<Leaves>,
    /// `null` without anything to approve, or for whoever cannot.
    approve: Option<Action<ContractAction>>,
    withdraw: Option<Action<ContractAction>>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "SiteApproval")]
struct ApprovedBy {
    site: String,
    /// `null` once nobody knows their name.
    name: Option<String>,
    at: DateTime<Utc>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ServiceLeaves")]
struct Leaves {
    service: Usage,
    /// The type of record that it works on.
    object: Option<Labels>,
    /// `null` if its method is gone.
    sends: Option<Sends>,
}

async fn approval(
    db: &Db,
    ctx: &Context,
    (id, program, origins): (Uuid, String, Vec<String>),
    calling: Vec<Service>,
) -> Result<Option<Approval>> {
    let told = services::approved_sites(db, ctx, Some(id)).await?;
    if !told.copy {
        return Ok(None);
    }
    let waiting = waiting(&told, id, &origins);
    let mut tx = db.begin(ctx, WRITE).await?;
    let by = events::by_program(&mut tx, id).await?;
    let moved = told.all.iter().any(|one| !origins.contains(&one.site))
        || by.as_ref().is_some_and(|by| !by.made);
    let mut approved = Vec::new();
    for one in told.all {
        if origins.contains(&one.site) {
            approved.push(ApprovedBy {
                name: actor_name(&mut tx, &one.by).await?,
                site: one.site,
                at: one.at,
            });
        }
    }
    let mut services = Vec::new();
    let records = tx.records().await?;
    for service in calling {
        let object = service.definition.object.as_deref();
        let object = object.and_then(|name| records.iter().find(|one| one.object.name == name));
        let sends = service.code(None, Labels::default(), false)?.sends;
        services.push(Leaves {
            object: object.map(|one| one.object.names.into()),
            sends,
            service: store::usage(service),
        });
    }
    let can = ctx.allows(CREATE_MODULES);
    let action = |one: ContractAction, useful: bool| (can && useful).then(|| one.told(None));
    Ok(Some(Approval {
        program,
        by,
        moved,
        approve: action(ContractAction::Approve, !waiting.is_empty()),
        withdraw: action(ContractAction::Withdraw, !approved.is_empty()),
        waiting,
        approved,
        services,
    }))
}

pub fn setting<'a>(module: &'a str, key: &'a str) -> Setting<'a> {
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
    let approval = match stored.program {
        Some(program) => {
            let origins = origins(&calls, &stored.site);
            approval(db, ctx, (id, program, origins), calling.clone()).await?
        }
        None => None,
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
            to_approve: (approval.as_ref()).is_some_and(|one| !one.waiting.is_empty()),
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
        approval,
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
pub struct MethodView {
    pub method: Operation,
    /// Those that it leads to.
    pub models: Vec<Model>,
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
    let view = exchange(stored, key).await?;
    Ok(Json(view.ok_or(Error::NotFound)?))
}

/// `None` if it does not have this method.
pub async fn exchange(stored: Stored, key: String) -> Result<Option<MethodView>> {
    let calls = told(stored.files.0, move |sources| calls::one(sources, &key)).await?;
    let models = calls.models;
    let method = calls.methods.into_iter().next();
    Ok(method.map(|method| MethodView { method, models }))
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
pub struct Update {
    pub name: String,
    /// Key of one.
    pub category: Option<String>,
    pub site: String,
    /// As they were read again. None: those that it has stay.
    pub files: Option<Vec<File>>,
    /// Of the one that was read.
    pub version: String,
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
    let input = Update {
        name,
        files: is_new.then_some(files),
        ..input
    };
    save(&mut tx, id, input, false).await?;
    tx.commit().await?;
    Ok(Json(view(&db, &ctx, id).await?))
}

/// `input` is checked. `leads_away`: a program makes it call another site. One that a program
/// added stays so, whoever changes it.
pub async fn save(tx: &mut TenantTx, id: Uuid, input: Update, leads_away: bool) -> Result<()> {
    uses::lock(tx).await?;
    find(tx, id).await?;
    if version(tx, id).await? != input.version {
        return Err(Error::conflict(Reason::ExternalContractChanged));
    }
    categories::check(tx, input.category.as_deref()).await?;
    let program = match leads_away {
        true => program_name(tx).await?,
        false => None,
    };
    sqlx::query(
        "UPDATE services.contracts SET name = $2, site = $3, category = $5,
             files = COALESCE($4, files),
             read_at = CASE WHEN $4 IS NULL THEN read_at ELSE now() END,
             program = COALESCE(program, $6)
         WHERE id = $1",
    )
    .bind(id)
    .bind(&input.name)
    .bind(&input.site)
    .bind(input.files.map(Jsonb))
    .bind(input.category)
    .bind(program)
    .execute(tx.conn())
    .await
    .map_err(taken)?;
    events::record(tx, objects::CONTRACT_UPDATED, id).await
}

async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = begin_module(&db, &ctx).await?;
    remove(&mut tx, id).await?;
    tx.commit().await?;
    services::withdraw_sites(&db, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What its environments have for it goes afterwards: see [`services::withdraw_sites`].
pub async fn remove(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    let stored = find(tx, id).await?;
    uses::check_none(tx, setting(&stored.module, &stored.key)).await?;
    sqlx::query("DELETE FROM services.contracts WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(tx, objects::CONTRACT_DELETED, id).await
}

/// Who approves, or withdraws it: a person who makes modules. The settings do not change, so
/// that no batch has to be open.
async fn approving(db: &Db, ctx: &Context, id: Uuid) -> Result<Stored> {
    ctx.require(WRITE)?;
    ctx.require(CREATE_MODULES)?;
    if ctx.is_program() {
        return Err(Error::forbidden(crm_kernel::Reason::OnlyPeople));
    }
    find(&mut db.begin(ctx, WRITE).await?, id).await
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "SitesApproved")]
struct Approved {
    /// Those that the person read.
    sites: Vec<String>,
}

async fn approve(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(Approved { sites }): Json<Approved>,
) -> Result<Json<View>> {
    let stored = approving(&db, &ctx, id).await?;
    let now = match &stored.program {
        Some(_) => origins_of(stored.files.0, stored.site).await?,
        None => Vec::new(),
    };
    let now = waiting(
        &services::approved_sites(&db, &ctx, Some(id)).await?,
        id,
        &now,
    );
    // It leads elsewhere since: the person has to read where first.
    if now != sites {
        return Err(Error::conflict(Reason::ExternalContractChanged));
    }
    let labels = Labels::in_every_language(&stored.name);
    services::approve_sites(&db, &ctx, id, &labels, &sites).await?;
    Ok(Json(view(&db, &ctx, id).await?))
}

async fn withdraw(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<Json<View>> {
    approving(&db, &ctx, id).await?;
    services::withdraw_sites(&db, &ctx, id).await?;
    Ok(Json(view(&db, &ctx, id).await?))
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

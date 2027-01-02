use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Extension, Router};
use crm_kernel::actions::Action;
use crm_kernel::culture::{Labels, Names};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::registries::{self, Registry, is_newer};
use crm_kernel::services::Caller;
use crm_kernel::uses::{self, Usage};
use crm_kernel::{Context, Db, Error, Reason as Common, Result};
use crm_schemas::{WRITE, begin_module, module_lock};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::running::{Brought, bring};
use super::store::setting;
use super::{RustChange, RustContent, RustService, RustTrial, changes, store, tried};
use crate::Reason;
use crate::call::Inputs;

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(all).post(create))
        .route("/versions", get(versions))
        .route("/content", get(content))
        .route("/{id}", get(detail).put(update).delete(delete))
        .route("/{id}/newest", get(newest))
        .route("/{id}/changes", get(changes_to))
        .route("/{id}/try", post(try_it))
}

/// What can be done with the services written in Rust: the buttons of the screens, and what a
/// program is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RustAction {
    Add,
    /// Takes another version.
    ChangeVersion,
    Delete,
    Try,
}

impl RustAction {
    pub fn names(self) -> Names {
        match self {
            Self::Add => Names::new(
                "Ajouter le service",
                "Add the service",
                "Añadir el servicio",
                "Dienst hinzufügen",
                "Aggiungere il servizio",
            ),
            Self::ChangeVersion => Names::new(
                "Changer de version",
                "Change the version",
                "Cambiar de versión",
                "Version wechseln",
                "Cambiare versione",
            ),
            Self::Delete => Names::new(
                "Supprimer le service",
                "Delete the service",
                "Eliminar el servicio",
                "Dienst löschen",
                "Eliminare il servizio",
            ),
            Self::Try => Names::new("Essayer", "Try", "Probar", "Ausprobieren", "Provare"),
        }
    }

    /// `off`: what would refuse it now.
    fn told(self, off: Option<&Error>) -> Action<Self> {
        Action::new(self, self.names(), off)
    }
}

/// Those that exist, and where others can be taken.
#[derive(Serialize, TS)]
#[ts(export)]
struct RustServices {
    services: Vec<RustService>,
    registries: Vec<Registry>,
    add: Action<RustAction>,
}

async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<RustServices>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let lock = module_lock(&mut tx).await?;
    let services = store::all(&mut tx).await?;
    drop(tx);
    Ok(Json(RustServices {
        services,
        registries: registries::all(&db).await?,
        add: RustAction::Add.told(lock.as_ref()),
    }))
}

/// Everything there is of one for a screen.
#[derive(Serialize, TS)]
#[ts(export)]
struct RustServiceView {
    #[serde(flatten)]
    service: RustService,
    /// Name of its registry. `null` once nobody allows it any more.
    registry_name: Option<String>,
    /// How long it can take, in seconds.
    max_seconds: u32,
    used_by: Vec<Usage>,
    actions: Vec<Action<RustAction>>,
}

async fn view(db: &Db, ctx: &Context, id: Uuid) -> Result<Json<RustServiceView>> {
    let mut tx = db.begin(ctx, WRITE).await?;
    let service = store::get(&mut tx, id).await?;
    let used_by = uses::of(&mut tx, setting(&service.module, &service.key)).await?;
    let lock = module_lock(&mut tx).await?;
    drop(tx);
    let registries = registries::all(db).await?.into_iter();
    let mut registry = registries.filter(|one| one.address == service.definition.registry);
    let used = (!used_by.is_empty()).then(|| {
        let used_by = used_by.clone();
        Error::conflict(Common::SettingUsed { used_by })
    });
    Ok(Json(RustServiceView {
        registry_name: registry.next().map(|one| one.name),
        max_seconds: u32::try_from(crm_sandbox::MAX_TIME.as_secs()).unwrap_or(u32::MAX),
        service,
        used_by,
        actions: vec![
            RustAction::ChangeVersion.told(lock.as_ref()),
            RustAction::Delete.told(lock.as_ref().or(used.as_ref())),
            RustAction::Try.told(None),
        ],
    }))
}

async fn detail(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<RustServiceView>> {
    view(&db, &ctx, id).await
}

/// Only whoever can build here has a registry asked.
async fn check_builder(db: &Db, ctx: &Context) -> Result<()> {
    begin_module(db, ctx).await.map(drop)
}

#[derive(Deserialize)]
struct Packaged {
    /// Address of the registry.
    registry: String,
    package: String,
}

/// The newest first.
async fn versions(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Query(Packaged { registry, package }): Query<Packaged>,
) -> Result<Json<Vec<String>>> {
    check_builder(&db, &ctx).await?;
    let versions = caller
        .package_versions(&db, &ctx, &registry, &package)
        .await?;
    Ok(Json(versions))
}

#[derive(Deserialize)]
struct Versioned {
    registry: String,
    package: String,
    version: String,
}

/// A service of a file, before it is added.
#[derive(Serialize, TS)]
#[ts(export)]
struct RustOffer {
    labels: Labels,
    #[serde(flatten)]
    content: RustContent,
}

/// What a version holds.
async fn content(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Query(asked): Query<Versioned>,
) -> Result<Json<Vec<RustOffer>>> {
    check_builder(&db, &ctx).await?;
    let place = (&*asked.registry, &*asked.package, &*asked.version);
    let brought = bring(&db, &ctx, &caller, place).await?;
    let offers = brought.services.into_iter();
    Ok(Json(
        offers
            .map(|(labels, content)| RustOffer { labels, content })
            .collect(),
    ))
}

/// The one that is asked for, or the only one.
pub fn chosen(brought: &Brought, service: Option<&str>) -> Result<(Labels, RustContent)> {
    let found = match (service, &brought.services[..]) {
        (None, [only]) => Some(only),
        (None, _) => None,
        (Some(service), all) => all.iter().find(|(_, one)| one.service == service),
    };
    found.cloned().ok_or_else(|| {
        let services = brought.services.iter();
        let services = services.map(|(_, one)| one.service.clone()).collect();
        Error::invalid(Reason::RustServiceToChoose { services }).on("service")
    })
}

/// The service of another version of the same package.
pub fn same(brought: &Brought, service: &str) -> Result<(Labels, RustContent)> {
    let mut services = brought.services.iter();
    let found = services.find(|(_, one)| one.service == service);
    found.cloned().ok_or_else(|| {
        let service = service.to_owned();
        Error::invalid(Reason::RustServiceGone { service }).on("version")
    })
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct RustServiceInput {
    /// Key of the module.
    module: String,
    /// Address of the registry.
    registry: String,
    package: String,
    version: String,
    /// Which service of the file. Not needed when there is only one.
    #[serde(default)]
    service: Option<String>,
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Json(input): Json<RustServiceInput>,
) -> Result<(StatusCode, Json<RustServiceView>)> {
    check_builder(&db, &ctx).await?;
    let place = (&*input.registry, &*input.package, &*input.version);
    let brought = bring(&db, &ctx, &caller, place).await?;
    let (labels, content) = chosen(&brought, input.service.as_deref())?;
    let definition = brought.keep(&db, content).await?;
    let mut tx = begin_module(&db, &ctx).await?;
    let id = store::create(&mut tx, &input.module, &labels, &definition).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, view(&db, &ctx, id).await?))
}

/// The newest version of its package.
#[derive(Serialize, TS)]
#[ts(export)]
struct RustNewest {
    /// `null` if it has it already.
    newer: Option<String>,
    versions: Vec<String>,
}

async fn saved(db: &Db, ctx: &Context, id: Uuid) -> Result<RustService> {
    let mut tx = db.begin(ctx, WRITE).await?;
    store::get(&mut tx, id).await
}

/// The registry is asked: whoever shows the service does not wait for it.
async fn newest(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Path(id): Path<Uuid>,
) -> Result<Json<RustNewest>> {
    let one = saved(&db, &ctx, id).await?.definition.0;
    let versions = caller
        .package_versions(&db, &ctx, &one.registry, &one.package)
        .await?;
    let newer = versions
        .first()
        .filter(|newest| is_newer(newest, &one.version));
    Ok(Json(RustNewest {
        newer: newer.cloned(),
        versions,
    }))
}

#[derive(Deserialize)]
struct To {
    version: String,
}

/// What another version takes and gives otherwise, and what uses it.
#[derive(Serialize, TS)]
#[ts(export)]
struct RustChanges {
    from: String,
    to: String,
    changes: Vec<RustChange>,
}

async fn changes_to(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Path(id): Path<Uuid>,
    Query(To { version }): Query<To>,
) -> Result<Json<RustChanges>> {
    let service = saved(&db, &ctx, id).await?;
    let one = &service.definition;
    let brought = bring(&db, &ctx, &caller, (&one.registry, &one.package, &version)).await?;
    let (_, after) = same(&brought, &one.content.service)?;
    let mut tx = db.begin(&ctx, WRITE).await?;
    Ok(Json(RustChanges {
        from: one.version.clone(),
        to: version,
        changes: changes::told(&mut tx, &service, &after).await?,
    }))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct RustVersionInput {
    version: String,
    /// The digest of the one that it has, as it was read.
    from: String,
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Path(id): Path<Uuid>,
    Json(input): Json<RustVersionInput>,
) -> Result<Json<RustServiceView>> {
    check_builder(&db, &ctx).await?;
    let one = saved(&db, &ctx, id).await?.definition.0;
    let place = (&*one.registry, &*one.package, &*input.version);
    let brought = bring(&db, &ctx, &caller, place).await?;
    let (labels, content) = same(&brought, &one.content.service)?;
    let definition = brought.keep(&db, content).await?;
    let mut tx = begin_module(&db, &ctx).await?;
    store::update(&mut tx, id, &input.from, (&labels, &definition)).await?;
    tx.commit().await?;
    view(&db, &ctx, id).await
}

async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = begin_module(&db, &ctx).await?;
    store::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The values that it is tried with, by key of what it takes.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct RustTry {
    #[ts(type = "Record<string, unknown>")]
    inputs: Inputs,
}

/// It only computes: whoever sets the modules tries it anywhere.
async fn try_it(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(RustTry { inputs }): Json<RustTry>,
) -> Result<Json<RustTrial>> {
    let service = saved(&db, &ctx, id).await?;
    Ok(Json(tried(&db, &ctx, &service.definition, &inputs).await?))
}

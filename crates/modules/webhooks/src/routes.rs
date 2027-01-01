use std::collections::BTreeMap;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::routing::{self, get, post, put};
use axum::{Extension, Router};
use crm_kernel::events::{self, Identifier, Identifying, IncomingError, MessageEnd, NotNow};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::receivers::{self, ReceiverView};
use crm_kernel::services::{Caller, Secret};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, text};
use crm_openapi::Told;
use crm_openapi::reading::{self, File};
use crm_schemas::CREATE_MODULES;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::changing::{self, Versions};
use crate::copying;
use crate::identifiers::{self, Checked, Identifiers, Typed};
use crate::receiving::MAX_METHOD;
use crate::retention::{self, Before, Limit, RetentionInput};
use crate::store::{
    self, ContractRow, Exposed, Marks, MethodSource, Reception, ServiceRow, Source, Stored,
    Versioning, Wanted, WantedVersion,
};
use crate::versions::Policy;
use crate::{Contract, Proof, Reason, VersionUses, proof};

/// What does something with the messages, for each version of a contract.
pub type Uses = &'static [&'static dyn VersionUses];

/// Of a request: a contract inside JSON takes more room, twice at worst for one that is
/// JSON itself. What it says is measured afterwards.
const MAX_BODY: usize = 3 * <Contract as Told>::MAX_SIZE;
/// Of a secret, in bytes.
const MIN_SECRET: usize = 16;

pub fn routes(uses: Uses) -> Router<Db> {
    Router::new()
        .route("/", get(all))
        .route("/exposed", get(exposed))
        .route("/read", post(read))
        .route("/retention", put(retention::set_limit))
        .route("/contracts", post(put_contract))
        .route("/contracts/{id}", get(contract).delete(delete_contract))
        .route("/services", post(create))
        .route("/recognise", post(copying::recognise))
        .route("/copies", post(copying::copy))
        .route("/waiting", get(copying::waiting))
        .route(
            "/services/{id}/transactions",
            post(copying::copy_transactions),
        )
        .route("/services/{id}", get(detail).put(update).delete(delete))
        .route("/services/{id}/identifier", post(try_identifier))
        .route("/services/{id}/receiver", get(receiver))
        .route("/services/{id}/secret", put(set_secret))
        .route("/services/{id}/versions", post(changing::add))
        .route("/services/{id}/versions/compare", post(changing::preview))
        .route(
            "/services/{id}/versions/{name}",
            routing::delete(changing::remove),
        )
        .route(
            "/services/{id}/versions/{name}/methods",
            post(changing::copy_method),
        )
        .layer(Extension(uses))
        .layer(DefaultBodyLimit::max(MAX_BODY))
}

#[derive(Serialize, TS)]
#[ts(export, rename = "Webhooks")]
struct All {
    services: Vec<ServiceRow>,
    contracts: Vec<ContractRow>,
    retention: Limit,
}

async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<All>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    Ok(Json(All {
        services: store::services(&mut tx).await?,
        contracts: store::contracts(&mut tx).await?,
        retention: retention::limit(&mut tx).await?,
    }))
}

/// For whoever makes modules. What is not exposed does not exist for them.
async fn exposed(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Exposed>>> {
    let mut tx = db.begin(&ctx, CREATE_MODULES).await?;
    Ok(Json(store::exposed(&mut tx).await?))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookAddress")]
struct Address {
    url: String,
}

/// A contract that is read and not kept yet.
#[derive(Serialize, TS)]
#[ts(export, rename = "WebhookReading")]
struct Reading {
    url: String,
    /// To give back when the service is saved.
    files: Vec<File>,
    contract: Contract,
}

async fn read(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Json(input): Json<Address>,
) -> Result<Json<Reading>> {
    // Nothing is kept waiting while the site answers.
    drop(db.begin(&ctx, Permission::Admin).await?);
    let url = reading::address(&caller, &input.url)?;
    let (files, contract) = reading::fetch(&ctx, &caller, &url).await?;
    Ok(Json(Reading {
        url: url.into(),
        files,
        contract,
    }))
}

/// A file for the space « Contrats entrants ».
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookContractInput")]
struct ContractInput {
    name: String,
    text: String,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "WebhookContractView")]
struct ContractView {
    id: Uuid,
    name: String,
    contract: Contract,
}

async fn put_contract(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Json(input): Json<ContractInput>,
) -> Result<(StatusCode, Json<ContractView>)> {
    drop(db.begin(&ctx, Permission::Admin).await?);
    let name = text::required("name", input.name)?;
    let (files, contract) = reading::given(&ctx, &caller, input.text).await?;
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let id = store::add_contract(&mut tx, Some(&name), None, &files).await?;
    tx.commit().await?;
    let view = ContractView { id, name, contract };
    Ok((StatusCode::CREATED, Json(view)))
}

async fn contract(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<ContractView>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let found = store::contract(&mut tx, id).await?;
    drop(tx);
    let name = found.name.ok_or(Error::NotFound)?;
    let (_, contract) = reading::again(found.files.0).await?;
    Ok(Json(ContractView { id, name, contract }))
}

async fn delete_contract(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    store::delete_contract(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, TS)]
#[ts(export, rename = "WebhookServiceView")]
pub struct ServiceView {
    id: Uuid,
    name: String,
    /// The version of its contract that the rest is about.
    contract_version: String,
    #[serde(flatten)]
    versions: Versions,
    contract_id: Uuid,
    /// Where the contract is published, if it is not a file of « Contrats entrants ».
    url: Option<String>,
    /// Name of that file.
    file: Option<String>,
    /// As the CRM has it.
    contract: Contract,
    exposed: Vec<String>,
    #[ts(type = "Record<string, Array<string>>")]
    personal: Marks,
    /// Who sends, in each message: `boutique-paris`.
    sender: String,
    /// Names the contract in each message, for good.
    contract_key: String,
    #[serde(flatten)]
    reception: ReceptionView,
    /// How the identifier of what its messages are about is worked out, by method. One
    /// that is not there has none.
    identifiers: Identifiers,
    /// Where its messages say which version of the contract they follow. `null`: they do
    /// not.
    version_source: Option<MethodSource>,
    /// Of the field, or of the header.
    version_name: Option<String>,
    /// What to do with one that may be of both versions.
    unknown_version: Policy,
    /// For how long its messages are kept as they came…
    retention_days: i32,
    /// … and what is done then with what they have about people.
    retention_action: MessageEnd,
    /// The methods of which messages already came to this environment.
    received: Vec<String>,
    version: i32,
}

/// How its messages say what they are, and who sends them. Never the secret.
#[derive(Serialize, TS)]
#[ts(export, rename = "WebhookReceptionView")]
struct ReceptionView {
    method_source: MethodSource,
    /// Of the field, or of the header.
    method_name: String,
    proof: Proof,
}

/// `version`: of its contract. The newest one if nobody says.
pub async fn view(db: &Db, ctx: &Context, id: Uuid, version: Option<&str>) -> Result<ServiceView> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    let service = store::service(&mut tx, id).await?;
    let shown = service.taken_one(version)?.clone();
    let stored = store::contract(&mut tx, shown.contract_id).await?;
    let received = events::methods_received(&mut tx, &service.contract_key).await?;
    let lock = crm_kernel::settings_lock(&mut tx).await?;
    let versions = changing::told(db, ctx, tx, id, &service, lock).await?;
    let (_, contract) = reading::again(stored.files.0).await?;
    Ok(ServiceView {
        id,
        name: service.name,
        contract_version: shown.name,
        versions,
        contract_id: stored.id,
        url: stored.url,
        file: stored.name,
        contract,
        exposed: shown.exposed.0,
        personal: shown.personal.0,
        sender: service.sender,
        contract_key: service.contract_key,
        reception: ReceptionView {
            method_source: service.method_source,
            method_name: service.method_name,
            proof: service.proof.0,
        },
        identifiers: shown.identifiers.0,
        version_source: service.version_source,
        version_name: service.version_name,
        unknown_version: service.unknown_version,
        retention_days: service.retention_days,
        retention_action: service.retention_action,
        received,
        version: service.version,
    })
}

#[derive(Deserialize)]
struct Shown {
    version: Option<String>,
}

async fn detail(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(shown): Query<Shown>,
) -> Result<Json<ServiceView>> {
    Ok(Json(view(&db, &ctx, id, shown.version.as_deref()).await?))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookServiceInput")]
struct ServiceInput {
    name: String,
    /// The version of its contract that the source, the methods, the marks and the
    /// identifiers are for. `null`: the newest one.
    contract_version: Option<String>,
    source: Source,
    /// Names of the methods that the modules can use.
    exposed: Vec<String>,
    /// What is about people: properties by the key of their model. Without any, the
    /// whole model is.
    #[ts(type = "Record<string, Array<string>>")]
    personal: Marks,
    /// `null`: the one that it has, or one made from its name.
    sender: Option<String>,
    /// `null`: what it has, or the usual for a new one.
    reception: Option<ReceptionInput>,
    /// `null`: what it has, or none for a new one.
    versioning: Option<VersioningInput>,
    /// By method. `null`: what it has, or none for a new one.
    identifiers: Option<BTreeMap<String, Typed>>,
    /// `null`: what it has, or the usual for a new one.
    #[serde(default)]
    #[ts(optional)]
    retention: Option<RetentionInput>,
    /// Whoever asks knows that messages already received are concerned.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    confirmed: bool,
    /// Of the service that was read. None for a new one.
    version: Option<i32>,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookVersioningInput")]
struct VersioningInput {
    /// `null`: the messages do not say which version they follow.
    version_source: Option<MethodSource>,
    version_name: Option<String>,
    unknown_version: Policy,
}

impl VersioningInput {
    fn checked(self) -> Result<Versioning> {
        let name = self.version_name.unwrap_or_default();
        let said = self
            .version_source
            .map(|source| name_of(source, "version_name", name));
        Ok(Versioning {
            said: said.transpose()?,
            unknown: self.unknown_version,
        })
    }
}

/// The name of a field at the top of the messages, or of a header.
fn name_of(
    source: MethodSource,
    field: &'static str,
    typed: String,
) -> Result<(MethodSource, String)> {
    let name = match source {
        MethodSource::Field => text::required(field, typed)?,
        MethodSource::Header => proof::header_name(field, &typed)?,
    };
    Ok((source, name))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookReceptionInput")]
struct ReceptionInput {
    method_source: MethodSource,
    method_name: String,
    proof: Proof,
}

impl ReceptionInput {
    fn checked(self) -> Result<Reception> {
        let (method_source, method_name) =
            name_of(self.method_source, "method_name", self.method_name)?;
        Ok(Reception {
            method_source,
            method_name,
            proof: self.proof.checked()?,
        })
    }
}

/// The identifiers that a service will have, each one checked. Again for those that it
/// has already: they may now read something about people. No transaction is open
/// meanwhile.
async fn read_identifiers(
    db: &Db,
    ctx: &Context,
    typed: &Option<BTreeMap<String, Typed>>,
    service: Option<(Uuid, Option<&str>)>,
) -> Result<BTreeMap<String, Checked>> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    let typed = match (typed, service) {
        (Some(typed), _) => typed.clone(),
        (None, Some((id, version))) => {
            let service = store::service(&mut tx, id).await?;
            typed_again(service.taken_one(version)?.identifiers.0.clone())
        }
        (None, None) => BTreeMap::new(),
    };
    let tenant = tx.tenant_id();
    drop(tx);
    check_identifiers(db, tenant, typed).await
}

/// As someone would type those that are there.
pub fn typed_again(now: Identifiers) -> BTreeMap<String, Typed> {
    let again = |now: Identifying| Typed {
        expression: now.expression,
        shorten: now.shorten,
    };
    (now.into_iter())
        .map(|(method, now)| (method, again(now)))
        .collect()
}

pub async fn check_identifiers(
    db: &Db,
    tenant: Uuid,
    typed: BTreeMap<String, Typed>,
) -> Result<BTreeMap<String, Checked>> {
    let mut all = BTreeMap::new();
    for (method, typed) in typed {
        let checked = identifiers::checked(db, tenant, &method, typed).await?;
        all.insert(method, checked);
    }
    Ok(all)
}

/// The contract that is asked for, kept in the database. `now`: the one that is there, kept
/// if it is the same.
pub async fn contract_of(
    tx: &mut TenantTx,
    caller: &Caller,
    source: Source,
    now: Option<Stored>,
) -> Result<(Uuid, Contract)> {
    Ok(match source {
        Source::Space { contract_id } => {
            let found = store::of_space(tx, contract_id).await?;
            (found.id, reading::again(found.files.0).await?.1)
        }
        Source::Address { url, files } => {
            let url = reading::address(caller, &url)?;
            let now = now.filter(|now| now.url.as_deref() == Some(url.as_str()));
            let not_read = || Error::invalid(Reason::ContractNotRead).on("url");
            match (now, files) {
                // Read again, and nothing moved.
                (Some(now), files) if files.as_ref().is_none_or(|files| *files == now.files.0) => {
                    (now.id, reading::again(now.files.0).await?.1)
                }
                (_, None) => return Err(not_read()),
                (_, Some(files)) => {
                    let (files, contract) = reading::again(files).await?;
                    let id = store::add_contract(tx, None, Some(url.as_str()), &files).await?;
                    (id, contract)
                }
            }
        }
    })
}

/// What is asked for, with its contract in the database. `service`: the one that is
/// changed.
async fn prepared(
    tx: &mut TenantTx,
    caller: &Caller,
    input: ServiceInput,
    mut identifiers: BTreeMap<String, Checked>,
    service: Option<Uuid>,
) -> Result<Wanted> {
    let name = text::required("name", input.name)?;
    let reception = input.reception.map(ReceptionInput::checked).transpose()?;
    let versioning = input.versioning.map(VersioningInput::checked).transpose()?;
    let keeping = input.retention.map(RetentionInput::checked).transpose()?;
    let usual = Reception::default();
    let mut method = (usual.method_source, usual.method_name);
    let mut now = None;
    if let Some(id) = service {
        let service = store::service(tx, id).await?;
        let version = service.taken_one(input.contract_version.as_deref())?;
        now = Some(store::contract(tx, version.contract_id).await?);
        method = (service.method_source, service.method_name);
    }
    if let Some(reception) = &reception {
        method = (reception.method_source, reception.method_name.clone());
    }
    let (contract_id, contract) = contract_of(tx, caller, input.source, now).await?;
    let (exposed, personal) = checked(&contract, input.exposed, input.personal)?;
    if input.identifiers.is_none() {
        // They go with their methods.
        let has = |name: &String| contract.methods.iter().any(|method| method.name == *name);
        identifiers.retain(|name, _| has(name));
    }
    let method = identifiers::method_field(method.0, &method.1);
    let identifiers = identifiers::kept(identifiers, &contract, &personal, method)?;
    Ok(Wanted {
        name,
        sender: input.sender,
        reception,
        versioning,
        keeping,
        contract: WantedVersion {
            contract: contract_id,
            exposed,
            personal,
            identifiers,
        },
    })
}

/// In the order of the contract, without anything that it does not have.
fn checked(
    contract: &Contract,
    exposed: Vec<String>,
    personal: Marks,
) -> Result<(Vec<String>, Marks)> {
    let names = || contract.methods.iter().map(|method| &method.name);
    if let Some(name) = exposed.iter().find(|name| !names().any(|one| one == *name)) {
        let name = name.clone();
        return Err(Error::invalid(Reason::UnknownMethod { name }).on("exposed"));
    }
    // It names an event.
    if exposed.iter().any(|name| name.chars().count() > MAX_METHOD) {
        let refused = crm_kernel::Reason::TooLong { max: MAX_METHOD };
        return Err(Error::invalid(refused).on("exposed"));
    }
    for (key, properties) in &personal {
        let model = contract.models.iter().find(|model| model.key == *key);
        let has =
            |name: &String| model.is_some_and(|model| model.fields.iter().any(|f| f.key == *name));
        if model.is_none() || !properties.iter().all(has) {
            return Err(Error::invalid(Reason::UnknownModel).on("personal"));
        }
    }
    let exposed = names().filter(|name| exposed.contains(name)).cloned();
    Ok((exposed.collect(), personal))
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Json(input): Json<ServiceInput>,
) -> Result<(StatusCode, Json<ServiceView>)> {
    let identifiers = read_identifiers(&db, &ctx, &input.identifiers, None).await?;
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let wanted = prepared(&mut tx, &caller, input, identifiers, None).await?;
    let id = store::create(&mut tx, wanted).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(view(&db, &ctx, id, None).await?)))
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Path(id): Path<Uuid>,
    Json(input): Json<ServiceInput>,
) -> Result<Json<ServiceView>> {
    let of = input.contract_version.clone();
    let now = Some((id, of.as_deref()));
    let identifiers = read_identifiers(&db, &ctx, &input.identifiers, now).await?;
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let version = input.version.unwrap_or_default();
    let confirmed = input.confirmed;
    let wanted = prepared(&mut tx, &caller, input, identifiers, Some(id)).await?;
    let before = Before::of(&mut tx, id).await?;
    store::update(&mut tx, id, version, of.as_deref(), wanted).await?;
    retention::check_confirmed(&mut tx, &before, confirmed).await?;
    tx.commit().await?;
    Ok(Json(view(&db, &ctx, id, of.as_deref()).await?))
}

async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    store::delete(&mut tx, id).await?;
    tx.commit().await?;
    // If it stays by accident, it leads nowhere.
    receivers::forget(&db, &ctx, &[id]).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// An identifier that is not saved yet.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookTryInput")]
struct TryInput {
    /// The version of the contract that it is for. `null`: the last message of any.
    contract_version: Option<String>,
    method: String,
    expression: String,
    shorten: bool,
}

/// What it gives on the last message received.
#[derive(Serialize, TS)]
#[ts(export, rename = "WebhookTried")]
struct Tried {
    /// That message. `null`: none was received, and nothing was tried.
    event_id: Option<Uuid>,
    external_id: Option<String>,
    /// What it was before it was shortened, if it was.
    external_id_full: Option<String>,
    error: Option<IncomingError>,
}

async fn try_identifier(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<TryInput>,
) -> Result<Json<Tried>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    store::service(&mut tx, id).await?;
    let version = input.contract_version.as_deref();
    let last = events::last_received(&mut tx, id, version, &input.method).await?;
    let tenant = tx.tenant_id();
    drop(tx);
    let TryInput {
        method,
        expression,
        shorten,
        ..
    } = input;
    let typed = Typed {
        expression,
        shorten,
    };
    identifiers::checked(&db, tenant, &method, typed.clone()).await?;
    let mut tried = Tried {
        event_id: None,
        external_id: None,
        external_id_full: None,
        error: None,
    };
    if let Some((event, content)) = last {
        let identifying = Identifying {
            expression: typed.expression,
            shorten,
            personal: false,
        };
        let found = events::identify(&db, tenant, &identifying, content.as_deref()).await;
        tried.event_id = Some(event);
        match found.map_err(|NotNow| Error::Unavailable)? {
            Ok(Identifier { id, full }) => {
                tried.external_id = Some(id);
                tried.external_id_full = full;
            }
            Err(error) => tried.error = Some(error),
        }
    }
    Ok(Json(tried))
}

/// The address of a service here, and what came to it that was refused.
async fn receiver(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<ReceiverView>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let service = store::service(&mut tx, id).await?;
    drop(tx);
    let view = receivers::of_service(&db, &ctx, id, &service.name).await?;
    Ok(Json(view))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookSecretInput")]
struct SecretInput {
    secret: String,
}

/// It belongs to the environment, and not to the settings: it is given even where these
/// are locked.
async fn set_secret(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<SecretInput>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let service = store::service(&mut tx, id).await?;
    drop(tx);
    let secret = Secret::new("secret", &input.secret)?;
    if secret.reveal().len() < MIN_SECRET {
        return Err(Error::invalid(Reason::SecretTooShort { min: MIN_SECRET }).on("secret"));
    }
    let kind = service.proof.kind();
    receivers::set_secret(&db, &ctx, id, &service.name, kind, &secret).await?;
    Ok(StatusCode::NO_CONTENT)
}

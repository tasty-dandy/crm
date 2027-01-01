use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use crm_kernel::http::{Json, Path};
use crm_kernel::receivers::{self, ReceiverView};
use crm_kernel::services::{Caller, Secret};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, text};
use crm_schemas::CREATE_MODULES;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::reading::{self, File};
use crate::receiving::MAX_METHOD;
use crate::store::{
    self, ContractRow, Exposed, Marks, MethodSource, Reception, ServiceRow, Source, Wanted,
};
use crate::{Contract, Proof, Reason, proof};

/// Of a request: a contract inside JSON takes more room, twice at worst for one that is
/// JSON itself. What it says is measured afterwards.
const MAX_BODY: usize = 3 * reading::MAX_SIZE;
/// Of a secret, in bytes.
const MIN_SECRET: usize = 16;

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(all))
        .route("/exposed", get(exposed))
        .route("/read", post(read))
        .route("/contracts", post(put_contract))
        .route("/contracts/{id}", get(contract).delete(delete_contract))
        .route("/services", post(create))
        .route("/services/{id}", get(detail).put(update).delete(delete))
        .route("/services/{id}/receiver", get(receiver))
        .route("/services/{id}/secret", put(set_secret))
        .layer(DefaultBodyLimit::max(MAX_BODY))
}

#[derive(Serialize, TS)]
#[ts(export, rename = "Webhooks")]
struct All {
    services: Vec<ServiceRow>,
    contracts: Vec<ContractRow>,
}

async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<All>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    Ok(Json(All {
        services: store::services(&mut tx).await?,
        contracts: store::contracts(&mut tx).await?,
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
struct ServiceView {
    id: Uuid,
    name: String,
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

async fn view(db: &Db, ctx: &Context, id: Uuid) -> Result<ServiceView> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    let service = store::service(&mut tx, id).await?;
    let stored = store::contract(&mut tx, service.contract_id).await?;
    drop(tx);
    let (_, contract) = reading::again(stored.files.0).await?;
    Ok(ServiceView {
        id,
        name: service.name,
        contract_id: stored.id,
        url: stored.url,
        file: stored.name,
        contract,
        exposed: service.exposed.0,
        personal: service.personal.0,
        sender: service.sender,
        contract_key: service.contract_key,
        reception: ReceptionView {
            method_source: service.method_source,
            method_name: service.method_name,
            proof: service.proof.0,
        },
        version: service.version,
    })
}

async fn detail(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<ServiceView>> {
    Ok(Json(view(&db, &ctx, id).await?))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookServiceInput")]
struct ServiceInput {
    name: String,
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
    /// Of the service that was read. None for a new one.
    version: Option<i32>,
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
        let field = "method_name";
        let method_name = match self.method_source {
            MethodSource::Field => text::required(field, self.method_name)?,
            MethodSource::Header => proof::header_name(field, &self.method_name)?,
        };
        Ok(Reception {
            method_source: self.method_source,
            method_name,
            proof: self.proof.checked()?,
        })
    }
}

/// What is asked for, with its contract in the database. `service`: the one that is
/// changed.
async fn prepared(
    tx: &mut TenantTx,
    caller: &Caller,
    input: ServiceInput,
    service: Option<Uuid>,
) -> Result<Wanted> {
    let name = text::required("name", input.name)?;
    let reception = input.reception.map(ReceptionInput::checked).transpose()?;
    let now = match service {
        Some(id) => {
            let contract = store::service(tx, id).await?.contract_id;
            Some(store::contract(tx, contract).await?)
        }
        None => None,
    };
    let (contract_id, contract) = match input.source {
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
    };
    let (exposed, personal) = checked(&contract, input.exposed, input.personal)?;
    Ok(Wanted {
        name,
        contract: contract_id,
        exposed,
        personal,
        sender: input.sender,
        reception,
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
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let wanted = prepared(&mut tx, &caller, input, None).await?;
    let id = store::create(&mut tx, wanted).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(view(&db, &ctx, id).await?)))
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Path(id): Path<Uuid>,
    Json(input): Json<ServiceInput>,
) -> Result<Json<ServiceView>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let version = input.version.unwrap_or_default();
    let wanted = prepared(&mut tx, &caller, input, Some(id)).await?;
    store::update(&mut tx, id, version, wanted).await?;
    tx.commit().await?;
    Ok(Json(view(&db, &ctx, id).await?))
}

async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    store::delete(&mut tx, id).await?;
    tx.commit().await?;
    // If it stays by accident, it leads nowhere.
    receivers::forget(&db, &ctx, &[id]).await?;
    Ok(StatusCode::NO_CONTENT)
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

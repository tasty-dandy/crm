//! A new service for a contract that another one has already: it can start with a copy of
//! what the other has. The CRM only proposes it. Each one lives its own life afterwards.
//!
//! - **Recognised**: the same contract, however its file is written, or another version of
//!   it: published at the same address, or with the same title.
//! - **Copied**: the exposed methods, the marks, the identifiers, how the messages are
//!   received and kept, and what the modules do with them. Never who sends them, nor the
//!   secret, nor any message.
//! - What the modules do is only copied by whoever may change modules. Otherwise it waits
//!   in the new version: see [`waiting`].
//! - Both services then write in the same tables. What does not tell one sender from the
//!   other there is said before anything is saved.

use axum::Extension;
use axum::extract::State;
use axum::http::StatusCode;
use crm_kernel::actions::Action;
use crm_kernel::culture::Names;
use crm_kernel::events::Keeping;
use crm_kernel::http::{Json, Path};
use crm_kernel::services::Caller;
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, text, uses};
use crm_openapi::compare::{self, Comparison};
use crm_openapi::reading::{self, File};
use crm_schemas::CREATE_MODULES;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::changing;
use crate::routes::{self, ServiceView, Uses};
use crate::store::{self, Reception, Service, Source, Version, Versioning, Wanted};
use crate::{Adopting, Contract, Copied, Offering, Reason, VersionUses};

/// The screens have something to do for each one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "WebhookCopyAction")]
pub enum CopyAction {
    CopyService,
    CopyTransactions,
}

impl CopyAction {
    fn told(self, off: Option<&Error>) -> Action<Self> {
        let names = match self {
            Self::CopyService => Names::new(
                "Créer le service avec ces réglages",
                "Create the service with these settings",
                "Crear el servicio con esta configuración",
                "Dienst mit diesen Einstellungen anlegen",
                "Crea il servizio con queste impostazioni",
            ),
            Self::CopyTransactions => Names::new(
                "Copier les transactions",
                "Copy the transactions",
                "Copiar las transacciones",
                "Transaktionen kopieren",
                "Copia le transazioni",
            ),
        };
        Action::new(self, names, off)
    }
}

/// What a service has that another one can start with.
#[derive(Serialize, TS)]
#[ts(export, rename = "WebhookCopyOffer")]
pub struct Offer {
    /// The service that has it.
    id: Uuid,
    name: String,
    /// The version of its contract that is copied, and whether it has another one.
    contract_version: String,
    several: bool,
    /// Both contracts say the same.
    same: bool,
    /// What the contract of the new service changes, when they do not.
    comparison: Option<Comparison>,
    transactions: Vec<Copied>,
    /// Whoever asks can copy the transactions too.
    with_transactions: bool,
    /// Of the service, to give back.
    version: i32,
    copy: Action<CopyAction>,
}

/// A service and what its versions say, as they are in the database.
struct Known {
    id: Uuid,
    service: Service,
    /// Of the versions that it takes: where the contract is published, and its files.
    contracts: Vec<(Option<String>, Vec<File>)>,
}

impl Known {
    async fn read(tx: &mut TenantTx, id: Uuid) -> Result<Self> {
        let service = store::service(tx, id).await?;
        let mut contracts = Vec::new();
        for version in service.taken() {
            let stored = store::contract(tx, version.contract_id).await?;
            contracts.push((stored.url, stored.files.0));
        }
        Ok(Self {
            id,
            service,
            contracts,
        })
    }

    /// The version that suits this contract best, and what it changes there.
    async fn closest(self, wanted: &Contract, url: Option<&str>) -> Result<Close> {
        let mut read = Vec::with_capacity(self.contracts.len());
        let mut is_related = false;
        for (address, files) in self.contracts {
            let contract = reading::again::<Contract>(files).await?.1;
            is_related |= url.is_some() && address.as_deref() == url;
            is_related |= has_title_of(&contract, wanted);
            read.push(contract);
        }
        let wanted = wanted.clone();
        // Apart: big ones take a while.
        let found = tokio::task::spawn_blocking(move || best(&read, &wanted));
        let found = found
            .await
            .map_err(|error| Error::Internal(error.to_string()))?;
        let (rank, comparison) = found.ok_or(Error::NotFound)?;
        let several = self.service.taken().count() > 1;
        let version = self.service.taken().nth(rank).ok_or(Error::NotFound)?;
        Ok(Close {
            id: self.id,
            version: version.clone(),
            several,
            is_related: is_related || comparison.same,
            comparison,
            service: self.service,
        })
    }
}

/// A service with the version of it that is copied.
struct Close {
    id: Uuid,
    service: Service,
    version: Version,
    several: bool,
    is_related: bool,
    comparison: Comparison,
}

/// The same one, or else the newest. `all`: the oldest first.
fn best(all: &[Contract], wanted: &Contract) -> Option<(usize, Comparison)> {
    let compared = all.iter().map(|one| compare::compare(one, wanted));
    let mut compared: Vec<_> = compared.enumerate().collect();
    let same = compared.iter().position(|(_, one)| one.same);
    Some(match same {
        Some(rank) => compared.swap_remove(rank),
        None => compared.pop()?,
    })
}

fn has_title_of(one: &Contract, other: &Contract) -> bool {
    let title = |contract: &Contract| contract.title.as_deref().unwrap_or("").trim().to_owned();
    !title(one).is_empty() && title(one) == title(other)
}

/// The methods whose messages have an identifier that tells who sends them.
async fn told_apart(db: &Db, tenant: Uuid, version: &Version) -> Result<Vec<String>> {
    let mut all = Vec::new();
    for (method, identifying) in &version.identifiers.0 {
        let reads = db.scripts().reads(tenant, &identifying.expression).await;
        match reads {
            Ok(reads) if reads.paths.iter().any(|path| *path == [crate::SENDER]) => {
                all.push(method.clone());
            }
            Err(failure) if failure.origin() == crm_scripts::Origin::Crm => {
                return Err(Error::Unavailable);
            }
            _ => {}
        }
    }
    Ok(all)
}

/// What each module would copy. No transaction is open meanwhile.
type Plan = Vec<(&'static dyn VersionUses, Vec<Copied>)>;

/// `to`: the version that gets it, if it is there already.
async fn planned(
    db: &Db,
    ctx: &Context,
    uses: Uses,
    close: &Close,
    methods: &[String],
    to: Option<(Uuid, &str)>,
) -> Result<Plan> {
    let tenant = db.begin(ctx, Permission::Member).await?.tenant_id();
    let told_apart = told_apart(db, tenant, &close.version).await?;
    let mut plan = Plan::new();
    for one in uses {
        let offering = Offering {
            service: close.id,
            version: &close.version.name,
            methods,
            told_apart: &told_apart,
            to,
        };
        plan.push((*one, one.offered(db, ctx, offering).await?));
    }
    Ok(plan)
}

/// Refuses that two senders write on the same records without anyone knowing.
fn check_told(plan: &Plan, with_sender: Option<bool>) -> Result<()> {
    let loose = plan.iter().flat_map(|(_, all)| all);
    let loose = loose.filter(|one| !one.loose.is_empty());
    let methods: Vec<String> = loose.map(|one| one.method.clone()).collect();
    if methods.is_empty() || with_sender.is_some() {
        return Ok(());
    }
    Err(Error::conflict(Reason::WebhookSenderMissing { methods }).on("with_sender"))
}

fn offer(close: Close, plan: Plan, with_transactions: bool, copy: Action<CopyAction>) -> Offer {
    Offer {
        id: close.id,
        name: close.service.name,
        contract_version: close.version.name,
        several: close.several,
        same: close.comparison.same,
        comparison: (!close.comparison.same).then_some(close.comparison),
        transactions: plan.into_iter().flat_map(|(_, all)| all).collect(),
        with_transactions,
        version: close.service.version,
        copy,
    }
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookRecogniseInput")]
pub struct RecogniseInput {
    source: Source,
}

/// The services that have this contract, or another version of it. Those with the same one
/// come first. Nothing is kept.
pub async fn recognise(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Extension(uses): Extension<Uses>,
    Json(input): Json<RecogniseInput>,
) -> Result<Json<Vec<Offer>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let files = changing::files_of(&mut tx, &caller, &input.source).await?;
    let url = match &input.source {
        Source::Address { url, .. } => Some(String::from(reading::address(&caller, url)?)),
        Source::Space { .. } => None,
    };
    let mut all = Vec::new();
    for id in store::ids(&mut tx).await? {
        all.push(Known::read(&mut tx, id).await?);
    }
    let lock = crm_kernel::settings_lock(&mut tx).await?.in_batch;
    drop(tx);
    let wanted = reading::again::<Contract>(files).await?.1;
    let with_transactions = ctx.allows(CREATE_MODULES);
    let mut offers = Vec::new();
    for known in all {
        let close = known.closest(&wanted, url.as_deref()).await?;
        if !close.is_related {
            continue;
        }
        let methods = close.version.left(&wanted);
        let plan = planned(&db, &ctx, uses, &close, &methods, None).await?;
        let copy = CopyAction::CopyService.told(lock.as_ref());
        offers.push(offer(close, plan, with_transactions, copy));
    }
    offers.sort_by_key(|one| !one.same);
    Ok(Json(offers))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookCopyInput")]
pub struct CopyInput {
    name: String,
    /// Who sends the messages of the new one: never the same as the other.
    sender: String,
    source: Source,
    /// The service that is copied…
    from: Uuid,
    /// … as it was read.
    version: i32,
    /// `false`: someone else does it later, from the new service. It is so too for whoever
    /// cannot do it.
    with_transactions: bool,
    /// Whether the keys that do not tell who sends a message get it. To be said when there
    /// are some.
    #[ts(optional = nullable)]
    with_sender: Option<bool>,
}

/// Makes a service with what another one has.
pub async fn copy(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Extension(uses): Extension<Uses>,
    Json(input): Json<CopyInput>,
) -> Result<(StatusCode, Json<ServiceView>)> {
    let name = text::required("name", input.name)?;
    let sender = text::required("sender", input.sender)?;
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let files = changing::files_of(&mut tx, &caller, &input.source).await?;
    let known = Known::read(&mut tx, input.from).await?;
    let tenant = tx.tenant_id();
    drop(tx);
    let contract = reading::again::<Contract>(files).await?.1;
    let close = known.closest(&contract, None).await?;
    let methods = close.version.left(&contract);
    let typed = changing::identifiers_left(&db, tenant, &close.version, &contract).await?;
    let plan = planned(&db, &ctx, uses, &close, &methods, None).await?;
    let has_some = plan.iter().any(|(_, all)| !all.is_empty());
    let with_transactions = has_some && input.with_transactions && ctx.allows(CREATE_MODULES);
    if with_transactions {
        check_told(&plan, input.with_sender)?;
    }

    let mut tx = begin(&db, &ctx, with_transactions).await?;
    store::check_read(&mut tx, close.id, input.version).await?;
    let (contract_id, contract) = routes::contract_of(&mut tx, &caller, input.source, None).await?;
    let (service, version) = (&close.service, &close.version);
    let said = service.version_source.zip(service.version_name.clone());
    let keeping = service.keeping();
    let max = store::max_days(&mut tx).await?;
    let wanted = Wanted {
        name,
        sender: Some(sender),
        reception: Some(Reception {
            method_source: service.method_source,
            method_name: service.method_name.clone(),
            proof: service.proof.0.clone(),
        }),
        versioning: Some(Versioning {
            said,
            unknown: service.unknown_version,
        }),
        keeping: Some(Keeping {
            days: max.map_or(keeping.days, |max| max.min(keeping.days)),
            ..keeping
        }),
        contract: changing::inherited(service, version, (contract_id, &contract), typed)?,
    };
    let id = store::create(&mut tx, wanted).await?;
    if with_transactions {
        let with_sender = input.with_sender.unwrap_or_default();
        adopt(&mut tx, &close, plan, id, with_sender).await?;
    } else if has_some {
        store::wait_for(&mut tx, id, close.id).await?;
    }
    tx.commit().await?;
    let view = routes::view(&db, &ctx, id, None).await?;
    Ok((StatusCode::CREATED, Json(view)))
}

/// What is needed to change the services, and the modules too.
async fn begin(db: &Db, ctx: &Context, modules: bool) -> Result<TenantTx> {
    if !modules {
        return changing::begin(db, ctx).await;
    }
    ctx.require(Permission::Admin)?;
    begin_modules(db, ctx).await
}

async fn begin_modules(db: &Db, ctx: &Context) -> Result<TenantTx> {
    let mut tx = crm_schemas::begin_module(db, ctx).await?;
    uses::lock(&mut tx).await?;
    Ok(tx)
}

/// Has the modules do with the newest version of a service what they do with another one.
async fn adopt(
    tx: &mut TenantTx,
    close: &Close,
    plan: Plan,
    to: Uuid,
    with_sender: bool,
) -> Result<()> {
    let version = store::service(tx, to).await?.taken_one(None)?.clone();
    let other_contract = !close.comparison.same;
    let before = other_contract.then_some(close.version.contract_id);
    store::copied(tx, &version, before).await?;
    for (one, copied) in plan {
        let adopting = Adopting {
            service: to,
            version: &version.name,
            other_contract,
            with_sender,
        };
        one.adopt(tx, &copied, adopting).await?;
    }
    Ok(())
}

/// A service that lacks the transactions of the one that it was copied from.
#[derive(Serialize, TS)]
#[ts(export, rename = "WebhookWaiting")]
pub struct Waiting {
    /// The service that waits.
    id: Uuid,
    name: String,
    offer: Offer,
}

/// What a service waits for.
struct Found {
    name: String,
    /// The version that waits.
    version: Version,
    close: Close,
    plan: Plan,
}

/// `None` when nothing is left to copy, or the other service is gone.
async fn find(db: &Db, ctx: &Context, uses: Uses, id: Uuid) -> Result<Option<Found>> {
    let mut tx = db.begin(ctx, CREATE_MODULES).await?;
    let service = store::service(&mut tx, id).await?;
    let waits = service
        .taken()
        .find_map(|one| Some((one.clone(), one.transactions_from?)));
    let Some((version, from)) = waits else {
        return Ok(None);
    };
    let known = match Known::read(&mut tx, from).await {
        Err(Error::NotFound) => return Ok(None),
        known => known?,
    };
    let files = store::contract(&mut tx, version.contract_id).await?.files.0;
    drop(tx);
    let contract = reading::again::<Contract>(files).await?.1;
    let close = known.closest(&contract, None).await?;
    let mut methods = close.version.left(&contract);
    methods.retain(|name| version.exposed.contains(name));
    let to = Some((id, version.name.as_str()));
    let plan = planned(db, ctx, uses, &close, &methods, to).await?;
    let has_some = plan.iter().any(|(_, all)| !all.is_empty());
    Ok(has_some.then_some(Found {
        name: service.name,
        version,
        close,
        plan,
    }))
}

/// For whoever makes modules, who may not see the services themselves: nothing else of them
/// is told.
pub async fn waiting(
    State(db): State<Db>,
    ctx: Context,
    Extension(uses): Extension<Uses>,
) -> Result<Json<Vec<Waiting>>> {
    let mut tx = db.begin(&ctx, CREATE_MODULES).await?;
    let ids = store::waiting(&mut tx).await?;
    let lock = crm_schemas::module_lock(&mut tx).await?;
    drop(tx);
    let mut all = Vec::new();
    for id in ids {
        if let Some(found) = find(&db, &ctx, uses, id).await? {
            let copy = CopyAction::CopyTransactions.told(lock.as_ref());
            all.push(Waiting {
                id,
                name: found.name,
                offer: offer(found.close, found.plan, true, copy),
            });
        }
    }
    Ok(Json(all))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookTransactionsInput")]
pub struct TransactionsInput {
    /// Of the service that is copied, as it was read.
    version: i32,
    /// See [`CopyInput`].
    #[ts(optional = nullable)]
    with_sender: Option<bool>,
}

/// Copies the transactions that a service waits for.
pub async fn copy_transactions(
    State(db): State<Db>,
    ctx: Context,
    Extension(uses): Extension<Uses>,
    Path(id): Path<Uuid>,
    Json(input): Json<TransactionsInput>,
) -> Result<StatusCode> {
    let found = find(&db, &ctx, uses, id).await?.ok_or(Error::NotFound)?;
    check_told(&found.plan, input.with_sender)?;
    let mut tx = begin_modules(&db, &ctx).await?;
    store::check_read(&mut tx, found.close.id, input.version).await?;
    let now = store::service(&mut tx, id).await?;
    if now.taken_one(Some(&found.version.name))?.transactions_from != Some(found.close.id) {
        return Err(Error::NotFound);
    }
    let with_sender = input.with_sender.unwrap_or_default();
    adopt(&mut tx, &found.close, found.plan, id, with_sender).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Method;

    fn contract(title: &str, methods: &[&str]) -> Contract {
        let method = |name: &&str| Method {
            name: (*name).to_owned(),
            documentation: None,
            body: None,
        };
        Contract {
            title: Some(title.to_owned()),
            methods: methods.iter().map(method).collect(),
            ..Contract::default()
        }
    }

    #[test]
    fn the_version_with_the_same_contract_is_copied_or_else_the_newest() {
        let all = [contract("A", &["a"]), contract("A", &["a", "b"])];
        let chosen = |wanted: &[&str]| {
            let (rank, compared) = best(&all, &contract("A", wanted)).unwrap();
            (rank, compared.same)
        };
        assert_eq!(chosen(&["a"]), (0, true));
        assert_eq!(chosen(&["b", "a"]), (1, true));
        assert_eq!(chosen(&["c"]), (1, false));
        assert!(best(&[], &all[0]).is_none());
    }

    #[test]
    fn a_contract_is_known_by_its_title() {
        let named = |title: &str| contract(title, &[]);
        assert!(has_title_of(&named("Boutique"), &named(" Boutique ")));
        assert!(!has_title_of(&named("Boutique"), &named("Caisse")));
        // Nobody named them: they have nothing in common.
        assert!(!has_title_of(&named(""), &named(" ")));
    }
}

//! Going from a version of a contract to the next one, while the other program sends both:
//! the next one is added with what the other had, then the former one goes away. Each has
//! its own settings from then on. All of it is only done where the settings are changed.

use std::collections::BTreeMap;

use axum::Extension;
use axum::extract::State;
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use crm_kernel::actions::Action;
use crm_kernel::culture::Names;
use crm_kernel::http::{Json, Path};
use crm_kernel::services::Caller;
use crm_kernel::{Context, Db, Error, Permission, Result, SettingsLock, TenantTx, events, uses};
use crm_openapi::compare::{self, Comparison};
use crm_openapi::reading::{self, File};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::identifiers::Checked;
use crate::routes::{self, ServiceView, Uses};
use crate::store::{self, Marks, Service, Source, Version, WantedVersion};
use crate::{Contract, Reason, identifiers};

/// What is changed here. The screens have something to do for each one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "WebhookVersionAction")]
pub enum VersionAction {
    AddVersion,
    RemoveVersion,
    /// Of a method that the former version has and the new one has not, to another one.
    CopyMethod,
}

type Told = Action<VersionAction>;

impl VersionAction {
    fn told(self, off: Option<&Error>) -> Told {
        let names = match self {
            Self::AddVersion => Names::new(
                "Ajouter une version",
                "Add a version",
                "Añadir una versión",
                "Version hinzufügen",
                "Aggiungi una versione",
            ),
            Self::RemoveVersion => {
                Names::new("Supprimer", "Delete", "Eliminar", "Löschen", "Elimina")
            }
            Self::CopyMethod => Names::new(
                "Copier le réglage",
                "Copy the settings",
                "Copiar la configuración",
                "Einstellung kopieren",
                "Copia l'impostazione",
            ),
        };
        Action::new(self, names, off)
    }
}

/// The versions of the contract of a service, and what can be done with them.
#[derive(Serialize, TS)]
#[ts(export, rename = "WebhookVersions")]
pub struct Versions {
    /// The oldest first.
    versions: Vec<VersionView>,
    /// What the newest one changes, when there are two.
    comparison: Option<Comparison>,
    add_version: Told,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "WebhookVersionView")]
pub struct VersionView {
    /// `v1`, in each message.
    name: String,
    /// The version that the contract gives itself.
    given: Option<String>,
    /// The messages that follow it are taken in the production.
    accepted: bool,
    /// When the last one came there.
    last_received: Option<DateTime<Utc>>,
    /// Those in error there, that can still be asked for again.
    #[ts(type = "number")]
    errors: i64,
    /// Names of its methods that the modules can use.
    exposed: Vec<String>,
    /// To take it away.
    remove: Told,
    /// To copy to it the settings of a method of the version before, if there is one.
    copy_method: Option<Told>,
}

pub async fn told(
    db: &Db,
    ctx: &Context,
    mut tx: TenantTx,
    id: Uuid,
    service: &Service,
    lock: SettingsLock,
) -> Result<Versions> {
    let mut files = Vec::new();
    for version in service.taken() {
        files.push(store::contract(&mut tx, version.contract_id).await?.files.0);
    }
    // What counts is what is sent for good, even from a copy.
    let mut names: Vec<String> = service.taken().map(|one| one.name.clone()).collect();
    let production = crm_kernel::read_production(db, ctx).await?;
    if let Some(production) = production {
        tx = production;
        names = match store::service(&mut tx, id).await {
            Ok(service) => service.taken().map(|one| one.name.clone()).collect(),
            Err(Error::NotFound) => Vec::new(),
            Err(error) => return Err(error),
        };
    }
    let received = events::versions_received(&mut tx, id).await?;
    drop(tx);
    let mut contracts = Vec::with_capacity(files.len());
    for files in files {
        contracts.push(reading::again::<Contract>(files).await?.1);
    }
    let comparison = match &contracts[..] {
        [before, after] => Some(compared(before.clone(), after.clone()).await?),
        _ => None,
    };
    let told = |action: VersionAction, own: Result<()>| {
        action.told(lock.in_batch.as_ref().or(own.err().as_ref()))
    };
    let versions = service.taken().zip(&contracts).enumerate();
    let versions = versions.map(|(rank, (version, contract))| {
        let mut received = received.iter();
        let received = received.find(|one| one.version == version.name);
        VersionView {
            name: version.name.clone(),
            given: contract.version.clone(),
            accepted: names.contains(&version.name),
            last_received: received.map(|one| one.last),
            errors: received.map_or(0, |one| one.errors),
            exposed: version.exposed.0.clone(),
            remove: told(VersionAction::RemoveVersion, service.check_other()),
            copy_method: (rank > 0).then(|| told(VersionAction::CopyMethod, Ok(()))),
        }
    });
    Ok(Versions {
        versions: versions.collect(),
        comparison,
        add_version: told(VersionAction::AddVersion, service.check_room()),
    })
}

/// Apart: two big ones take a while, and everyone else would wait.
async fn compared(before: Contract, after: Contract) -> Result<Comparison> {
    let compared = tokio::task::spawn_blocking(move || compare::compare(&before, &after));
    compared
        .await
        .map_err(|error| Error::Internal(error.to_string()))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookNewVersionInput")]
pub struct NewVersion {
    source: Source,
    /// Of the service that was read.
    version: i32,
}

/// What a contract would change, before anyone adds it.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookCompareInput")]
pub struct CompareInput {
    source: Source,
}

/// What the newest version of a service and the one that would come next say.
struct Both {
    tenant: Uuid,
    service: Service,
    before: Contract,
    after: Contract,
}

/// Of a contract that is not kept yet.
pub async fn files_of(tx: &mut TenantTx, caller: &Caller, source: &Source) -> Result<Vec<File>> {
    match source {
        Source::Space { contract_id } => Ok(store::of_space(tx, *contract_id).await?.files.0),
        Source::Address { url, files } => {
            reading::address(caller, url)?;
            let not_read = || Error::invalid(Reason::ContractNotRead).on("url");
            files.clone().ok_or_else(not_read)
        }
    }
}

/// Nothing is kept.
async fn both(db: &Db, ctx: &Context, caller: &Caller, id: Uuid, source: &Source) -> Result<Both> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    let service = store::service(&mut tx, id).await?;
    let now = service.taken_one(None)?.contract_id;
    let now = store::contract(&mut tx, now).await?.files.0;
    let files = files_of(&mut tx, caller, source).await?;
    let tenant = tx.tenant_id();
    drop(tx);
    Ok(Both {
        tenant,
        service,
        before: reading::again(now).await?.1,
        after: reading::again::<Contract>(files).await?.1,
    })
}

pub async fn preview(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Path(id): Path<Uuid>,
    Json(input): Json<CompareInput>,
) -> Result<Json<Comparison>> {
    let Both { before, after, .. } = both(&db, &ctx, &caller, id, &input.source).await?;
    Ok(Json(compared(before, after).await?))
}

/// With what the version before has for the methods that both have: exposed, marks,
/// identifiers, and what the modules do with them.
pub async fn add(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Extension(uses): Extension<Uses>,
    Path(id): Path<Uuid>,
    Json(input): Json<NewVersion>,
) -> Result<(StatusCode, Json<ServiceView>)> {
    let Both {
        tenant,
        service,
        before,
        after,
    } = both(&db, &ctx, &caller, id, &input.source).await?;
    service.check_room()?;
    if compared(before, after.clone()).await?.same {
        return Err(Error::conflict(Reason::WebhookSameContract));
    }
    let former = service.taken_one(None)?;
    let typed = identifiers_left(&db, tenant, former, &after).await?;

    let mut tx = begin(&db, &ctx).await?;
    let (contract_id, contract) = routes::contract_of(&mut tx, &caller, input.source, None).await?;
    let wanted = inherited(&service, former, (contract_id, &contract), typed)?;
    let name = store::add_version(&mut tx, id, input.version, &wanted).await?;
    let same: Vec<_> = (wanted.exposed.into_iter())
        .map(|method| (method.clone(), method))
        .collect();
    for one in uses {
        let versions = (former.name.as_str(), name.as_str());
        one.copy(&mut tx, id, versions, &same).await?;
    }
    tx.commit().await?;
    let view = routes::view(&db, &ctx, id, Some(&name)).await?;
    Ok((StatusCode::CREATED, Json(view)))
}

/// The identifiers of a version, for the methods that this contract has too. No transaction
/// is to be open meanwhile.
pub async fn identifiers_left(
    db: &Db,
    tenant: Uuid,
    version: &Version,
    contract: &Contract,
) -> Result<BTreeMap<String, Checked>> {
    let has = |name: &String| contract.methods.iter().any(|method| method.name == *name);
    let mut typed = routes::typed_again(version.identifiers.0.clone());
    typed.retain(|method, _| has(method));
    routes::check_identifiers(db, tenant, typed).await
}

/// What another version of a contract gets from the one before.
pub fn inherited(
    service: &Service,
    version: &Version,
    (id, contract): (Uuid, &Contract),
    identifiers: BTreeMap<String, Checked>,
) -> Result<WantedVersion> {
    let personal = carried(&version.personal, contract);
    let method = identifiers::method_field(service.method_source, &service.method_name);
    Ok(WantedVersion {
        identifiers: identifiers::kept(identifiers, contract, &personal, method)?,
        contract: id,
        exposed: version.left(contract),
        personal,
    })
}

/// For what is only changed in a copy.
pub async fn begin(db: &Db, ctx: &Context) -> Result<TenantTx> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    crm_kernel::check_batch(&mut tx).await?;
    uses::lock(&mut tx).await?;
    Ok(tx)
}

/// What is still there of the marks. Without any property left, a model is not marked:
/// all of it would be.
fn carried(marks: &Marks, contract: &Contract) -> Marks {
    let mut all = BTreeMap::new();
    for (key, properties) in marks {
        let Some(model) = contract.models.iter().find(|model| model.key == *key) else {
            continue;
        };
        let has = |name: &&String| model.fields.iter().any(|field| field.key == **name);
        let left: std::collections::BTreeSet<String> =
            properties.iter().filter(has).cloned().collect();
        if properties.is_empty() || !left.is_empty() {
            all.insert(key.clone(), left);
        }
    }
    all
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookVersionRemoval")]
pub struct Removal {
    /// Of the service that was read.
    version: i32,
}

pub async fn remove(
    State(db): State<Db>,
    ctx: Context,
    Extension(uses): Extension<Uses>,
    Path((id, name)): Path<(Uuid, String)>,
    Json(input): Json<Removal>,
) -> Result<StatusCode> {
    let mut tx = begin(&db, &ctx).await?;
    let service = store::service(&mut tx, id).await?;
    service.taken_one(Some(&name))?;
    service.check_other()?;
    for one in uses {
        one.take_away(&mut tx, id, &name).await?;
    }
    store::remove_version(&mut tx, id, input.version, &name).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A method that was renamed: nobody guesses it, someone says so.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookMethodCopy")]
pub struct MethodCopy {
    /// In the version before.
    from: String,
    /// In this one.
    to: String,
    /// Of the service that was read.
    version: i32,
}

pub async fn copy_method(
    State(db): State<Db>,
    ctx: Context,
    Extension(uses): Extension<Uses>,
    Path((id, name)): Path<(Uuid, String)>,
    Json(input): Json<MethodCopy>,
) -> Result<Json<ServiceView>> {
    let MethodCopy { from, to, version } = input;
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let service = store::service(&mut tx, id).await?;
    let changed = service.taken_one(Some(&name))?;
    let former = service.taken().take_while(|one| one.name != name).last();
    let former = former.ok_or(Error::NotFound)?;
    let files = store::contract(&mut tx, changed.contract_id).await?.files.0;
    let tenant = tx.tenant_id();
    drop(tx);
    let unknown = |name: &String, field| {
        let name = name.clone();
        Err(Error::invalid(Reason::UnknownMethod { name }).on(field))
    };
    if !former.exposed.contains(&from) {
        return unknown(&from, "from");
    }
    let (_, contract) = reading::again::<Contract>(files).await?;
    if !contract.methods.iter().any(|method| method.name == to) {
        return unknown(&to, "to");
    }
    let mut typed = routes::typed_again(changed.identifiers.0.clone());
    if let Some(known) = former.identifiers.get(&from) {
        let known = BTreeMap::from([(to.clone(), known.clone())]);
        for (method, known) in routes::typed_again(known) {
            typed.entry(method).or_insert(known);
        }
    }
    let typed = routes::check_identifiers(&db, tenant, typed).await?;
    let method = identifiers::method_field(service.method_source, &service.method_name);
    let names = contract.methods.iter().map(|method| &method.name);
    let exposed = names.filter(|name| **name == to || changed.exposed.contains(name));
    let wanted = WantedVersion {
        contract: changed.contract_id,
        exposed: exposed.cloned().collect(),
        personal: changed.personal.0.clone(),
        identifiers: identifiers::kept(typed, &contract, &changed.personal, method)?,
    };

    let mut tx = begin(&db, &ctx).await?;
    store::expose(&mut tx, id, version, changed, &wanted).await?;
    for one in uses {
        let versions = (former.name.as_str(), name.as_str());
        let methods = [(from.clone(), to.clone())];
        one.copy(&mut tx, id, versions, &methods).await?;
    }
    tx.commit().await?;
    Ok(Json(routes::view(&db, &ctx, id, Some(&name)).await?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Field, Model, Shape};

    #[test]
    fn the_marks_that_are_left_go_with_a_new_version() {
        let model = |key: &str, fields: &[&str]| Model {
            key: key.to_owned(),
            fields: (fields.iter())
                .map(|key| Field {
                    key: (*key).to_owned(),
                    required: false,
                    documentation: None,
                    shape: Shape::default(),
                })
                .collect(),
            ..Model::default()
        };
        let contract = Contract {
            models: vec![
                model("Client", &["courriel", "name"]),
                model("Whole", &["a"]),
            ],
            ..Contract::default()
        };
        let marks = |all: &[(&str, &[&str])]| -> Marks {
            let names = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
            (all.iter())
                .map(|(key, properties)| ((*key).to_owned(), names(properties)))
                .collect()
        };
        let before = marks(&[
            ("Client", &["email", "name"]),
            ("Gone", &[]),
            ("Whole", &[]),
        ]);
        let after = marks(&[("Client", &["name"]), ("Whole", &[])]);
        assert_eq!(carried(&before, &contract), after);
        // Nothing is left of it, and the whole model is not marked instead.
        assert_eq!(
            carried(&marks(&[("Client", &["email"])]), &contract),
            marks(&[])
        );
    }
}

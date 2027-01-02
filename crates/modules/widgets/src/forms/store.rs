use std::collections::HashMap;
use std::sync::Arc;

use crm_guards::Catalogue;
use crm_kernel::culture::{self, Labels};
use crm_kernel::structure::MODULE;
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{
    Code, CodeRight, Context, Db, Error, Result, SettingsState, TenantTx, check_code, events,
};
use crm_services::Service;
use serde::Deserialize;
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use uuid::Uuid;

use super::code::{Files, Script};
use super::model::{
    self, FORMS, Form, FormDetail, FormInput, FormPlace, check_files, check_key, check_places,
    component_of, fingerprint, main_of,
};
use super::rights::{Right, SERVICE, service_of};
use super::{FORM, apart, building};
use crate::component::Component;
use crate::model::Widget;
use crate::{Reason, WIDGET, check, objects, offer, store as widgets};

/// The services are kept with the other rights.
const COLUMNS: &str = "id, module, key, labels, places, fingerprint,
     ARRAY(SELECT r FROM unnest(rights) WITH ORDINALITY u(r, i)
           WHERE r NOT LIKE 'service:%' ORDER BY i) AS rights,
     ARRAY(SELECT substring(r FROM 9) FROM unnest(rights) WITH ORDINALITY u(r, i)
           WHERE r LIKE 'service:%' ORDER BY i) AS services,
     md5(concat_ws(' ', labels, places, rights, fingerprint)) AS version";

pub async fn all(tx: &mut TenantTx) -> Result<Vec<Form>> {
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM widgets.forms
         WHERE NOT schemas.is_archived('m_' || module || '.') ORDER BY module, id"
    )))
    .fetch_all(tx.conn())
    .await?)
}

pub async fn get(tx: &mut TenantTx, id: Uuid) -> Result<Form> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM widgets.forms
         WHERE id = $1 AND NOT schemas.is_archived('m_' || module || '.')"
    )))
    .bind(id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)
}

async fn files(tx: &mut TenantTx, id: Uuid) -> Result<Files> {
    let files: Json<Files> = sqlx::query_scalar("SELECT files FROM widgets.forms WHERE id = $1")
        .bind(id)
        .fetch_one(tx.conn())
        .await?;
    Ok(files.0)
}

pub async fn detail(tx: &mut TenantTx, form: Form) -> Result<FormDetail> {
    let (key, module) = (form.key.clone(), form.module.clone());
    let used_by = uses::of(tx, setting(&module, &key)).await?;
    let files = files(tx, form.id).await?;
    let actions = building::actions(tx, &used_by).await?;
    Ok(FormDetail {
        form,
        files,
        used_by,
        actions,
    })
}

/// Those of the program, then those of this tenant.
pub async fn with_standard(tx: &mut TenantTx, standard: &[Component]) -> Result<Vec<Component>> {
    let mut components = standard.to_vec();
    components.extend(all(tx).await?.iter().map(Form::component));
    Ok(components)
}

fn setting<'a>(module: &'a str, key: &'a str) -> Setting<'a> {
    Setting {
        kind: FORM,
        within: module,
        key,
    }
}

/// What a browser runs, unless something in the code is wrong.
pub async fn compiled(key: &str, places: &[FormPlace], files: &Files) -> Result<Arc<Vec<Script>>> {
    let places: Vec<_> = places.iter().map(|place| place.key.clone()).collect();
    apart::compile(files, &fingerprint(files), &main_of(key), &places).await
}

/// A form that is about to be saved, checked and cleaned up. It takes time: to call
/// before the transaction that saves it.
pub async fn checked(tx: &mut TenantTx, input: FormInput) -> Result<FormInput> {
    let language = culture::reference(tx).await?.language();
    check_key(&input.key)?;
    check_files(&input.files, &input.key)?;
    let mut rights = input.rights;
    rights.sort();
    rights.dedup();
    let mut services = input.services;
    services.sort();
    services.dedup();
    let form = component_of(&input.module, &input.key);
    for name in &services {
        let refused = |error: Error| error.on("services");
        if crm_services::named(tx, name).await?.is_none() {
            return Err(refused(Error::invalid(
                crm_services::Reason::UnknownService,
            )));
        }
        crm_services::check_reach(tx, &form, name)
            .await
            .map_err(refused)?;
    }
    Ok(FormInput {
        services,
        labels: input.labels.validated("labels", language)?,
        places: check_places(input.places, language)?,
        rights,
        ..input
    })
}

fn keys(rights: &[Right], services: &[String]) -> Vec<String> {
    let rights = rights.iter().map(|right| right.told().key);
    let services = services.iter().map(|name| format!("{SERVICE}{name}"));
    rights.chain(services).collect()
}

/// `input` is checked.
pub async fn create(tx: &mut TenantTx, input: FormInput) -> Result<Form> {
    // The services that it ticked are not deleted meanwhile.
    uses::lock(tx).await?;
    crm_schemas::check_module(tx, &input.module).await?;
    let same: Option<Json<Labels>> =
        sqlx::query_scalar("SELECT labels FROM widgets.forms WHERE module = $1 AND key = $2")
            .bind(&input.module)
            .bind(&input.key)
            .fetch_optional(tx.conn())
            .await?;
    if let Some(Json(name)) = same {
        let key = input.key;
        return Err(Error::conflict(Reason::FormKeyTaken { key, name }).on("key"));
    }
    let form: Form = sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO widgets.forms (id, module, key, labels, places, rights, files, fingerprint)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING {COLUMNS}"
    )))
    .bind(Uuid::now_v7())
    .bind(&input.module)
    .bind(&input.key)
    .bind(Json(&input.labels))
    .bind(Json(&input.places))
    .bind(keys(&input.rights, &input.services))
    .bind(Json(&input.files))
    .bind(fingerprint(&input.files))
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, objects::FORM_CREATED, form.id).await?;
    Ok(form)
}

/// `input` is checked. Its module and its key stay as they are.
pub async fn update(tx: &mut TenantTx, id: Uuid, version: &str, input: FormInput) -> Result<Form> {
    uses::lock(tx).await?;
    let before = get(tx, id).await?;
    if before.version != version {
        let by = widgets::author(tx, id).await?;
        return Err(Error::conflict(Reason::FormChanged { by }));
    }
    if before.module != input.module || before.key != input.key {
        return Err(Error::NotFound);
    }
    let form: Form = sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE widgets.forms
         SET labels = $2, places = $3, rights = $4, files = $5, fingerprint = $6
         WHERE id = $1 RETURNING {COLUMNS}"
    )))
    .bind(id)
    .bind(Json(&input.labels))
    .bind(Json(&input.places))
    .bind(keys(&input.rights, &input.services))
    .bind(Json(&input.files))
    .bind(fingerprint(&input.files))
    .fetch_one(tx.conn())
    .await?;
    let widgets = unsuited(tx, &form.component()).await?;
    if !widgets.is_empty() && !input.confirmed {
        let widgets = widgets.iter().map(usage).collect();
        return Err(Error::conflict(Reason::PlacesUsed { widgets }).on("places"));
    }
    events::record(tx, objects::FORM_UPDATED, id).await?;
    for widget in widgets {
        widgets::put_back(tx, widget).await?;
    }
    Ok(form)
}

fn usage(widget: &Widget) -> Usage {
    Usage {
        object: WIDGET,
        id: widget.id,
        labels: widget.labels.clone(),
    }
}

/// The widgets that say something else than what this component takes now, without what
/// goes nowhere any more. What they lack stays missing until someone sets it.
pub async fn unsuited(tx: &mut TenantTx, component: &Component) -> Result<Vec<Widget>> {
    let mut found = widgets::all(tx).await?;
    found.retain(|widget| widget.component == component.key);
    if found.is_empty() {
        return Ok(found);
    }
    let catalogue = Catalogue::load(tx).await?;
    let language = culture::reference(tx).await?.language();
    let mut unsuited = Vec::new();
    for mut widget in found {
        let offers = offer::of(&catalogue, &widget.object);
        let mut definition = widget.definition.0.clone();
        let object = &widget.object;
        if check::definition(component, object, &offers, &mut definition, language).is_ok() {
            continue;
        }
        let suits = |key: &str, plug: &_| {
            let place = component.places.iter().find(|place| place.key == key);
            place.is_some_and(|place| {
                let mut plug = Clone::clone(plug);
                check::plugged(place.accepts, &offers, &mut plug, language).is_ok()
            })
        };
        let places = &mut widget.definition.0.places;
        for (key, plugs) in places.iter_mut() {
            plugs.retain(|plug| suits(key, plug));
        }
        places.retain(|_, plugs| !plugs.is_empty());
        unsuited.push(widget);
    }
    Ok(unsuited)
}

pub async fn delete(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    let form = get(tx, id).await?;
    uses::check_none(tx, setting(&form.module, &form.key)).await?;
    sqlx::query("DELETE FROM widgets.forms WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(tx, objects::FORM_DELETED, id).await
}

/// A form with its files, if it may run where the person is.
pub async fn runnable(
    db: &Db,
    tx: &mut TenantTx,
    ctx: &Context,
    id: Uuid,
) -> Result<(Form, Files)> {
    let form = get(tx, id).await?;
    let files = files(tx, id).await?;
    let kept = Kept {
        id,
        module: form.module.clone(),
        key: form.key.clone(),
        labels: form.labels.clone(),
        rights: keys(&[], &form.services)
            .into_iter()
            .chain(form.rights.clone())
            .collect(),
        files,
        fingerprint: form.fingerprint.clone(),
    };
    let code = kept.code(Labels::default(), &HashMap::new());
    check_code(db, ctx, &code).await?;
    Ok((form, code.files))
}

/// A service that a form may have called, for someone who sees the records of a widget
/// that has the form.
pub async fn callable(
    tx: &mut TenantTx,
    ctx: &Context,
    form: &Form,
    service: &str,
) -> Result<Service> {
    if !form.services.iter().any(|name| name == service) {
        return Err(Error::NotFound);
    }
    let component = component_of(&form.module, &form.key);
    let catalogue = Catalogue::load(tx).await?;
    let widgets = widgets::all(tx).await?;
    let mut widgets = widgets
        .iter()
        .filter(|widget| widget.component == component);
    let seen = widgets.any(|widget| {
        let record = catalogue.record(&widget.object).ok();
        record.is_some_and(|record| ctx.require(crm_guards::read(record)).is_ok())
    });
    if !seen {
        return Err(Error::NotFound);
    }
    let service = crm_services::named(tx, service).await?;
    service.ok_or(Error::NotFound)
}

/// A row of the settings.
#[derive(Deserialize)]
struct Kept {
    id: Uuid,
    module: String,
    key: String,
    labels: Labels,
    rights: Vec<String>,
    files: Files,
    fingerprint: String,
}

impl Kept {
    /// What is accepted is what is there: whatever the row says of it is not trusted.
    /// `services`: their names, by their full ones.
    fn code(self, module: Labels, services: &HashMap<String, Labels>) -> Code {
        let right = |key: &String| match service_of(key) {
            Some(service) => Some(CodeRight {
                key: key.clone(),
                names: services.get(service).cloned().unwrap_or_default(),
            }),
            None => Right::of(key).map(Right::told),
        };
        Code {
            id: self.id,
            rights: self.rights.iter().filter_map(right).collect(),
            sends: None,
            fingerprint: fingerprint(&self.files),
            labels: self.labels,
            files: self.files,
            module,
        }
    }
}

fn kept(settings: &SettingsState) -> Result<Vec<Kept>> {
    let rows = settings.get(FORMS).cloned().unwrap_or_default();
    Ok(serde_json::from_value(Value::Array(rows))?)
}

/// Names of the modules, by key.
fn modules(settings: &SettingsState) -> HashMap<String, Labels> {
    let rows = settings.get(crm_schemas::MODULES).into_iter().flatten();
    rows.filter_map(|row| {
        let labels = serde_json::from_value(row["labels"].clone()).ok()?;
        Some((row["key"].as_str()?.to_owned(), labels))
    })
    .collect()
}

/// Names of the services, by their full ones.
fn services(settings: &SettingsState) -> Result<HashMap<String, Labels>> {
    let services = crm_services::kept(settings)?.into_iter();
    Ok(services
        .map(|service| (service.name(), service.labels))
        .collect())
}

/// The forms that say that they need a service, and those that are why a module needs
/// another one.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    if !matches!(setting.kind, crm_services::SERVICE | MODULE) {
        return Ok(Vec::new());
    }
    let service = crm_services::name_of(setting.within, setting.key);
    let relies = |form: &Form| {
        let name = component_of(&form.module, &form.key);
        let mut services = form.services.iter();
        services.any(|one| match setting.kind {
            MODULE => crm_services::relies(&name, one, setting),
            _ => *one == service,
        })
    };
    let forms = all(tx).await?.into_iter().filter(relies);
    let usage = |form: Form| Usage {
        object: FORM,
        id: form.id,
        labels: form.labels,
    };
    Ok(forms.map(usage).collect())
}

pub fn code(settings: &SettingsState) -> Result<Vec<Code>> {
    let modules = modules(settings);
    let services = services(settings)?;
    let kept = kept(settings)?.into_iter();
    let code = kept.map(|form| {
        let module = modules.get(&form.module).cloned().unwrap_or_default();
        form.code(module, &services)
    });
    Ok(code.collect())
}

/// Refuses forms that could not be what someone saved here.
pub fn check_settings(settings: &SettingsState) -> Result<()> {
    let modules = modules(settings);
    let services = services(settings)?;
    let needs = crm_schemas::needs_in(settings)?;
    for form in kept(settings)? {
        if !modules.contains_key(&form.module) {
            return Err(Error::conflict(crm_schemas::Reason::NeededModuleMissing {
                name: form.labels,
                needed: form.module,
            }));
        }
        check_key(&form.key)?;
        check_files(&form.files, &form.key)?;
        let name = component_of(&form.module, &form.key);
        for service in form.rights.iter().filter_map(|key| service_of(key)) {
            if !services.contains_key(service) {
                let error = Error::invalid(crm_services::Reason::UnknownService);
                return Err(error.on("services"));
            }
            if let Some((by, module)) = crm_schemas::link(&name, service) {
                let needed = needs.get(by).map(Vec::as_slice).unwrap_or_default();
                if !needed.iter().any(|key| key == module) {
                    return Err(crm_services::out_of_reach(by, module));
                }
            }
        }
        let known = |key: &String| service_of(key).is_some() || Right::of(key).is_some();
        let known = form.rights.iter().all(known);
        if !known || fingerprint(&form.files) != form.fingerprint {
            return Err(Error::Internal(format!("form {name} was altered")));
        }
    }
    Ok(())
}

pub use model::drafted;

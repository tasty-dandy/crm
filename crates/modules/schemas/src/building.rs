//! What a program does with the modules of the tenant: what the grids of « Modules » ask
//! ([`crate::asked`]), then the same change as theirs.

use crm_kernel::building::{Form, Site};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::parameters::Parameter;
use crm_kernel::{Result, TenantTx, elements};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::menus::ModuleAction;
use crate::modules::{self, MODULES, Module, ModuleInput, ModuleUpdate};
use crate::{CREATE_MODULES, WRITE, asked, keys};

const ADD_MODULE: &str = "add_module";
const UPDATE_MODULE: &str = "update_module";

const LABELS: &str = "labels";
const DESCRIPTIONS: &str = "descriptions";

/// That of this place, unless it is archived or a part of the program.
async fn module_at(tx: &mut TenantTx, site: &Site) -> Result<Option<Module>> {
    let Site::Module { id, .. } = site else {
        return Ok(None);
    };
    let all = modules::every(tx).await?.into_iter();
    let mut all = all.filter(|one| one.archived_at.is_none());
    Ok(all.find(|one| one.id == *id))
}

pub async fn deeds(tx: &mut TenantTx, site: &Site) -> Result<Vec<Deed>> {
    let (key, names) = match site {
        Site::Modules => (ADD_MODULE, ModuleAction::AddModule.names()),
        Site::Module { .. } if module_at(tx, site).await?.is_some() => (
            UPDATE_MODULE,
            Names::new(
                "Modifier le module",
                "Change the module",
                "Modificar el módulo",
                "Modul ändern",
                "Modifica il modulo",
            ),
        ),
        _ => return Ok(Vec::new()),
    };
    let deed = Deed::new(key, names, None);
    let ctx = tx.context();
    let is_allowed = ctx.allows(WRITE) && ctx.allows(CREATE_MODULES);
    Ok(vec![Deed {
        is_allowed,
        off: modules::lock(tx).await?,
        ..deed
    }])
}

pub async fn form(
    tx: &mut TenantTx,
    site: &Site,
    key: &str,
    given: &Map<String, Value>,
) -> Result<Option<Form>> {
    match (key, site) {
        (ADD_MODULE, Site::Modules) => {
            let parameters = asked::for_module(tx, None).await?;
            let english = given.get("labels.en").and_then(Value::as_str);
            let english = english.filter(|name| !name.trim().is_empty());
            let mut start = needs_of(&parameters, &[]);
            start.insert("key".to_owned(), json!(english.map(keys::of_module)));
            Ok(Some(Form {
                groups: asked::groups(&parameters),
                parameters,
                start,
                version: None,
            }))
        }
        (UPDATE_MODULE, Site::Module { .. }) => {
            let Some(module) = module_at(tx, site).await? else {
                return Ok(None);
            };
            let parameters = asked::for_module(tx, Some(&module.key)).await?;
            let mut start = needs_of(&parameters, &module.needs);
            start.insert("key".to_owned(), json!(module.key));
            for (name, labels) in [
                (LABELS, &module.labels),
                (DESCRIPTIONS, &module.descriptions),
            ] {
                let texts = labels.iter();
                start.extend(
                    texts.map(|(one, text)| (format!("{name}.{}", one.code()), json!(text))),
                );
            }
            let dates = elements::dates(tx, &[(MODULES, module.id)]).await?;
            Ok(Some(Form {
                groups: asked::groups(&parameters),
                parameters,
                start,
                version: Some(dates.version.to_string()),
            }))
        }
        _ => Ok(None),
    }
}

/// Whether each module that can be needed is.
fn needs_of(parameters: &[Parameter], needs: &[String]) -> Map<String, Value> {
    let all = parameters
        .iter()
        .filter_map(|one| one.key.strip_prefix("needs."));
    all.map(|key| {
        let is_needed = needs.iter().any(|needed| needed == key);
        (format!("needs.{key}"), json!(is_needed))
    })
    .collect()
}

pub async fn build(
    tx: &mut TenantTx,
    site: &Site,
    key: &str,
    values: &Map<String, Value>,
) -> Result<Option<Uuid>> {
    let needs = values.iter().filter(|(_, value)| **value == json!(true));
    let needs = needs.filter_map(|(key, _)| Some(key.strip_prefix("needs.")?.to_owned()));
    let mut needs: Vec<String> = needs.collect();
    let descriptions = texts(values, DESCRIPTIONS, &Language::ALL);
    let module = match (key, site) {
        (ADD_MODULE, Site::Modules) => {
            modules::enter(tx).await?;
            // The name in English is always asked for, and only kept by who uses it.
            let languages = culture::languages(tx).await?;
            let english = values.get("labels.en").and_then(Value::as_str);
            let input = ModuleInput {
                key: english.map(keys::of_module).unwrap_or_default(),
                labels: texts(values, LABELS, &languages),
                descriptions,
                needs,
            };
            modules::make(tx, input).await?
        }
        (UPDATE_MODULE, Site::Module { .. }) => {
            let Some(module) = module_at(tx, site).await? else {
                return Ok(None);
            };
            modules::enter(tx).await?;
            // One that is not asked for any more stays, until it is given up on the screen.
            let asked = |needed: &String| values.contains_key(&format!("needs.{needed}"));
            needs.extend(module.needs.iter().filter(|one| !asked(one)).cloned());
            let input = ModuleUpdate {
                labels: texts(values, LABELS, &Language::ALL),
                descriptions,
                needs,
            };
            modules::change(tx, &module.key, input).await?
        }
        _ => return Ok(None),
    };
    Ok(Some(module.id))
}

/// Those given for a name, in each of these languages.
fn texts(values: &Map<String, Value>, name: &str, languages: &[Language]) -> Labels {
    let texts = languages.iter().filter_map(|language| {
        let text = values.get(&format!("{name}.{}", language.code()))?;
        Some((*language, text.as_str()?.to_owned()))
    });
    texts.collect()
}

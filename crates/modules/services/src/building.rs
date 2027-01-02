//! The contracts and the services of « Modules », as a program adds, opens, changes and tries
//! them: with the same checks as the screen.
//!
//! What a program adds waits for a person: nobody but them approves the sites that it leads
//! to, or has the keys. No action here does either, nor says that one exists.

use std::collections::HashMap;

use crm_kernel::building::{Ahead, Built, Came, Form, Parts, Site, Wrong};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{Detail, Element, Section};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterKind};
use crm_kernel::services::{self, ServiceFailure};
use crm_kernel::uses::{self, Usage};
use crm_kernel::views::{Column, Kind as Told, Line, Lines, Table};
use crm_kernel::{Context, Db, Error, Reason as Common, Result, TenantTx};
use crm_openapi::calls;
use crm_openapi::reading::{self, File};
use crm_openapi::{Calls, ChangeKind};
use crm_schemas::{
    CREATE_MODULES, GENERAL, WRITE, check_confirmed, confirmed, module_lock, naming, together,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::contracts::{self, ContractAction, Input as NewContract, Origin, Stored, Update};
use crate::model::{
    Definition, Effect, Input, InputType, Service, ServiceAction, ServiceInput, ServiceTrial,
    ServiceTry, ServiceType, name_of,
};
use crate::native::RECORD;
use crate::rust::{self, RUST_SERVICES, RustService};
use crate::words::*;
use crate::{CONTRACTS, Reason, SERVICES, call, categories, records, store};

pub(crate) type Given = Map<String, Value>;

const ADD_A_CONTRACT: &str = "add_contract";
const ADD_A_SERVICE: &str = "add_service";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const FIND: &str = "find_methods";
const READ: &str = "read_method";
pub(crate) const TRY: &str = "try";
const REMOVE: &str = "remove_input";

const KEY: &str = "key";
/// What was worked out with no transaction open. No parameter has this name.
const READY: &str = "ready";

/// As many methods as an answer tells at once.
const MAX_FOUND: usize = 50;

const TYPES: [(&str, Names); 4] = [
    ("text", TEXT),
    ("number", NUMBER),
    ("boolean", BOOLEAN),
    ("date", DATE),
];
const EFFECTS: [(&str, Names); 2] = [("reads", READS), ("changes", CHANGES)];

/// What an action here is about.
enum Of {
    Contract(Stored),
    Service(Service),
    Rust(Box<RustService>),
}

/// Nothing for what is neither, nor for what is archived with its module.
async fn own(tx: &mut TenantTx, site: &Site) -> Result<Option<Of>> {
    let Site::Element(element) = site else {
        return Ok(None);
    };
    of(tx, element).await
}

async fn of(tx: &mut TenantTx, element: &Element) -> Result<Option<Of>> {
    if element.archived_at.is_some() {
        return Ok(None);
    }
    Ok(match element.table {
        Some(CONTRACTS) => Some(Of::Contract(contracts::find(tx, element.id).await?)),
        Some(SERVICES) => Some(Of::Service(store::get(tx, element.id).await?)),
        Some(RUST_SERVICES) => Some(Of::Rust(Box::new(rust::store::get(tx, element.id).await?))),
        _ => None,
    })
}

fn told_off(off: Option<&Error>) -> Option<Error> {
    off.map(|off| Error::conflict(off.told()))
}

pub(crate) fn used(used_by: Vec<Usage>) -> Option<Error> {
    (!used_by.is_empty()).then(|| Error::conflict(Common::SettingUsed { used_by }))
}

pub async fn deeds(tx: &mut TenantTx, site: &Site) -> Result<Vec<Deed>> {
    let lock = module_lock(tx).await?;
    let is_allowed = tx.context().allows(CREATE_MODULES);
    let deed = |key: &str, names: Labels, off: Option<&Error>| Deed {
        is_allowed,
        off: told_off(off),
        ..Deed::new(key, names, None)
    };
    if let Site::Module { id, .. } = site {
        let modules = crm_schemas::every_module(tx).await?;
        let is_open = (modules.iter()).any(|one| one.id == *id && one.archived_at.is_none());
        let all = [
            deed(ADD_A_CONTRACT, ADD_CONTRACT.into(), lock.as_ref()),
            deed(ADD_A_SERVICE, ADD_SERVICE.into(), lock.as_ref()),
        ];
        let in_rust = rust::building::of_module(|key, names| deed(key, names, lock.as_ref()));
        let all = all.into_iter().chain(in_rust);
        return Ok(all.filter(|_| is_open).collect());
    }
    let look = |key: &str, names: Names| Deed::new(key, names, None);
    Ok(match own(tx, site).await? {
        None => Vec::new(),
        Some(Of::Contract(one)) => {
            let used = used(uses::of(tx, contracts::setting(&one.module, &one.key)).await?);
            let change = ContractAction::Change.told(None).names.into();
            let delete = ContractAction::Delete.told(None).names.into();
            vec![
                look(FIND, FIND_METHODS),
                look(READ, READ_METHOD),
                deed(UPDATE, change, lock.as_ref()),
                deed(DELETE, delete, lock.as_ref().or(used.as_ref())),
            ]
        }
        Some(Of::Rust(one)) => {
            let with_lock = |key: &str, names: Labels, off: Option<&Error>| {
                deed(key, names, lock.as_ref().or(off))
            };
            rust::building::deeds(tx, &one, with_lock).await?
        }
        Some(Of::Service(one)) => {
            let used = used(uses::of(tx, store::setting(&one.module, &one.key)).await?);
            let named = |action: ServiceAction| action.told(None).names.into();
            // Where a copy is changed, whoever makes modules tries them. In a production, an
            // administrator: never a program.
            let copy = services::approved_sites_in(tx, one.id).await?.copy;
            let only_copy = (!copy).then(|| Error::conflict(Common::OnlyInCopy));
            let mut all = vec![
                deed(UPDATE, named(ServiceAction::Change), lock.as_ref()),
                deed(TRY, named(ServiceAction::Try), only_copy.as_ref()),
            ];
            if !one.definition.inputs.is_empty() {
                all.push(deed(REMOVE, REMOVE_INPUT.into(), lock.as_ref()));
            }
            let off = lock.as_ref().or(used.as_ref());
            all.push(deed(DELETE, named(ServiceAction::Delete), off));
            all
        }
    })
}

pub(crate) fn text<'a>(given: &'a Given, name: &str) -> Option<&'a str> {
    let text = given.get(name)?.as_str()?.trim();
    (!text.is_empty()).then_some(text)
}

pub(crate) fn owned(given: &Given, name: &str) -> Option<String> {
    text(given, name).map(str::to_owned)
}

fn lines_of(given: &Given, name: &str) -> Vec<Given> {
    let lines = given.get(name).and_then(Value::as_array);
    let lines = lines.into_iter().flatten().filter_map(Value::as_object);
    lines.cloned().collect()
}

fn choices(all: &[(&str, Names)]) -> Vec<ParameterChoice> {
    let all = all.iter();
    all.map(|(key, names)| ParameterChoice::new(*key, *names))
        .collect()
}

pub(crate) fn asked(
    key: impl Into<String>,
    names: impl Into<Labels>,
    kind: ParameterKind,
) -> Parameter {
    Parameter::new(key, names, GENERAL, kind)
}

pub(crate) fn form_of(parameters: Vec<Parameter>, start: Given, version: Option<String>) -> Form {
    Form {
        groups: crm_schemas::asked_groups(&parameters),
        parameters,
        start,
        version,
        ..Form::default()
    }
}

// ---- Contracts

async fn for_contract(tx: &mut TenantTx, stored: Option<&Stored>) -> Result<Vec<Parameter>> {
    let categories = categories::rows(tx).await?.into_iter();
    let categories = categories.map(|one| ParameterChoice::new(one.key, one.labels));
    let mut all = vec![
        asked("name", NAME, ParameterKind::Text).required(),
        asked("category", CATEGORY, ParameterKind::Choice).choices(categories.collect()),
    ];
    match stored {
        None => all.push(asked("url", ADDRESS, ParameterKind::Text).help(ADDRESS_HELP)),
        Some(_) => all.push(asked("again", AGAIN, ParameterKind::YesNo).help(AGAIN_HELP)),
    }
    all.push(asked("file", FILE, ParameterKind::Code));
    all.push(asked("site", SITE, ParameterKind::Text).help(SITE_HELP));
    Ok(all)
}

/// A contract that was read, with no transaction open, and that is ready to be saved.
#[derive(Serialize, Deserialize)]
struct ContractRead {
    name: String,
    site: String,
    url: Option<String>,
    /// None: those that it has stay.
    files: Option<Vec<File>>,
    /// See [`contracts::save`].
    leads_away: bool,
    /// Sites that a person still has to approve.
    waits: Vec<String>,
    added: Vec<String>,
    changed: Vec<String>,
    removed: Vec<String>,
}

/// The one that is called, among those that the contract names.
fn site_among(sites: &[String], given: Option<&str>) -> Result<String> {
    match (given, sites) {
        (Some(site), _) if sites.iter().any(|one| one == site) => Ok(site.to_owned()),
        (None, [one]) => Ok(one.clone()),
        _ => {
            let sites = sites.to_vec();
            Err(Error::invalid(Reason::SiteToChoose { sites }).on("site"))
        }
    }
}

fn methods_of(calls: &Calls) -> Vec<String> {
    calls.methods.iter().map(|one| one.key.clone()).collect()
}

/// Reads one that is not there yet.
async fn read_new(asked: &Ahead<'_>) -> Result<ContractRead> {
    let (values, caller) = (asked.values, asked.caller);
    let origin = match (text(values, "url"), values.get("file")) {
        (None, Some(Value::String(text))) => Origin::Text(text.clone()),
        (Some(url), _) => Origin::Url(url.to_owned()),
        (None, _) => return Err(Error::invalid(Common::Required).on("url")),
    };
    let (url, files, calls) = contracts::fetched(asked.ctx, caller, origin).await?;
    let site = site_among(&calls.sites, text(values, "site"))?;
    let name = owned(values, "name").unwrap_or_default();
    let (name, files) = contracts::checked(caller, name, &site, files).await?;
    Ok(ContractRead {
        name,
        waits: contracts::origins(&calls, &site),
        site,
        url,
        files: Some(files),
        leads_away: false,
        added: methods_of(&calls),
        changed: Vec::new(),
        removed: Vec::new(),
    })
}

/// Reads one again if the program asks for it, and where it leads from then on.
async fn read_changed(asked: &Ahead<'_>, id: Uuid, stored: Stored) -> Result<ContractRead> {
    let (values, caller) = (asked.values, asked.caller);
    let again = values.get("again") == Some(&json!(true));
    let origin = match (values.get("file"), &stored.url) {
        (Some(Value::String(text)), _) => Some(Origin::Text(text.clone())),
        (_, Some(url)) if again => Some(Origin::Url(url.clone())),
        // Nobody knows where it is.
        _ if again => return Err(Error::invalid(Common::Required).on("file")),
        _ => None,
    };
    let (_, before) = reading::again::<Calls>(stored.files.0.clone()).await?;
    let is_new = origin.is_some();
    let (files, now) = match origin {
        Some(origin) => {
            let (_, files, now) = contracts::fetched(asked.ctx, caller, origin).await?;
            (files, now)
        }
        None => (stored.files.0, before.clone()),
    };
    let wanted = text(values, "site");
    // It may not name its former site any more.
    let moved = is_new && wanted == Some(stored.site.as_str());
    let wanted = wanted.filter(|site| !moved || now.sites.iter().any(|one| one == site));
    let site = site_among(&now.sites, wanted)?;
    let name = owned(values, "name").unwrap_or_default();
    let (name, files) = contracts::checked(caller, name, &site, files).await?;
    let (was, origins) = (
        contracts::origins(&before, &stored.site),
        contracts::origins(&now, &site),
    );
    let leads_away = origins.iter().any(|one| !was.contains(one));
    let mut waits = Vec::new();
    if leads_away || stored.program.is_some() {
        let approved = services::approved_sites(asked.db, asked.ctx, Some(id)).await?;
        waits = contracts::waiting(&approved, id, &origins);
    }
    let changes = before.changes(&now);
    let those = |what: ChangeKind| -> Vec<String> {
        let those = changes.iter().filter(|one| one.what == what);
        those.map(|one| one.method.clone()).collect()
    };
    Ok(ContractRead {
        name,
        site,
        url: None,
        files: is_new.then_some(files),
        leads_away,
        waits,
        added: those(ChangeKind::New),
        changed: those(ChangeKind::Changed),
        removed: those(ChangeKind::Gone),
    })
}

/// Names of a module, whatever it is called elsewhere.
async fn module_named(tx: &mut TenantTx, key: &str) -> Result<Labels> {
    let all = crm_schemas::every_module(tx).await?;
    let found = all.into_iter().find(|one| one.key == key);
    Ok(found.map_or_else(|| Labels::in_every_language(key), |one| one.labels))
}

/// A sentence that says where a person does something.
fn placed(sentence: Names, module: &Labels, name: &Labels, sites: &[String]) -> Labels {
    Labels::in_each(|language| {
        let of = |labels: &Labels| {
            let own = labels.get(language).filter(|name| !name.is_empty());
            let any = || labels.iter().next().map(|(_, name)| name);
            own.or_else(any).unwrap_or_default().to_owned()
        };
        sentence
            .get(language)
            .replace("{site}", &sites.join(", "))
            .replace("{module}", &of(module))
            .replace("{name}", &of(name))
    })
}

async fn save_contract(
    tx: &mut TenantTx,
    (module, before): (&str, Option<&Stored>),
    values: &Given,
) -> Result<Built> {
    let read: ContractRead = ready(values)?;
    let category = owned(values, "category");
    let mut notes = Vec::new();
    let mut parts = Parts {
        added: read.added,
        changed: read.changed,
        kept: Vec::new(),
        removed: read.removed,
    };
    let id = match before {
        None => {
            let input = NewContract {
                module: module.to_owned(),
                name: read.name.clone(),
                category,
                url: read.url,
                site: read.site,
                files: read.files.unwrap_or_default(),
            };
            contracts::insert(tx, input).await?
        }
        Some(stored) => {
            let contract = name_of(&stored.module, &stored.key);
            let lost = store::calling(tx, &contract).await?.into_iter();
            let lost = lost.filter(|one| parts.removed.contains(&one.definition.method));
            let lost: Vec<_> = lost.map(|one| one.labels).collect();
            if !lost.is_empty() {
                notes.push(naming(LOST, &lost));
            }
            let input = Update {
                name: read.name.clone(),
                category,
                site: read.site,
                files: read.files,
                version: contracts::version(tx, stored.id).await?,
            };
            contracts::save(tx, stored.id, input, read.leads_away).await?;
            stored.id
        }
    };
    if !read.waits.is_empty() {
        let module = module_named(tx, module).await?;
        let name = Labels::in_every_language(&read.name);
        notes.push(placed(FIRST_APPROVED, &module, &name, &read.waits));
    }
    parts.added.sort();
    Ok(Built::Done {
        id,
        parts: Some(parts),
        note: (!notes.is_empty()).then(|| together(&notes)),
    })
}

pub(crate) fn table(columns: Vec<Column>, lines: Vec<Line>) -> Table {
    let total = i64::try_from(lines.len()).unwrap_or(i64::MAX);
    Table {
        object: None,
        columns,
        lines: Lines { lines, total },
    }
}

pub(crate) fn line(id: Option<Uuid>, values: Value) -> Line {
    let values = match values {
        Value::Object(values) => values,
        _ => Given::new(),
    };
    Line { id, values }
}

fn method_columns() -> Vec<Column> {
    vec![
        Column::new("method", METHOD, Told::Text),
        Column::new("summary", SUMMARY, Told::Text),
        Column::new("deprecated", DEPRECATED, Told::Boolean),
    ]
}

/// Those with all these words, or all of them without any.
async fn methods(files: Vec<File>, words: &str) -> Result<Vec<Line>> {
    let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    let calls = contracts::told(files, calls::names).await?;
    let found = calls.methods.into_iter().filter_map(|method| {
        let summary = method.summary.or(method.documentation);
        let said = format!("{} {}", method.key, summary.as_deref().unwrap_or_default());
        let said = said.to_lowercase();
        words.iter().all(|word| said.contains(word)).then(|| {
            line(
                None,
                json!({
                    "method": method.key,
                    "summary": summary,
                    "deprecated": method.deprecated,
                }),
            )
        })
    });
    Ok(found.collect())
}

async fn look(id: Uuid, stored: Stored, key: &str, values: &Given) -> Result<Built> {
    let shown = if key == FIND {
        let words = text(values, "search").unwrap_or_default();
        let mut found = table(method_columns(), methods(stored.files.0, words).await?);
        // How many there are is told.
        found.lines.lines.truncate(MAX_FOUND);
        found
    } else {
        let method = owned(values, "method").unwrap_or_default();
        let view = contracts::exchange(stored, method).await?;
        let unknown = || Error::invalid(Reason::ExternalMethodUnknown).on("method");
        let view = view.ok_or_else(unknown)?;
        table(
            vec![
                Column::new("exchange", EXPECTS, Told::Raw),
                Column::new("models", MODELS, Told::Raw),
            ],
            vec![line(
                None,
                json!({ "exchange": view.method, "models": view.models }),
            )],
        )
    };
    Ok(Built::Tried {
        id,
        shown: Some(shown),
        note: None,
    })
}

// ---- Services

/// A service as it is, or as a new one starts.
#[derive(Clone)]
struct Draft {
    /// None for a new one.
    id: Option<Uuid>,
    module: String,
    key: String,
    labels: Labels,
    definition: Definition,
}

impl Draft {
    fn new(module: &str, given: &Given) -> Self {
        Self {
            id: None,
            module: module.to_owned(),
            key: text(given, "labels.en")
                .map(crm_schemas::object_key)
                .unwrap_or_default(),
            labels: Labels::default(),
            definition: Definition {
                service_type: ServiceType::OpenApi,
                effect: Effect::Reads,
                contract: String::new(),
                method: String::new(),
                object: None,
                inputs: Vec::new(),
                parameters: String::new(),
                body: String::new(),
                keep: String::new(),
                reads: Vec::new(),
                gives: Vec::new(),
            },
        }
    }

    fn of(service: &Service) -> Self {
        Self {
            id: Some(service.id),
            module: service.module.clone(),
            key: service.key.clone(),
            labels: service.labels.clone(),
            definition: service.definition.0.clone(),
        }
    }

    fn start(&self) -> Given {
        let mut start: Given = crm_schemas::labels_told(&self.labels).collect();
        if !self.key.is_empty() {
            start.insert(KEY.to_owned(), json!(self.key));
        }
        if self.id.is_none() {
            return start;
        }
        let one = &self.definition;
        let inputs = one.inputs.iter().map(|input| {
            let mut line: Given = crm_schemas::labels_told(&input.labels).collect();
            line.insert(KEY.to_owned(), json!(input.key));
            line.insert("type".to_owned(), json!(input.input_type));
            line.insert("required".to_owned(), json!(input.required));
            line.insert("norm".to_owned(), json!(input.norm));
            Value::Object(line)
        });
        let told = [
            ("contract", json!(one.contract)),
            ("method", json!(one.method)),
            ("effect", json!(one.effect)),
            ("object", json!(one.object)),
            ("inputs", inputs.collect()),
            ("parameters", json!(one.parameters)),
            ("body", json!(one.body)),
            ("keep", json!(one.keep)),
        ];
        // What is empty was never given.
        let told = told.into_iter().filter(|(_, value)| match value {
            Value::Null => false,
            Value::String(text) => !text.is_empty(),
            _ => true,
        });
        start.extend(told.map(|(key, value)| (key.to_owned(), value)));
        start
    }

    /// With what the program gives. Each line of the inputs, by its key, and everything wrong.
    fn with(mut self, values: &Given) -> (Self, Vec<String>, Vec<Wrong>) {
        let mut labels: Given = crm_schemas::labels_told(&self.labels).collect();
        labels.extend(values.clone());
        self.labels = crm_schemas::given_texts(&labels, "labels", &Language::ALL);
        let one = &mut self.definition;
        let set = |to: &mut String, key: &str| match values.get(key) {
            Some(Value::String(text)) => to.clone_from(text),
            Some(Value::Null) => to.clear(),
            _ => {}
        };
        set(&mut one.contract, "contract");
        set(&mut one.method, "method");
        set(&mut one.parameters, "parameters");
        set(&mut one.body, "body");
        set(&mut one.keep, "keep");
        if let Some(object) = values.get("object") {
            one.object = object.as_str().map(str::to_owned);
        }
        let effect = values.get("effect").cloned();
        if let Some(effect) = effect.and_then(|one| serde_json::from_value(one).ok()) {
            one.effect = effect;
        }
        let (lines, wrong) = merged(&mut one.inputs, &lines_of(values, "inputs"));
        (self, lines, wrong)
    }
}

/// Puts the lines that are given in what the service asks for. One without a key is new.
fn merged(all: &mut Vec<Input>, lines: &[Given]) -> (Vec<String>, Vec<Wrong>) {
    let mut wrong = Vec::new();
    let at = |at: usize, rest: &str, error| Wrong {
        field: format!("inputs[{at}].{rest}"),
        error,
    };
    let named = lines.iter().filter_map(|line| owned(line, KEY));
    let mut taken: Vec<String> = named.collect();
    taken.extend(all.iter().map(|one| one.key.clone()));
    let mut keys: Vec<String> = Vec::new();
    for (rank, line) in lines.iter().enumerate() {
        let key = match (owned(line, KEY), text(line, "labels.en")) {
            (Some(key), _) => key,
            (None, Some(name)) => {
                let base = crm_schemas::object_key(name);
                let others = (2..).map(|n| format!("{base}_{n}"));
                let mut free = std::iter::once(base.clone()).chain(others);
                let key = free.find(|key| !taken.contains(key)).unwrap_or(base);
                taken.push(key.clone());
                key
            }
            (None, None) => {
                wrong.push(at(rank, "labels.en", Error::invalid(Common::Required)));
                keys.push(String::new());
                continue;
            }
        };
        if keys.contains(&key) {
            let error = Error::invalid(Reason::PartKeyTwice { key: key.clone() });
            wrong.push(at(rank, KEY, error));
        }
        keys.push(key.clone());
        let known = all.iter().position(|one| one.key == key);
        let known = known.unwrap_or_else(|| {
            all.push(Input {
                key,
                labels: Labels::default(),
                input_type: InputType::Text,
                required: false,
                norm: None,
            });
            all.len() - 1
        });
        let one = &mut all[known];
        let mut labels: Given = crm_schemas::labels_told(&one.labels).collect();
        labels.extend(line.clone());
        one.labels = crm_schemas::given_texts(&labels, "labels", &Language::ALL);
        let kind = line.get("type").cloned();
        if let Some(kind) = kind.and_then(|kind| serde_json::from_value(kind).ok()) {
            one.input_type = kind;
        }
        if let Some(Value::Bool(required)) = line.get("required") {
            one.required = *required;
        }
        if line.contains_key("norm") {
            one.norm = owned(line, "norm");
        }
    }
    (keys, wrong)
}

/// A refusal where the program gave what is refused.
fn told_at(error: Error, inputs: &[Input], lines: &[String]) -> Error {
    let Some(field) = error.field().map(str::to_owned) else {
        return error;
    };
    if field == KEY {
        // It comes from there.
        return error.on("labels.en");
    }
    let Some(field) = field.strip_prefix("definition.") else {
        return error;
    };
    let input = field.strip_prefix("inputs[");
    let input = input.and_then(|rest| rest.split_once("]."));
    let Some((rank, rest)) = input else {
        return error.on(field);
    };
    let key = rank.parse().ok().and_then(|rank: usize| inputs.get(rank));
    let line = key.and_then(|one| lines.iter().position(|line| *line == one.key));
    match line {
        Some(line) => error.on(format!("inputs[{line}].{rest}")),
        None => error.on(field),
    }
}

async fn for_service(tx: &mut TenantTx, draft: &Draft) -> Result<Vec<Parameter>> {
    let languages = culture::languages(tx).await?;
    let is_new = draft.id.is_none();
    let needs = crm_schemas::needs_of(tx, &draft.module).await?;
    let near = |name: &str| records::is_near(&draft.module, &needs, name);
    let contracts = contracts::choices(tx).await?.into_iter();
    let contracts = contracts.filter(|(name, _)| near(name));
    let contracts = contracts
        .map(|(name, label)| ParameterChoice::new(name, Labels::in_every_language(&label)));
    let all_records = tx.records().await?;
    let ctx = tx.context();
    let objects = all_records.iter().filter(|one| {
        near(one.object.name)
            && (ctx.allows(one.table.read)
                || draft.definition.object.as_deref() == Some(one.object.name))
    });
    let objects = objects.map(|one| ParameterChoice::new(one.object.name, one.table.names));
    let mut columns = vec![asked(KEY, KEY_NAMES, ParameterKind::Text).help(KEY_HELP)];
    let names = crm_schemas::asked_names(&languages, true).into_iter();
    // None is required of one that is known.
    columns.extend(names.map(|one| Parameter {
        required: false,
        ..one
    }));
    columns.push(asked("type", TYPE, ParameterKind::Choice).choices(choices(&TYPES)));
    columns.push(asked("required", REQUIRED, ParameterKind::YesNo));
    columns.push(asked("norm", NORM, ParameterKind::Text).help(NORM_HELP));

    let mut all = crm_schemas::asked_names(&languages, is_new);
    all.push(crm_schemas::asked_key(is_new));
    all.extend([
        asked("contract", CONTRACT_NAMES, ParameterKind::Choice)
            .required()
            .choices(contracts.collect()),
        asked("method", METHOD, ParameterKind::Text)
            .required()
            .help(METHOD_HELP),
        asked("effect", EFFECT, ParameterKind::Choice)
            .required()
            .choices(choices(&EFFECTS)),
        asked("object", OBJECT, ParameterKind::Choice).choices(objects.collect()),
        asked("inputs", INPUTS, ParameterKind::Lines)
            .columns(columns)
            .help(INPUTS_HELP),
        asked("parameters", PARAMETERS, ParameterKind::Code).help(PARAMETERS_HELP),
        asked("body", BODY, ParameterKind::Code).help(BODY_HELP),
        asked("keep", KEEP, ParameterKind::Code).help(KEEP_HELP),
    ]);
    Ok(all)
}

/// What the person has to agree with: what uses it works otherwise afterwards.
async fn concerned(tx: &mut TenantTx, draft: &Draft, after: &Definition) -> Result<Vec<Labels>> {
    // What is worked out of the scripts is not known yet.
    let bare = |one: &Definition| Definition {
        reads: Vec::new(),
        gives: Vec::new(),
        ..one.clone()
    };
    if draft.id.is_none() || bare(&draft.definition) == bare(after) {
        return Ok(Vec::new());
    }
    let used_by = uses::of(tx, store::setting(&draft.module, &draft.key)).await?;
    let names: Vec<_> = used_by.into_iter().map(|one| one.labels).collect();
    Ok((!names.is_empty())
        .then(|| naming(CONCERNED, &names))
        .into_iter()
        .collect())
}

fn without(mut definition: Definition, key: Option<&str>) -> Definition {
    definition
        .inputs
        .retain(|one| Some(one.key.as_str()) != key);
    definition
}

/// The same checks as for the screen, with no transaction open.
async fn check_service(asked: &Ahead<'_>, draft: Draft) -> Result<Came> {
    let (draft, lines, wrong) = match asked.key {
        REMOVE => (
            Draft {
                definition: without(draft.definition.clone(), text(asked.values, "input")),
                ..draft
            },
            Vec::new(),
            Vec::new(),
        ),
        _ => draft.with(asked.values),
    };
    if !wrong.is_empty() {
        return Ok(Came::Over(Built::Wrong(wrong)));
    }
    let mut tx = asked.db.begin(asked.ctx, WRITE).await?;
    let language = store::language(&mut tx).await?;
    drop(tx);
    let inputs = draft.definition.inputs.clone();
    let input = ServiceInput {
        module: draft.module,
        key: draft.key,
        labels: draft.labels,
        definition: draft.definition,
        // Asked beside, in the words of the action.
        confirmed: true,
    };
    let checked = store::checked(asked.db, asked.ctx, asked.caller, language, input).await;
    let checked = checked.map_err(|error| told_at(error, &inputs, &lines))?;
    came(&checked)
}

async fn save_service(
    tx: &mut TenantTx,
    tables: &'static [crm_schemas::Table],
    draft: Draft,
    values: &Given,
) -> Result<Built> {
    let input: ServiceInput = ready(values)?;
    let mut parts = Parts::default();
    for one in &input.definition.inputs {
        let was = draft
            .definition
            .inputs
            .iter()
            .find(|was| was.key == one.key);
        let list = match was {
            None => &mut parts.added,
            Some(was) if was == one => &mut parts.kept,
            Some(_) => &mut parts.changed,
        };
        list.push(one.key.clone());
    }
    let now = &input.definition.inputs;
    let gone = draft.definition.inputs.iter();
    let gone = gone.filter(|was| now.iter().all(|one| one.key != was.key));
    parts.removed = gone.map(|one| one.key.clone()).collect();
    let consequences = concerned(tx, &draft, &input.definition).await?;
    if let Some(wrong) = check_confirmed(&consequences, values) {
        return Ok(wrong);
    }
    let inputs = now.clone();
    let saved = match draft.id {
        None => store::create(tx, input).await,
        Some(id) => {
            let known = store::version(tx, id).await?;
            store::update(tx, tables, id, &known, input).await
        }
    };
    let saved = saved.map_err(|error| told_at(error, &inputs, &[]))?;
    Ok(Built::Done {
        id: saved.id,
        parts: Some(parts),
        note: note_of(tx, &saved).await?,
    })
}

/// That a person still has to approve its site.
async fn note_of(tx: &mut TenantTx, service: &Service) -> Result<Option<Labels>> {
    let Some(stored) = contracts::named(tx, &service.definition.contract).await? else {
        return Ok(None);
    };
    if stored.program.is_none() {
        return Ok(None);
    }
    let id = stored.id;
    let approved = services::approved_sites_in(tx, id).await?;
    let module = module_named(tx, &stored.module).await?;
    let name = Labels::in_every_language(&stored.name);
    let origins = contracts::origins_of(stored.files.0, stored.site).await?;
    let waits = contracts::waiting(&approved, id, &origins);
    Ok((!waits.is_empty()).then(|| placed(FIRST_APPROVED, &module, &name, &waits)))
}

fn for_try(service: &Service) -> Vec<Parameter> {
    let record = service.definition.object.iter().map(|_| {
        asked(
            format!("inputs.{RECORD}"),
            RECORD_NAMES,
            ParameterKind::Text,
        )
        .required()
        .help(RECORD_HELP)
    });
    let inputs = service.definition.inputs.iter().map(|one| {
        let kind = match one.input_type {
            InputType::Text => ParameterKind::Text,
            InputType::Number => ParameterKind::Number,
            InputType::Boolean => ParameterKind::YesNo,
            InputType::Date => ParameterKind::Date,
        };
        let asked = asked(format!("inputs.{}", one.key), one.labels.clone(), kind);
        match one.required {
            true => asked.required(),
            false => asked,
        }
    });
    record.chain(inputs).collect()
}

/// Calls it, as far as a program can: see [`call::tried`].
async fn try_service(asked: &Ahead<'_>, service: Service) -> Result<Came> {
    let (db, ctx) = (asked.db, asked.ctx);
    store::may_set(ctx, services::accesses(db, ctx).await?.copy)?;
    let given = asked.values.iter();
    let given = given.filter_map(|(key, value)| {
        let key = key.strip_prefix("inputs.")?;
        Some((key.to_owned(), value.clone()))
    });
    let tried = ServiceTry {
        inputs: Some(given.collect()),
        call: true,
        answer: None,
    };
    let trial = call::tried(db, asked.caller, ctx, &service, tried).await?;
    let note = said_of(db, ctx, &service, &trial).await?;
    let problem = trial.trouble.as_ref().or(trial.unread.as_ref());
    let values = json!({
        "request": trial.request,
        "answer": trial.answer,
        "kept": trial.results,
        "problem": problem,
    });
    let columns = vec![
        Column::new("request", SENT, Told::Raw),
        Column::new("answer", ANSWER, Told::Raw),
        Column::new("kept", KEPT, Told::Raw),
        Column::new("problem", PROBLEM, Told::Raw),
    ];
    Ok(Came::Over(Built::Tried {
        id: service.id,
        shown: Some(table(columns, vec![line(None, values)])),
        note,
    }))
}

/// What a person has to do before it can be called, and where.
async fn said_of(
    db: &Db,
    ctx: &Context,
    service: &Service,
    trial: &ServiceTrial,
) -> Result<Option<Labels>> {
    let mut tx = db.begin(ctx, WRITE).await?;
    Ok(match trial.trouble.as_ref().map(|one| &one.failure) {
        Some(ServiceFailure::ServiceSiteToApprove { site, contract }) => {
            let stored = contracts::find(&mut tx, *contract).await?;
            let module = module_named(&mut tx, &stored.module).await?;
            let name = Labels::in_every_language(&stored.name);
            let site = std::slice::from_ref(site);
            Some(placed(NOT_APPROVED, &module, &name, site))
        }
        Some(ServiceFailure::ServiceKeyMissing) => {
            let module = module_named(&mut tx, &service.module).await?;
            Some(placed(NO_KEY, &module, &service.labels, &[]))
        }
        None if trial.example => Some(STAYS.into()),
        _ => None,
    })
}

// ---- Both

pub(crate) fn came<T: Serialize>(ready: &T) -> Result<Came> {
    let ready = (READY.to_owned(), serde_json::to_value(ready)?);
    Ok(Came::Ready(Given::from_iter([ready])))
}

pub(crate) fn ready<T: serde::de::DeserializeOwned>(values: &Given) -> Result<T> {
    let ready = values.get(READY).cloned().unwrap_or_default();
    Ok(serde_json::from_value(ready)?)
}

pub async fn form(
    tx: &mut TenantTx,
    site: &Site,
    (key, given): (&str, &Given),
) -> Result<Option<Form>> {
    let ahead = |form: Form| {
        Some(Form {
            ahead: true,
            ..form
        })
    };
    if let Site::Module { key: module, .. } = site {
        return Ok(match key {
            ADD_A_CONTRACT => ahead(form_of(for_contract(tx, None).await?, Given::new(), None)),
            ADD_A_SERVICE => {
                let draft = Draft::new(module, given);
                let parameters = for_service(tx, &draft).await?;
                ahead(form_of(parameters, draft.start(), None))
            }
            _ => rust::building::form_for_module(tx, key).await?,
        });
    }
    let Some(own) = own(tx, site).await? else {
        return Ok(None);
    };
    if let Of::Rust(one) = own {
        return rust::building::form(tx, &one, key).await;
    }
    let for_good = || confirmed(&[FOR_GOOD.into()]).into_iter().collect();
    Ok(match (own, key) {
        (Of::Contract(stored), UPDATE) => {
            let parameters = for_contract(tx, Some(&stored)).await?;
            let version = contracts::version(tx, stored.id).await?;
            let mut start = Given::new();
            start.insert("name".to_owned(), json!(stored.name));
            start.insert("site".to_owned(), json!(stored.site));
            if let Some(category) = stored.category {
                start.insert("category".to_owned(), json!(category));
            }
            ahead(form_of(parameters, start, Some(version)))
        }
        (Of::Contract(stored), DELETE) => {
            let version = contracts::version(tx, stored.id).await?;
            Some(form_of(for_good(), Given::new(), Some(version)))
        }
        (Of::Contract(_), FIND) => {
            let search = asked("search", SEARCH, ParameterKind::Text).help(SEARCH_HELP);
            Some(form_of(vec![search], Given::new(), None))
        }
        (Of::Contract(_), READ) => {
            let method = asked("method", METHOD, ParameterKind::Text);
            let method = method.required().help(METHOD_HELP);
            Some(form_of(vec![method], Given::new(), None))
        }
        (Of::Service(service), UPDATE) => {
            let draft = Draft::of(&service);
            let mut parameters = for_service(tx, &draft).await?;
            let (after, ..) = draft.clone().with(given);
            let agreed = concerned(tx, &draft, &after.definition).await?;
            parameters.extend(confirmed(&agreed));
            let version = store::version(tx, service.id).await?;
            ahead(form_of(parameters, draft.start(), Some(version)))
        }
        (Of::Service(service), REMOVE) => {
            let inputs = service.definition.inputs.iter();
            let inputs = inputs.map(|one| ParameterChoice::new(&one.key, one.labels.clone()));
            let input = asked("input", INPUT, ParameterKind::Choice);
            let mut parameters = vec![input.required().choices(inputs.collect())];
            let draft = Draft::of(&service);
            let after = without(draft.definition.clone(), text(given, "input"));
            parameters.extend(confirmed(&concerned(tx, &draft, &after).await?));
            let version = store::version(tx, service.id).await?;
            ahead(form_of(parameters, Given::new(), Some(version)))
        }
        (Of::Service(service), DELETE) => {
            let version = store::version(tx, service.id).await?;
            Some(form_of(for_good(), Given::new(), Some(version)))
        }
        (Of::Service(service), TRY) => ahead(form_of(for_try(&service), Given::new(), None)),
        _ => None,
    })
}

/// What is asked before, whatever is changed.
pub async fn confirmation(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Labels>> {
    let is_it = key == DELETE && own(tx, site).await?.is_some();
    Ok(is_it.then(|| FOR_GOOD.into()))
}

pub async fn ahead(asked: Ahead<'_>) -> Result<Option<Came>> {
    let (key, values) = (asked.key, asked.values);
    if let Site::Module { id, key: module } = asked.site {
        return Ok(match key {
            ADD_A_CONTRACT => Some(came(&read_new(&asked).await?)?),
            ADD_A_SERVICE => Some(check_service(&asked, Draft::new(module, values)).await?),
            _ => rust::building::ahead_for_module(&asked, *id).await?,
        });
    }
    let mut tx = asked.db.begin(asked.ctx, WRITE).await?;
    let own = own(&mut tx, asked.site).await?;
    drop(tx);
    Ok(match (own, key) {
        (Some(Of::Contract(stored)), UPDATE) => {
            let id = stored.id;
            Some(came(&read_changed(&asked, id, stored).await?)?)
        }
        (Some(Of::Service(service)), UPDATE | REMOVE) => {
            Some(check_service(&asked, Draft::of(&service)).await?)
        }
        (Some(Of::Service(service)), TRY) => Some(try_service(&asked, service).await?),
        (Some(Of::Rust(one)), _) => rust::building::ahead(&asked, *one).await?,
        _ => None,
    })
}

pub async fn build(
    tx: &mut TenantTx,
    tables: &'static [crm_schemas::Table],
    site: &Site,
    (key, values): (&str, &Given),
) -> Result<Option<Built>> {
    if let Site::Module { key: module, .. } = site {
        return Ok(match key {
            ADD_A_CONTRACT => {
                crm_schemas::enter_module(tx).await?;
                Some(save_contract(tx, (module, None), values).await?)
            }
            ADD_A_SERVICE => {
                crm_schemas::enter_module(tx).await?;
                let draft = Draft::new(module, values);
                Some(save_service(tx, tables, draft, values).await?)
            }
            rust::building::ADD_ONE => {
                crm_schemas::enter_module(tx).await?;
                Some(rust::building::add(tx, module, values).await?)
            }
            _ => None,
        });
    }
    let Some(own) = own(tx, site).await? else {
        return Ok(None);
    };
    if let (Of::Contract(stored), FIND | READ) = (&own, key) {
        let stored = contracts::find(tx, stored.id).await?;
        return look(stored.id, stored, key, values).await.map(Some);
    }
    crm_schemas::enter_module(tx).await?;
    uses::lock(tx).await?;
    if let Of::Rust(one) = own {
        return rust::building::build(tx, *one, (key, values)).await;
    }
    if key == DELETE {
        if let Some(wrong) = check_confirmed(&[FOR_GOOD.into()], values) {
            return Ok(Some(wrong));
        }
        let id = match own {
            Of::Contract(stored) => {
                contracts::remove(tx, stored.id).await?;
                stored.id
            }
            Of::Service(service) => {
                store::delete(tx, service.id).await?;
                service.id
            }
            Of::Rust(one) => one.id,
        };
        return Ok(Some(id.into()));
    }
    Ok(match (own, key) {
        (Of::Contract(stored), UPDATE) => {
            let module = stored.module.clone();
            Some(save_contract(tx, (&module, Some(&stored)), values).await?)
        }
        (Of::Service(service), UPDATE | REMOVE) => {
            Some(save_service(tx, tables, Draft::of(&service), values).await?)
        }
        _ => None,
    })
}

/// What an environment had for one that is deleted.
pub async fn built(db: &Db, ctx: &Context, site: &Site, key: &str) -> Result<()> {
    let Site::Element(element) = site else {
        return Ok(());
    };
    match (element.table, key) {
        (Some(CONTRACTS), DELETE) => services::withdraw_sites(db, ctx, element.id).await,
        (Some(SERVICES), DELETE) => services::forget(db, ctx, &[element.id]).await,
        _ => Ok(()),
    }
}

pub(crate) fn section(key: &str, names: Names, columns: Vec<Column>, lines: Vec<Line>) -> Section {
    Section {
        key: key.to_owned(),
        names: names.into(),
        table: table(columns, lines),
        opens: false,
        on_request: false,
    }
}

pub(crate) fn named(key: &str, all: &[(&str, Names)]) -> Value {
    let names = all.iter().find(|(one, _)| *one == key);
    let labels: Labels = names.map(|(_, names)| (*names).into()).unwrap_or_default();
    json!({ "key": key, "labels": labels })
}

pub(crate) fn users(used_by: Vec<Usage>) -> Section {
    let lines = used_by.into_iter();
    let lines = lines.map(|one| line(Some(one.id), json!({ "name": one.labels })));
    let name = vec![Column::new("name", NAME, Told::Labels)];
    section("used_by", USED_BY, name, lines.collect())
}

/// What one has: the methods of a contract, or the scripts of a service.
pub async fn detail(tx: &mut TenantTx, element: &Element) -> Result<Option<Detail>> {
    Ok(match of(tx, element).await? {
        None => None,
        Some(Of::Contract(stored)) => Some(of_contract(tx, stored).await?),
        Some(Of::Service(service)) => Some(of_service(tx, service).await?),
        Some(Of::Rust(one)) => Some(rust::building::detail(tx, *one).await?),
    })
}

async fn of_contract(tx: &mut TenantTx, stored: Stored) -> Result<Detail> {
    let used_by = uses::of(tx, contracts::setting(&stored.module, &stored.key)).await?;
    let mut waits = Vec::new();
    if stored.program.is_some() {
        let approved = services::approved_sites_in(tx, stored.id).await?;
        let origins = contracts::origins_of(stored.files.0.clone(), stored.site.clone()).await?;
        waits = contracts::waiting(&approved, stored.id, &origins);
    }
    let categories = categories::rows(tx).await?.into_iter();
    let categories: HashMap<_, _> = categories.map(|one| (one.key, one.labels)).collect();
    let category = stored.category.map(|key| {
        let labels = categories.get(&key).cloned().unwrap_or_default();
        json!({ "key": key, "labels": labels })
    });
    let values = json!({
        "site": stored.site,
        "category": category,
        "url": stored.url,
        "read_at": stored.read_at,
        "program": stored.program,
        "to_approve": waits,
    });
    let methods = methods(stored.files.0, "").await?;
    Ok(Detail {
        columns: vec![
            Column::new("site", SITE, Told::Url),
            Column::new("category", CATEGORY, Told::Named),
            Column::new("url", ADDRESS, Told::Url),
            Column::new("read_at", READ_AT, Told::Moment),
            Column::new("program", PROGRAM, Told::Text),
            Column::new("to_approve", TO_APPROVE, Told::Url).many(),
        ],
        values: line(None, values).values,
        sections: vec![
            section("methods", METHODS, method_columns(), methods),
            users(used_by).opening(),
        ],
        ..Detail::default()
    })
}

async fn of_service(tx: &mut TenantTx, service: Service) -> Result<Detail> {
    let used_by = uses::of(tx, store::setting(&service.module, &service.key)).await?;
    let one = service.definition.0;
    let filled = |text: &String| (!text.is_empty()).then(|| text.clone());
    let effect = json!(one.effect);
    let values = json!({
        "contract": one.contract,
        "method": one.method,
        "effect": named(effect.as_str().unwrap_or_default(), &EFFECTS),
        "object": one.object,
        "parameters": filled(&one.parameters),
        "body": filled(&one.body),
        "keep": filled(&one.keep),
    });
    let inputs = one.inputs.into_iter().map(|input| {
        let kind = json!(input.input_type);
        line(
            None,
            json!({
                "name": input.labels,
                "key": input.key,
                "type": named(kind.as_str().unwrap_or_default(), &TYPES),
                "required": input.required,
                "norm": input.norm,
            }),
        )
    });
    let inputs = section(
        "inputs",
        INPUTS,
        vec![
            Column::new("name", NAME, Told::Labels),
            Column::new(KEY, KEY_NAMES, Told::Text),
            Column::new("type", TYPE, Told::Named),
            Column::new("required", REQUIRED, Told::Boolean),
            Column::new("norm", NORM, Told::Text),
        ],
        inputs.collect(),
    );
    Ok(Detail {
        columns: vec![
            Column::new("contract", CONTRACT_NAMES, Told::Text),
            Column::new("method", METHOD, Told::Text),
            Column::new("effect", EFFECT, Told::Named),
            Column::new("object", OBJECT, Told::Text),
            Column::new("parameters", PARAMETERS, Told::Text),
            Column::new("body", BODY, Told::Text),
            Column::new("keep", KEEP, Told::Text),
        ],
        values: line(None, values).values,
        sections: vec![inputs, users(used_by)],
        ..Detail::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(lines: Value) -> Given {
        Given::from_iter([("inputs".to_owned(), lines)])
    }

    #[test]
    fn an_input_that_is_left_out_stays() {
        let lines = json!([{ "labels.en": "Text", "required": true }, { "labels.en": "Text" }]);
        let (draft, keys, wrong) = Draft::new("sms", &Given::new()).with(&given(lines));
        assert!(wrong.is_empty());
        assert_eq!(keys, ["text", "text_2"]);
        let again = json!([{ "key": "text_2", "type": "number" }]);
        let (draft, ..) = draft.with(&given(again));
        let inputs = &draft.definition.inputs;
        assert_eq!(inputs.len(), 2);
        assert!(inputs[0].required);
        assert_eq!(inputs[1].input_type, InputType::Number);
        assert_eq!(inputs[1].labels.get(Language::En), Some("Text"));
    }

    #[test]
    fn a_refusal_is_told_where_it_was_given() {
        let (draft, keys, _) = Draft::new("sms", &Given::new()).with(&given(json!([
            { "labels.en": "One" }, { "labels.en": "Two" },
        ])));
        let (draft, lines, _) = draft.with(&given(json!([{ "key": "two" }])));
        assert_eq!(keys.len(), 2);
        let inputs = &draft.definition.inputs;
        let at = |field: &str| {
            let error = Error::invalid(Common::Required).on(field);
            told_at(error, inputs, &lines).field().map(str::to_owned)
        };
        assert_eq!(
            at("definition.inputs[1].norm").as_deref(),
            Some("inputs[0].norm")
        );
        assert_eq!(at("definition.body").as_deref(), Some("body"));
        assert_eq!(at("key").as_deref(), Some("labels.en"));
    }

    #[test]
    fn a_site_is_only_chosen_when_there_is_one() {
        let sites = [
            "https://a.example".to_owned(),
            "https://b.example".to_owned(),
        ];
        assert!(site_among(&sites, None).is_err());
        assert!(site_among(&sites, Some("https://c.example")).is_err());
        assert_eq!(site_among(&sites, Some(&sites[1])).unwrap(), sites[1]);
        assert_eq!(site_among(&sites[..1], None).unwrap(), sites[0]);
    }
}

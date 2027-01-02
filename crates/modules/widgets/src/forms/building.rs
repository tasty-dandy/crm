//! The forms with code of « Modules », as a program writes them: with the same checks as the
//! editor of the screen. Its code is only ever read here, and no action accepts it for a
//! production: a person does.

use std::collections::BTreeMap;

use crm_guards::Catalogue;
use crm_kernel::building::{Built, Form as Asked, Parts, Site, Wrong};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{Detail, Element, Section};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterGroup, ParameterKind};
use crm_kernel::uses::{self, Usage};
use crm_kernel::views::{Column, Kind as Told, Line, Lines, Table};
use crm_kernel::{Error, Reason as Common, Result, TenantTx};
use crm_schemas::{GENERAL, ModuleAction, ToldAction, block_of};
use crm_services::Service;
use serde_json::{Map, Value, json};
use sqlx::types::Json;
use uuid::Uuid;

use super::code::Files;
use super::model::{FORMS, Form, FormInput, FormPlace, PlaceType, component_of, drafted, main_of};
use super::rights::{ALL, Right};
use super::store;
use super::words::*;
use crate::model::{Definition, Plug, Widget, WidgetDraft};
use crate::widget_building::{check_confirmed, confirmed, together};
use crate::{Reason, check, offer, page, reading};

const ADD: &str = "add_form";
const UPDATE: &str = "update";
const REMOVE_PLACE: &str = "remove_place";
const REMOVE_FILE: &str = "remove_file";
const DELETE: &str = "delete";

const KEY: &str = "key";
const PLACES_KEY: &str = "places";
const FILES_KEY: &str = "files";
const CONTENT: &str = "content";
const TYPE_KEY: &str = "type";
const REQUIRED_KEY: &str = "required";
const PLACE_CHOICE: &str = "place";
const FILE_CHOICE: &str = "file";
const TRY_KEY: &str = "try";
const TRY_OBJECT_KEY: &str = "try_object";
/// Before the key of a right, then before the full name of a service.
const MAY: &str = "rights.";
const SERVICES: &str = "services.";

const RIGHTS_GROUP: &str = "rights";
const TRIAL_GROUP: &str = "trial";

type Given = Map<String, Value>;

/// Nothing for what is not one, nor for one that is archived with its module.
async fn own_form(tx: &mut TenantTx, element: &Element) -> Result<Option<Form>> {
    if element.table != Some(FORMS) || element.archived_at.is_some() {
        return Ok(None);
    }
    store::get(tx, element.id).await.map(Some)
}

/// To add one to a module.
pub async fn adding(tx: &mut TenantTx) -> Result<ToldAction> {
    let lock = crm_schemas::module_lock(tx).await?;
    Ok(ModuleAction::AddForm.told(lock.as_ref()))
}

/// To change it, then to delete it.
pub async fn actions(tx: &mut TenantTx, used_by: &[Usage]) -> Result<[ToldAction; 2]> {
    let lock = crm_schemas::module_lock(tx).await?;
    let used = (!used_by.is_empty()).then(|| {
        Error::conflict(crm_kernel::Reason::SettingUsed {
            used_by: used_by.to_vec(),
        })
    });
    Ok([
        ModuleAction::Update.told(lock.as_ref()),
        ToldAction::new(
            ModuleAction::Delete,
            DELETES,
            lock.as_ref().or(used.as_ref()),
        ),
    ])
}

pub async fn deeds(tx: &mut TenantTx, site: &Site) -> Result<Vec<Deed>> {
    match site {
        Site::Modules => Ok(Vec::new()),
        Site::Module { id, .. } => {
            let modules = crm_schemas::every_module(tx).await?;
            let mut modules = modules.iter();
            let is_open = modules.any(|one| one.id == *id && one.archived_at.is_none());
            if !is_open {
                return Ok(Vec::new());
            }
            Ok(vec![crm_schemas::module_deed(adding(tx).await?)])
        }
        Site::Element(element) => {
            let Some(form) = own_form(tx, element).await? else {
                return Ok(Vec::new());
            };
            let detail = store::detail(tx, form).await?;
            let [update, delete] = detail.actions;
            let update = crm_schemas::module_deed(update);
            let lock = crm_schemas::module_lock(tx).await?;
            let removal = |key: &str, names: Names| Deed {
                is_allowed: update.is_allowed,
                off: lock.as_ref().map(|one| Error::conflict(one.told())),
                ..Deed::new(key, names, None)
            };
            let place =
                (detail.form.places.len() > 1).then(|| removal(REMOVE_PLACE, REMOVES_PLACE));
            let file = (detail.files.len() > 1).then(|| removal(REMOVE_FILE, REMOVES_FILE));
            let mut all = vec![update];
            all.extend(place.into_iter().chain(file));
            all.push(crm_schemas::module_deed(delete));
            Ok(all)
        }
    }
}

fn text<'a>(given: &'a Given, name: &str) -> Option<&'a str> {
    let text = given.get(name)?.as_str()?.trim();
    (!text.is_empty()).then_some(text)
}

fn lines_of<'a>(given: &'a Given, name: &str) -> Vec<&'a Given> {
    let lines = given.get(name).and_then(Value::as_array);
    let lines = lines.into_iter().flatten();
    lines.filter_map(Value::as_object).collect()
}

/// A form as it is, or as a new one starts.
struct Draft {
    /// None for a new one.
    form: Option<Form>,
    module: String,
    key: String,
    labels: Labels,
    places: Vec<FormPlace>,
    rights: Vec<Right>,
    services: Vec<String>,
    files: Files,
}

/// What its key is made of. None as long as its name is not known.
fn new_key(given: &Given) -> Option<String> {
    text(given, "labels.en").map(crm_schemas::object_key)
}

impl Draft {
    fn new(module: &str, given: &Given, languages: &[Language]) -> Self {
        let key = new_key(given).unwrap_or_else(|| "form".to_owned());
        let sample = |key: &str, names: Names, kind| {
            let said =
                |language: &Language| *language == Language::En || languages.contains(language);
            let labels = Language::ALL.into_iter().filter(said);
            FormPlace {
                key: key.to_owned(),
                labels: labels.map(|one| (one, names.get(one).to_owned())).collect(),
                kind,
                required: true,
            }
        };
        Self {
            form: None,
            module: module.to_owned(),
            labels: Labels::default(),
            places: vec![
                sample("label", LABEL, PlaceType::Text),
                sample("value", VALUE, PlaceType::Number),
            ],
            rights: Vec::new(),
            services: Vec::new(),
            files: Files::from([(main_of(&key), STARTER.to_owned())]),
            key,
        }
    }

    async fn of(tx: &mut TenantTx, form: Form) -> Result<Self> {
        let detail = store::detail(tx, form).await?;
        let form = detail.form;
        Ok(Self {
            module: form.module.clone(),
            key: form.key.clone(),
            labels: form.labels.clone(),
            places: form.places.0.clone(),
            rights: form
                .rights
                .iter()
                .filter_map(|key| Right::of(key))
                .collect(),
            services: form.services.clone(),
            files: detail.files,
            form: Some(form),
        })
    }

    fn name(&self) -> String {
        component_of(&self.module, &self.key)
    }

    /// Those that it can have called.
    async fn reached(&self, tx: &mut TenantTx) -> Result<Vec<Service>> {
        let mut reached = Vec::new();
        for service in crm_services::all(tx).await? {
            let name = service.name();
            let is_ticked = self.services.contains(&name);
            if is_ticked
                || crm_services::check_reach(tx, &self.name(), &name)
                    .await
                    .is_ok()
            {
                reached.push(service);
            }
        }
        Ok(reached)
    }

    fn start(&self) -> Given {
        let mut start: Given = crm_schemas::labels_told(&self.labels).collect();
        let places = self.places.iter().map(|place| {
            let mut line: Given = crm_schemas::labels_told(&place.labels).collect();
            line.insert(KEY.to_owned(), json!(place.key));
            line.insert(TYPE_KEY.to_owned(), json!(place.kind));
            line.insert(REQUIRED_KEY.to_owned(), json!(place.required));
            Value::Object(line)
        });
        start.insert(PLACES_KEY.to_owned(), places.collect());
        // The main one comes first.
        let main = main_of(&self.key);
        let (first, others): (Vec<_>, Vec<_>) =
            (self.files.iter()).partition(|(name, _)| **name == main);
        let files = first.into_iter().chain(others);
        let files = files.map(|(name, content)| json!({ KEY: name, CONTENT: content }));
        start.insert(FILES_KEY.to_owned(), files.collect());
        for right in ALL {
            let is_ticked = self.rights.contains(&right);
            start.insert(format!("{MAY}{}", right.told().key), json!(is_ticked));
        }
        start.extend((self.services.iter()).map(|name| (format!("{SERVICES}{name}"), json!(true))));
        start.insert(TRY_KEY.to_owned(), json!(false));
        start
    }

    fn given_labels(&self, values: &Given) -> Labels {
        let mut all: Given = crm_schemas::labels_told(&self.labels).collect();
        all.extend(values.clone());
        crm_schemas::given_texts(&all, "labels", &Language::ALL)
    }

    fn with_ticked(&self, values: &Given) -> (Vec<Right>, Vec<String>) {
        let is_ticked = |key: String, now: bool| match values.get(&key) {
            Some(Value::Bool(given)) => *given,
            _ => now,
        };
        let rights = ALL.into_iter().filter(|right| {
            let key = format!("{MAY}{}", right.told().key);
            is_ticked(key, self.rights.contains(right))
        });
        let mut services = self.services.clone();
        services.retain(|name| is_ticked(format!("{SERVICES}{name}"), true));
        let more = values.iter().filter(|(_, ticked)| **ticked == json!(true));
        for name in more.filter_map(|(key, _)| key.strip_prefix(SERVICES)) {
            if !services.iter().any(|one| one == name) {
                services.push(name.to_owned());
            }
        }
        (rights.collect(), services)
    }
}

/// Where each thing was given, by its key.
struct Merged<T> {
    all: T,
    /// Key of each line.
    lines: Vec<String>,
    wrong: Vec<Wrong>,
}

fn wrong_at(list: &str, at: usize, error: Error) -> Wrong {
    let setting = error.field().unwrap_or(KEY);
    Wrong {
        field: format!("{list}[{at}].{setting}"),
        error,
    }
}

fn twice(key: &str) -> Error {
    let key = key.to_owned();
    Error::conflict(Reason::ElementTwice { key }).on(KEY)
}

/// The places with what each line says of them. Nothing that is left out is taken away.
fn merged_places(now: &[FormPlace], lines: &[&Given]) -> Merged<Vec<FormPlace>> {
    let mut merged = Merged {
        all: now.to_vec(),
        lines: Vec::new(),
        wrong: Vec::new(),
    };
    let named = lines.iter().filter_map(|line| text(line, KEY));
    let mut taken: Vec<String> = named.map(str::to_owned).collect();
    taken.extend(now.iter().map(|place| place.key.clone()));
    for (at, line) in lines.iter().enumerate() {
        let key = match (text(line, KEY), text(line, "labels.en")) {
            (Some(key), _) => key.to_owned(),
            (None, Some(name)) => {
                let base = crm_schemas::object_key(name);
                let others = (2..).map(|n| format!("{base}_{n}"));
                let mut all = std::iter::once(base.clone()).chain(others);
                let key = all.find(|key| !taken.contains(key)).unwrap_or(base);
                taken.push(key.clone());
                key
            }
            (None, None) => {
                let error = Error::invalid(Common::Required).on("labels.en");
                merged.lines.push(String::new());
                merged.wrong.push(wrong_at(PLACES_KEY, at, error));
                continue;
            }
        };
        if merged.lines.contains(&key) {
            merged.wrong.push(wrong_at(PLACES_KEY, at, twice(&key)));
        }
        merged.lines.push(key.clone());
        let known = merged.all.iter().position(|place| place.key == key);
        let known = known.unwrap_or_else(|| {
            merged.all.push(FormPlace {
                key,
                labels: Labels::default(),
                kind: PlaceType::Text,
                required: false,
            });
            merged.all.len() - 1
        });
        let place = &mut merged.all[known];
        let mut labels: Given = crm_schemas::labels_told(&place.labels).collect();
        labels.extend((*line).clone());
        place.labels = crm_schemas::given_texts(&labels, "labels", &Language::ALL);
        let kind = line.get(TYPE_KEY).cloned();
        if let Some(kind) = kind.and_then(|kind| serde_json::from_value(kind).ok()) {
            place.kind = kind;
        }
        if let Some(Value::Bool(required)) = line.get(REQUIRED_KEY) {
            place.required = *required;
        }
    }
    let keys: Vec<_> = merged.all.iter().map(|place| place.key.clone()).collect();
    let given: Vec<_> = (merged.lines.iter().filter(|key| !key.is_empty()).cloned()).collect();
    let order = crm_schemas::in_given_order(&keys, &given);
    let rank = |place: &FormPlace| order.iter().position(|key| *key == place.key);
    merged.all.sort_by_key(rank);
    merged
}

/// The same for the files. One without a name is the main one.
fn merged_files(now: &Files, main: &str, lines: &[&Given]) -> Merged<Files> {
    let mut merged = Merged {
        all: now.clone(),
        lines: Vec::new(),
        wrong: Vec::new(),
    };
    for (at, line) in lines.iter().enumerate() {
        let name = text(line, KEY).unwrap_or(main).to_owned();
        if merged.lines.contains(&name) {
            merged.wrong.push(wrong_at(FILES_KEY, at, twice(&name)));
        }
        merged.lines.push(name.clone());
        match line.get(CONTENT) {
            Some(Value::String(content)) => {
                merged.all.insert(name, content.clone());
            }
            None if merged.all.contains_key(&name) => {}
            _ => {
                let error = Error::invalid(Common::Required).on(CONTENT);
                merged.wrong.push(wrong_at(FILES_KEY, at, error));
            }
        }
    }
    merged
}

/// A refusal where the program gave what is refused, or else with its key.
fn told_at(error: Error, input: &[FormPlace], places: &[String], files: &[String]) -> Error {
    let Some(field) = error.field().map(str::to_owned) else {
        return error;
    };
    let at = |list: &str, lines: &[String], key: &str, rest: &str| match lines
        .iter()
        .position(|one| one == key)
    {
        Some(at) => format!("{list}[{at}].{rest}"),
        None => format!("{list}.{key}.{rest}"),
    };
    if let Some(name) = field.strip_prefix("files.") {
        return error.on(at(FILES_KEY, files, name, CONTENT));
    }
    if field == FILES_KEY {
        let name = error
            .reason()
            .and_then(|told| Some(told.get("name")?.as_str()?.to_owned()));
        return match name {
            Some(name) => error.on(at(FILES_KEY, files, &name, KEY)),
            None => error,
        };
    }
    let place = field
        .strip_prefix("places[")
        .and_then(|rest| rest.split_once("]."));
    let place = place.and_then(|(rank, rest)| Some((rank.parse::<usize>().ok()?, rest)));
    match place.and_then(|(rank, rest)| Some((input.get(rank)?, rest))) {
        Some((place, rest)) => error.on(at(PLACES_KEY, places, &place.key, rest)),
        None => error,
    }
}

fn names_in(sentence: Names, all: &[Labels]) -> Labels {
    Labels::in_each(|language| {
        let all: Vec<_> = all.iter().filter_map(|one| one.get(language)).collect();
        sentence.get(language).replace("{names}", &all.join(", "))
    })
}

/// What the person has to agree with: what the widgets that have it lose.
async fn concerned(tx: &mut TenantTx, draft: &Draft, places: &[FormPlace]) -> Result<Vec<Labels>> {
    let Some(form) = &draft.form else {
        return Ok(Vec::new());
    };
    let form = Form {
        places: Json(places.to_vec()),
        ..form.clone()
    };
    let widgets: Vec<Widget> = store::unsuited(tx, &form.component()).await?;
    let names: Vec<_> = widgets.into_iter().map(|one| one.labels).collect();
    Ok((!names.is_empty())
        .then(|| names_in(CONCERNED, &names))
        .into_iter()
        .collect())
}

fn place_columns(languages: &[Language]) -> Vec<Parameter> {
    let types = TYPES.map(|(key, names)| ParameterChoice::new(key, names));
    let mut all =
        vec![Parameter::new(KEY, PLACE_KEY, GENERAL, ParameterKind::Text).help(PLACE_KEY_HELP)];
    // None is required of a place that is known.
    let names = crm_schemas::asked_names(languages, true).into_iter();
    all.extend(names.map(|one| Parameter {
        required: false,
        ..one
    }));
    all.push(Parameter::new(TYPE_KEY, TYPE, GENERAL, ParameterKind::Choice).choices(types.into()));
    all.push(Parameter::new(
        REQUIRED_KEY,
        REQUIRED,
        GENERAL,
        ParameterKind::YesNo,
    ));
    all
}

/// The records to try it with, those of its module first.
async fn objects(tx: &mut TenantTx, module: &str) -> Result<Vec<ParameterChoice>> {
    let catalogue = Catalogue::load(tx).await?;
    let ctx = tx.context();
    let records = catalogue.records().iter();
    let records = records.filter(|one| ctx.allows(crm_guards::read(one)));
    let (own, others): (Vec<_>, Vec<_>) =
        records.partition(|one| block_of(one.object.name) == module);
    let all = own.into_iter().chain(others);
    Ok(all
        .map(|one| ParameterChoice::new(one.object.name, one.table.names))
        .collect())
}

async fn parameters(
    tx: &mut TenantTx,
    draft: &Draft,
    languages: &[Language],
) -> Result<Vec<Parameter>> {
    let is_new = draft.form.is_none();
    let mut all = crm_schemas::asked_names(languages, is_new);
    all.push(crm_schemas::asked_key(is_new));
    all.push(
        Parameter::new(PLACES_KEY, PLACES, GENERAL, ParameterKind::Lines)
            .columns(place_columns(languages))
            .help(PLACES_HELP),
    );
    let help = Labels::in_each(|one| FILES_HELP.get(one).replace("{example}", STARTER));
    all.push(
        Parameter::new(FILES_KEY, FILES, GENERAL, ParameterKind::Lines)
            .columns(vec![
                Parameter::new(KEY, FILE_KEY, GENERAL, ParameterKind::Text).help(FILE_KEY_HELP),
                Parameter::new(CONTENT, CODE, GENERAL, ParameterKind::Code),
            ])
            .help(help),
    );
    all.extend(ALL.map(|right| {
        let told = right.told();
        let key = format!("{MAY}{}", told.key);
        Parameter::new(key, told.names, RIGHTS_GROUP, ParameterKind::Check).help(RIGHTS_HELP)
    }));
    for service in draft.reached(tx).await? {
        let name = service.name();
        let names = Labels::in_each(|one| {
            CALLS
                .get(one)
                .replace("{name}", service.labels.get(one).unwrap_or(&service.key))
        });
        let inputs = service.definition.inputs.iter();
        let inputs: Vec<_> = inputs
            .map(|input| format!("{}: \"…\"", input.key))
            .collect();
        // How the code calls it.
        let call = format!("call(\"{name}\", {{ {} }})", inputs.join(", "));
        let key = format!("{SERVICES}{name}");
        all.push(
            Parameter::new(key, names, RIGHTS_GROUP, ParameterKind::Check)
                .detail(vec![Labels::in_every_language(&call)])
                .help(RIGHTS_HELP),
        );
    }
    all.push(Parameter::new(TRY_KEY, TRY, TRIAL_GROUP, ParameterKind::YesNo).help(TRY_HELP));
    let objects = objects(tx, &draft.module).await?;
    all.push(
        Parameter::new(
            TRY_OBJECT_KEY,
            TRY_OBJECT,
            TRIAL_GROUP,
            ParameterKind::Choice,
        )
        .choices(objects),
    );
    Ok(all)
}

fn groups(parameters: &[Parameter]) -> Vec<ParameterGroup> {
    let mut all = crm_schemas::asked_groups(parameters);
    let own = [
        (RIGHTS_GROUP, RIGHTS, Some(RIGHTS_HELP)),
        (TRIAL_GROUP, TRIAL, None),
    ];
    let used = own
        .into_iter()
        .filter(|(key, ..)| parameters.iter().any(|one| one.group == *key));
    all.extend(used.map(|(key, names, help)| ParameterGroup { key, names, help }));
    all
}

fn asked(parameters: Vec<Parameter>, start: Given, version: Option<String>) -> Asked {
    Asked {
        groups: groups(&parameters),
        parameters,
        start,
        version,
        ..Asked::default()
    }
}

pub async fn form(
    tx: &mut TenantTx,
    site: &Site,
    (key, given): (&str, &Given),
) -> Result<Option<Asked>> {
    let languages = culture::languages(tx).await?;
    let element = match (key, site) {
        (ADD, Site::Module { key: module, .. }) => {
            let draft = Draft::new(module, given, &languages);
            let mut start = draft.start();
            start.extend(new_key(given).map(|key| (KEY.to_owned(), json!(key))));
            let parameters = parameters(tx, &draft, &languages).await?;
            return Ok(Some(asked(parameters, start, None)));
        }
        (UPDATE | REMOVE_PLACE | REMOVE_FILE | DELETE, Site::Element(element)) => element,
        _ => return Ok(None),
    };
    let Some(form) = own_form(tx, element).await? else {
        return Ok(None);
    };
    let version = Some(form.version.clone());
    let draft = Draft::of(tx, form).await?;
    Ok(Some(match key {
        UPDATE => {
            let mut start = draft.start();
            start.insert(KEY.to_owned(), json!(draft.key));
            let mut parameters = parameters(tx, &draft, &languages).await?;
            let places = merged_places(&draft.places, &lines_of(given, PLACES_KEY));
            parameters.extend(confirmed(&concerned(tx, &draft, &places.all).await?));
            asked(parameters, start, version)
        }
        REMOVE_PLACE => {
            let places = draft.places.iter();
            let places = places.map(|one| ParameterChoice::new(&one.key, one.labels.clone()));
            let place = Parameter::new(PLACE_CHOICE, PLACE, GENERAL, ParameterKind::Choice);
            let mut parameters = vec![place.required().choices(places.collect())];
            if let Some(key) = text(given, PLACE_CHOICE) {
                let left = without(&draft.places, key);
                parameters.extend(confirmed(&concerned(tx, &draft, &left).await?));
            }
            asked(parameters, Given::new(), version)
        }
        REMOVE_FILE => {
            let main = main_of(&draft.key);
            let files = draft.files.keys().filter(|name| **name != main);
            let files =
                files.map(|name| ParameterChoice::new(name, Labels::in_every_language(name)));
            let file = Parameter::new(FILE_CHOICE, FILE, GENERAL, ParameterKind::Choice);
            let file = file.required().choices(files.collect());
            asked(vec![file], Given::new(), version)
        }
        _ => {
            let agreed = confirmed(&[FOR_GOOD.into()]);
            asked(agreed.into_iter().collect(), Given::new(), version)
        }
    }))
}

fn without(places: &[FormPlace], key: &str) -> Vec<FormPlace> {
    let left = places.iter().filter(|place| place.key != key);
    left.cloned().collect()
}

/// What is asked before, whatever is changed.
pub async fn confirmation(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Labels>> {
    let Site::Element(element) = site else {
        return Ok(None);
    };
    let is_it = key == DELETE && own_form(tx, element).await?.is_some();
    Ok(is_it.then(|| FOR_GOOD.into()))
}

/// What a program gives of a form, or everything that is refused.
struct Written {
    input: FormInput,
    /// Of the places, then of the files.
    lines: (Vec<String>, Vec<String>),
}

fn written(draft: &Draft, values: &Given) -> std::result::Result<Written, Vec<Wrong>> {
    let given_places = lines_of(values, PLACES_KEY);
    // The samples of a new one leave as soon as it has places of its own.
    let now = match draft.form {
        None if !given_places.is_empty() => &[],
        _ => draft.places.as_slice(),
    };
    let places = merged_places(now, &given_places);
    let main = main_of(&draft.key);
    let files = merged_files(&draft.files, &main, &lines_of(values, FILES_KEY));
    let wrong: Vec<_> = places.wrong.into_iter().chain(files.wrong).collect();
    if !wrong.is_empty() {
        return Err(wrong);
    }
    let (rights, services) = draft.with_ticked(values);
    Ok(Written {
        input: FormInput {
            module: draft.module.clone(),
            key: draft.key.clone(),
            labels: draft.given_labels(values),
            places: places.all,
            rights,
            services,
            files: files.all,
            // Asked beside, in the words of the action.
            confirmed: true,
        },
        lines: (places.lines, files.lines),
    })
}

/// The same checks as for the screen.
async fn checked(tx: &mut TenantTx, input: FormInput) -> Result<FormInput> {
    let input = store::checked(tx, input).await?;
    store::compiled(&input.key, &input.places, &input.files).await?;
    Ok(input)
}

fn became<T: PartialEq>(before: &[(String, T)], after: &[(String, T)], parts: &mut Parts) {
    for (key, now) in after {
        let was = before.iter().find(|(one, _)| one == key);
        let list = match was {
            None => &mut parts.added,
            Some((_, was)) if was == now => &mut parts.kept,
            Some(_) => &mut parts.changed,
        };
        list.push(key.clone());
    }
    let gone = before
        .iter()
        .filter(|(key, _)| after.iter().all(|(one, _)| one != key));
    parts.removed.extend(gone.map(|(key, _)| key.clone()));
}

fn parts_of(draft: &Draft, input: &FormInput) -> Parts {
    let places = |all: &[FormPlace]| -> Vec<_> {
        all.iter()
            .map(|one| (one.key.clone(), one.clone()))
            .collect()
    };
    let files = |all: &Files| -> Vec<_> { all.clone().into_iter().collect() };
    let mut parts = Parts::default();
    // What a new one starts with was nowhere.
    let (before, code) = match draft.form {
        Some(_) => (places(&draft.places), files(&draft.files)),
        None => (Vec::new(), Vec::new()),
    };
    became(&before, &places(&input.places), &mut parts);
    became(&code, &files(&input.files), &mut parts);
    parts
}

/// What the person should know: what it asks for besides, and that nobody saw it run.
async fn note(tx: &mut TenantTx, draft: &Draft, input: &FormInput) -> Result<Option<Labels>> {
    let more = input
        .rights
        .iter()
        .filter(|one| !draft.rights.contains(one));
    let mut more: Vec<Labels> = more.map(|right| right.told().names).collect();
    for name in &input.services {
        if draft.services.contains(name) {
            continue;
        }
        if let Some(service) = crm_services::named(tx, name).await? {
            more.push(Labels::in_each(|one| {
                CALLS
                    .get(one)
                    .replace("{name}", service.labels.get(one).unwrap_or(&service.key))
            }));
        }
    }
    let mut all = Vec::new();
    if !more.is_empty() {
        let sentence = if more.len() > 1 {
            ASKS_SEVERAL
        } else {
            ASKS_MORE
        };
        all.push(names_in(sentence, &more));
    }
    let is_same_code = draft.form.is_some() && draft.files == input.files;
    if !is_same_code {
        all.push(ONLY_READ.into());
    }
    if !is_same_code || !more.is_empty() {
        all.push(TO_ACCEPT.into());
    }
    Ok((!all.is_empty()).then(|| together(&all)))
}

/// What the form would receive, and what to say of it. Something that suits goes in each
/// place, as in the preview of the screen.
async fn tried(
    tx: &mut TenantTx,
    input: &FormInput,
    values: &Given,
) -> Result<(Option<Table>, Option<Labels>)> {
    let first = objects(tx, &input.module).await?.into_iter().next();
    let chosen = text(values, TRY_OBJECT_KEY).map(str::to_owned);
    let Some(object) = chosen.or(first.map(|one| one.value)) else {
        return Ok((None, Some(NO_RECORDS.into())));
    };
    let component = drafted(&input.key, &input.places);
    let catalogue = Catalogue::load(tx).await?;
    let offers = offer::of(&catalogue, &object);
    let language = culture::reference(tx).await?.language();
    let mut used: Vec<&str> = Vec::new();
    let mut plugs: BTreeMap<String, Vec<Plug>> = BTreeMap::new();
    for place in &component.places {
        let suited = offers.iter().filter(|offer| {
            let mut plug = Plug::Information {
                key: offer.key.clone(),
            };
            !offer.archived && check::plugged(place.accepts, &offers, &mut plug, language).is_ok()
        });
        let suited: Vec<&str> = suited.map(|offer| offer.key.as_str()).collect();
        let free = suited.iter().find(|key| !used.contains(key));
        match free.or(suited.first()) {
            Some(key) => {
                used.push(key);
                let key = (*key).to_owned();
                plugs.insert(place.key.clone(), vec![Plug::Information { key }]);
            }
            None if place.least > 0 => {
                let why = Labels::in_each(|one| {
                    NOTHING_FOR
                        .get(one)
                        .replace("{name}", place.names.get(one).unwrap_or(&place.key))
                });
                return Ok((None, Some(why)));
            }
            None => {}
        }
    }
    let widget = WidgetDraft {
        component: component.key.clone(),
        object: object.clone(),
        definition: Definition {
            places: plugs,
            ..Definition::default()
        },
        from: Some(object),
        path: Vec::new(),
    };
    let ctx = tx.context().clone();
    let data = page::preview(tx, &ctx, &[component], None, widget, None).await?;
    let mut table = reading::table_of(data);
    // The code never knows which records they are.
    for line in table.iter_mut().flat_map(|table| &mut table.lines.lines) {
        line.id = None;
    }
    Ok((table, None))
}

/// Saves what is given, or only tries it.
async fn save(tx: &mut TenantTx, draft: Draft, on: Uuid, values: &Given) -> Result<Built> {
    let Written { input, lines } = match written(&draft, values) {
        Ok(written) => written,
        Err(wrong) => return Ok(Built::Wrong(wrong)),
    };
    let places = input.places.clone();
    let at = |error| told_at(error, &places, &lines.0, &lines.1);
    let input = checked(tx, input).await.map_err(at)?;
    let consequences = concerned(tx, &draft, &input.places).await?;
    let said = note(tx, &draft, &input).await?;
    if values.get(TRY_KEY) == Some(&json!(true)) {
        let (shown, why) = tried(tx, &input, values).await?;
        let all: Vec<_> = consequences.into_iter().chain(said).chain(why).collect();
        return Ok(Built::Tried {
            id: on,
            shown,
            note: (!all.is_empty()).then(|| together(&all)),
        });
    }
    if let Some(wrong) = check_confirmed(&consequences, values) {
        return Ok(wrong);
    }
    let parts = Some(parts_of(&draft, &input));
    let saved = match &draft.form {
        None => store::create(tx, input).await.map_err(|error| {
            // Its key comes from there.
            match error.field() {
                Some(KEY) => error.on("labels.en"),
                _ => error,
            }
        })?,
        Some(form) => store::update(tx, form.id, &form.version, input).await?,
    };
    Ok(Built::Done {
        id: saved.id,
        parts,
        note: said,
    })
}

pub async fn build(
    tx: &mut TenantTx,
    site: &Site,
    (key, values): (&str, &Given),
) -> Result<Option<Built>> {
    let element = match (key, site) {
        (ADD, Site::Module { id, key: module }) => {
            crm_schemas::enter_module(tx).await?;
            let languages = culture::languages(tx).await?;
            let draft = Draft::new(module, values, &languages);
            return save(tx, draft, *id, values).await.map(Some);
        }
        (UPDATE | REMOVE_PLACE | REMOVE_FILE | DELETE, Site::Element(element)) => element,
        _ => return Ok(None),
    };
    uses::lock(tx).await?;
    let Some(form) = own_form(tx, element).await? else {
        return Ok(None);
    };
    crm_schemas::enter_module(tx).await?;
    if key == DELETE {
        if let Some(wrong) = check_confirmed(&[FOR_GOOD.into()], values) {
            return Ok(Some(wrong));
        }
        store::delete(tx, form.id).await?;
        return Ok(Some(form.id.into()));
    }
    let draft = Draft::of(tx, form).await?;
    if key == UPDATE {
        return save(tx, draft, element.id, values).await.map(Some);
    }
    let mut written = match written(&draft, &Given::new()) {
        Ok(written) => written,
        Err(wrong) => return Ok(Some(Built::Wrong(wrong))),
    };
    if let Some(place) = text(values, PLACE_CHOICE) {
        written.input.places = without(&written.input.places, place);
    }
    if let Some(file) = text(values, FILE_CHOICE) {
        written.input.files.remove(file);
    }
    let concerned = concerned(tx, &draft, &written.input.places).await?;
    if let Some(wrong) = check_confirmed(&concerned, values) {
        return Ok(Some(wrong));
    }
    let places = written.input.places.clone();
    let input = checked(tx, written.input).await;
    let input = input.map_err(|error| told_at(error, &places, &[], &[]))?;
    let parts = Some(parts_of(&draft, &input));
    let note = note(tx, &draft, &input).await?;
    let (id, version) = match &draft.form {
        Some(form) => (form.id, form.version.as_str()),
        None => return Ok(None),
    };
    let saved = store::update(tx, id, version, input).await?;
    Ok(Some(Built::Done {
        id: saved.id,
        parts,
        note,
    }))
}

fn section(key: &str, names: Names, columns: Vec<Column>, lines: Vec<Line>) -> Section {
    let total = i64::try_from(lines.len()).unwrap_or(i64::MAX);
    Section {
        key: key.to_owned(),
        names: names.into(),
        table: Table {
            object: None,
            columns,
            lines: Lines { lines, total },
        },
        opens: false,
        on_request: false,
    }
}

fn line(id: Option<Uuid>, values: Value) -> Line {
    let values = match values {
        Value::Object(values) => values,
        _ => Given::new(),
    };
    Line { id, values }
}

/// Its places, all its code, and the widgets that have it.
pub async fn detail(tx: &mut TenantTx, element: &Element) -> Result<Option<Detail>> {
    let Some(form) = own_form(tx, element).await? else {
        return Ok(None);
    };
    let used_by = store::detail(tx, form.clone()).await?.used_by;
    let draft = Draft::of(tx, form).await?;
    let named = |key: &str, labels: Labels| json!({ "key": key, "labels": labels });
    let mut rights: Vec<Value> = Vec::new();
    for right in &draft.rights {
        let told = right.told();
        rights.push(named(&told.key, told.names));
    }
    for name in &draft.services {
        let service = crm_services::named(tx, name).await?;
        rights.push(named(
            name,
            service.map(|one| one.labels).unwrap_or_default(),
        ));
    }
    let places = draft.places.iter().map(|place| {
        let kind = json!(place.kind);
        let mut types = TYPES.into_iter();
        let names = types.find(|(key, _)| kind == *key).map(|(_, names)| names);
        let names: Labels = names.map(Labels::from).unwrap_or_default();
        line(
            None,
            json!({
                "name": place.labels,
                "key": place.key,
                "type": named(kind.as_str().unwrap_or_default(), names),
                "required": place.required,
            }),
        )
    });
    let start = draft.start();
    let files = lines_of(&start, FILES_KEY).into_iter();
    let files = files.map(|file| line(None, Value::Object(file.clone())));
    let widgets = used_by.into_iter();
    let widgets = widgets.map(|one| line(Some(one.id), json!({ "name": one.labels })));
    let name = || Column::new("name", NAME, Told::Labels);
    Ok(Some(Detail {
        columns: vec![Column::new(RIGHTS_GROUP, RIGHTS, Told::Named).many()],
        values: [(RIGHTS_GROUP.to_owned(), Value::Array(rights))]
            .into_iter()
            .collect(),
        sections: vec![
            section(
                PLACES_KEY,
                PLACES,
                vec![
                    name(),
                    Column::new(KEY, PLACE_KEY, Told::Text),
                    Column::new(TYPE_KEY, TYPE, Told::Named),
                    Column::new(REQUIRED_KEY, REQUIRED, Told::Boolean),
                ],
                places.collect(),
            ),
            section(
                FILES_KEY,
                FILES,
                vec![
                    Column::new(KEY, FILE_KEY, Told::Text),
                    Column::new(CONTENT, CODE, Told::Text),
                ],
                files.collect(),
            ),
            section("widgets", USED_BY, vec![name()], widgets.collect()).opening(),
        ],
        ..Detail::default()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(key: &str) -> FormPlace {
        FormPlace {
            key: key.to_owned(),
            labels: Labels::in_every_language(key),
            kind: PlaceType::Text,
            required: true,
        }
    }

    fn given(lines: Value) -> Given {
        [("lines".to_owned(), lines)].into_iter().collect()
    }

    fn fields(wrong: &[Wrong]) -> Vec<&str> {
        wrong.iter().map(|one| one.field.as_str()).collect()
    }

    #[test]
    fn a_place_that_is_left_out_stays() {
        let now = [place("label"), place("value")];
        let given = given(json!([
            { "key": "value", "type": "number" },
            { "labels.en": "Value", "labels.fr": "Valeur" },
        ]));
        let merged = merged_places(&now, &lines_of(&given, "lines"));
        assert!(merged.wrong.is_empty());
        assert_eq!(merged.lines, ["value", "value_2"]);
        let keys: Vec<_> = merged.all.iter().map(|one| one.key.as_str()).collect();
        assert_eq!(keys, ["label", "value", "value_2"]);
        assert_eq!(merged.all[1].kind, PlaceType::Number);
        // The rest of it is as it was.
        assert!(merged.all[1].required);
        assert_eq!(merged.all[1].labels, now[1].labels);
        assert_eq!(merged.all[2].labels.get(Language::Fr), Some("Valeur"));
    }

    #[test]
    fn all_that_is_wrong_in_the_lines_is_told() {
        let given_lines = given(json!([{ "key": "a" }, { "key": "a" }, { "type": "text" }]));
        let merged = merged_places(&[], &lines_of(&given_lines, "lines"));
        assert_eq!(
            fields(&merged.wrong),
            ["places[1].key", "places[2].labels.en"]
        );
        let now = Files::from([("gauge.ts".to_owned(), "1".to_owned())]);
        let files = given(json!([{ "content": "2" }, { "key": "scale.ts" }]));
        let merged = merged_files(&now, "gauge.ts", &lines_of(&files, "lines"));
        assert_eq!(merged.all["gauge.ts"], "2");
        assert_eq!(fields(&merged.wrong), ["files[1].content"]);
    }

    #[test]
    fn a_refusal_says_which_line_or_which_file() {
        let places = [place("label"), place("value")];
        let (given, files) = (["value".to_owned()], ["scale.ts".to_owned()]);
        let at = |field: &str| {
            let error = Error::invalid(Common::Required).on(field);
            let error = told_at(error, &places, &given, &files);
            error.field().unwrap().to_owned()
        };
        assert_eq!(at("places[1].labels.fr"), "places[0].labels.fr");
        assert_eq!(at("places[0].labels.fr"), "places.label.labels.fr");
        assert_eq!(at("files.scale.ts"), "files[0].content");
        assert_eq!(at("files.gauge.ts"), "files.gauge.ts.content");
        assert_eq!(at("labels.fr"), "labels.fr");
    }

    #[test]
    fn the_example_is_right() {
        let files = Files::from([("gauge.ts".to_owned(), STARTER.to_owned())]);
        super::super::code::compile(&files, "gauge.ts", &["label", "value"]).unwrap();
    }
}

//! What a program does with the public forms: the same as on their page, but for what makes
//! one public. Whether it is open, and on which sites, is for a person to say.

use crm_kernel::building::{Built, Form as Asked, Site, Wrong};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{Detail, Element, Kind as Of, Section};
use crm_kernel::fields::{Field, Kind};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterKind};
use crm_kernel::views::{Column, Kind as Told, Line, Lines, Table as Shown};
use crm_kernel::{Error, Reason as Common, Result, TenantTx};
use crm_schemas::{CREATE_MODULES, GENERAL, Table, given_texts, module_lock, together};
use serde::Serialize;
use serde_json::{Map, Value, json};
use ts_rs::TS;

use crate::asking::{Record, gone};
use crate::form::{Consent, Form, FormInput, Question};
use crate::{store, words};

/// What can be done with a form: the buttons of its screen, and what a program is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FormDeed {
    Add,
    Change,
    Delete,
    Open,
    Close,
    /// Where it can be shown.
    Sites,
}

impl FormDeed {
    pub const fn names(self) -> Names {
        match self {
            Self::Add => words::ADD,
            Self::Change => words::CHANGE,
            Self::Delete => words::DELETE,
            Self::Open => words::OPEN,
            Self::Close => words::CLOSE,
            Self::Sites => words::SITES,
        }
    }
}

const ADD_A_FORM: &str = "add_public_form";
const UPDATE: &str = "update";
const DELETE: &str = "delete";

const OBJECT: &str = "object";
const RULE: &str = "rule";
const QUESTIONS: &str = "questions";
const PRESETS: &str = "presets";
const FIELD: &str = "field";
const LABELS: &str = "labels";
const HELP: &str = "help";
const REQUIRED: &str = "required";
const VALUE: &str = "value";
const LANGUAGES: &str = "languages";
const THANKS: &str = "thanks";
const PAGE: &str = "page";
const CLOSED: &str = "closed";
const CONSENT: &str = "consent";
const CONSENT_REQUIRED: &str = "consent_required";
const CAMPAIGN: &str = "campaign";

type Given = Map<String, Value>;

fn text<'a>(given: &'a Given, name: &str) -> Option<&'a str> {
    let text = given.get(name)?.as_str()?.trim();
    (!text.is_empty()).then_some(text)
}

fn is(given: &Given, name: &str) -> bool {
    given.get(name) == Some(&json!(true))
}

fn said(labels: &Labels, language: Language) -> &str {
    let any = || labels.iter().map(|(_, name)| name).next();
    labels.get(language).or_else(any).unwrap_or_default()
}

/// `thanks.fr`, one for each language.
fn told(all: &mut Given, name: &str, labels: Option<&Labels>) {
    for (language, text) in labels.into_iter().flat_map(Labels::iter) {
        all.insert(format!("{name}.{}", language.code()), json!(text));
    }
}

/// `None` if nothing is written in any language.
fn texts(given: &Given, name: &str) -> Option<Labels> {
    let all = given_texts(given, name, &Language::ALL);
    let is_written = all.iter().any(|(_, text)| !text.trim().is_empty());
    is_written.then_some(all)
}

/// The same parameter for each language of the tenant.
fn in_each(
    languages: &[Language],
    (name, names): (&str, Names),
    kind: ParameterKind,
    help: Option<Names>,
) -> impl Iterator<Item = Parameter> {
    languages.iter().enumerate().map(move |(rank, language)| {
        let names = match rank {
            0 => names.into(),
            _ => Labels::in_each(|read| {
                format!("{} ({})", names.get(read), language.names().get(read))
            }),
        };
        let key = format!("{name}.{}", language.code());
        let one = Parameter::new(key, names, GENERAL, kind);
        match help {
            Some(help) if rank == 0 => one.help(help),
            _ => one,
        }
    })
}

/// What a form has, as it is given.
fn values_of(form: FormInput) -> Given {
    let mut all = Given::new();
    told(&mut all, LABELS, Some(&form.labels));
    told(&mut all, THANKS, form.thanks.as_ref());
    told(&mut all, CLOSED, form.closed.as_ref());
    told(
        &mut all,
        CONSENT,
        form.consent.as_ref().map(|one| &one.text),
    );
    let more = json!({
        OBJECT: form.object, RULE: form.rule, PAGE: form.page, CAMPAIGN: form.campaign,
        LANGUAGES: form.languages, QUESTIONS: question_lines(&form.questions),
        PRESETS: preset_lines(&form.presets),
        CONSENT_REQUIRED: form.consent.is_some_and(|one| one.required),
    });
    all.extend(more.as_object().cloned().unwrap_or_default());
    all.retain(|_, value| !value.is_null());
    all
}

fn question_lines(questions: &[Question]) -> Vec<Given> {
    let lines = questions.iter().map(|one| {
        let mut line = Given::new();
        line.insert(FIELD.to_owned(), json!(one.field));
        line.insert(REQUIRED.to_owned(), json!(one.required));
        told(&mut line, LABELS, one.labels.as_ref());
        told(&mut line, HELP, one.help.as_ref());
        line
    });
    lines.collect()
}

fn preset_lines(presets: &Map<String, Value>) -> Vec<Given> {
    let lines = presets.iter().map(|(field, value)| {
        let value = match value {
            Value::String(_) => value.clone(),
            Value::Array(all) => {
                let all: Vec<_> = all.iter().filter_map(Value::as_str).collect();
                json!(all.join(", "))
            }
            other => json!(other.to_string()),
        };
        Given::from_iter([(FIELD.to_owned(), json!(field)), (VALUE.to_owned(), value)])
    });
    lines.collect()
}

// ---- What is asked

async fn parameters(
    tx: &mut TenantTx,
    module: &str,
    object: &str,
    is_new: bool,
) -> Result<Vec<Parameter>> {
    let languages = culture::languages(tx).await?;
    let asked = |key: &str, names: Names, kind| Parameter::new(key, names, GENERAL, kind);
    let needs = crm_schemas::needs_of(tx, module).await?;
    let records = tx.records().await?;
    let objects = records.iter().filter(|one| {
        let is_known = one.object.properties.is_some();
        is_known && store::is_in_reach(module, &needs, one.object.name)
    });
    let objects = objects.map(|one| ParameterChoice::new(one.object.name, one.object.names));
    let objects = objects.collect();
    let (mut rules, mut fields, mut listed) = (Vec::new(), Vec::new(), Vec::new());
    if let Some(record) = Record::find(tx, object).await? {
        let record = record.within(module, &needs);
        let all = store::rules(tx, &record).await?.into_iter();
        rules.extend(all.map(|(key, labels)| ParameterChoice::new(key, labels)));
        for field in record.asked() {
            fields.push(ParameterChoice::new(&field.key, field.labels.clone()));
        }
        for asked in crate::asking::offered(tx, &record).await? {
            // The countries are those that everyone knows.
            if !asked.choices.is_empty() && asked.choices.len() <= 100 {
                let keys: Vec<_> = asked.choices.iter().map(|one| one.key.as_str()).collect();
                let keys = keys.join(" | ");
                listed.push(Labels::in_every_language(&format!(
                    "{}: {keys}.",
                    asked.field
                )));
            }
        }
    }
    let field = || asked(FIELD, words::FIELD, ParameterKind::Choice).choices(fields.clone());
    let mut of_question = vec![field().required()];
    let label = (LABELS, words::ASKED);
    let help = Some(words::ASKED_HELP);
    of_question.extend(in_each(&languages, label, ParameterKind::Text, help));
    of_question.extend(in_each(
        &languages,
        (HELP, words::HELP),
        ParameterKind::Text,
        None,
    ));
    of_question.push(asked(REQUIRED, words::REQUIRED, ParameterKind::YesNo));
    let values: Vec<_> = [words::PRESETS_HELP.into()]
        .into_iter()
        .chain(listed)
        .collect();

    let mut all = crm_schemas::asked_names(&languages, is_new);
    all.push(crm_schemas::asked_key(is_new));
    all.push(
        asked(OBJECT, words::OBJECT, ParameterKind::Choice)
            .choices(objects)
            .required()
            .help(words::OBJECT_HELP),
    );
    all.push(
        asked(RULE, words::RULE, ParameterKind::Choice)
            .choices(rules)
            .help(words::RULE_HELP),
    );
    let questions = asked(QUESTIONS, words::QUESTIONS, ParameterKind::Lines)
        .columns(of_question)
        .help(words::QUESTIONS_HELP);
    // Those that are there stay until others are given.
    all.push(Parameter {
        required: is_new,
        ..questions
    });
    all.push(
        asked(PRESETS, words::PRESETS, ParameterKind::Lines)
            .columns(vec![
                field().required(),
                asked(VALUE, words::VALUE, ParameterKind::Text),
            ])
            .help(together(&values)),
    );
    let long = ParameterKind::LongText;
    all.extend(in_each(&languages, (THANKS, words::THANKS), long, None));
    all.push(asked(PAGE, words::THE_PAGE, ParameterKind::Text).help(words::THE_PAGE_HELP));
    all.extend(in_each(&languages, (CLOSED, words::CLOSED), long, None));
    let help = Some(words::CONSENT_TEXT_HELP);
    all.extend(in_each(
        &languages,
        (CONSENT, words::CONSENT_TEXT),
        long,
        help,
    ));
    all.push(asked(
        CONSENT_REQUIRED,
        words::CONSENT_REQUIRED,
        ParameterKind::YesNo,
    ));
    let others = Language::ALL
        .iter()
        .filter(|one| Some(*one) != languages.first());
    let others = others.map(|one| ParameterChoice::new(one.code(), one.names()));
    all.push(
        asked(LANGUAGES, words::LANGUAGES, ParameterKind::Choices)
            .choices(others.collect())
            .help(words::LANGUAGES_HELP),
    );
    all.push(
        asked(CAMPAIGN, words::KEEP_CAMPAIGN, ParameterKind::YesNo).help(words::KEEP_CAMPAIGN_HELP),
    );
    Ok(all)
}

// ---- Where it is done

async fn found(tx: &mut TenantTx, site: &Site) -> Result<Option<Form>> {
    let Site::Element(element) = site else {
        return Ok(None);
    };
    if element.kind != Of::PublicForm {
        return Ok(None);
    }
    match store::find(tx, element.id).await {
        Ok(form) => Ok(Some(form)),
        Err(Error::NotFound) => Ok(None),
        Err(error) => Err(error),
    }
}

pub async fn deeds(tx: &mut TenantTx, site: &Site) -> Result<Vec<Deed>> {
    let all = if let Site::Module { id, .. } = site {
        let modules = crm_schemas::every_module(tx).await?;
        let mut modules = modules.iter();
        if !modules.any(|one| one.id == *id && one.archived_at.is_none()) {
            return Ok(Vec::new());
        }
        vec![(ADD_A_FORM, FormDeed::Add)]
    } else if found(tx, site).await?.is_some() {
        vec![(UPDATE, FormDeed::Change), (DELETE, FormDeed::Delete)]
    } else {
        return Ok(Vec::new());
    };
    let lock = module_lock(tx).await?;
    let is_allowed = tx.context().allows(CREATE_MODULES);
    let all = all.into_iter().map(|(key, one)| Deed {
        is_allowed,
        off: lock.as_ref().map(|lock| Error::conflict(lock.told())),
        ..Deed::new(key, one.names(), None)
    });
    Ok(all.collect())
}

pub async fn form(
    tx: &mut TenantTx,
    site: &Site,
    key: &str,
    given: &Given,
) -> Result<Option<Asked>> {
    let object = text(given, OBJECT);
    let (parameters, start, version) = match (key, site) {
        (ADD_A_FORM, Site::Module { key, .. }) => {
            let all = parameters(tx, key, object.unwrap_or_default(), true).await?;
            let made = text(given, "labels.en").map(key_of);
            let start = Given::from_iter([("key".to_owned(), json!(made))]);
            (all, start, None)
        }
        (UPDATE, _) => {
            let Some(form) = found(tx, site).await? else {
                return Ok(None);
            };
            let object = object.unwrap_or(&form.object);
            let all = parameters(tx, &form.module, object, false).await?;
            let (version, key) = (form.version, form.key.clone());
            let mut start = values_of(form.into_input());
            start.insert("key".to_owned(), json!(key));
            (all, start, Some(version))
        }
        (DELETE, _) => {
            let version = found(tx, site).await?.map(|form| form.version);
            return Ok(version.map(|version| Asked {
                version: Some(version.to_string()),
                ..Asked::default()
            }));
        }
        _ => return Ok(None),
    };
    Ok(Some(Asked {
        groups: crm_schemas::asked_groups(&parameters),
        parameters,
        start,
        version: version.map(|version| version.to_string()),
        ..Asked::default()
    }))
}

/// What the screen asks before it deletes one. What refuses it is told now.
pub async fn confirmation(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Labels>> {
    if key != DELETE {
        return Ok(None);
    }
    let Some(form) = found(tx, site).await? else {
        return Ok(None);
    };
    crm_schemas::enter_module(tx).await?;
    store::delete(tx, form.id).await?;
    Ok(Some(words::GOES_AWAY.into()))
}

// ---- Doing it

fn key_of(name: &str) -> String {
    let key = crm_schemas::object_key(name);
    let key = key.get(..crate::form::MAX_KEY).unwrap_or(&key);
    key.trim_end_matches('_').to_owned()
}

fn lines<'a>(given: &'a Given, name: &str) -> Option<Vec<&'a Given>> {
    let lines = given.get(name)?.as_array()?;
    Some(lines.iter().filter_map(Value::as_object).collect())
}

/// A value of the kind of its field. One that is not stays a text, which is refused where it
/// is checked.
fn constant_of(field: Option<&Field>, text: &str) -> Value {
    let kind = field.map(|field| field.kind);
    let read = match kind {
        Some(Kind::Number) => text.trim().parse().ok().map(Value::Number),
        Some(Kind::Boolean) => text.trim().parse().ok().map(Value::Bool),
        Some(Kind::List) if field.is_some_and(|field| field.multiple) => {
            let all = text.split(',').map(str::trim);
            Some(all.filter(|one| !one.is_empty()).collect())
        }
        _ => None,
    };
    read.unwrap_or_else(|| json!(text))
}

/// What is given, on what was there. Questions that are given replace all those before;
/// presets are added, and an empty one goes away.
fn read(before: Option<FormInput>, record: &Record, object: &str, given: &Given) -> FormInput {
    let old = before.as_ref().filter(|form| form.object == object);
    let questions = match lines(given, QUESTIONS).filter(|all| !all.is_empty()) {
        Some(lines) => {
            let lines = lines.into_iter().map(|line| Question {
                field: text(line, FIELD).unwrap_or_default().to_owned(),
                labels: texts(line, LABELS),
                help: texts(line, HELP),
                required: is(line, REQUIRED),
            });
            lines.collect()
        }
        None => old.map(|form| form.questions.clone()).unwrap_or_default(),
    };
    let mut presets = old.map(|form| form.presets.clone()).unwrap_or_default();
    for line in lines(given, PRESETS).unwrap_or_default() {
        let field = text(line, FIELD).unwrap_or_default();
        let value = text(line, VALUE).map(|text| constant_of(record.field(field), text));
        // The empty ones are not saved.
        presets.insert(field.to_owned(), value.unwrap_or_default());
    }
    let languages = given.get(LANGUAGES).cloned();
    let languages = languages.and_then(|all| serde_json::from_value(all).ok());
    FormInput {
        labels: given_texts(given, LABELS, &Language::ALL),
        object: object.to_owned(),
        rule: text(given, RULE).map(str::to_owned),
        questions,
        presets,
        languages: languages.unwrap_or_default(),
        thanks: texts(given, THANKS),
        page: text(given, PAGE).map(str::to_owned),
        closed: texts(given, CLOSED),
        consent: texts(given, CONSENT).map(|text| Consent {
            text,
            required: is(given, CONSENT_REQUIRED),
        }),
        campaign: is(given, CAMPAIGN),
    }
}

/// Where a program said what is refused: `presets[1].value` for `presets.extended.city`.
fn told_at(path: &str, given: &Given) -> String {
    if let Some(language) = path.strip_prefix("consent.text.") {
        return format!("{CONSENT}.{language}");
    }
    let Some(field) = path.strip_prefix("presets.") else {
        return path.to_owned();
    };
    let lines = lines(given, PRESETS).unwrap_or_default();
    let mut lines = lines.into_iter();
    match lines.position(|line| text(line, FIELD) == Some(field)) {
        Some(rank) => format!("{PRESETS}[{rank}].{VALUE}"),
        None => path.to_owned(),
    }
}

/// What nothing gives to a new record is told at once.
fn note(record: &Record, form: &Form, more: Option<Names>) -> Option<Labels> {
    let input = form.clone().into_input();
    let lacks: Vec<_> = record.lacks(&input).collect();
    let mut note: Vec<Labels> = more.into_iter().map(Labels::from).collect();
    if !lacks.is_empty() {
        note.push(Labels::in_each(|language| {
            let names: Vec<_> = lacks
                .iter()
                .map(|one| said(&one.labels, language))
                .collect();
            words::LACKS
                .get(language)
                .replace("{fields}", &names.join(", "))
        }));
    }
    (!note.is_empty()).then(|| together(&note))
}

pub async fn build(
    tx: &mut TenantTx,
    known: &'static [Table],
    site: &Site,
    key: &str,
    given: &Given,
) -> Result<Option<Built>> {
    let (before, module) = match (key, site) {
        (ADD_A_FORM, Site::Module { key, .. }) => (None, key.clone()),
        (UPDATE | DELETE, _) => match found(tx, site).await? {
            Some(form) => (Some(form.clone()), form.module),
            None => return Ok(None),
        },
        _ => return Ok(None),
    };
    crm_schemas::enter_module(tx).await?;
    if let (DELETE, Some(form)) = (key, &before) {
        store::delete(tx, form.id).await?;
        return Ok(Some(form.id.into()));
    }
    let Some(object) = text(given, OBJECT) else {
        let error = Error::invalid(Common::Required);
        let field = OBJECT.to_owned();
        return Ok(Some(Built::Wrong(vec![Wrong { field, error }])));
    };
    let record = Record::find(tx, object).await?.ok_or_else(gone)?;
    let old = before.clone().map(Form::into_input);
    let input = read(old, &record, object, given);
    let saved = match &before {
        Some(form) => store::update(tx, known, form.id, form.version, input).await,
        None => {
            let key = key_of(text(given, "labels.en").unwrap_or_default());
            store::create(tx, known, &module, &key, input).await
        }
    };
    let form = match saved {
        Ok(form) => form,
        Err(error) => {
            let Some(field) = error.field().map(|path| told_at(path, given)) else {
                return Err(error);
            };
            return Ok(Some(Built::Wrong(vec![Wrong { field, error }])));
        }
    };
    let made = before.is_none().then_some(words::MADE);
    Ok(Some(Built::Done {
        id: form.id,
        parts: None,
        note: note(&record, &form, made),
    }))
}

// ---- Opening one

fn section(key: &str, names: Names, columns: Vec<Column>, lines: Vec<Given>) -> Section {
    let lines: Vec<_> = lines
        .into_iter()
        .map(|values| Line { id: None, values })
        .collect();
    let total = i64::try_from(lines.len()).unwrap_or(i64::MAX);
    Section {
        key: key.to_owned(),
        names: names.into(),
        table: Shown {
            object: None,
            columns,
            lines: Lines { lines, total },
        },
        opens: false,
        on_request: false,
    }
}

/// A text in several languages, as one value.
fn whole(line: &mut Given, name: &str, labels: Option<&Labels>) {
    line.retain(|key, _| !key.starts_with(&format!("{name}.")));
    line.insert(name.to_owned(), json!(labels));
}

pub async fn detail(tx: &mut TenantTx, element: &Element) -> Result<Option<Detail>> {
    if element.kind != Of::PublicForm {
        return Ok(None);
    }
    let Some(form) = found(tx, &Site::Element(element.clone())).await? else {
        return Ok(Some(Detail::default()));
    };
    let event = form.event.clone();
    let form = form.into_input();
    let mut values = values_of(form.clone());
    values.insert("event".to_owned(), json!(format!("event.{event}")));
    whole(&mut values, THANKS, form.thanks.as_ref());
    whole(&mut values, CLOSED, form.closed.as_ref());
    whole(
        &mut values,
        CONSENT,
        form.consent.as_ref().map(|one| &one.text),
    );
    let languages: Vec<_> = form.languages.iter().map(|one| one.code()).collect();
    values.insert(LANGUAGES.to_owned(), json!(languages.join(", ")));
    for name in [QUESTIONS, PRESETS] {
        values.remove(name);
    }
    values.retain(|key, _| !key.starts_with("labels."));
    let mut questions = question_lines(&form.questions);
    for (line, question) in questions.iter_mut().zip(&form.questions) {
        whole(line, LABELS, question.labels.as_ref());
        whole(line, HELP, question.help.as_ref());
    }
    let column = |key: &str, names: Names, kind: Told| Column::new(key, names, kind);
    Ok(Some(Detail {
        columns: vec![
            column("event", words::EVENT, Told::Text),
            column(OBJECT, words::OBJECT, Told::Text),
            column(RULE, words::RULE, Told::Text),
            column(THANKS, words::THANKS, Told::Labels),
            column(PAGE, words::THE_PAGE, Told::Text),
            column(CLOSED, words::CLOSED, Told::Labels),
            column(CONSENT, words::CONSENT_TEXT, Told::Labels),
            column(CONSENT_REQUIRED, words::CONSENT_REQUIRED, Told::Boolean),
            column(LANGUAGES, words::LANGUAGES, Told::Text),
            column(CAMPAIGN, words::KEEP_CAMPAIGN, Told::Boolean),
        ],
        values,
        sections: vec![
            section(
                QUESTIONS,
                words::QUESTIONS,
                vec![
                    column(FIELD, words::FIELD, Told::Text),
                    column(LABELS, words::ASKED, Told::Labels),
                    column(HELP, words::HELP, Told::Labels),
                    column(REQUIRED, words::REQUIRED, Told::Boolean),
                ],
                questions,
            ),
            section(
                PRESETS,
                words::PRESETS,
                vec![
                    column(FIELD, words::FIELD, Told::Text),
                    column(VALUE, words::VALUE, Told::Text),
                ],
                preset_lines(&form.presets),
            ),
        ],
        rows: Vec::new(),
    }))
}

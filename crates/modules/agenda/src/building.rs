//! What a program does with the dates that have an event leave: the same as on the page of the
//! event.

use crm_guards::{Catalogue, Guard};
use crm_kernel::building::{Built, Form, Parts, Site, Wrong};
use crm_kernel::culture::{Labels, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{Detail, Element, Kind as Of, Section};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterKind};
use crm_kernel::views::{Column, Kind as Told, Line, Lines, Table};
use crm_kernel::{Error, Reason as Common, Result, TenantTx, uses};
use crm_presets::Fill;
use crm_schemas::{
    BusinessEvent, CREATE_MODULES, Definition, Field, FieldType, GENERAL, check_confirmed,
    confirmed, listening_to, module_lock, together,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use ts_rs::TS;
use uuid::Uuid;

use crate::building_words::{self as words, rule_name, said};
use crate::choices::{self, Object, PlaceView};
use crate::rule::{DateRuleInput, Fills, Place, Rule, Side, Unit, WhenPast};
use crate::{RULES, Reason, store};

/// What can be done with a date: the buttons of its screen, and what a program is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DateDeed {
    Add,
    Change,
    Delete,
}

impl DateDeed {
    pub const fn names(self) -> Names {
        match self {
            Self::Add => words::ADD,
            Self::Change => words::CHANGE,
            Self::Delete => words::DELETE,
        }
    }
}

const ADD_DATE: &str = "add_date";
const UPDATE: &str = "update";
const DELETE: &str = "delete";

const OBJECT: &str = "object";
const FIELD: &str = "field";
const AMOUNT: &str = "amount";
const UNIT: &str = "unit";
const SIDE: &str = "side";
const AT: &str = "at";
const TIMEZONE: &str = "timezone";
const GUARD: &str = "guard";
const WHEN_PAST: &str = "when_past";
const VALUES: &str = "values";
const VALUE: &str = "value";
const SOURCE: &str = "source";

const UNITS: [(&str, Names); 3] = [
    ("day", words::UNITS[0]),
    ("week", words::UNITS[1]),
    ("month", words::UNITS[2]),
];
const SIDES: [(&str, Names); 2] = [("before", words::SIDES[0]), ("after", words::SIDES[1])];
const PASTS: [(&str, Names); 2] = [("nothing", words::PASTS[0]), ("send", words::PASTS[1])];

type Given = Map<String, Value>;

fn text<'a>(given: &'a Given, name: &str) -> Option<&'a str> {
    let text = given.get(name)?.as_str()?.trim();
    (!text.is_empty()).then_some(text)
}

fn named<T: DeserializeOwned>(given: &Given, name: &str) -> Option<T> {
    serde_json::from_value(given.get(name)?.clone()).ok()
}

// ---- Where it is done

enum At {
    /// For a new one.
    Event(String),
    Rule(Box<Rule>),
}

async fn at(tx: &mut TenantTx, site: &Site) -> Result<Option<At>> {
    let Site::Element(element) = site else {
        return Ok(None);
    };
    Ok(match element.kind {
        Of::Event if element.table.is_some() && element.archived_at.is_none() => {
            element.key.clone().map(At::Event)
        }
        Of::DateRule => found(tx, element.id).await?.map(|one| At::Rule(one.into())),
        _ => None,
    })
}

async fn found(tx: &mut TenantTx, id: Uuid) -> Result<Option<Rule>> {
    match store::find(tx, id).await {
        Ok(rule) => Ok(Some(rule)),
        Err(Error::NotFound) => Ok(None),
        Err(error) => Err(error),
    }
}

/// « 30 jours avant Date de fin », with the name of today.
fn name_of(catalogue: &Catalogue, rule: &Rule) -> Labels {
    let mut dates = choices::dates(catalogue, &rule.object);
    let date = dates.find(|date| date.key == rule.field);
    let date = date.map_or(&rule.labels, |date| &date.labels);
    rule_name(rule.amount, rule.unit, rule.side, date)
}

pub async fn element(tx: &mut TenantTx, id: Uuid) -> Result<Option<Element>> {
    let Some(rule) = found(tx, id).await? else {
        return Ok(None);
    };
    let catalogue = Catalogue::load(tx).await?;
    Ok(Some(Element {
        id,
        table: Some(RULES),
        kind: Of::DateRule,
        key: None,
        labels: name_of(&catalogue, &rule),
        module: Some(rule.module),
        supplied: false,
        archived_at: None,
    }))
}

// ---- What there is, as it is given

fn place_key(place: &Place) -> String {
    let link = place.link.as_deref().unwrap_or_default();
    format!("{}:{link}", place.object)
}

/// A value as a text, whatever its kind.
fn typed(value: &Value) -> Value {
    match value {
        Value::Null | Value::String(_) => value.clone(),
        Value::Array(all) => {
            let all = all.iter().map(typed);
            let all: Vec<_> = all
                .map(|one| one.as_str().unwrap_or_default().to_owned())
                .collect();
            json!(all.join(", "))
        }
        other => json!(other.to_string()),
    }
}

fn value_lines(values: &Fills) -> Vec<Given> {
    let all = values.iter().map(|(field, fill)| {
        let (way, value) = match fill {
            Fill::Copy { source } => (SOURCE, json!(source)),
            Fill::Constant { value } => (VALUE, typed(value)),
            // Nothing else is ever saved.
            _ => (VALUE, Value::Null),
        };
        Given::from_iter([(FIELD.to_owned(), json!(field)), (way.to_owned(), value)])
    });
    all.collect()
}

fn told(input: &DateRuleInput) -> Given {
    let all = json!({
        OBJECT: input.object, FIELD: input.field, AMOUNT: input.amount, UNIT: input.unit,
        SIDE: input.side, AT: input.at, TIMEZONE: input.timezone.as_ref().map(place_key),
        GUARD: input.guard, WHEN_PAST: input.when_past, VALUES: value_lines(&input.values),
    });
    let mut all = all.as_object().cloned().unwrap_or_default();
    all.retain(|_, value| !value.is_null() && value != "");
    all
}

/// What the screen starts with, but for what has to be said.
fn usual() -> Given {
    let all = json!({
        UNIT: Unit::Day, SIDE: Side::Before, AT: "08:00", WHEN_PAST: WhenPast::Nothing,
    });
    all.as_object().cloned().unwrap_or_default()
}

/// On other records, nothing of the present ones is left: only what never changes.
fn moved_to(mut input: DateRuleInput, object: &str) -> DateRuleInput {
    if input.object != object {
        input.object = object.to_owned();
        input.field.clear();
        input.timezone = None;
        input.guard = None;
        let is_fixed = |fill: &Fill| matches!(fill, Fill::Constant { .. });
        input.values.retain(|_, fill| is_fixed(fill));
    }
    input
}

// ---- What is asked

/// All that a date of an event can use.
struct Board {
    event: BusinessEvent,
    fields: Definition,
    objects: Vec<Object>,
    /// Those of the modules that this one does not need, when they have a date.
    far: Vec<ParameterChoice>,
    guards: Vec<Guard>,
    catalogue: Catalogue,
}

impl Board {
    async fn load(tx: &mut TenantTx, event: &str) -> Result<Self> {
        let (event, fields) = store::event(tx, event).await?;
        let objects = {
            let fields: Vec<_> = fields.active_fields().collect();
            choices::all(tx, &event, &fields).await?
        };
        let catalogue = Catalogue::load(tx).await?;
        let far = catalogue.records().iter().filter_map(|record| {
            let object = record.object.name;
            let is_near = objects.iter().any(|one| one.object == object);
            let mut dates = choices::dates(&catalogue, object);
            if is_near || !dates.any(|date| !date.archived) {
                return None;
            }
            let module = crm_schemas::block_of(object).to_owned();
            let off = Error::invalid(Reason::DateOutOfReach { module });
            Some(ParameterChoice::new(object, record.object.names).off(Some(&off)))
        });
        let far = far.collect();
        let guards = crm_guards::all(tx).await?.into_iter();
        Ok(Self {
            event,
            fields,
            objects,
            far,
            guards: guards.filter(|one| one.other.is_none()).collect(),
            catalogue,
        })
    }

    fn object(&self, object: &str) -> Option<&Object> {
        self.objects.iter().find(|one| one.object == object)
    }

    fn places(&self, object: &str) -> impl Iterator<Item = &PlaceView> {
        self.object(object).into_iter().flat_map(|one| &one.places)
    }

    /// `now`: what is there, which can still be chosen even if it is put aside.
    fn parameters(&self, object: &str, now: Option<&Rule>) -> Vec<Parameter> {
        let asked = |key: &str, names: Names, kind: ParameterKind| {
            Parameter::new(key, names, GENERAL, kind)
        };
        let choice = |key: &str, names: Names, all: Vec<ParameterChoice>| {
            asked(key, names, ParameterKind::Choice).choices(all)
        };
        let listed = |key: &str, names: Names, all: &[(&str, Names)]| {
            let all = all.iter();
            let all = all.map(|(key, names)| ParameterChoice::new(*key, *names));
            choice(key, names, all.collect()).required()
        };
        let now = now.filter(|rule| rule.object == object);
        let with = |mut all: Vec<ParameterChoice>, key: Option<String>, names: Labels| {
            if let Some(key) = key.filter(|key| !all.iter().any(|one| one.value == *key)) {
                all.push(ParameterChoice::new(key, names));
            }
            all
        };

        let objects = self.objects.iter().filter(|one| !one.dates.is_empty());
        let objects = objects.map(|one| ParameterChoice::new(one.object, one.one.clone()));
        let objects = objects.chain(self.far.iter().cloned()).collect();
        let one = self.catalogue.record(object).ok();
        let one = one.map_or_else(
            || Labels::in_every_language(object),
            |record| record.object.names.into(),
        );
        let objects = with(objects, now.map(|rule| rule.object.clone()), one);

        let dates = self.object(object).into_iter().flat_map(|one| &one.dates);
        let dates = dates.map(|one| ParameterChoice::new(&one.key, one.labels.clone()));
        let labels = now.map(|rule| rule.labels.clone()).unwrap_or_default();
        let dates = with(dates.collect(), now.map(|rule| rule.field.clone()), labels);

        let places = self.places(object).map(|place| {
            let names = match &place.link_labels {
                Some(link) => Labels::in_each(|language| {
                    let sentence = words::OF_LINK.get(language);
                    let sentence = sentence.replace("{one}", said(&place.one, language));
                    sentence.replace("{link}", said(link, language))
                }),
                None => Labels::in_each(|language| {
                    let sentence = words::OF_RECORD.get(language);
                    sentence.replace("{one}", said(&place.one, language))
                }),
            };
            ParameterChoice::new(place_key(&place.place), names)
        });
        let there = now.and_then(Rule::place).map(|place| place_key(&place));
        let names = Labels::in_every_language(there.as_deref().unwrap_or_default());
        let places = with(places.collect(), there, names);

        let guards = self.guards.iter().filter(|guard| guard.object == object);
        let guards = guards.map(|one| ParameterChoice::new(&one.key, one.labels.clone()));
        let there = now.and_then(|rule| rule.guard.clone());
        let names = Labels::in_every_language(there.as_deref().unwrap_or_default());
        let guards = with(guards.collect(), there, names);

        let mut all = vec![
            choice(OBJECT, words::OBJECT, objects)
                .required()
                .help(words::OBJECT_HELP),
            choice(FIELD, words::FIELD, dates)
                .required()
                .help(words::FIELD_HELP),
            asked(AMOUNT, words::AMOUNT, ParameterKind::Number)
                .required()
                .help(words::AMOUNT_HELP),
            listed(UNIT, words::UNIT, &UNITS),
            listed(SIDE, words::SIDE, &SIDES),
            asked(AT, words::AT, ParameterKind::Text)
                .required()
                .help(words::AT_HELP),
            choice(TIMEZONE, words::TIMEZONE, places).help(words::TIMEZONE_HELP),
            choice(GUARD, words::GUARD, guards).help(words::GUARD_HELP),
            listed(WHEN_PAST, words::WHEN_PAST, &PASTS).help(words::WHEN_PAST_HELP),
        ];
        if self.fields.active_fields().next().is_some() {
            all.push(self.values(object));
        }
        all
    }

    /// The fields of the event, and what each can have.
    fn values(&self, object: &str) -> Parameter {
        let asked = |key: &str, names: Names, kind| Parameter::new(key, names, GENERAL, kind);
        let fields = self.fields.active_fields();
        let fields = fields.map(|one| ParameterChoice::new(&one.key, one.labels.clone()));
        let sources = || self.object(object).into_iter().flat_map(|one| &one.sources);
        let suits = self.fields.active_fields().map(|field| {
            let all = sources().filter(|one| one.suits.contains(&field.key));
            let all: Vec<_> = all.map(|one| one.key.as_str()).collect();
            Labels::in_each(|language| {
                let name = said(&field.labels, language);
                let required = match field.required {
                    true => format!(", {}", words::REQUIRED.get(language)),
                    false => String::new(),
                };
                let source = match all.is_empty() {
                    true => String::new(),
                    false => format!(", source = {}", all.join(" | ")),
                };
                format!("{} ({name}{required}) : value{source}.", field.key)
            })
        });
        let help: Vec<_> = [words::VALUES_HELP.into()]
            .into_iter()
            .chain(suits)
            .collect();
        asked(VALUES, words::VALUES, ParameterKind::Lines)
            .columns(vec![
                asked(FIELD, words::ONE_FIELD, ParameterKind::Choice).choices(fields.collect()),
                asked(SOURCE, words::SOURCE, ParameterKind::Text),
                asked(VALUE, words::VALUE, ParameterKind::Text).help(words::VALUE_HELP),
            ])
            .help(together(&help))
    }
}

pub async fn deeds(tx: &mut TenantTx, site: &Site) -> Result<Vec<Deed>> {
    let all = match at(tx, site).await? {
        None => return Ok(Vec::new()),
        Some(At::Event(_)) => vec![(ADD_DATE, DateDeed::Add)],
        Some(At::Rule(_)) => vec![(UPDATE, DateDeed::Change), (DELETE, DateDeed::Delete)],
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

fn form_of(parameters: Vec<Parameter>, start: Given, version: Option<i32>) -> Form {
    Form {
        groups: crm_schemas::asked_groups(&parameters),
        parameters,
        start,
        version: version.map(|version| version.to_string()),
        ..Form::default()
    }
}

pub async fn form(
    tx: &mut TenantTx,
    site: &Site,
    key: &str,
    given: &Given,
) -> Result<Option<Form>> {
    Ok(Some(match (key, at(tx, site).await?) {
        (ADD_DATE, Some(At::Event(event))) => {
            let board = Board::load(tx, &event).await?;
            let object = text(given, OBJECT).unwrap_or_default();
            form_of(board.parameters(object, None), usual(), None)
        }
        (UPDATE, Some(At::Rule(rule))) => {
            let board = Board::load(tx, &rule.event).await?;
            let object = text(given, OBJECT).unwrap_or(&rule.object).to_owned();
            let parameters = board.parameters(&object, Some(&rule));
            let version = Some(rule.version);
            let start = told(&moved_to(rule.into_input(), &object));
            form_of(parameters, start, version)
        }
        (DELETE, Some(At::Rule(rule))) => {
            let asked = confirmed(&[words::CANCELLED.into()]).into_iter().collect();
            form_of(asked, Given::new(), Some(rule.version))
        }
        _ => return Ok(None),
    }))
}

pub fn confirmation(site: &Site, key: &str) -> Option<Labels> {
    let is_rule = matches!(site, Site::Element(element) if element.kind == Of::DateRule);
    (is_rule && key == DELETE).then(|| words::CANCELLED.into())
}

// ---- Doing it

/// A value of the kind of its field. One that is not stays a text, which is refused where it is
/// checked.
fn constant_of(field: &Field, value: &Value) -> Value {
    let read = |text: &str| {
        let text = text.trim();
        let read = match field.field_type {
            FieldType::Number => text.parse().ok().map(Value::Number),
            FieldType::Boolean => text.parse().ok().map(Value::Bool),
            _ => None,
        };
        read.unwrap_or_else(|| json!(text))
    };
    match value.as_str() {
        Some(text) if field.multiple => {
            let all = text.split(',').filter(|one| !one.trim().is_empty());
            all.map(read).collect()
        }
        Some(text) => read(text),
        None => value.clone(),
    }
}

/// The line that says each field.
type Lined = Vec<(String, usize)>;

/// Adds to what there is what the lines say.
fn read_values(board: &Board, values: &mut Fills, given: &Given, wrong: &mut Vec<Wrong>) -> Lined {
    let mut lined = Lined::new();
    // Of a field that the event no longer has.
    let known = |key: &str| board.fields.active_fields().find(|field| field.key == key);
    values.retain(|key, _| known(key).is_some());
    let lines = given.get(VALUES).and_then(Value::as_array);
    for (rank, line) in lines.into_iter().flatten().enumerate() {
        let Some(line) = line.as_object() else {
            continue;
        };
        let mut refuse = |error: Error| {
            let field = format!("{VALUES}[{rank}].{FIELD}");
            wrong.push(Wrong { field, error });
        };
        let Some(key) = text(line, FIELD) else {
            refuse(Error::invalid(Common::Required));
            continue;
        };
        let Some(field) = known(key) else {
            refuse(Error::invalid(Reason::UnknownEventField));
            continue;
        };
        let fill = match (text(line, SOURCE), line.get(VALUE)) {
            (Some(source), _) => Some(Fill::Copy {
                source: source.to_owned(),
            }),
            (None, Some(value)) if !value.is_null() && value != "" => Some(Fill::Constant {
                value: constant_of(field, value),
            }),
            _ => None,
        };
        lined.push((key.to_owned(), rank));
        match fill {
            Some(fill) => values.insert(key.to_owned(), fill),
            None => values.remove(key),
        };
    }
    lined
}

/// Where a field of the event was said.
fn told_at(path: &str, lined: &Lined, values: &Fills) -> String {
    let field = path.strip_prefix("values.").map(|rest| {
        let rest = rest.split(['.', '[']).next();
        rest.unwrap_or_default()
    });
    let Some(field) = field else {
        return path.to_owned();
    };
    let line = lined.iter().rev().find(|(key, _)| key == field);
    let Some((_, rank)) = line else {
        return format!("{VALUES}.{field}");
    };
    let column = match values.get(field) {
        Some(Fill::Copy { .. }) => SOURCE,
        _ => VALUE,
    };
    format!("{VALUES}[{rank}].{column}")
}

/// What is given, and all that is refused of it before it is saved.
fn read(
    board: &Board,
    before: Option<DateRuleInput>,
    given: &Given,
) -> (DateRuleInput, Vec<Wrong>) {
    let owned = |name: &str| text(given, name).unwrap_or_default().to_owned();
    let object = owned(OBJECT);
    let mut wrong = Vec::new();
    let before = before.map(|input| moved_to(input, &object));
    let place = text(given, TIMEZONE).and_then(|key| {
        let there = before.as_ref().and_then(|input| input.timezone.clone());
        let mut places = board
            .places(&object)
            .map(|one| one.place.clone())
            .chain(there);
        places.find(|place| place_key(place) == key)
    });
    // What is no such number is refused as one that is out of range.
    let amount = given.get(AMOUNT).and_then(Value::as_f64);
    let amount = amount.filter(|amount| amount.fract() == 0.0);
    let amount = amount.and_then(|amount| format!("{amount:.0}").parse().ok());
    let mut values = before.map(|input| input.values).unwrap_or_default();
    let lined = read_values(board, &mut values, given, &mut wrong);
    let input = DateRuleInput {
        field: owned(FIELD),
        amount: amount.unwrap_or(-1),
        unit: named(given, UNIT).unwrap_or(Unit::Day),
        side: named(given, SIDE).unwrap_or(Side::Before),
        at: owned(AT),
        timezone: place,
        guard: text(given, GUARD).map(str::to_owned),
        when_past: named(given, WHEN_PAST).unwrap_or(WhenPast::Nothing),
        values,
        object,
    };
    let refused = store::wrong_values(&board.catalogue, &board.fields, &input);
    let all = input.wrongs().into_iter().chain(refused);
    wrong.extend(all.map(|error| Wrong {
        field: told_at(error.field().unwrap_or_default(), &lined, &input.values),
        error,
    }));
    (input, wrong)
}

/// What became of the fields of the event.
fn parts(before: &Fills, after: &Fills) -> Parts {
    let mut parts = Parts::default();
    for (key, fill) in after {
        let among = match before.get(key) {
            None => &mut parts.added,
            Some(one) if one == fill => &mut parts.kept,
            Some(_) => &mut parts.changed,
        };
        among.push(key.clone());
    }
    let gone = before.keys().filter(|key| !after.contains_key(*key));
    parts.removed = gone.cloned().collect();
    parts
}

pub async fn build(
    tx: &mut TenantTx,
    site: &Site,
    key: &str,
    values: &Given,
) -> Result<Option<Built>> {
    if ![ADD_DATE, UPDATE, DELETE].contains(&key) {
        return Ok(None);
    }
    Ok(Some(match (key, at(tx, site).await?) {
        (ADD_DATE, Some(At::Event(event))) => {
            crm_schemas::enter_module(tx).await?;
            uses::lock(tx).await?;
            let board = Board::load(tx, &event).await?;
            let (input, wrong) = read(&board, None, values);
            if !wrong.is_empty() {
                return Ok(Some(Built::Wrong(wrong)));
            }
            let made = store::create(tx, &board.event.key, input).await?;
            let mut note = vec![words::ADDED.into()];
            if listening_to(tx, &board.event.key).await?.is_empty() {
                note.push(crm_schemas::NOBODY_LISTENS.into());
            }
            Built::Done {
                id: made.id,
                parts: Some(parts(&Fills::new(), &made.values)),
                note: Some(together(&note)),
            }
        }
        (UPDATE, Some(At::Rule(rule))) => {
            crm_schemas::enter_module(tx).await?;
            uses::lock(tx).await?;
            let board = Board::load(tx, &rule.event).await?;
            let before = rule.values.clone();
            let (id, version) = (rule.id, rule.version);
            let (input, wrong) = read(&board, Some(rule.into_input()), values);
            if !wrong.is_empty() {
                return Ok(Some(Built::Wrong(wrong)));
            }
            let saved = store::update(tx, id, version, input).await?;
            Built::Done {
                id,
                parts: Some(parts(&before, &saved.values)),
                note: Some(words::SAVED.into()),
            }
        }
        (DELETE, Some(At::Rule(rule))) => {
            let going: [Labels; 1] = [words::CANCELLED.into()];
            if let Some(wrong) = check_confirmed(&going, values) {
                return Ok(Some(wrong));
            }
            crm_schemas::enter_module(tx).await?;
            store::delete(tx, rule.id).await?;
            let [note] = going;
            Built::Done {
                id: rule.id,
                parts: None,
                note: Some(note),
            }
        }
        _ => return Ok(None),
    }))
}

// ---- Opening one

fn section(columns: Vec<Column>, lines: Vec<Line>) -> Section {
    let total = i64::try_from(lines.len()).unwrap_or(i64::MAX);
    Section {
        key: VALUES.to_owned(),
        names: words::VALUES.into(),
        table: Table {
            object: None,
            columns,
            lines: Lines { lines, total },
        },
        opens: false,
        on_request: false,
    }
}

pub async fn detail(tx: &mut TenantTx, element: &Element) -> Result<Option<Detail>> {
    if element.kind != Of::DateRule {
        return Ok(None);
    }
    let Some(rule) = found(tx, element.id).await? else {
        return Ok(None);
    };
    let event = rule.event.clone();
    let mut values = told(&rule.into_input());
    values.remove(VALUES);
    values.insert("event".to_owned(), json!(event));
    let rule = store::find(tx, element.id).await?;
    let lines = value_lines(&rule.values).into_iter();
    let lines = lines.map(|values| Line { id: None, values }).collect();
    let text = |key: &str, names: Names| Column::new(key, names, Told::Text);
    Ok(Some(Detail {
        columns: vec![
            text("event", words::EVENT),
            text(OBJECT, words::OBJECT),
            text(FIELD, words::FIELD),
            Column::new(AMOUNT, words::AMOUNT, Told::Number),
            text(UNIT, words::UNIT),
            text(SIDE, words::SIDE),
            text(AT, words::AT),
            text(TIMEZONE, words::TIMEZONE),
            text(GUARD, words::GUARD),
            text(WHEN_PAST, words::WHEN_PAST),
        ],
        values,
        sections: vec![section(
            vec![
                text(FIELD, words::ONE_FIELD),
                text(SOURCE, words::SOURCE),
                text(VALUE, words::VALUE),
            ],
            lines,
        )],
        rows: Vec::new(),
    }))
}

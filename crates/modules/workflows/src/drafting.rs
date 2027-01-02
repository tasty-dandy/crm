//! What a program says of a workflow, line by line, over what it already has. A line that is
//! not there changes nothing, and neither does a column that a line leaves out.
//!
//! The same lines make a whole workflow at once, and a single one of them changes a step or an
//! action: whatever is refused is told where it was said.

use std::collections::{BTreeMap, HashMap};

use crm_filling::texts;
use crm_guards::{Catalogue, Kind as Information};
use crm_kernel::building::Wrong;
use crm_kernel::culture::{Labels, Language};
use crm_kernel::{Error, Reason as Common, Result, TenantTx};
use crm_presets::{Case, Composed, Fill, Sharing, Since, Way};
use crm_schemas::{given_texts, in_given_order, labels_told};
use crm_services::{Expected, Field, FieldKind};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::Reason;
use crate::asking::Asked;
use crate::delay::{Delay, Unit};
use crate::model::{
    Action, Button, CREATE, Change, Count, Definition, Expiration, Match, Moment, Quantity,
    Records, Start, Step, Total, Transition,
};
use crate::sources::{self, RECORD};

pub type Given = Map<String, Value>;

pub const STARTS: &str = "starts";
pub const STEPS: &str = "steps";
pub const WAYS: &str = "ways";
pub const ACTIONS: &str = "actions";
pub const VALUES: &str = "values";
pub const KEY: &str = "key";

pub fn text<'a>(given: &'a Given, name: &str) -> Option<&'a str> {
    let text = given.get(name)?.as_str()?.trim();
    (!text.is_empty()).then_some(text)
}

pub fn lines_of(given: &Given, name: &str) -> Vec<Given> {
    let lines = given.get(name).and_then(Value::as_array);
    let lines = lines.into_iter().flatten().filter_map(Value::as_object);
    lines.cloned().collect()
}

/// A key as it is told: `at_least`.
fn told<T: Serialize>(one: T) -> Value {
    serde_json::to_value(one).unwrap_or_default()
}

fn named<T: DeserializeOwned>(given: &Given, name: &str) -> Option<T> {
    serde_json::from_value(given.get(name)?.clone()).ok()
}

/// A number without decimals. One that has some is out of any range.
fn whole(value: &Value) -> Option<i64> {
    let number = value.as_f64()?;
    let text = (number.fract() == 0.0).then(|| format!("{number:.0}"));
    Some(text.and_then(|text| text.parse().ok()).unwrap_or(0))
}

fn owned(given: &Given, name: &str) -> String {
    text(given, name).unwrap_or_default().to_owned()
}

// ---- Names of what has none

/// What can happen at a step, with the ranks of its cases.
pub struct Happening {
    /// Among those of the step: that of the button, or the name of the event.
    pub key: String,
    pub ranks: Vec<usize>,
}

fn free(base: &str, is_taken: impl Fn(&str) -> bool) -> String {
    if !is_taken(base) {
        return base.to_owned();
    }
    let mut others = (2u32..).map(|n| format!("{base}_{n}"));
    others.find(|key| !is_taken(key)).unwrap_or_default()
}

/// From its name in English, or in any language without it.
fn key_from(labels: &Labels, default: &str) -> String {
    let any = || labels.iter().map(|(_, name)| name).next();
    match labels.get(Language::En).or_else(any) {
        Some(name) if !name.trim().is_empty() => crm_schemas::object_key(name),
        _ => default.to_owned(),
    }
}

pub fn happenings(step: &Step) -> Vec<Happening> {
    let mut all: Vec<Happening> = Vec::new();
    for (rank, way) in step.transitions.iter().enumerate() {
        if step.lead(rank) != rank {
            continue;
        }
        let base = match (&way.button, &way.event) {
            (Some(button), _) => match &button.key {
                Some(key) => key.clone(),
                None => key_from(&button.labels, "button"),
            },
            (None, Some(event)) => event.clone(),
            (None, None) => "records".to_owned(),
        };
        let key = free(&base, |key| all.iter().any(|one| one.key == key));
        let ranks = step.cases(rank);
        all.push(Happening { key, ranks });
    }
    all
}

pub fn start_key(rank: usize) -> String {
    format!("start_{}", rank + 1)
}

pub fn happening_key(step: &str, happening: &str) -> String {
    format!("{step}/{happening}")
}

pub fn case_key(step: &str, happening: &str, rank: usize) -> String {
    format!("{step}/{happening}/{}", rank + 1)
}

/// The key of each way out of a step, in their order.
pub fn way_keys(step: &Step) -> Vec<String> {
    let mut all = vec![String::new(); step.transitions.len()];
    for one in happenings(step) {
        for (place, rank) in one.ranks.iter().enumerate() {
            all[*rank] = case_key(&step.key, &one.key, place);
        }
    }
    all
}

// ---- What there is, as lines

fn set(line: &mut Given, name: &str, value: Option<Value>) {
    if let Some(value) = value.filter(|value| !value.is_null()) {
        line.insert(name.to_owned(), value);
    }
}

fn follows_told(follows: &BTreeMap<String, String>) -> Option<Value> {
    let all: Vec<_> = follows
        .iter()
        .map(|(from, to)| format!("{from}={to}"))
        .collect();
    (!all.is_empty()).then(|| json!(all.join(", ")))
}

fn change_told(line: &mut Given, change: Option<&Change>) {
    let Some(change) = change else { return };
    set(line, "change_field", Some(json!(change.field)));
    set(line, "change_from", change.from.as_ref().map(typed));
    set(line, "change_to", change.to.as_ref().map(typed));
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

pub fn start_line(rank: usize, start: &Start) -> Given {
    let mut line = Given::new();
    set(&mut line, KEY, Some(json!(start_key(rank))));
    set(&mut line, "event", Some(json!(start.event)));
    set(&mut line, "guard", Some(json!(start.guard)));
    change_told(&mut line, start.change.as_ref());
    set(&mut line, "follows", follows_told(&start.follows));
    line
}

pub fn step_line(step: &Step) -> Given {
    let mut line: Given = labels_told(&step.labels).collect();
    set(&mut line, KEY, Some(json!(step.key)));
    set(&mut line, "fields", Some(json!(step.fields)));
    if let Some(one) = &step.expiration {
        set(&mut line, "expires_after", Some(json!(one.after.amount)));
        set(&mut line, "expires_unit", Some(told(one.after.unit)));
        set(&mut line, "expires_to", Some(json!(one.to)));
    }
    if let Some(normal) = &step.normal {
        set(&mut line, "normal", Some(json!(normal.amount)));
        set(&mut line, "normal_unit", Some(told(normal.unit)));
    }
    line
}

/// `key`: that of the way, then that of what happens.
pub fn way_line(step: &Step, (key, happening): (&str, &str), way: &Transition) -> Given {
    let mut line = Given::new();
    set(&mut line, KEY, Some(json!(key)));
    set(&mut line, "step", Some(json!(step.key)));
    set(&mut line, "event", Some(json!(way.event)));
    if let Some(button) = &way.button {
        line.extend(labels_told(&button.labels));
        set(&mut line, "button", Some(json!(happening)));
        set(&mut line, "confirm", Some(json!(button.confirm)));
        if !button.question.is_empty() {
            let question = texts::spelled(&button.question);
            set(&mut line, "question", Some(json!(question)));
        }
        if !button.roles.is_empty() {
            set(&mut line, "roles", Some(json!(button.roles)));
        }
        for (name, is_told) in ASKED {
            let told = button.asks.iter().filter(|one| is_told(one));
            let told: Vec<_> = told.map(|one| &one.field).collect();
            set(&mut line, name, (!told.is_empty()).then(|| json!(told)));
        }
    }
    set(&mut line, "guard", Some(json!(way.guard)));
    change_told(&mut line, way.change.as_ref());
    set(&mut line, "follows", follows_told(&way.follows));
    if let Some(both) = &way.matches {
        set(&mut line, "match_field", Some(json!(both.field)));
        set(&mut line, "match_to", Some(json!(both.to)));
    }
    if let Some(records) = &way.records {
        set(&mut line, "awaits", Some(json!(records.object)));
        set(&mut line, "awaits_filter", Some(json!(records.filter)));
        if let Some(count) = &records.count {
            set(&mut line, "awaits_quantity", Some(told(count.quantity)));
            set(&mut line, "awaits_least", Some(json!(count.least)));
            set(&mut line, "awaits_guard", Some(json!(count.guard)));
        }
        if let Some(total) = &records.total {
            set(&mut line, "total_field", Some(json!(total.field)));
            set(&mut line, "total_is", Some(told(total.is)));
            set(&mut line, "total_value", Some(json!(total.value)));
        }
    }
    for (language, said) in way.otherwise.iter().flat_map(Labels::iter) {
        let name = format!("otherwise.{}", language.code());
        set(&mut line, &name, Some(json!(said)));
    }
    set(&mut line, "to", Some(json!(way.to)));
    line
}

pub fn action_line(step: &str, moment: Moment, action: &Action) -> Given {
    let mut line = Given::new();
    set(&mut line, KEY, Some(json!(action.key)));
    set(&mut line, "step", Some(json!(step)));
    set(&mut line, "moment", Some(json!(moment.name())));
    set(&mut line, "service", Some(json!(action.service)));
    for (name, value) in &action.context {
        set(&mut line, name, Some(json!(value)));
    }
    set(
        &mut line,
        "find_first",
        action.find_first.then_some(json!(true)),
    );
    set(&mut line, "guard", Some(json!(action.guard)));
    if let Some(after) = &action.after {
        set(&mut line, "after", Some(json!(after.amount)));
        set(&mut line, "unit", Some(told(after.unit)));
    }
    line
}

/// Where its values come from: one line for each, and one for each case of a text.
pub fn value_lines(action: &Action) -> Vec<Given> {
    let mut all = Vec::new();
    for (field, fill) in &action.values {
        let mut add = |values: Value| {
            let mut line = Given::new();
            set(&mut line, "action", Some(json!(action.key)));
            set(&mut line, "field", Some(json!(field)));
            for (name, value) in values.as_object().into_iter().flatten() {
                set(&mut line, name, Some(value.clone()));
            }
            all.push(line);
        };
        match fill {
            Fill::Constant { value } => add(json!({ "value": typed(value) })),
            Fill::Copy { source } | Fill::Link { source } => add(json!({ "source": source })),
            Fill::Date { days, since } => add(json!({ "days": days, "since": since })),
            Fill::DaysAfter { days, source } => add(json!({ "days": days, "source": source })),
            Fill::Text { text } => add(json!({ "text": texts::spelled(text) })),
            Fill::Team(one) => add(
                json!({ "team": one.team, "way": one.way, "guard": one.guard,
                "most": one.most, "otherwise": one.otherwise }),
            ),
            Fill::Cases { cases, otherwise } => {
                for one in cases {
                    add(json!({ "guard": one.guard, "text": texts::spelled(&one.text) }));
                }
                if !otherwise.is_empty() {
                    add(json!({ "text": texts::spelled(otherwise) }));
                }
            }
        }
    }
    all
}

/// Every line, by table.
pub fn told_as_lines(definition: &Definition) -> Given {
    let list = |all: Vec<Given>| Value::Array(all.into_iter().map(Value::Object).collect());
    let starts = definition.starts.iter().enumerate();
    let starts = starts.map(|(rank, one)| start_line(rank, one)).collect();
    let steps = definition.steps.iter().map(step_line).collect();
    let (mut ways, mut actions, mut values) = (Vec::new(), Vec::new(), Vec::new());
    for step in &definition.steps {
        for one in happenings(step) {
            for (place, rank) in one.ranks.iter().enumerate() {
                let key = case_key(&step.key, &one.key, place);
                let way = &step.transitions[*rank];
                ways.push(way_line(step, (&key, &one.key), way));
            }
        }
        for moment in Moment::ALL {
            for action in step.list(moment) {
                actions.push(action_line(&step.key, moment, action));
                values.extend(value_lines(action));
            }
        }
    }
    Given::from_iter([
        (STARTS.to_owned(), list(starts)),
        (STEPS.to_owned(), list(steps)),
        (WAYS.to_owned(), list(ways)),
        (ACTIONS.to_owned(), list(actions)),
        (VALUES.to_owned(), list(values)),
    ])
}

// ---- What is said, over what there is

/// Where something was said, and the key that it had before.
#[derive(Clone, Default)]
struct Mark {
    key: Option<String>,
    at: Option<usize>,
}

/// A workflow being changed.
pub struct Draft {
    pub definition: Definition,
    /// The line of each, for those that have one.
    starts: Vec<Mark>,
    steps: HashMap<String, usize>,
    /// By step, in the order of its ways out.
    ways: HashMap<String, Vec<Mark>>,
    actions: HashMap<String, usize>,
    /// By action and field: a text has several.
    values: HashMap<(String, String), Vec<usize>>,
    pub wrong: Vec<Wrong>,
}

pub struct About<'a> {
    pub catalogue: &'a Catalogue,
    /// Type of the records that follow it.
    pub object: &'a str,
}

fn required() -> Error {
    Error::invalid(Common::Required)
}

fn unknown(key: &str) -> Error {
    let key = key.to_owned();
    Error::invalid(Reason::UnknownLine { key })
}

/// What a new one says: an empty column is one that was left out.
fn said(line: &Given) -> Given {
    let all = line.iter().filter(|(_, value)| !value.is_null());
    all.map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

fn says(line: &Given, names: &[&str]) -> bool {
    names.iter().any(|name| line.contains_key(*name))
}

/// The names that are given in the place of those that are there.
pub fn relabel(labels: &mut Labels, line: &Given, prefix: &str) {
    let all = Language::ALL.into_iter().filter_map(|language| {
        let name = match line.get(&format!("{prefix}.{}", language.code())) {
            Some(given) => given.as_str(),
            None => labels.get(language),
        };
        Some((
            language,
            name.filter(|name| !name.trim().is_empty())?.to_owned(),
        ))
    });
    *labels = all.collect();
}

fn keys_in(line: &Given, name: &str) -> Vec<String> {
    let all = line.get(name).and_then(Value::as_array);
    let all = all.into_iter().flatten().filter_map(Value::as_str);
    all.map(str::to_owned).collect()
}

/// `type=place, type=place`. An event of the CRM only comes from one type: its place is enough.
fn read_follows(given: &str, event: Option<&str>) -> Result<BTreeMap<String, String>> {
    let only = event.filter(|event| crm_schemas::key_of(event).is_none());
    let only = only.and_then(|event| event.rsplit_once('.'));
    let all = given
        .split(',')
        .map(str::trim)
        .filter(|one| !one.is_empty());
    all.map(|one| match (one.split_once('='), only) {
        (Some((from, place)), _) => Ok((from.trim().to_owned(), place.trim().to_owned())),
        (None, Some((from, _))) => Ok((from.to_owned(), one.to_owned())),
        _ => Err(Error::invalid(Reason::UnknownSource).on("follows")),
    })
    .collect()
}

/// A value of this kind, from a text. One that is not stays a text, which is refused where it
/// is checked.
fn read_value(value: &Value, is_number: bool, is_boolean: bool) -> Value {
    let Some(text) = value.as_str().map(str::trim) else {
        return value.clone();
    };
    let read = match text {
        "true" | "false" if is_boolean => text.parse().ok().map(Value::Bool),
        _ if is_number => text.parse().ok().map(Value::Number),
        _ => None,
    };
    read.unwrap_or_else(|| json!(text))
}

fn constant_of(field: &Field, value: &Value) -> Value {
    let (number, boolean) = (
        field.kind == FieldKind::Number,
        field.kind == FieldKind::Boolean,
    );
    match value.as_str() {
        Some(text) if field.multiple => {
            let all = text.split(',').map(str::trim).filter(|one| !one.is_empty());
            all.map(|one| read_value(&json!(one), number, boolean))
                .collect()
        }
        _ => read_value(value, number, boolean),
    }
}

impl About<'_> {
    fn read_change(
        &self,
        now: Option<&Change>,
        line: &Given,
        (event, follows): (Option<&str>, &BTreeMap<String, String>),
    ) -> Option<Change> {
        if !says(line, &["change_field", "change_from", "change_to"]) {
            return now.cloned();
        }
        let field = match line.get("change_field") {
            Some(_) => owned(line, "change_field"),
            None => now.map(|now| now.field.clone()).unwrap_or_default(),
        };
        // An event of the CRM can be about another type of record.
        let own = event.is_some_and(|event| crm_schemas::key_of(event).is_some());
        let from = follows.keys().next().filter(|_| !own);
        let object = from.map_or(self.object, String::as_str);
        let kind = crm_guards::find(self.catalogue.all_of(object), &field);
        let kind = kind.ok().map(|one| one.kind);
        let value = |name: &str, now: Option<&Value>| match line.get(name) {
            None => now.cloned(),
            Some(Value::Null) => None,
            Some(value) => Some(read_value(
                value,
                kind == Some(Information::Number),
                kind == Some(Information::Boolean),
            )),
        };
        let from = value("change_from", now.and_then(|now| now.from.as_ref()));
        let to = value("change_to", now.and_then(|now| now.to.as_ref()));
        let is_empty = field.is_empty() && from.is_none() && to.is_none();
        (!is_empty).then_some(Change { field, from, to })
    }
}

fn read_records(now: Option<&Records>, line: &Given) -> Option<Records> {
    let names = [
        "awaits",
        "awaits_filter",
        "awaits_quantity",
        "awaits_least",
        "awaits_guard",
        "total_field",
        "total_is",
        "total_value",
    ];
    if !says(line, &names) {
        return now.cloned();
    }
    let said: Vec<&str> = names
        .into_iter()
        .filter(|name| line.get(*name).is_some_and(|value| !value.is_null()))
        .collect();
    if line.get("awaits") == Some(&Value::Null) || (now.is_none() && said.is_empty()) {
        return None;
    }
    let mut records = now.cloned().unwrap_or_default();
    if says(line, &["awaits"]) {
        records.object = owned(line, "awaits");
    }
    if says(line, &["awaits_filter"]) {
        records.filter = text(line, "awaits_filter").map(str::to_owned);
    }
    if says(line, &names[2..5]) {
        let is_over = line.get("awaits_quantity") == Some(&Value::Null);
        let mut count = records.count.take().unwrap_or(Count {
            quantity: Quantity::All,
            least: None,
            guard: String::new(),
        });
        count.quantity = named(line, "awaits_quantity").unwrap_or(count.quantity);
        if let Some(least) = line.get("awaits_least") {
            count.least = whole(least).map(|least| u32::try_from(least).unwrap_or(0));
        }
        if says(line, &["awaits_guard"]) {
            count.guard = owned(line, "awaits_guard");
        }
        records.count = (!is_over).then_some(count);
    }
    if says(line, &names[5..]) {
        let is_over = line.get("total_field") == Some(&Value::Null);
        let mut total = records.total.take().unwrap_or(Total {
            field: String::new(),
            is: crate::model::Bound::AtLeast,
            value: None,
        });
        if says(line, &["total_field"]) {
            total.field = owned(line, "total_field");
        }
        total.is = named(line, "total_is").unwrap_or(total.is);
        if let Some(value) = line.get("total_value") {
            total.value = value.as_f64();
        }
        records.total = (!is_over).then_some(total);
    }
    Some(records)
}

/// What a button is, which all of its cases share.
fn read_button(now: Option<&Button>, line: &Given) -> Result<Option<Button>> {
    let is_said = |name: &String, value: &Value| match name.as_str() {
        "confirm" => value == &json!(true),
        "roles" | "asks" => value.as_array().is_some_and(|all| !all.is_empty()),
        "button" | "question" => !value.is_null(),
        _ => name.starts_with("labels.") && !value.is_null(),
    };
    if now.is_none() && !line.iter().any(|(name, value)| is_said(name, value)) {
        return Ok(None);
    }
    // Those that are there from before can still change, and none is added.
    let Some(now) = now else {
        let at = ["button", "confirm", "question", "roles", "asks"];
        let at = at.into_iter().find(|name| says(line, &[name]));
        let at = at.map(str::to_owned);
        let name = || {
            line.keys()
                .find(|name| name.starts_with("labels."))
                .cloned()
        };
        let error = Error::invalid(Reason::ButtonOfPage);
        return Err(error.on(at.or_else(name).unwrap_or_default()));
    };
    let mut button = now.clone();
    relabel(&mut button.labels, line, "labels");
    if let Some(confirm) = line.get("confirm").and_then(Value::as_bool) {
        button.confirm = confirm;
    }
    if says(line, &["question"]) {
        let question = text(line, "question").unwrap_or_default();
        let question = texts::read(question).map_err(|error| error.on("question"))?;
        // Nobody would read it otherwise.
        button.confirm |= !question.is_empty() && line.get("confirm") != Some(&json!(false));
        button.question = question;
    }
    if says(line, &["roles"]) {
        let roles = keys_in(line, "roles").into_iter();
        button.roles = roles.filter_map(|id| id.parse::<Uuid>().ok()).collect();
    }
    if says(line, &["asks", "asks_required", "asks_filled"]) {
        let now = std::mem::take(&mut button.asks);
        let told = |name: &str, is_told: fn(&Asked) -> bool| match line.contains_key(name) {
            true => keys_in(line, name),
            false => asked_in(&now, is_told),
        };
        let [asks, required, filled] = ASKED.map(|(name, is_told)| told(name, is_told));
        button.asks = (asks.into_iter())
            .map(|field: String| Asked {
                required: required.contains(&field),
                filled: filled.contains(&field),
                field,
            })
            .collect();
    }
    Ok(Some(button))
}

type Says = fn(&Asked) -> bool;

/// What a button asks for, in three columns: the fields, those that are required, and those
/// that open with their value.
const ASKED: [(&str, Says); 3] = [
    ("asks", |_| true),
    ("asks_required", |one| one.required),
    ("asks_filled", |one| one.filled),
];

fn asked_in(asks: &[Asked], is_told: fn(&Asked) -> bool) -> Vec<String> {
    let told = asks.iter().filter(|one| is_told(one));
    told.map(|one| one.field.clone()).collect()
}

impl Draft {
    pub fn of(definition: &Definition) -> Self {
        let starts = (0..definition.starts.len()).map(|rank| Mark {
            key: Some(start_key(rank)),
            at: None,
        });
        let ways = definition.steps.iter().map(|step| {
            let marks = way_keys(step).into_iter();
            let marks = marks.map(|key| Mark {
                key: Some(key),
                at: None,
            });
            (step.key.clone(), marks.collect())
        });
        Self {
            definition: definition.clone(),
            starts: starts.collect(),
            steps: HashMap::new(),
            ways: ways.collect(),
            actions: HashMap::new(),
            values: HashMap::new(),
            wrong: Vec::new(),
        }
    }

    fn refuse(&mut self, (table, at): (&str, usize), error: Error, default: &str) {
        let column = error.field().unwrap_or(default);
        self.wrong.push(Wrong {
            field: format!("{table}[{at}].{column}"),
            error,
        });
    }

    /// Everything that is said, but the values of the actions: see [`Self::fill`].
    pub fn say(&mut self, given: &Given, about: &About<'_>) {
        if let Some(multiple) = given.get("multiple").and_then(Value::as_bool) {
            self.definition.multiple = multiple;
        }
        self.say_starts(&lines_of(given, STARTS), about);
        self.say_steps(&lines_of(given, STEPS));
        self.say_ways(&lines_of(given, WAYS), about);
        self.say_actions(&lines_of(given, ACTIONS));
    }

    fn rank_of(&self, start: &str) -> Option<usize> {
        let mut all = self.starts.iter();
        all.position(|one| one.key.as_deref() == Some(start))
    }

    fn say_starts(&mut self, lines: &[Given], about: &About<'_>) {
        for (at, line) in lines.iter().enumerate() {
            let known = text(line, KEY);
            let rank = match known.map(|key| self.rank_of(key)) {
                Some(Some(rank)) => rank,
                Some(None) => {
                    let error = unknown(known.unwrap_or_default());
                    self.refuse((STARTS, at), error, KEY);
                    continue;
                }
                None => {
                    self.definition.starts.push(Start {
                        event: String::new(),
                        guard: None,
                        change: None,
                        follows: BTreeMap::new(),
                    });
                    self.starts.push(Mark::default());
                    self.starts.len() - 1
                }
            };
            self.starts[rank].at = Some(at);
            let line = match known {
                Some(_) => line.clone(),
                None => said(line),
            };
            let start = &mut self.definition.starts[rank];
            if says(&line, &["event"]) {
                start.event = owned(&line, "event");
            }
            if says(&line, &["guard"]) {
                start.guard = text(&line, "guard").map(str::to_owned);
            }
            if says(&line, &["follows"]) {
                let follows = text(&line, "follows").unwrap_or_default();
                match read_follows(follows, Some(&start.event)) {
                    Ok(follows) => start.follows = follows,
                    Err(error) => {
                        self.refuse((STARTS, at), error, "follows");
                        continue;
                    }
                }
            }
            let of = (Some(start.event.as_str()), &start.follows);
            start.change = about.read_change(start.change.as_ref(), &line, of);
        }
    }

    fn say_steps(&mut self, lines: &[Given]) {
        let keys = |definition: &Definition| -> Vec<String> {
            definition.steps.iter().map(|one| one.key.clone()).collect()
        };
        let before = keys(&self.definition);
        let mut taken = before.clone();
        taken.extend(
            lines
                .iter()
                .filter_map(|line| text(line, KEY))
                .map(str::to_owned),
        );
        let mut order = Vec::new();
        for (at, line) in lines.iter().enumerate() {
            let given = text(line, KEY).map(str::to_owned);
            if let Some(key) = given.as_ref().filter(|key| self.steps.contains_key(*key)) {
                let key = key.clone();
                let error = Error::conflict(Reason::StepKeyTaken { key });
                self.refuse((STEPS, at), error, KEY);
                continue;
            }
            let steps = &mut self.definition.steps;
            let known = steps
                .iter()
                .position(|one| Some(&one.key) == given.as_ref());
            let rank = known.unwrap_or_else(|| {
                let mut labels = Labels::default();
                relabel(&mut labels, line, "labels");
                let key = given.unwrap_or_else(|| {
                    free(&key_from(&labels, "step"), |key| {
                        taken.iter().any(|one| one == key)
                    })
                });
                taken.push(key.clone());
                self.ways.insert(key.clone(), Vec::new());
                steps.push(Step {
                    key,
                    labels,
                    fields: Vec::new(),
                    actions: Vec::new(),
                    exit_actions: Vec::new(),
                    timed_actions: Vec::new(),
                    transitions: Vec::new(),
                    expiration: None,
                    normal: None,
                });
                steps.len() - 1
            });
            let step = &mut steps[rank];
            relabel(&mut step.labels, line, "labels");
            if says(line, &["fields"]) {
                step.fields = keys_in(line, "fields");
            }
            read_expiration(step, line);
            if says(line, &["normal", "normal_unit"]) {
                let normal = read_delay(step.normal, line, ("normal", "normal_unit"));
                step.normal = normal.filter(|normal| normal.amount.is_some());
            }
            order.push(step.key.clone());
            self.steps.insert(step.key.clone(), at);
        }
        let order = in_given_order(&before, &order);
        let rank = |step: &Step| order.iter().position(|key| *key == step.key);
        self.definition.steps.sort_by_key(rank);
    }

    /// The step and the rank of a way out.
    fn way_at(&self, key: &str) -> Option<(usize, usize)> {
        let steps = self.definition.steps.iter().enumerate();
        let mut found = steps.filter_map(|(place, step)| {
            let mut marks = self.ways.get(&step.key)?.iter();
            let rank = marks.position(|one| one.key.as_deref() == Some(key))?;
            Some((place, rank))
        });
        found.next()
    }

    fn step_at(&self, line: &Given) -> Result<usize> {
        let key = text(line, "step").ok_or_else(|| required().on("step"))?;
        let mut steps = self.definition.steps.iter();
        let place = steps.position(|one| one.key == key);
        place.ok_or_else(|| Error::invalid(Reason::NoSuchStep).on("step"))
    }

    fn say_ways(&mut self, lines: &[Given], about: &About<'_>) {
        let mut order: HashMap<usize, Vec<String>> = HashMap::new();
        for (at, line) in lines.iter().enumerate() {
            match self.say_way(at, line, about) {
                Ok((place, Some(key))) => order.entry(place).or_default().push(key),
                Ok((_, None)) => {}
                Err(error) => self.refuse((WAYS, at), error, KEY),
            }
        }
        for (place, given) in order {
            let step = &mut self.definition.steps[place];
            let Some(marks) = self.ways.get_mut(&step.key) else {
                continue;
            };
            // Each new one is already where it goes.
            let keys = marks.iter().enumerate().map(|(rank, one)| match &one.key {
                Some(key) => key.clone(),
                None => format!("#{rank}"),
            });
            let keys: Vec<String> = keys.collect();
            let known: Vec<String> = (keys.iter())
                .filter(|key| given.contains(*key))
                .cloned()
                .collect();
            // Only those that are given change places between them.
            let mut wanted = given.into_iter().filter(|key| known.contains(key));
            let to: Vec<String> = (keys.iter())
                .map(|key| match known.contains(key) {
                    true => wanted.next().unwrap_or_default(),
                    false => key.clone(),
                })
                .collect();
            let from: Vec<usize> = (to.iter())
                .filter_map(|key| keys.iter().position(|one| one == key))
                .collect();
            if from.len() == keys.len() {
                *marks = from.iter().map(|rank| marks[*rank].clone()).collect();
                let ways = from.iter().map(|rank| step.transitions[*rank].clone());
                step.transitions = ways.collect();
            }
        }
    }

    /// The step where it is, and its key if it was there.
    fn say_way(
        &mut self,
        at: usize,
        line: &Given,
        about: &About<'_>,
    ) -> Result<(usize, Option<String>)> {
        let known = text(line, KEY).map(str::to_owned);
        let (place, rank, line) = match &known {
            Some(key) => {
                let (place, rank) = self.way_at(key).ok_or_else(|| unknown(key).on(KEY))?;
                // It is a case of this step.
                if says(line, &["step"]) && self.step_at(line)? != place {
                    return Err(unknown(key).on("step"));
                }
                (place, rank, line.clone())
            }
            None => {
                let line = said(line);
                let place = self.step_at(&line)?;
                (place, self.new_way(place, &line), line)
            }
        };
        let step = &mut self.definition.steps[place];
        let cases = step.cases(rank);
        let now = &step.transitions[rank];
        let mut shared = now.clone();
        shared.button = read_button(now.button.as_ref(), &line)?;
        if let Some(event) = line.get("event") {
            shared.event = event
                .as_str()
                .filter(|one| !one.is_empty())
                .map(str::to_owned);
            // It takes the place of the button, unless both were said.
            let says_both = says(&line, &["button", "question"])
                || line.keys().any(|name| name.starts_with("labels."));
            if shared.event.is_some() && now.event.is_none() && !says_both {
                shared.button = None;
            }
        }
        if says(&line, &["follows"]) {
            let follows = text(&line, "follows").unwrap_or_default();
            shared.follows = read_follows(follows, shared.event.as_deref())?;
        }
        if says(&line, &["match_field", "match_to"]) {
            let now = shared.matches.take().unwrap_or(Match {
                field: String::new(),
                to: String::new(),
            });
            let or = |name: &str, now: String| match line.contains_key(name) {
                true => owned(&line, name),
                false => now,
            };
            let both = Match {
                field: or("match_field", now.field),
                to: or("match_to", now.to),
            };
            let is_empty = both.field.is_empty() && both.to.is_empty();
            shared.matches = (!is_empty).then_some(both);
        }
        if line.keys().any(|name| name.starts_with("otherwise.")) {
            let mut labels = shared.otherwise.take().unwrap_or_default();
            relabel(&mut labels, &line, "otherwise");
            let is_empty = labels.iter().next().is_none();
            shared.otherwise = (!is_empty).then_some(labels);
        }
        for rank in cases {
            let one = &mut step.transitions[rank];
            one.event.clone_from(&shared.event);
            one.button.clone_from(&shared.button);
            one.follows.clone_from(&shared.follows);
            one.matches.clone_from(&shared.matches);
            one.otherwise.clone_from(&shared.otherwise);
        }
        let way = &mut step.transitions[rank];
        if says(&line, &["guard"]) {
            way.guard = text(&line, "guard").map(str::to_owned);
        }
        let of = (way.event.as_deref(), &way.follows);
        way.change = about.read_change(way.change.as_ref(), &line, of);
        way.records = read_records(way.records.as_ref(), &line);
        if says(&line, &["to"]) {
            way.to = owned(&line, "to");
        }
        let marks = self.ways.entry(step.key.clone()).or_default();
        marks[rank].at = Some(at);
        if known.is_none() {
            // Nothing is tried after a case that is always met.
            let cases = step.cases(rank);
            let plain = cases.iter().find(|one| step.transitions[**one].is_plain());
            if let Some(plain) = plain.filter(|one| **one < rank) {
                let way = step.transitions.remove(rank);
                step.transitions.insert(*plain, way);
                let mark = marks.remove(rank);
                marks.insert(*plain, mark);
            }
        }
        Ok((place, known))
    }

    /// The rank of one more way out of a step: a case of something that can already happen
    /// there, or something else.
    fn new_way(&mut self, place: usize, line: &Given) -> usize {
        let step = &mut self.definition.steps[place];
        let mut way = Transition {
            event: None,
            button: None,
            guard: None,
            change: None,
            follows: BTreeMap::new(),
            matches: None,
            records: None,
            otherwise: None,
            to: String::new(),
        };
        let (button, event) = (text(line, "button"), text(line, "event"));
        let with = happenings(step).into_iter().find(|one| {
            let first = &step.transitions[one.ranks[0]];
            match (&first.button, button) {
                (Some(_), Some(key)) => one.key == key,
                (None, None) => event.is_some() && first.event.as_deref() == event,
                _ => false,
            }
        });
        if let Some(with) = with {
            for rank in &with.ranks {
                if let Some(button) = &mut step.transitions[*rank].button {
                    button.key = Some(with.key.clone());
                }
            }
            let first = step.transitions[with.ranks[0]].clone();
            way = Transition {
                guard: None,
                change: None,
                records: None,
                to: String::new(),
                ..first
            };
        } else {
            way.event = event.map(str::to_owned);
        }
        step.transitions.push(way);
        let marks = self.ways.entry(step.key.clone()).or_default();
        marks.push(Mark::default());
        step.transitions.len() - 1
    }

    fn action_at(&self, key: &str) -> Option<(usize, Moment, usize)> {
        let steps = self.definition.steps.iter().enumerate();
        let mut found = steps.flat_map(|(place, step)| {
            Moment::ALL.into_iter().filter_map(move |moment| {
                let rank = step.list(moment).iter().position(|one| one.key == key)?;
                Some((place, moment, rank))
            })
        });
        found.next()
    }

    fn say_actions(&mut self, lines: &[Given]) {
        let mut taken: Vec<String> = (self.definition.actions())
            .map(|(.., one)| one.key.clone())
            .collect();
        let before = self.definition.clone();
        taken.extend(
            lines
                .iter()
                .filter_map(|line| text(line, KEY))
                .map(str::to_owned),
        );
        let mut order = Vec::new();
        for (at, line) in lines.iter().enumerate() {
            match self.say_action(line, &mut taken) {
                Ok(key) => {
                    self.actions.insert(key.clone(), at);
                    order.push(key);
                }
                Err(error) => self.refuse((ACTIONS, at), error, KEY),
            }
        }
        for step in &mut self.definition.steps {
            for moment in Moment::ALL {
                let was = before
                    .step(&step.key)
                    .map_or(&[][..], |one| one.list(moment));
                let was: Vec<String> = was.iter().map(|one| one.key.clone()).collect();
                let all = step.list_mut(moment);
                let given = order
                    .iter()
                    .filter(|key| all.iter().any(|one| one.key == **key));
                let given: Vec<String> = given.cloned().collect();
                let order = in_given_order(&was, &given);
                all.sort_by_key(|one| order.iter().position(|key| *key == one.key));
            }
        }
    }

    fn say_action(&mut self, line: &Given, taken: &mut Vec<String>) -> Result<String> {
        let given = text(line, KEY);
        if let Some(key) = given.filter(|key| self.actions.contains_key(*key)) {
            let key = key.to_owned();
            return Err(Error::conflict(Reason::ActionKeyTaken { key }).on(KEY));
        }
        let known = given.and_then(|key| self.action_at(key));
        let line = match known {
            Some(_) => line.clone(),
            None => said(line),
        };
        let moment: Option<Moment> = named(&line, "moment");
        let (mut action, place, was) = match known {
            Some((place, was, rank)) => {
                let to = match says(&line, &["step"]) {
                    true => self.step_at(&line)?,
                    false => place,
                };
                let step = &mut self.definition.steps[place];
                let action = step.list_mut(was).remove(rank);
                (action, to, was)
            }
            None => {
                let place = self.step_at(&line)?;
                let service = text(&line, "service").unwrap_or_default();
                let key = given.map(str::to_owned).unwrap_or_else(|| {
                    let object = text(&line, "object").unwrap_or_default();
                    let base = match service {
                        CREATE => {
                            let object = object.rsplit(':').next().unwrap_or_default();
                            format!("create_{object}")
                        }
                        _ => service.rsplit(':').next().unwrap_or_default().to_owned(),
                    };
                    let base = crm_schemas::object_key(&base);
                    free(&base, |key| taken.iter().any(|one| one == key))
                });
                taken.push(key.clone());
                let action = Action {
                    key,
                    service: String::new(),
                    context: BTreeMap::new(),
                    guard: None,
                    after: None,
                    find_first: false,
                    values: BTreeMap::new(),
                };
                (action, place, Moment::Enter)
            }
        };
        if says(&line, &["service"]) {
            action.service = owned(&line, "service");
        }
        for name in ["object", "field", "event", "automation"] {
            match line.get(name).map(|_| owned(&line, name)) {
                None => {}
                Some(value) if value.is_empty() => {
                    action.context.remove(name);
                }
                Some(value) => {
                    action.context.insert(name.to_owned(), value);
                }
            }
        }
        if let Some(find_first) = line.get("find_first").and_then(Value::as_bool) {
            action.find_first = find_first;
        }
        if says(&line, &["guard"]) {
            action.guard = text(&line, "guard").map(str::to_owned);
        }
        if says(&line, &["after", "unit"]) {
            action.after = read_delay(action.after, &line, ("after", "unit"));
        }
        let moment = moment.unwrap_or(was);
        let key = action.key.clone();
        self.definition.steps[place].list_mut(moment).push(action);
        Ok(key)
    }

    /// Where the values of the actions come from, once the fields of their services are known.
    pub async fn fill(
        &mut self,
        tx: &mut TenantTx,
        given: &Given,
        about: &About<'_>,
    ) -> Result<()> {
        let lines = lines_of(given, VALUES);
        let mut by_action: HashMap<String, Vec<usize>> = HashMap::new();
        for (at, line) in lines.iter().enumerate() {
            match text(line, "action") {
                Some(key) if self.action_at(key).is_some() => {
                    by_action.entry(key.to_owned()).or_default().push(at);
                }
                Some(key) => self.refuse((VALUES, at), unknown(key), "action"),
                None => self.refuse((VALUES, at), required(), "action"),
            }
        }
        let mut touched: Vec<String> = self.actions.keys().cloned().collect();
        touched.extend(
            by_action
                .keys()
                .filter(|key| !self.actions.contains_key(*key))
                .cloned(),
        );
        for key in touched {
            let Some((place, moment, rank)) = self.action_at(&key) else {
                continue;
            };
            let mut action = self.definition.steps[place].list(moment)[rank].clone();
            let fields = fields_of(tx, &mut action, about).await?;
            let ours = by_action.remove(&key).unwrap_or_default();
            if let Some(fields) = fields {
                let known = |key: &String| fields.iter().any(|one| one.key == *key);
                action.values.retain(|key, _| known(key));
                self.read_values(&mut action, &fields, (&lines, &ours), about);
            }
            self.definition.steps[place].list_mut(moment)[rank] = action;
        }
        Ok(())
    }

    fn read_values(
        &mut self,
        action: &mut Action,
        fields: &[Field],
        (lines, ours): (&[Given], &[usize]),
        about: &About<'_>,
    ) {
        let mut by_field: Vec<(&Field, Vec<usize>)> = Vec::new();
        for at in ours {
            let name = text(&lines[*at], "field").unwrap_or_default();
            let Some(field) = fields.iter().find(|one| one.key == name) else {
                let error = match name {
                    "" => required(),
                    _ => Error::invalid(Reason::UnknownField),
                };
                self.refuse((VALUES, *at), error, "field");
                continue;
            };
            let path = (action.key.clone(), field.key.clone());
            self.values.entry(path).or_default().push(*at);
            match by_field.iter_mut().find(|(one, _)| one.key == field.key) {
                Some((_, all)) => all.push(*at),
                None => by_field.push((field, vec![*at])),
            }
        }
        for (field, all) in by_field {
            let first = &lines[all[0]];
            let is_case = text(first, "guard").is_some() && text(first, "team").is_none();
            let has_cases = all.len() > 1 || is_case;
            let read = match has_cases {
                true => read_cases(lines, &all),
                false => {
                    let fill = self.read_fill(field, &lines[all[0]], about);
                    fill.map_err(|error| (all[0], error))
                }
            };
            match read {
                Ok(Some(fill)) => {
                    action.values.insert(field.key.clone(), fill);
                }
                Ok(None) => {
                    action.values.remove(&field.key);
                }
                Err((at, error)) => self.refuse((VALUES, at), error, "text"),
            }
        }
    }

    /// Nothing when it is emptied.
    fn read_fill(&self, field: &Field, line: &Given, about: &About<'_>) -> Result<Option<Fill>> {
        if let Some(team) = text(line, "team") {
            // What is no such id is refused as one that is not there.
            let id = |id: &str| id.parse().unwrap_or_default();
            let most = line.get("most").and_then(whole);
            return Ok(Some(Fill::Team(Sharing {
                team: id(team),
                way: named(line, "way").unwrap_or(Way::Turn),
                guard: text(line, "guard").map(str::to_owned),
                most: most.map(|most| u32::try_from(most).unwrap_or_default()),
                otherwise: text(line, "otherwise").map(id),
            })));
        }
        let source = text(line, "source").map(str::to_owned);
        // What is no such number is refused as one that is too big.
        let days = line.get("days").and_then(whole);
        let days = days.map(|days| u16::try_from(days).unwrap_or(u16::MAX));
        if let Some(typed) = text(line, "text") {
            let text = texts::read(typed).map_err(|error| error.on("text"))?;
            return Ok(Some(Fill::Text { text }));
        }
        Ok(match (source, days) {
            (Some(source), Some(days)) => Some(Fill::DaysAfter { days, source }),
            (Some(source), None) => {
                let definition = &self.definition;
                let place = sources::place(about.catalogue, about.object, definition, &source);
                // The record itself, rather than something that is read there.
                let is_link = field.kind == FieldKind::Record && place.is_some();
                Some(match is_link {
                    true => Fill::Link { source },
                    false => Fill::Copy { source },
                })
            }
            (None, Some(days)) => {
                let since = named(line, "since").unwrap_or(Since::Entered);
                Some(Fill::Date { days, since })
            }
            (None, None) => {
                let value = line.get("value").filter(|value| !value.is_null());
                value.map(|value| Fill::Constant {
                    value: constant_of(field, value),
                })
            }
        })
    }

    /// The keys of the actions that were talked about.
    pub fn said_actions(&self) -> impl Iterator<Item = &str> {
        self.actions.keys().map(String::as_str)
    }

    /// The ways out that were there, by step: the key that they have now, then the one that
    /// they had.
    pub fn former_ways(&self) -> HashMap<String, String> {
        let all = self.definition.steps.iter().flat_map(|step| {
            let marks = self.ways.get(&step.key).into_iter().flatten();
            way_keys(step).into_iter().zip(marks)
        });
        let all = all.filter_map(|(now, mark)| Some((now, mark.key.clone()?)));
        all.collect()
    }

    /// The table and the key of the only thing that was said.
    pub fn only_one(&self) -> Option<(&'static str, String)> {
        if let Some(rank) = self.starts.iter().position(|one| one.at.is_some()) {
            return Some((STARTS, start_key(rank)));
        }
        if let Some(key) = self.steps.keys().next() {
            return Some((STEPS, key.clone()));
        }
        if let Some(key) = self.said_actions().next() {
            return Some((ACTIONS, key.to_owned()));
        }
        let mut steps = self.definition.steps.iter();
        steps.find_map(|step| {
            let mut marks = self.ways.get(&step.key)?.iter();
            let rank = marks.position(|one| one.at.is_some())?;
            Some((WAYS, way_keys(step).swap_remove(rank)))
        })
    }

    /// Where something that is refused was said. `path`: among the settings of the workflow.
    pub fn told_at(&self, path: &str) -> String {
        let Some(path) = path.strip_prefix("definition.") else {
            return path.to_owned();
        };
        if let Some((rank, rest)) = ranked(path, STARTS) {
            let mark = self.starts.get(rank).and_then(|one| one.at);
            return said_at(STARTS, mark, &start_key(rank), start_column(rest));
        }
        let Some((place, rest)) = ranked(path, STEPS) else {
            return path.to_owned();
        };
        let Some(step) = self.definition.steps.get(place) else {
            return path.to_owned();
        };
        if let Some((rank, rest)) = ranked(rest, "transitions") {
            let marks = self.ways.get(&step.key);
            let at = marks.and_then(|all| all.get(rank)?.at);
            let keys = way_keys(step);
            let key = keys.get(rank).map_or("", String::as_str);
            return said_at(WAYS, at, key, way_column(rest));
        }
        for moment in Moment::ALL {
            let Some((rank, rest)) = ranked(rest, moment.list()) else {
                continue;
            };
            let key = step
                .list(moment)
                .get(rank)
                .map_or("", |one| one.key.as_str());
            if let Some(rest) = rest.strip_prefix("values.") {
                return self.value_at(key, rest);
            }
            let column = match rest.strip_prefix("context.").unwrap_or(rest) {
                "after.amount" => "after",
                "" => KEY,
                other => other,
            };
            return said_at(ACTIONS, self.actions.get(key).copied(), key, column);
        }
        let column = match rest {
            "" => KEY,
            "expiration.after.amount" => "expires_after",
            "expiration.to" => "expires_to",
            "normal.amount" => "normal",
            other if other.starts_with("fields") => "fields",
            other => other,
        };
        said_at(STEPS, self.steps.get(&step.key).copied(), &step.key, column)
    }

    fn fill_at(&self, action: &str, field: &str) -> Option<&Fill> {
        let (place, moment, rank) = self.action_at(action)?;
        let step = &self.definition.steps[place];
        step.list(moment).get(rank)?.values.get(field)
    }

    /// `rest`: the field, then where it is wrong, if it is told.
    fn value_at(&self, action: &str, rest: &str) -> String {
        let said = |field: &str| self.values.get(&(action.to_owned(), field.to_owned()));
        // « seller.team »: how someone of a team is chosen. A field can also be called so.
        if said(rest).is_none()
            && let Some((field, column)) = rest.rsplit_once('.')
            && ["team", "guard", "most", "otherwise"].contains(&column)
            && let Some(Fill::Team(_)) = self.fill_at(action, field)
        {
            return match said(field).and_then(|all| all.first()) {
                Some(at) => format!("{VALUES}[{at}].{column}"),
                None => format!("{VALUES}.{action}.{field}"),
            };
        }
        let (field, inside) = match rest.find(".cases[").or_else(|| rest.find(".otherwise")) {
            Some(at) => rest.split_at(at),
            None => match rest.find(".text").filter(|_| !rest.ends_with(".text.text")) {
                Some(at) => rest.split_at(at),
                None => (rest, ""),
            },
        };
        let path = (action.to_owned(), field.to_owned());
        let Some(all) = self.values.get(&path) else {
            return format!("{VALUES}.{action}.{field}");
        };
        let case = ranked(inside.trim_start_matches('.'), "cases");
        let at = match case {
            Some((rank, _)) => all.get(rank),
            None if inside.starts_with(".otherwise") => all.last(),
            None => all.first(),
        };
        let at = at.or(all.first()).copied().unwrap_or_default();
        let column = match case {
            Some((_, inside)) if inside.starts_with("guard") => "guard",
            _ if !inside.is_empty() => "text",
            _ => match self.fill_at(action, field) {
                Some(Fill::Copy { .. } | Fill::Link { .. }) => "source",
                Some(Fill::Date { .. } | Fill::DaysAfter { .. }) => "days",
                Some(Fill::Text { .. } | Fill::Cases { .. }) => "text",
                Some(Fill::Team(_)) => "team",
                _ => "value",
            },
        };
        format!("{VALUES}[{at}].{column}")
    }
}

/// The fields of the service of an action. Nothing when it has none yet: what is wrong is told
/// when it is checked. What goes without saying is set on the way.
pub async fn fields_of(
    tx: &mut TenantTx,
    action: &mut Action,
    about: &About<'_>,
) -> Result<Option<Vec<Field>>> {
    let offer = match crm_services::find(tx, &action.service).await {
        Ok(offer) => offer,
        Err(error) if error.reason().is_some() => return Ok(None),
        Err(error) => return Err(error),
    };
    let object = Expected::Object.key();
    let asks = |name: &str| offer.context.iter().any(|one| one.key() == name);
    action.context.retain(|name, _| asks(name));
    if asks(object) && !action.context.contains_key(object) && action.service != CREATE {
        let followed = about.object.to_owned();
        action.context.insert(object.to_owned(), followed);
    }
    let fields = match offer.fields(tx, &action.context).await {
        Ok(fields) => fields,
        Err(error) if error.reason().is_some() => return Ok(None),
        Err(error) => return Err(error),
    };
    // It is done on the record that follows the workflow, unless it is said otherwise.
    let own = fields.iter().find(|one| {
        let is_own = one.object.as_deref().is_none_or(|it| it == about.object);
        one.key == RECORD && one.kind == FieldKind::Record && is_own
    });
    if own.is_some() && !action.values.contains_key(RECORD) {
        let source = RECORD.to_owned();
        action
            .values
            .insert(RECORD.to_owned(), Fill::Link { source });
    }
    Ok(Some(fields))
}

type Found<T> = std::result::Result<T, (usize, Error)>;

/// One text for each line, in their order: the one without a guard is for the others.
fn read_cases(lines: &[Given], all: &[usize]) -> Found<Option<Fill>> {
    let mut cases = Vec::new();
    let mut otherwise = Composed::new();
    for (rank, at) in all.iter().enumerate() {
        let line = &lines[*at];
        let typed = text(line, "text").unwrap_or_default();
        let read = texts::read(typed).map_err(|error| (*at, error.on("text")))?;
        match text(line, "guard") {
            Some(guard) => cases.push(Case {
                guard: guard.to_owned(),
                text: read,
            }),
            None if rank + 1 == all.len() => otherwise = read,
            None => {
                let error = Error::invalid(Reason::ConditionMissing);
                return Err((*at, error.on("guard")));
            }
        }
    }
    Ok(Some(Fill::Cases { cases, otherwise }))
}

fn read_delay(now: Option<Delay>, line: &Given, (amount, unit): (&str, &str)) -> Option<Delay> {
    let delay = Delay {
        amount: match line.get(amount) {
            Some(amount) => whole(amount),
            None => now.and_then(|now| now.amount),
        },
        unit: named(line, unit)
            .or(now.map(|now| now.unit))
            .unwrap_or(Unit::Day),
    };
    (line.get(amount) != Some(&Value::Null)).then_some(delay)
}

fn read_expiration(step: &mut Step, line: &Given) {
    if !says(line, &["expires_after", "expires_unit", "expires_to"]) {
        return;
    }
    let now = step.expiration.take();
    let after = now.as_ref().map(|now| now.after);
    let after = read_delay(after, line, ("expires_after", "expires_unit"));
    let to = match says(line, &["expires_to"]) {
        true => owned(line, "expires_to"),
        false => now.map(|now| now.to).unwrap_or_default(),
    };
    step.expiration = after
        .filter(|after| after.amount.is_some() || !to.is_empty())
        .map(|after| Expiration { after, to });
}

// ---- Where something is refused

/// `steps[2].labels.fr` is `labels.fr` of the one with the rank 2 among `steps`.
fn ranked<'a>(path: &'a str, list: &str) -> Option<(usize, &'a str)> {
    let rest = path.strip_prefix(list)?.strip_prefix('[')?;
    let (rank, rest) = rest.split_once(']')?;
    Some((rank.parse().ok()?, rest.strip_prefix('.').unwrap_or(rest)))
}

fn said_at(table: &str, at: Option<usize>, key: &str, column: &str) -> String {
    match at {
        Some(at) => format!("{table}[{at}].{column}"),
        None => format!("{table}.{key}.{column}"),
    }
}

fn start_column(rest: &str) -> &str {
    match rest {
        "" => KEY,
        "change.field" => "change_field",
        "change.from" => "change_from",
        "change.to" => "change_to",
        other if other.starts_with("follows") => "follows",
        other => other,
    }
}

fn way_column(rest: &str) -> &str {
    match rest {
        "matches.field" => "match_field",
        "matches.to" => "match_to",
        "button.key" => "button",
        "records.object" => "awaits",
        "records.filter" => "awaits_filter",
        "records.count.quantity" => "awaits_quantity",
        "records.count.least" => "awaits_least",
        "records.count.guard" => "awaits_guard",
        "records.total.field" => "total_field",
        "records.total.value" => "total_value",
        other if other.starts_with("button.question") => "question",
        other if other.starts_with("button.roles") => "roles",
        other if other.starts_with("button.asks") => "asks",
        other => start_column(other.strip_prefix("button.").unwrap_or(other)),
    }
}

/// The names that a line gives.
pub fn names_in(line: &Given) -> Labels {
    given_texts(line, "labels", &Language::ALL)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCOUNT: &str = "accounts.account";

    fn workflow() -> Definition {
        let button = json!({
            "key": "close", "confirm": true, "question": [{ "text": "Close it?" }],
            "labels": { "en": "Close", "fr": "Clôturer" },
        });
        let step = |key: &str, name: &str, ways: Value| json!({ "key": key, "labels": { "en": name }, "transitions": ways });
        let mut first = step(
            "to_sort",
            "To sort",
            json!([
                { "button": button, "guard": "urgent", "to": "running" },
                { "button": button, "to": "closed" },
                { "event": "account.updated", "change": { "field": "status", "to": "won" },
                  "to": "running" },
            ]),
        );
        first["actions"] = json!([
            { "key": "one", "service": "crm.create", "context": { "object": ACCOUNT } },
            { "key": "two", "service": "crm.update", "guard": "urgent" },
        ]);
        first["expiration"] = json!({ "after": { "amount": 3, "unit": "day" }, "to": "closed" });
        serde_json::from_value(json!({
            "starts": [{ "event": "account.created", "guard": "client" }],
            "steps": [
                first,
                step("running", "Running", json!([
                    { "records": { "object": ACCOUNT, "count": {
                        "quantity": "at_least", "least": 2, "guard": "client" } },
                      "to": "closed" },
                ])),
                step("closed", "Closed", json!([])),
            ],
        }))
        .unwrap()
    }

    fn said(definition: &Definition, given: &Value) -> Draft {
        let catalogue = Catalogue::default();
        let about = About {
            catalogue: &catalogue,
            object: ACCOUNT,
        };
        let mut draft = Draft::of(definition);
        draft.say(given.as_object().unwrap(), &about);
        draft
    }

    #[track_caller]
    fn sound(definition: &Definition, given: &Value) -> Definition {
        let draft = said(definition, given);
        assert!(draft.wrong.is_empty(), "{:?}", draft.wrong);
        draft.definition
    }

    #[track_caller]
    fn refused(given: &Value) -> Vec<String> {
        let wrong = said(&workflow(), given).wrong.into_iter();
        wrong.map(|one| one.field).collect()
    }

    fn ways_of(definition: &Definition, step: &str) -> Vec<(Option<String>, String)> {
        let ways = definition.step(step).unwrap().transitions.iter();
        ways.map(|way| (way.guard.clone(), way.to.clone()))
            .collect()
    }

    #[test]
    fn what_is_told_can_be_said_again() {
        let before = workflow();
        let lines = Value::Object(told_as_lines(&before));
        assert_eq!(sound(&before, &lines), before);
        assert_eq!(sound(&before, &json!({})), before);

        // All of it can be said of a new one, whose starts and ways have no key yet. Only the
        // buttons cannot: they are those of the pages.
        let mut before = before;
        for step in &mut before.steps {
            for way in step
                .transitions
                .iter_mut()
                .filter(|way| way.button.is_some())
            {
                way.button = None;
                way.event = Some("account.archived".into());
            }
        }
        let mut lines = Value::Object(told_as_lines(&before));
        for table in [STARTS, WAYS] {
            for line in lines[table].as_array_mut().unwrap() {
                line.as_object_mut().unwrap().remove(KEY);
            }
        }
        assert_eq!(sound(&Definition::default(), &lines), before);
    }

    #[test]
    fn each_thing_has_a_key() {
        let step = &workflow().steps[0];
        assert_eq!(
            way_keys(step),
            [
                "to_sort/close/1",
                "to_sort/close/2",
                "to_sort/account.updated/1"
            ]
        );
    }

    #[test]
    fn what_a_line_leaves_out_stays() {
        let before = workflow();
        let after = sound(
            &before,
            &json!({
                "steps": [{ "key": "running", "labels.fr": "En cours" }],
                "ways": [
                    { "key": "to_sort/account.updated/1", "guard": "client" },
                    { "key": "running/records/1", "awaits_least": 3 },
                ],
                "actions": [{ "key": "two", "guard": null }],
            }),
        );
        let labels = &after.steps[1].labels;
        assert_eq!(labels.get(Language::En), Some("Running"));
        assert_eq!(labels.get(Language::Fr), Some("En cours"));
        let way = &after.steps[0].transitions[2];
        assert_eq!(way.guard.as_deref(), Some("client"));
        assert_eq!(way.change, before.steps[0].transitions[2].change);
        let records = after.steps[1].transitions[0].records.as_ref().unwrap();
        let count = records.count.as_ref().unwrap();
        assert_eq!((count.least, count.guard.as_str()), (Some(3), "client"));
        assert_eq!(after.steps[0].actions[1].guard, None);
        assert_eq!(after.steps[0].expiration, before.steps[0].expiration);
    }

    #[test]
    fn one_more_case_comes_before_the_one_that_is_always_met() {
        let more = json!({ "ways": [
            { "step": "to_sort", "button": "close", "guard": "client", "to": "to_sort" },
        ] });
        let draft = said(&workflow(), &more);
        let way = |guard: Option<&str>, to: &str| (guard.map(str::to_owned), to.to_owned());
        let wanted = [
            way(Some("urgent"), "running"),
            way(Some("client"), "to_sort"),
            way(None, "closed"),
            way(None, "running"),
        ];
        assert_eq!(ways_of(&draft.definition, "to_sort"), wanted);
        // It is a case of the same button.
        let added = draft.definition.steps[0].transitions[1]
            .button
            .as_ref()
            .unwrap();
        assert_eq!(added.labels.get(Language::Fr), Some("Clôturer"));
        assert_eq!(draft.only_one().unwrap(), (WAYS, "to_sort/close/2".into()));
        let former = draft.former_ways();
        assert_eq!(former["to_sort/close/3"], "to_sort/close/2");
        let told = draft.told_at("definition.steps[0].transitions[1].guard");
        assert_eq!(told, "ways[0].guard");
        let told = draft.told_at("definition.steps[0].transitions[2].to");
        assert_eq!(told, "ways.to_sort/close/3.to");
    }

    #[test]
    fn an_event_is_not_a_case_of_what_waits() {
        let after = sound(
            &workflow(),
            &json!({ "ways": [{ "step": "running", "event": "account.updated", "to": "closed" }] }),
        );
        let ways = &after.steps[1].transitions;
        assert!(ways[0].is_automatic() && ways[1].event.is_some());
        // What a button tells is the same for all of its cases.
        let after = sound(
            &workflow(),
            &json!({ "ways": [{ "key": "to_sort/close/1", "labels.en": "End" }] }),
        );
        let named = |rank: usize| after.steps[0].transitions[rank].button.clone().unwrap();
        assert_eq!(named(0), named(1));
        assert_eq!(named(1).labels.get(Language::En), Some("End"));
    }

    #[test]
    fn the_order_given_is_kept() {
        let after = sound(
            &workflow(),
            &json!({
                "steps": [
                    { "key": "to_sort" },
                    { "labels.en": "On hold" },
                    { "key": "running" },
                ],
                "ways": [{ "key": "to_sort/close/2" }, { "key": "to_sort/close/1" }],
                "actions": [{ "key": "two" }, { "key": "one" }],
            }),
        );
        let steps: Vec<_> = after.steps.iter().map(|one| one.key.as_str()).collect();
        assert_eq!(steps, ["to_sort", "on_hold", "running", "closed"]);
        let first: Vec<_> = (ways_of(&after, "to_sort").into_iter())
            .map(|(guard, _)| guard)
            .collect();
        assert_eq!(first, [None, Some("urgent".to_owned()), None]);
        let actions = after.steps[0].actions.iter();
        let actions: Vec<_> = actions.map(|one| one.key.as_str()).collect();
        assert_eq!(actions, ["two", "one"]);
    }

    #[test]
    fn an_action_goes_to_another_step() {
        let after = sound(
            &workflow(),
            &json!({ "actions": [
                { "key": "one", "step": "closed", "moment": "exit" },
                { "step": "running", "moment": "during", "service": CREATE,
                  "object": "m_x:ticket", "after": 2, "unit": "hour" },
            ] }),
        );
        assert_eq!(after.steps[2].exit_actions[0].key, "one");
        let timed = &after.steps[1].timed_actions[0];
        let delay = timed.after.unwrap();
        assert_eq!(
            (timed.key.as_str(), delay.amount, delay.unit),
            ("create_ticket", Some(2), Unit::Hour)
        );
    }

    #[test]
    fn what_is_not_there_is_refused_where_it_is_said() {
        let given = json!({
            "starts": [{ "key": "start_9", "guard": "client" }],
            "steps": [{ "key": "closed" }, { "key": "closed" }],
            "ways": [
                { "key": "to_sort/close/9" },
                { "step": "nowhere", "event": "account.updated", "to": "closed" },
                { "event": "account.updated", "to": "closed" },
            ],
            "actions": [{ "key": "one", "step": "nowhere" }],
        });
        let wanted = [
            "starts[0].key",
            "steps[1].key",
            "ways[0].key",
            "ways[1].step",
            "ways[2].step",
            "actions[0].step",
        ];
        assert_eq!(refused(&given), wanted);
    }

    #[test]
    fn what_is_wrong_is_told_by_its_line_or_by_its_key() {
        let given = json!({ "steps": [{ "key": "running" }], "actions": [{ "key": "two" }] });
        let draft = said(&workflow(), &given);
        for (path, told) in [
            ("definition.steps[1].expiration.to", "steps[0].expires_to"),
            ("definition.steps[2].labels.fr", "steps.closed.labels.fr"),
            ("definition.steps[2]", "steps.closed.key"),
            (
                "definition.steps[0].actions[1].service",
                "actions[0].service",
            ),
            (
                "definition.steps[0].actions[0].context.object",
                "actions.one.object",
            ),
            (
                "definition.steps[0].actions[0].values.name",
                "values.one.name",
            ),
            (
                "definition.starts[0].change.field",
                "starts.start_1.change_field",
            ),
            (
                "definition.steps[1].transitions[0].records.count.guard",
                "ways.running/records/1.awaits_guard",
            ),
            ("labels.fr", "labels.fr"),
        ] {
            assert_eq!(draft.told_at(path), told);
        }
    }
}

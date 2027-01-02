//! What a program does with the guards: the same as on their page. The conditions are lines, each
//! with a key that tells its place, and one that is left out stays.

use std::collections::{HashMap, HashSet};

use crm_kernel::actions::Action;
use crm_kernel::building::{Built, Form, Parts, Site, Wrong};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{self, Detail, Element, Kind as Of, Section};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterKind};
use crm_kernel::views::{Column, Kind as Told, Line, Lines, Table};
use crm_kernel::{Error, Reason as Common, Result, TenantTx, settings_lock, uses};
use crm_schemas::{
    GENERAL, USED_BY, asked_groups, asked_key, asked_names, check_confirmed, confirmed,
    fully_named, given_texts, labels_told, naming, together, users_told,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::building_words::{self as words, with};
use crate::check::{self, Refused};
use crate::information::{Catalogue, Information, Kind};
use crate::model::{
    Comparison, Condition, Group, Guard, GuardInput, GuardUpdate, Matching, Quantity,
};
use crate::store::{self, Outcome, setting};
use crate::{Reason, TABLE, WRITE};

/// What can be done with a guard: the buttons of its screen, and what a program is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum GuardDeed {
    Add,
    Change,
    Delete,
}

impl GuardDeed {
    pub const fn names(self) -> Names {
        match self {
            Self::Add => words::ADD,
            Self::Change => words::CHANGE,
            Self::Delete => words::DELETE,
        }
    }
}

/// The same for each guard.
pub async fn actions(tx: &mut TenantTx) -> Result<Vec<Action<GuardDeed>>> {
    let lock = lock(tx).await?;
    let all = [GuardDeed::Add, GuardDeed::Change, GuardDeed::Delete];
    let all = all.map(|one| Action::new(one, one.names(), lock.as_ref()));
    Ok(all.into())
}

/// What would refuse a change of any guard.
async fn lock(tx: &mut TenantTx) -> Result<Option<Error>> {
    Ok(match tx.context().require(WRITE) {
        Err(refused) => Some(refused),
        Ok(()) => settings_lock(tx).await?.any,
    })
}

const ADD_GUARD: &str = "add_guard";
const UPDATE: &str = "update";
const TRY: &str = "try";
const DELETE: &str = "delete";

const LABELS: &str = "labels";
const OBJECT: &str = "object";
const OTHER: &str = "other";
const MATCHING: &str = "matching";
const CONDITIONS: &str = "conditions";
const RECORD: &str = "record";

const KEY: &str = "key";
const WITHIN: &str = "in";
const TYPE: &str = "type";
const FIELD: &str = "field";
const IS: &str = "is";
const VALUE: &str = "value";
const OTHER_FIELD: &str = "other_field";
const CASE: &str = "case_sensitive";
const ACCENTS: &str = "accent_sensitive";
const RELATION: &str = "relation";
const QUANTITY: &str = "quantity";
const LEAST: &str = "least";
const REMOVED: &str = "removed";

type Given = Map<String, Value>;

fn text<'a>(given: &'a Given, name: &str) -> Option<&'a str> {
    let text = given.get(name)?.as_str()?.trim();
    (!text.is_empty()).then_some(text)
}

fn named<T: DeserializeOwned>(given: &Given, name: &str) -> Option<T> {
    serde_json::from_value(given.get(name)?.clone()).ok()
}

fn is_guard(site: &Site) -> Option<&Element> {
    match site {
        Site::Element(element) if element.kind == Of::Guard && element.archived_at.is_none() => {
            Some(element)
        }
        _ => None,
    }
}

// ---- The conditions, as lines

/// A condition, apart from what it contains.
#[derive(Clone, Debug)]
struct Node {
    key: String,
    /// The line that says it, if one does.
    rank: Option<usize>,
    said: Given,
}

/// A value as a text, whatever its kind. Several are separated by commas, unless one of them has
/// some.
fn typed(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(all) => {
            let all: Vec<_> = all.iter().map(typed).collect();
            match all.iter().any(|one| one.contains(',')) {
                true => all.iter().map(|one| format!("{one}\n")).collect(),
                false => all.join(", "),
            }
        }
        other => other.to_string(),
    }
}

/// Each with its place as its key: `2.1` is the first one of the second one.
fn nodes_of(conditions: &[Condition], within: Option<&str>, nodes: &mut Vec<Node>) {
    for (at, condition) in conditions.iter().enumerate() {
        let key = match within {
            Some(within) => format!("{within}.{}", at + 1),
            None => (at + 1).to_string(),
        };
        let (said, inside) = match condition {
            Condition::Field {
                field,
                is,
                value,
                other,
                case_sensitive,
                accent_sensitive,
            } => {
                let told = json!({
                    TYPE: "field", FIELD: field, IS: is, VALUE: value.as_ref().map(typed),
                    OTHER_FIELD: other, CASE: case_sensitive.then_some(true),
                    ACCENTS: accent_sensitive.then_some(true),
                });
                (told, None)
            }
            Condition::Group {
                matching,
                conditions,
            } => {
                let told = json!({ TYPE: "group", MATCHING: matching });
                (told, Some(conditions))
            }
            Condition::Related {
                relation,
                quantity,
                least,
                matching,
                conditions,
            } => {
                let told = json!({
                    TYPE: "related", RELATION: relation, QUANTITY: quantity, LEAST: least,
                    MATCHING: matching,
                });
                (told, Some(conditions))
            }
        };
        let mut said = said.as_object().cloned().unwrap_or_default();
        said.insert(KEY.to_owned(), json!(key));
        said.insert(WITHIN.to_owned(), json!(within));
        said.retain(|_, value| !value.is_null());
        nodes.push(Node {
            key: key.clone(),
            rank: None,
            said,
        });
        if let Some(inside) = inside {
            nodes_of(inside, Some(&key), nodes);
        }
    }
}

fn lines_of(definition: &Group) -> Vec<Node> {
    let mut nodes = Vec::new();
    nodes_of(&definition.conditions, None, &mut nodes);
    nodes
}

/// What a line changes in a condition. What goes with what it replaces goes away with it.
fn change(said: &mut Given, line: &Given) {
    let gives = |name: &str| line.get(name).is_some_and(|value| !value.is_null());
    let takes_none = matches!(
        named(line, IS),
        Some(Comparison::Me | Comparison::Empty | Comparison::Filled)
    );
    if gives(OTHER_FIELD) || takes_none {
        said.remove(VALUE);
    }
    if gives(VALUE) || takes_none {
        said.remove(OTHER_FIELD);
    }
    if named(line, QUANTITY).is_some_and(|quantity: Quantity| quantity != Quantity::AtLeast) {
        said.remove(LEAST);
    }
    for (name, value) in line {
        // Its key never changes.
        if name == KEY {
            continue;
        }
        match value.is_null() || value == "" {
            true => said.remove(name),
            false => said.insert(name.clone(), value.clone()),
        };
    }
}

/// What the lines make of the conditions that are there.
struct Merged {
    nodes: Vec<Node>,
    /// Keys of those that go away.
    removed: Vec<String>,
}

fn merged(before: &Group, given: &Given) -> Merged {
    let mut nodes = lines_of(before);
    let lines = given.get(CONDITIONS).and_then(Value::as_array);
    let lines = lines.into_iter().flatten().enumerate();
    let lines = lines.filter_map(|(rank, line)| Some((rank, line.as_object()?)));
    let mut going = Vec::new();
    for (rank, line) in lines {
        let key = text(line, KEY);
        let known = nodes.iter_mut().find(|node| key == Some(&node.key));
        if line.get(REMOVED) == Some(&json!(true)) {
            going.extend(known.map(|node| node.key.clone()));
            continue;
        }
        if let Some(node) = known {
            change(&mut node.said, line);
            node.rank = Some(rank);
            continue;
        }
        let mut said = Given::new();
        change(&mut said, line);
        nodes.push(Node {
            // Nothing can be named like this.
            key: key.map_or_else(|| format!("\n{rank}"), str::to_owned),
            rank: Some(rank),
            said,
        });
    }
    let mut removed = Vec::new();
    while let Some(key) = going.pop() {
        let inside = nodes
            .iter()
            .filter(|node| text(&node.said, WITHIN) == Some(&key));
        going.extend(
            inside
                .filter(|node| node.rank.is_none())
                .map(|one| one.key.clone()),
        );
        nodes.retain(|node| node.key != key);
        removed.push(key);
    }
    removed.sort();
    Merged { nodes, removed }
}

/// Conditions being put together again.
struct Builder<'a> {
    catalogue: &'a Catalogue,
    object: &'a str,
    nodes: &'a [Node],
    wrong: Vec<Wrong>,
    /// The condition at each path of the definition.
    places: HashMap<String, &'a Node>,
    done: HashSet<&'a str>,
}

fn place_of(node: &Node) -> String {
    match node.rank {
        Some(rank) => format!("{CONDITIONS}[{rank}]"),
        None => format!("{CONDITIONS}.{}", node.key),
    }
}

/// A value of this kind. One that is not stays a text, which is refused where it is checked.
fn value_of(information: Option<&Information>, is: Comparison, value: &Value) -> Value {
    let one = |text: &str| {
        let text = text.trim();
        let read = match information.map(|one| one.kind) {
            Some(Kind::Number) => text.parse().ok().map(Value::Number),
            Some(Kind::Boolean) => text.parse().ok().map(Value::Bool),
            _ => None,
        };
        read.unwrap_or_else(|| json!(text))
    };
    let Some(text) = value.as_str() else {
        return value.clone();
    };
    if !matches!(is, Comparison::OneOf | Comparison::Between) {
        return one(text);
    }
    let separator = if text.contains('\n') { '\n' } else { ',' };
    let all = text.split(separator).filter(|one| !one.trim().is_empty());
    all.map(one).collect()
}

impl<'a> Builder<'a> {
    fn missing(&mut self, node: &Node, name: &str) {
        self.wrong.push(Wrong {
            field: format!("{}.{name}", place_of(node)),
            error: Error::invalid(Common::Required),
        });
    }

    /// Those directly in this one. `there`: what they are about.
    fn inside(
        &mut self,
        within: Option<&str>,
        there: &'a [Information],
        path: &str,
    ) -> Vec<Condition> {
        let mut all = Vec::new();
        for node in self.nodes {
            if text(&node.said, WITHIN) != within || !self.done.insert(&node.key) {
                continue;
            }
            let path = format!("{path}.conditions[{}]", all.len());
            if let Some(condition) = self.condition(node, there, &path) {
                self.places.insert(path, node);
                all.push(condition);
            }
        }
        all
    }

    fn condition(
        &mut self,
        node: &'a Node,
        there: &'a [Information],
        path: &str,
    ) -> Option<Condition> {
        let said = &node.said;
        let matching = named(said, MATCHING).unwrap_or_default();
        Some(match text(said, TYPE) {
            Some("group") => Condition::Group {
                matching,
                conditions: self.inside(Some(&node.key), there, path),
            },
            Some("related") => {
                let relation = text(said, RELATION).map(str::to_owned);
                let Some(relation) = relation else {
                    self.missing(node, RELATION);
                    // What it contains is not about anything known.
                    self.done.extend(self.nodes.iter().filter_map(|one| {
                        (text(&one.said, WITHIN) == Some(&node.key)).then_some(one.key.as_str())
                    }));
                    return None;
                };
                let link = self.catalogue.link(self.object, &relation);
                let there = link.map_or(&[][..], |link| &link.information);
                // What is no such number is refused as one that is out of range.
                let least = said.get(LEAST).map(|least| {
                    let least = least.as_f64().filter(|least| least.fract() == 0.0);
                    let least = least.and_then(|least| format!("{least:.0}").parse().ok());
                    least.unwrap_or(0)
                });
                Condition::Related {
                    relation,
                    quantity: named(said, QUANTITY).unwrap_or(Quantity::Some),
                    least,
                    matching,
                    conditions: self.inside(Some(&node.key), there, path),
                }
            }
            _ => {
                let (field, is) = (text(said, FIELD), named(said, IS));
                if field.is_none() {
                    self.missing(node, FIELD);
                }
                if is.is_none() {
                    self.missing(node, IS);
                }
                let (field, is) = (field?, is?);
                let information = there.iter().find(|one| one.key == field);
                let is_said = |name: &str| said.get(name) == Some(&json!(true));
                Condition::Field {
                    field: field.to_owned(),
                    is,
                    value: said.get(VALUE).map(|one| value_of(information, is, one)),
                    other: text(said, OTHER_FIELD).map(str::to_owned),
                    case_sensitive: is_said(CASE),
                    accent_sensitive: is_said(ACCENTS),
                }
            }
        })
    }

    /// Where a path of the definition was said.
    fn told_at(&self, path: &str) -> String {
        let mut within = path;
        loop {
            if let Some(node) = self.places.get(within) {
                let rest = match &path[within.len()..] {
                    ".other" => ".other_field",
                    rest => rest,
                };
                return format!("{}{rest}", place_of(node));
            }
            match within.rfind('.') {
                Some(at) => within = &within[..at],
                None => break,
            }
        }
        match path {
            "definition" => CONDITIONS.to_owned(),
            _ => path.to_owned(),
        }
    }
}

/// What is given, and all that is refused of it.
struct Read {
    definition: Group,
    wrong: Vec<Wrong>,
    parts: Parts,
}

/// `about`: the type of record, and the one of the other record.
fn read(
    catalogue: &Catalogue,
    (object, other): (&str, Option<&str>),
    before: &Group,
    given: &Given,
) -> Read {
    let Merged { nodes, removed } = merged(before, given);
    let mut builder = Builder {
        catalogue,
        object,
        nodes: &nodes,
        wrong: Vec::new(),
        places: HashMap::new(),
        done: HashSet::new(),
    };
    let conditions = builder.inside(None, catalogue.all_of(object), "definition");
    let mut definition = Group {
        matching: named(given, MATCHING).unwrap_or(before.matching),
        conditions,
    };
    for node in &nodes {
        // What a condition that changed its type contained goes away with it.
        if node.rank.is_some() && !builder.done.contains(node.key.as_str()) {
            let key = text(&node.said, WITHIN).unwrap_or_default().to_owned();
            builder.wrong.push(Wrong {
                field: format!("{}.{WITHIN}", place_of(node)),
                error: Error::invalid(Reason::UnknownConditionGroup { key }),
            });
        }
    }
    let is_whole = builder.wrong.is_empty();
    for Refused { path, reason } in check::check_all(catalogue, object, other, &mut definition) {
        // It may only be empty for what was refused above.
        if is_whole || reason != Reason::NoCondition {
            let wrong = Wrong {
                field: builder.told_at(&path),
                error: Error::invalid(reason),
            };
            builder.wrong.push(wrong);
        }
    }
    let Builder { wrong, places, .. } = builder;
    let there = lines_of(before);
    let mut parts = Parts {
        removed,
        ..Parts::default()
    };
    for (path, node) in &places {
        // As it is told once the guard is opened again.
        let key = path.replace("definition.conditions[", "");
        let key = key.replace("].conditions[", ".").replace(']', "");
        let key = key
            .split('.')
            .filter_map(|at| at.parse::<usize>().ok().map(|at| (at + 1).to_string()));
        let key = key.collect::<Vec<_>>().join(".");
        let among = match there.iter().find(|one| one.key == node.key) {
            None => &mut parts.added,
            Some(one) if one.said == node.said => &mut parts.kept,
            Some(_) => &mut parts.changed,
        };
        among.push(key);
    }
    for all in [&mut parts.added, &mut parts.changed, &mut parts.kept] {
        all.sort();
    }
    Read {
        definition,
        wrong,
        parts,
    }
}

// ---- What is asked

fn asked(key: &str, names: Names, kind: ParameterKind) -> Parameter {
    Parameter::new(key, names, GENERAL, kind)
}

fn choice(key: &str, names: Names, all: &[(&str, Names)]) -> Parameter {
    let all = all.iter();
    let all = all.map(|(key, names)| ParameterChoice::new(*key, *names));
    asked(key, names, ParameterKind::Choice).choices(all.collect())
}

fn name_in(labels: &Labels, language: Language) -> &str {
    let own = labels.get(language).filter(|name| !name.is_empty());
    let mut any = labels.iter().map(|(_, name)| name);
    own.or_else(|| any.find(|name| !name.is_empty()))
        .unwrap_or_default()
}

/// « [is, is_not, empty, filled] status (Statut, liste ticket_status) », in this language.
fn information_told(all: &[Information], language: Language) -> String {
    let mut alike: Vec<(&[Comparison], Vec<String>)> = Vec::new();
    for one in all.iter().filter(|one| !one.archived) {
        let mut name = name_in(&one.labels, language).to_owned();
        if let Some(list) = &one.list {
            name = format!("{name}, {} {list}", words::LIST.get(language));
        } else if !one.choices.is_empty() {
            let keys: Vec<_> = one.choices.iter().map(|choice| choice.key).collect();
            name = format!("{name}, {}", keys.join(" | "));
        }
        let told = format!("{} ({name})", one.key);
        let comparisons = one.comparisons();
        match alike.iter_mut().find(|(other, _)| *other == comparisons) {
            Some((_, among)) => among.push(told),
            None => alike.push((comparisons, vec![told])),
        }
    }
    let alike = alike.iter().map(|(comparisons, all)| {
        let keys = comparisons.iter().map(|is| typed(&json!(is)));
        let keys: Vec<_> = keys.collect();
        format!("[{}] {}.", keys.join(", "), all.join(", "))
    });
    alike.collect::<Vec<_>>().join(" ")
}

/// Everything that the conditions can be about, for whoever writes them.
fn all_told(catalogue: &Catalogue, object: &str, other: Option<&str>) -> Labels {
    let name = catalogue.about().find(|(one, _)| *one == object);
    let Some((_, name)) = name else {
        return Labels::default();
    };
    Labels::in_each(|language| {
        let own = words::INFORMATION_OF.get(language);
        let own = own.replace("{name}", name_in(&name, language));
        let mut all = vec![own, information_told(catalogue.all_of(object), language)];
        for link in catalogue.links(object).iter().filter(|one| !one.archived) {
            let way = words::RELATION_OF.get(language);
            let way = way.replace("{key}", link.key);
            all.push(way.replace("{name}", name_in(&link.labels, language)));
            all.push(information_told(&link.information, language));
        }
        if let Some(other) = other {
            all.push(words::OTHER_HAS.get(language).to_owned());
            all.push(information_told(catalogue.all_of(other), language));
        }
        all.join(" ")
    })
}

fn conditions_asked(catalogue: &Catalogue, object: &str, other: Option<&str>) -> Vec<Parameter> {
    use ParameterKind::{Lines, Number, Text, YesNo};
    let links = catalogue.links(object).iter().filter(|link| !link.archived);
    let links = links.map(|link| ParameterChoice::new(link.key, link.labels.clone()));
    let relation = asked(RELATION, words::RELATION, ParameterKind::Choice);
    let columns = vec![
        asked(KEY, words::KEY, Text).help(words::KEY_HELP),
        asked(WITHIN, words::WITHIN, Text).help(words::WITHIN_HELP),
        choice(TYPE, words::TYPE, &words::TYPES).help(words::TYPE_HELP),
        asked(FIELD, words::INFORMATION, Text),
        choice(IS, words::COMPARISON, &words::COMPARISONS),
        asked(VALUE, words::VALUE, Text).help(words::VALUE_HELP),
        asked(OTHER_FIELD, words::OTHER_FIELD, Text).help(words::OTHER_FIELD_HELP),
        asked(CASE, words::CASE, YesNo),
        asked(ACCENTS, words::ACCENTS, YesNo),
        relation.choices(links.collect()),
        choice(QUANTITY, words::QUANTITY, &words::QUANTITIES),
        asked(LEAST, words::LEAST, Number),
        choice(MATCHING, words::MATCHING, &words::MATCHINGS),
        asked(REMOVED, words::REMOVED, YesNo),
    ];
    let help = [
        words::CONDITIONS_HELP.into(),
        all_told(catalogue, object, other),
    ];
    vec![
        choice(MATCHING, words::MATCHING, &words::MATCHINGS),
        asked(CONDITIONS, words::CONDITIONS, Lines)
            .columns(columns)
            .help(together(&help)),
    ]
}

fn told(definition: &Group) -> Given {
    let lines: Vec<_> = lines_of(definition)
        .into_iter()
        .map(|node| node.said)
        .collect();
    Given::from_iter([
        (MATCHING.to_owned(), json!(definition.matching)),
        (CONDITIONS.to_owned(), json!(lines)),
    ])
}

/// Only records are tried: the rest depends on what someone is doing.
fn can_be_tried(tx: &TenantTx, catalogue: &Catalogue, guard: &Guard) -> bool {
    let record = catalogue.record(&guard.object).ok();
    guard.other.is_none() && record.is_some_and(|record| tx.allows(record.table.read))
}

pub async fn deeds(tx: &mut TenantTx, site: &Site) -> Result<Vec<Deed>> {
    let lock = lock(tx).await?;
    let is_allowed = tx.context().allows(WRITE);
    let deed = |key: &str, names: Names, off: Option<&Error>| Deed {
        is_allowed,
        off: off.map(|off| Error::conflict(off.told())),
        ..Deed::new(key, names, None)
    };
    if crm_schemas::is_open_module(tx, site).await? {
        return Ok(vec![deed(ADD_GUARD, words::ADD, lock.as_ref())]);
    }
    let Some(element) = is_guard(site) else {
        return Ok(Vec::new());
    };
    let guard = store::get(tx, element.id).await?;
    let used_by = uses::of(tx, setting(&guard.key)).await?;
    let used_by = fully_named(tx, used_by).await?;
    let used = (!used_by.is_empty()).then(|| Error::conflict(Common::SettingUsed { used_by }));
    let mut all = vec![deed(UPDATE, words::CHANGE, lock.as_ref())];
    let catalogue = Catalogue::load(tx).await?;
    if can_be_tried(tx, &catalogue, &guard) {
        all.push(Deed::new(TRY, words::TRY, None));
    }
    let off = lock.as_ref().or(used.as_ref());
    all.push(deed(DELETE, words::DELETE, off));
    Ok(all)
}

async fn version_of(tx: &mut TenantTx, guard: &Guard) -> Result<Option<String>> {
    let dates = elements::dates(tx, &[(TABLE, guard.id)]).await?;
    Ok(Some(dates.version.to_string()))
}

fn for_new(catalogue: &Catalogue, languages: &[Language], given: &Given) -> Form {
    let objects = catalogue
        .about()
        .map(|(object, names)| ParameterChoice::new(object, names));
    let others = catalogue.records().iter().map(|one| one.object);
    let others = others.map(|one| ParameterChoice::new(one.name, one.names));
    let object = asked(OBJECT, words::OBJECT, ParameterKind::Choice);
    let other = asked(OTHER, words::OTHER, ParameterKind::Choice);
    let mut parameters = asked_names(languages, true);
    parameters.extend([
        asked_key(true),
        object
            .required()
            .choices(objects.collect())
            .help(words::OBJECT_HELP),
        other.choices(others.collect()).help(words::OTHER_HELP),
    ]);
    let about = text(given, OBJECT).unwrap_or_default();
    parameters.extend(conditions_asked(catalogue, about, text(given, OTHER)));
    Form {
        groups: asked_groups(&parameters),
        parameters,
        start: Given::from_iter([(MATCHING.to_owned(), json!(Matching::All))]),
        ..Form::default()
    }
}

pub async fn form(
    tx: &mut TenantTx,
    site: &Site,
    key: &str,
    given: &Given,
) -> Result<Option<Form>> {
    let languages = culture::languages(tx).await?;
    if key == ADD_GUARD && matches!(site, Site::Module { .. }) {
        let catalogue = Catalogue::load(tx).await?;
        return Ok(Some(for_new(&catalogue, &languages, given)));
    }
    let Some(element) = is_guard(site) else {
        return Ok(None);
    };
    let guard = store::get(tx, element.id).await?;
    let catalogue = Catalogue::load_with_values(tx).await?;
    let about = (guard.object.as_str(), guard.other.as_deref());
    let mut start = told(&guard.definition);
    let mut version = None;
    let parameters = match key {
        UPDATE => {
            let mut parameters = asked_names(&languages, false);
            parameters.extend([
                asked_key(false),
                asked(OBJECT, words::OBJECT, ParameterKind::Text).read_only(),
                asked(OTHER, words::OTHER, ParameterKind::Text).read_only(),
            ]);
            parameters.extend(conditions_asked(&catalogue, about.0, about.1));
            let next = read(&catalogue, about, &guard.definition, given);
            let is_changed = next.definition != guard.definition.0;
            let next = (next.wrong.is_empty() && is_changed).then_some(&next.definition);
            let all = consequences(tx, &catalogue, &guard, next).await?;
            parameters.extend(confirmed(&all).map(|one| Parameter {
                required: next.is_some(),
                ..one
            }));
            start.extend(labels_told(&guard.labels));
            start.extend([
                (KEY.to_owned(), json!(guard.key)),
                (OBJECT.to_owned(), json!(guard.object)),
                (OTHER.to_owned(), json!(guard.other)),
            ]);
            version = version_of(tx, &guard).await?;
            parameters
        }
        TRY => {
            let record = asked(RECORD, words::RECORD, ParameterKind::Text);
            let mut parameters = vec![record.help(words::RECORD_HELP)];
            parameters.extend(conditions_asked(&catalogue, about.0, about.1));
            parameters
        }
        DELETE => {
            start.clear();
            version = version_of(tx, &guard).await?;
            Vec::new()
        }
        _ => return Ok(None),
    };
    Ok(Some(Form {
        groups: asked_groups(&parameters),
        parameters,
        start,
        version,
        ..Form::default()
    }))
}

// ---- What else a change does

/// How many records meet it, when this can be told.
async fn met_by(tx: &mut TenantTx, catalogue: &Catalogue, guard: &Guard) -> Result<Option<i64>> {
    if !can_be_tried(tx, catalogue, guard) {
        return Ok(None);
    }
    let ctx = tx.context().clone();
    match store::count(tx, &ctx, catalogue, guard, None).await {
        Ok(count) => Ok(Some(count.met)),
        // It names something that is not there any more.
        Err(error) if error.reason().is_some() => Ok(None),
        Err(error) => Err(error),
    }
}

/// What someone has to know before this guard is changed, when something looks at it. `next`: its
/// new conditions.
async fn consequences(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    guard: &Guard,
    next: Option<&Group>,
) -> Result<Vec<Labels>> {
    let used_by = uses::of(tx, setting(&guard.key)).await?;
    let used_by = fully_named(tx, used_by).await?;
    let following = uses::following(tx, setting(&guard.key)).await?;
    let mut all = Vec::new();
    if !used_by.is_empty() {
        let names: Vec<_> = used_by.iter().map(|one| one.labels.clone()).collect();
        all.push(naming(words::AT_ONCE, &names));
    }
    if !following.is_empty() {
        let names = following.iter().map(|one| {
            Labels::in_each(|language| {
                format!("{} ({})", name_in(&one.labels, language), one.records)
            })
        });
        all.push(naming(words::IN_PROGRESS, &names.collect::<Vec<_>>()));
    }
    let Some(next) = next.filter(|_| !all.is_empty()) else {
        return Ok(all);
    };
    let next = Guard {
        definition: Json(next.clone()),
        ..guard.clone()
    };
    let before = met_by(tx, catalogue, guard).await?;
    let after = met_by(tx, catalogue, &next).await?;
    if let Some((before, after)) = before.zip(after) {
        let holes = [
            ("{before}", before.to_string()),
            ("{after}", after.to_string()),
        ];
        all.push(with(words::BEFORE_AFTER, &holes));
    }
    let specializations = used_by.iter().filter(|one| one.object == "linked_table");
    let names: Vec<_> = specializations.map(|one| one.labels.clone()).collect();
    if guard.other.is_none() && !names.is_empty() {
        let ctx = tx.context().clone();
        let leaving = store::leaving(tx, &ctx, catalogue, guard, &next).await?;
        if leaving > 0 {
            let sentence = naming(words::LEAVING, &names);
            all.push(with(sentence, &[("{count}", leaving.to_string())]));
        }
    }
    Ok(all)
}

/// What refuses it is told now.
pub async fn confirmation(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Labels>> {
    let (DELETE, Some(element)) = (key, is_guard(site)) else {
        return Ok(None);
    };
    store::delete(tx, element.id).await?;
    Ok(Some(words::UNUSED.into()))
}

// ---- Doing it

async fn add(tx: &mut TenantTx, values: &Given) -> Result<Built> {
    uses::lock(tx).await?;
    let languages = culture::languages(tx).await?;
    let catalogue = Catalogue::load_with_values(tx).await?;
    let object = text(values, OBJECT).unwrap_or_default();
    let other = text(values, OTHER);
    let nothing = Group {
        matching: Matching::All,
        conditions: Vec::new(),
    };
    let read = read(&catalogue, (object, other), &nothing, values);
    if !read.wrong.is_empty() {
        return Ok(Built::Wrong(read.wrong));
    }
    let english = text(values, "labels.en").unwrap_or_default();
    let taken: Vec<String> = sqlx::query_scalar("SELECT key FROM guards.guards")
        .fetch_all(tx.conn())
        .await?;
    let input = GuardInput {
        key: Some(crm_schemas::value_key(english, &taken)),
        object: object.to_owned(),
        other: other.map(str::to_owned),
        labels: given_texts(values, LABELS, &languages),
        definition: read.definition,
    };
    let made = store::create(tx, input).await?;
    Ok(Built::Done {
        id: made.id,
        parts: Some(read.parts),
        note: None,
    })
}

async fn update(tx: &mut TenantTx, guard: Guard, values: &Given) -> Result<Built> {
    uses::lock(tx).await?;
    let catalogue = Catalogue::load_with_values(tx).await?;
    let about = (guard.object.as_str(), guard.other.as_deref());
    let read = read(&catalogue, about, &guard.definition, values);
    if !read.wrong.is_empty() {
        return Ok(Built::Wrong(read.wrong));
    }
    let is_changed = read.definition != guard.definition.0;
    let all = match is_changed {
        true => consequences(tx, &catalogue, &guard, Some(&read.definition)).await?,
        false => Vec::new(),
    };
    if let Some(wrong) = check_confirmed(&all, values) {
        return Ok(wrong);
    }
    let input = GuardUpdate {
        labels: given_texts(values, LABELS, &Language::ALL),
        definition: read.definition,
    };
    store::update(tx, guard.id, input).await?;
    Ok(Built::Done {
        id: guard.id,
        parts: Some(read.parts),
        note: (!all.is_empty()).then(|| together(&all)),
    })
}

/// Of each condition of the guard, in the order of its lines.
fn outcome_lines(nodes: &[Node], within: Option<&str>, all: &[Outcome], lines: &mut Vec<Line>) {
    let here = nodes
        .iter()
        .filter(|node| text(&node.said, WITHIN) == within);
    for (node, one) in here.zip(all) {
        let values = json!({
            KEY: node.key, "met": one.met, "found": one.found, "matching": one.matching,
        });
        lines.push(Line {
            id: None,
            values: values.as_object().cloned().unwrap_or_default(),
        });
        outcome_lines(nodes, Some(&node.key), &one.conditions, lines);
    }
}

fn table(columns: Vec<Column>, lines: Vec<Line>) -> Table {
    let total = i64::try_from(lines.len()).unwrap_or(i64::MAX);
    Table {
        object: None,
        columns,
        lines: Lines { lines, total },
    }
}

/// With the conditions of the guard, or those given in their place. Nothing is saved.
async fn attempt(tx: &mut TenantTx, guard: Guard, values: &Given) -> Result<Built> {
    let catalogue = Catalogue::load_with_values(tx).await?;
    let about = (guard.object.as_str(), guard.other.as_deref());
    let read = read(&catalogue, about, &guard.definition, values);
    if !read.wrong.is_empty() {
        return Ok(Built::Wrong(read.wrong));
    }
    let asked = Guard {
        definition: Json(read.definition),
        ..guard
    };
    let ctx = tx.context().clone();
    let Some(record) = text(values, RECORD) else {
        let count = store::count(tx, &ctx, &catalogue, &asked, None).await?;
        let holes = [
            ("{met}", count.met.to_string()),
            ("{total}", count.total.to_string()),
        ];
        return Ok(Built::Tried {
            id: asked.id,
            shown: None,
            note: Some(with(words::COUNTED, &holes)),
        });
    };
    let unknown = || Error::invalid(Reason::UnknownRecord).on(RECORD);
    let record: Uuid = record.parse().map_err(|_| unknown())?;
    let outcome = store::try_on(tx, &ctx, &catalogue, &asked, record, None).await;
    let outcome = match outcome {
        Err(Error::NotFound) => return Err(unknown()),
        outcome => outcome?,
    };
    let mut lines = Vec::new();
    let nodes = lines_of(&asked.definition);
    outcome_lines(&nodes, None, &outcome.conditions, &mut lines);
    let columns = vec![
        Column::new(KEY, words::KEY, Told::Text),
        Column::new("met", words::MET, Told::Boolean),
        Column::new("found", words::FOUND, Told::Number),
        Column::new("matching", words::MATCHED, Told::Number),
    ];
    let note = if outcome.met {
        words::MET
    } else {
        words::NOT_MET
    };
    Ok(Built::Tried {
        id: asked.id,
        shown: Some(table(columns, lines)),
        note: Some(note.into()),
    })
}

pub async fn build(
    tx: &mut TenantTx,
    site: &Site,
    key: &str,
    values: &Given,
) -> Result<Option<Built>> {
    if key == ADD_GUARD && matches!(site, Site::Module { .. }) {
        return add(tx, values).await.map(Some);
    }
    let Some(element) = is_guard(site) else {
        return Ok(None);
    };
    let guard = store::get(tx, element.id).await?;
    Ok(Some(match key {
        UPDATE => update(tx, guard, values).await?,
        TRY => attempt(tx, guard, values).await?,
        DELETE => {
            store::delete(tx, guard.id).await?;
            guard.id.into()
        }
        _ => return Ok(None),
    }))
}

// ---- Opening one

pub async fn detail(tx: &mut TenantTx, element: &Element) -> Result<Option<Detail>> {
    if element.kind != Of::Guard || element.archived_at.is_some() {
        return Ok(None);
    }
    let guard = store::get(tx, element.id).await?;
    let details = store::details(tx, vec![guard]).await?;
    let Some(one) = details.into_iter().next() else {
        return Ok(None);
    };
    let problem = one.problem.map(|reason| json!(reason)["reason"].clone());
    let catalogue = Catalogue::load(tx).await?;
    // One that is gone keeps its key.
    let named = |key: &str| {
        let mut all = catalogue.about();
        let labels = all.find(|(object, _)| *object == key);
        json!({ "key": key, "labels": labels.map(|(_, labels)| labels).unwrap_or_default() })
    };
    let values = json!({
        OBJECT: named(&one.guard.object), OTHER: one.guard.other.as_deref().map(named),
        MATCHING: one.guard.definition.matching,
        "problem": problem,
    });
    let lines = lines_of(&one.guard.definition).into_iter();
    let lines = lines.map(|node| Line {
        id: None,
        values: node.said,
    });
    let text = |key: &str, names: Names| Column::new(key, names, Told::Text);
    let columns = vec![
        text(KEY, words::KEY),
        text(WITHIN, words::WITHIN),
        text(TYPE, words::TYPE),
        text(FIELD, words::INFORMATION),
        text(IS, words::COMPARISON),
        text(VALUE, words::VALUE),
        text(OTHER_FIELD, words::OTHER_FIELD),
        Column::new(CASE, words::CASE, Told::Boolean),
        Column::new(ACCENTS, words::ACCENTS, Told::Boolean),
        text(RELATION, words::RELATION),
        text(QUANTITY, words::QUANTITY),
        Column::new(LEAST, words::LEAST, Told::Number),
        text(MATCHING, words::MATCHING),
    ];
    let conditions = Section {
        key: CONDITIONS.to_owned(),
        names: words::CONDITIONS.into(),
        table: table(columns, lines.collect()),
        opens: false,
        on_request: false,
    };
    let used_by = users_told(tx, ("used_by", USED_BY), one.used_by).await?;
    Ok(Some(Detail {
        columns: vec![
            Column::new(OBJECT, words::OBJECT, Told::Named),
            Column::new(OTHER, words::OTHER, Told::Named),
            text(MATCHING, words::MATCHING),
            text("problem", words::PROBLEM),
        ],
        values: values.as_object().cloned().unwrap_or_default(),
        sections: vec![conditions, used_by],
        rows: Vec::new(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A prospect, whose parent is a customer and has a name.
    fn before() -> Group {
        let definition = json!({ "matching": "all", "conditions": [
            { "type": "field", "field": "status", "is": "is", "value": "prospect" },
            { "type": "related", "relation": "parent", "quantity": "some", "matching": "all",
              "conditions": [
                  { "type": "field", "field": "status", "is": "is", "value": "customer" },
                  { "type": "field", "field": "name", "is": "filled" },
              ] },
        ] });
        serde_json::from_value(definition).unwrap()
    }

    fn given(lines: Value) -> Given {
        Given::from_iter([(CONDITIONS.to_owned(), lines)])
    }

    fn keys(merged: &Merged) -> Vec<&str> {
        merged.nodes.iter().map(|node| &node.key[..]).collect()
    }

    #[test]
    fn what_is_left_out_stays() {
        let merged = merged(
            &before(),
            &given(json!([{ "key": "1", "is": "filled" }, { "field": "name", "is": "empty" }])),
        );
        assert_eq!(keys(&merged), ["1", "2", "2.1", "2.2", "\n1"]);
        assert!(merged.removed.is_empty());
        // A comparison without a value does not keep the former one.
        assert_eq!(merged.nodes[0].said.get(VALUE), None);
        assert_eq!(merged.nodes[0].said[FIELD], "status");
        assert_eq!(merged.nodes[2].said[VALUE], "customer");
    }

    #[test]
    fn what_contains_others_goes_with_them() {
        let all = merged(&before(), &given(json!([{ "key": "2", "removed": true }])));
        assert_eq!(keys(&all), ["1"]);
        assert_eq!(all.removed, ["2", "2.1", "2.2"]);
        let one = merged(
            &before(),
            &given(json!([{ "key": "2.1", "removed": true }])),
        );
        assert_eq!(keys(&one), ["1", "2", "2.2"]);
    }
}

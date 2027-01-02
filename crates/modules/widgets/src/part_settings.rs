//! What each thing on a page lets people set there, as its grid on the screen does: see
//! `web/src/modules/widgets/arrange`. The same settings are the columns of the whole page.

use std::collections::BTreeMap;

use crm_kernel::culture::{Labels, Language, Names};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterGroup, ParameterKind as Kind};
use crm_kernel::{Error, Result};
use crm_schemas::GENERAL;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use crate::Reason;
use crate::check::{self, Element};
use crate::model::{Arrangement, Placed, Section, Widget};
use crate::part_board::{Board, Way};
use crate::part_words::*;
use crate::sheet::{Piece, Sheet};
use crate::widget_settings::{Given, text};

pub const ARRANGEMENT: &str = "arrangement";
const LABELS: &str = "labels";
const WIDTH_KEY: &str = "width";
const SIZE_KEY: &str = "size";
const PATH_KEY: &str = "path";
const GUARD: &str = "guard";
const HIDE: &str = "hide_when_empty";
const AWAITED_KEY: &str = "awaited";
const ROLES: &str = "roles";
const ADD_GUARD: &str = "add_guard";
const ADD_TEXT: &str = "add_otherwise";
const PAGE_KEY: &str = "page";
const SHOWN: &str = "shown";
const FIELDS_KEY: &str = "fields";
const COLUMNS_KEY: &str = "columns";
const WIDGET_KEY: &str = "widget";
/// Before the key of each step.
const STEP: &str = "tabs.";

const CHOSEN_CODE: &str = "chosen";
const ALL_CODE: &str = "all";

const WHEN: &str = "when";
const TABS: &str = "tabs";
pub const POSITION: &str = "position";

fn choices(all: &[(&str, Names)]) -> Vec<ParameterChoice> {
    let all = all.iter();
    all.map(|(value, names)| ParameterChoice::new(*value, *names))
        .collect()
}

fn choice(key: impl Into<String>, names: impl Into<Labels>, group: &'static str) -> Parameter {
    Parameter::new(key, names, group, Kind::Choice)
}

/// Its name in each language. One that it can go without says what happens then.
fn names(languages: &[Language], without: Option<Names>, called: Option<Names>) -> Vec<Parameter> {
    let mut all = crm_schemas::asked_names(languages, false);
    if let (Some(first), Some(help)) = (all.first_mut(), without) {
        first.required = false;
        first.help = Some(help.into());
    }
    if let (Some(first), Some(called)) = (all.first_mut(), called) {
        first.names = called.into();
    }
    all
}

/// What can be set on something. `around`: the section that has it. `now`: what it has, with
/// what was said since.
pub fn asked(
    board: &Board<'_>,
    piece: &Piece,
    around: Option<&Piece>,
    now: &Given,
) -> Vec<Parameter> {
    let languages = &board.languages;
    let size = Board::has_sizes(around).then(size);
    match piece {
        Piece::Section(_) => {
            let mut all = names(languages, Some(SECTION_HELP), None);
            all.push(arrangement().required());
            all.push(width().required());
            all
        }
        Piece::Tab(_) => {
            let mut all = names(languages, None, None);
            all.extend(guard(board));
            all
        }
        Piece::Widget(placed) => {
            let widget = board.called.widgets.get(&placed.widget);
            let mut all = Vec::new();
            if let Some(widget) = widget {
                all.push(
                    Parameter::new(WIDGET_KEY, WIDGET, GENERAL, Kind::Text)
                        .read_only()
                        .detail(vec![widget.labels.clone()])
                        .help(WIDGET_HELP),
                );
                let mut ways = board.ways_to(widget);
                let used = board.way_of(placed);
                if !ways.iter().any(|one| one.code() == used.code()) {
                    ways.push(used);
                }
                let ways = ways.iter();
                let ways = ways.map(|one| ParameterChoice::new(one.code(), board.way_name(one)));
                let path = choice(PATH_KEY, PATH, POSITION).required();
                all.push(path.choices(ways.collect()));
            }
            all.extend(size);
            if is_button(widget) {
                all.push(awaited());
            }
            all.extend(guard(board));
            all.push(hide());
            if !is_button(widget) {
                all.push(roles(board));
            }
            if widget.is_some_and(|one| one.definition.adds.is_some()) {
                all.extend(add_guard(board));
                if text(now, ADD_GUARD).is_some() {
                    all.extend(add_otherwise(board));
                }
            }
            let tabs = board.sheet.tabs();
            if !tabs.is_empty() {
                let tabs = tabs.into_iter();
                let tabs = tabs.map(|one| ParameterChoice::new(&one.key, one.labels.clone()));
                let tabs: Vec<_> = tabs.collect();
                let steps = board.steps(&placed.widget).iter();
                all.extend(steps.map(|one| {
                    choice(format!("{STEP}{}", one.key), one.labels.clone(), TABS)
                        .choices(tabs.clone())
                }));
            }
            all
        }
        Piece::Supplied(_) => {
            let mut all = names(languages, Some(SUPPLIED_HELP), None);
            all.extend(some_of(board, piece, now));
            all.extend(size);
            all.extend(guard(board));
            all
        }
        Piece::List(_) => some_of(board, piece, now),
        Piece::Link(link) => {
            let mut all = vec![page(board, [link.page.as_str()]).required()];
            all.extend(names(languages, Some(LINK_TEXT_HELP), Some(LINK_TEXT)));
            all
        }
    }
}

fn arrangement() -> Parameter {
    choice(ARRANGEMENT, ARRANGEMENT_NAMES, GENERAL).choices(choices(&ARRANGEMENTS))
}

fn width() -> Parameter {
    choice(WIDTH_KEY, WIDTH, GENERAL).choices(choices(&WIDTHS))
}

fn size() -> Parameter {
    choice(SIZE_KEY, SIZE, POSITION)
        .required()
        .choices(choices(&SIZES))
}

/// Only on the page of a record.
fn guard(board: &Board<'_>) -> Option<Parameter> {
    board.screen().screen.object?;
    let guards = board.guards.iter();
    let guards = guards.map(|(key, labels)| ParameterChoice::new(key, labels.clone()));
    Some(choice(GUARD, IF_RECORD, WHEN).choices(guards.collect()))
}

fn is_button(widget: Option<&Widget>) -> bool {
    widget.is_some_and(|one| one.definition.button.is_some())
}

fn awaited() -> Parameter {
    Parameter::new(AWAITED_KEY, AWAITED, WHEN, Kind::YesNo).help(AWAITED_HELP)
}

fn roles(board: &Board<'_>) -> Parameter {
    let roles = board.roles.iter();
    let roles = roles.map(|one| ParameterChoice::new(one.id.to_string(), one.labels()));
    Parameter::new(ROLES, SEEN_BY, WHEN, Kind::Choices)
        .choices(roles.collect())
        .help(SEEN_BY_HELP)
}

fn add_guard(board: &Board<'_>) -> Option<Parameter> {
    let guard = guard(board)?;
    Some(choice(ADD_GUARD, ADD_IF, WHEN).choices(guard.choices))
}

fn add_otherwise(board: &Board<'_>) -> Vec<Parameter> {
    let texts = crm_schemas::asked_texts(ADD_TEXT, ADD_OTHERWISE, &board.languages);
    let texts = texts.into_iter().map(|one| Parameter {
        group: WHEN,
        required: false,
        ..one
    });
    texts.collect()
}

fn hide() -> Parameter {
    Parameter::new(HIDE, HIDE_EMPTY, WHEN, Kind::YesNo)
}

/// `used`: those that are opened already, even when they are gone.
fn page<'a>(board: &Board<'_>, used: impl IntoIterator<Item = &'a str>) -> Parameter {
    let mut pages = board.pages();
    let screens = board.called.pages_named(used);
    for (key, labels) in screens {
        if !pages.iter().any(|(known, _)| *known == key) {
            pages.push((key, labels));
        }
    }
    let pages = pages.into_iter();
    let pages = pages.map(|(key, labels)| ParameterChoice::new(key, labels));
    choice(PAGE_KEY, TARGET, GENERAL).choices(pages.collect())
}

/// All of its properties, or some.
fn some_of(board: &Board<'_>, piece: &Piece, now: &Given) -> Vec<Parameter> {
    let Some(known) = board.shown_by(piece) else {
        return Vec::new();
    };
    let (key, names) = some_key(piece);
    let mut all = vec![shown().required()];
    if text(now, SHOWN) == Some(CHOSEN_CODE) {
        let used = some(piece).cloned().unwrap_or_default();
        let known = known.into_iter();
        let known = known.filter(|(key, _, is_there)| *is_there || used.contains(key));
        let known = known.map(|(key, labels, _)| ParameterChoice::new(key, labels));
        all.push(several(key, names).choices(known.collect()));
    }
    all
}

fn shown() -> Parameter {
    choice(SHOWN, SHOWS, FIELDS_KEY)
        .choices(choices(&[(ALL_CODE, ALL), (CHOSEN_CODE, CHOSEN)]))
        .help(FIELDS_HELP)
}

fn several(key: &str, names: Names) -> Parameter {
    Parameter::new(key, names, FIELDS_KEY, Kind::Choices)
}

const fn some_key(piece: &Piece) -> (&'static str, Names) {
    match piece {
        Piece::List(_) => (COLUMNS_KEY, COLUMNS),
        _ => (FIELDS_KEY, FIELDS),
    }
}

const fn some(piece: &Piece) -> Option<&Vec<String>> {
    match piece {
        Piece::List(one) => one.columns.as_ref(),
        Piece::Supplied(one) => one.fields.as_ref(),
        _ => None,
    }
}

/// What can be set on anything there, each thing having its own: the columns of the whole page.
pub fn columns(board: &Board<'_>) -> Vec<Parameter> {
    let mut all = names(&board.languages, None, None);
    for one in &mut all {
        one.required = false;
        one.help = None;
    }
    all.push(arrangement());
    all.push(width());
    all.push(Parameter {
        required: false,
        ..size().help(SIZE_HELP)
    });
    all.push(Parameter::new(PATH_KEY, PATH, POSITION, Kind::Text).help(PATH_HELP));
    all.extend(guard(board));
    all.push(hide());
    all.push(awaited());
    all.push(roles(board));
    all.extend(add_guard(board));
    all.extend(add_otherwise(board));
    let pieces: Vec<&Piece> = board.pieces().collect();
    let links = pieces.iter().filter_map(|one| match one {
        Piece::Link(link) => Some(link.page.as_str()),
        _ => None,
    });
    let page = page(board, links);
    if !page.choices.is_empty() {
        all.push(page);
    }
    // What each block and each list can show, once.
    let mut some: BTreeMap<&str, (Names, Vec<ParameterChoice>)> = BTreeMap::new();
    let offered = board.can_choose();
    for piece in pieces.iter().copied().chain(&offered) {
        let (key, names) = some_key(piece);
        for (property, labels, is_there) in board.shown_by(piece).into_iter().flatten() {
            let (_, known) = some.entry(key).or_insert_with(|| (names, Vec::new()));
            if is_there && !known.iter().any(|one| one.value == property) {
                known.push(ParameterChoice::new(property, labels));
            }
        }
    }
    if !some.is_empty() {
        all.push(shown());
    }
    let some = some.into_iter();
    all.extend(some.map(|(key, (names, known))| several(key, names).choices(known)));
    let widgets = board.called.widgets.values();
    let mut steps: BTreeMap<&str, Labels> = BTreeMap::new();
    for step in widgets.flat_map(|one| board.steps(&one.key)) {
        steps
            .entry(&step.key)
            .or_insert_with(|| step.labels.clone());
    }
    // Those of several widgets can have the same key: only the widget says which one it is.
    let steps = steps.into_keys();
    all.extend(steps.map(|key| {
        let named = Labels::in_each(|one| format!("{} ({key})", OPENS_TAB.get(one)));
        Parameter::new(format!("{STEP}{key}"), named, TABS, Kind::Text).help(STEP_HELP)
    }));
    all
}

/// Only those that have something, after the general one.
pub fn groups(parameters: &[Parameter]) -> Vec<ParameterGroup> {
    let ours = [
        (FIELDS_KEY, FIELDS_NAMES),
        (WHEN, WHEN_SHOWN),
        (TABS, OPENS_TAB),
        (POSITION, PLACE),
    ];
    let ours = ours.map(|(key, names)| ParameterGroup {
        key,
        names,
        help: None,
    });
    let used = |group: &ParameterGroup| parameters.iter().any(|one| one.group == group.key);
    let mut all = crate::widget_settings::groups(parameters);
    all.extend(ours.into_iter().filter(used));
    all
}

/// What something has, as [`asked`] names it. Nothing for what is empty.
pub fn told(board: &Board<'_>, piece: &Piece) -> Given {
    let mut all = Given::new();
    let mut tell = |key: &str, value: Value| {
        if !value.is_null() {
            all.insert(key.to_owned(), value);
        }
    };
    let labels = match piece {
        Piece::Section(one) => {
            tell(ARRANGEMENT, json!(one.arrangement));
            tell(WIDTH_KEY, json!(one.width));
            one.labels.as_ref()
        }
        Piece::Tab(one) => {
            tell(GUARD, json!(one.guard));
            Some(&one.labels)
        }
        Piece::Widget(one) => {
            tell(WIDGET_KEY, json!(one.widget));
            tell(PATH_KEY, json!(board.way_of(one).code()));
            tell(SIZE_KEY, json!(one.size));
            tell(GUARD, json!(one.guard));
            tell(HIDE, json!(one.hide_when_empty));
            if is_button(board.called.widgets.get(&one.widget)) {
                tell(AWAITED_KEY, json!(one.awaited));
            }
            if !one.roles.is_empty() {
                tell(ROLES, json!(one.roles));
            }
            tell(ADD_GUARD, json!(one.add_guard));
            for (language, text) in one.add_otherwise.iter().flat_map(Labels::iter) {
                tell(&format!("{ADD_TEXT}.{}", language.code()), json!(text));
            }
            for (step, tab) in &one.tabs {
                tell(&format!("{STEP}{step}"), json!(tab));
            }
            None
        }
        Piece::Supplied(one) => {
            tell(SIZE_KEY, json!(one.size));
            tell(GUARD, json!(one.guard));
            one.labels.as_ref()
        }
        Piece::List(_) => None,
        Piece::Link(one) => {
            tell(PAGE_KEY, json!(one.page));
            one.labels.as_ref()
        }
    };
    if board.shown_by(piece).is_some() {
        let some = some(piece);
        tell(
            SHOWN,
            json!(if some.is_some() {
                CHOSEN_CODE
            } else {
                ALL_CODE
            }),
        );
        tell(some_key(piece).0, json!(some));
    }
    if let Some(labels) = labels {
        all.extend(crm_schemas::labels_told(labels));
    }
    all
}

/// From what is shown already: it is shorter to take some away.
pub fn with_all(board: &Board<'_>, piece: &Piece, start: &mut Given) {
    if let Some(known) = board.shown_by(piece) {
        start
            .entry(some_key(piece).0)
            .or_insert_with(|| all_of(known));
    }
}

fn all_of(known: Vec<(String, Labels, bool)>) -> Value {
    let known = known.into_iter().filter(|(_, _, is_there)| *is_there);
    json!(known.map(|(key, _, _)| key).collect::<Vec<_>>())
}

fn read<T: DeserializeOwned>(given: &Given, key: &str) -> Option<T> {
    serde_json::from_value(given.get(key)?.clone()).ok()
}

/// Changes what is given, and only that: nothing said empties it. Returns the way to arrange a
/// section, which moves what it holds.
pub fn set(board: &Board<'_>, piece: &mut Piece, given: &Given) -> Result<Option<Arrangement>> {
    check_known(board, piece, given)?;
    let guard = given
        .get(GUARD)
        .map(|_| text(given, GUARD).map(str::to_owned));
    let size = read(given, SIZE_KEY);
    let some = chosen(board, piece, given);
    match piece {
        Piece::Section(one) => {
            one.labels = named(one.labels.take().unwrap_or_default(), given);
            one.width = read(given, WIDTH_KEY).unwrap_or(one.width);
            return Ok(read(given, ARRANGEMENT).filter(|to| *to != one.arrangement));
        }
        Piece::Tab(one) => {
            one.labels = named(std::mem::take(&mut one.labels), given).unwrap_or_default();
            one.guard = guard.unwrap_or_else(|| one.guard.take());
        }
        Piece::Widget(one) => {
            one.size = size.unwrap_or(one.size);
            one.guard = guard.unwrap_or_else(|| one.guard.take());
            if let Some(hide) = given.get(HIDE) {
                one.hide_when_empty = *hide == json!(true);
            }
            if let Some(awaited) = given.get(AWAITED_KEY) {
                one.awaited = *awaited == json!(true);
            }
            if given.contains_key(ROLES) {
                one.roles = read(given, ROLES).unwrap_or_default();
            }
            if given.contains_key(ADD_GUARD) {
                one.add_guard = text(given, ADD_GUARD).map(str::to_owned);
            }
            let said = one.add_otherwise.take().unwrap_or_default();
            let said = texts_in(&said, given, ADD_TEXT);
            one.add_otherwise = said.filter(|_| one.add_guard.is_some());
            if given.contains_key(PATH_KEY) {
                set_way(board, one, text(given, PATH_KEY));
            }
            for (key, tab) in given {
                let Some(step) = key.strip_prefix(STEP) else {
                    continue;
                };
                match tab.as_str().filter(|tab| !tab.is_empty()) {
                    Some(tab) => one.tabs.insert(step.to_owned(), tab.to_owned()),
                    None => one.tabs.remove(step),
                };
            }
        }
        Piece::Supplied(one) => {
            one.labels = named(one.labels.take().unwrap_or_default(), given);
            one.size = size.unwrap_or(one.size);
            one.guard = guard.unwrap_or_else(|| one.guard.take());
            one.fields = some.unwrap_or_else(|| one.fields.take());
        }
        Piece::List(one) => one.columns = some.unwrap_or_else(|| one.columns.take()),
        Piece::Link(one) => {
            one.labels = named(one.labels.take().unwrap_or_default(), given);
            if given.contains_key(PAGE_KEY) {
                text(given, PAGE_KEY)
                    .unwrap_or_default()
                    .clone_into(&mut one.page);
            }
        }
    }
    Ok(None)
}

/// Refuses what this kind of thing does not have.
fn check_known(board: &Board<'_>, piece: &Piece, given: &Given) -> Result<()> {
    let has = |key: &str| {
        let is_name = key.starts_with("labels.");
        match piece {
            Piece::Section(_) => is_name || [ARRANGEMENT, WIDTH_KEY].contains(&key),
            Piece::Tab(_) => is_name || key == GUARD,
            Piece::Widget(one) => {
                let is_button = is_button(board.called.widgets.get(&one.widget));
                [PATH_KEY, SIZE_KEY, GUARD, HIDE, WIDGET_KEY].contains(&key)
                    || key.starts_with(STEP)
                    || key == AWAITED_KEY && is_button
                    || key == ROLES && !is_button
                    || key.starts_with(ADD_GUARD)
                    || key.starts_with(ADD_TEXT)
            }
            Piece::Supplied(_) => {
                let some = [SHOWN, FIELDS_KEY].contains(&key) && board.shown_by(piece).is_some();
                is_name || some || [SIZE_KEY, GUARD].contains(&key)
            }
            Piece::List(_) => [SHOWN, COLUMNS_KEY].contains(&key),
            Piece::Link(_) => is_name || key == PAGE_KEY,
        }
    };
    let beside = ["key", "what", "within", POSITION, "confirmed"];
    let mut given = given.iter();
    // Nothing is what it has.
    let other =
        given.find(|(key, value)| !value.is_null() && !beside.contains(&key.as_str()) && !has(key));
    match other {
        Some((key, _)) => Err(Error::invalid(Reason::UnsuitedSetting).on(key.clone())),
        None => Ok(()),
    }
}

/// None without any name.
fn named(labels: Labels, given: &Given) -> Option<Labels> {
    texts_in(&labels, given, LABELS)
}

/// A text in each language, once those that are given changed it.
fn texts_in(labels: &Labels, given: &Given, start: &str) -> Option<Labels> {
    let mut all: BTreeMap<Language, String> = labels
        .iter()
        .map(|(language, name)| (language, name.to_owned()))
        .collect();
    for language in Language::ALL {
        let key = format!("{start}.{}", language.code());
        if given.contains_key(&key) {
            match text(given, &key).filter(|name| !name.trim().is_empty()) {
                Some(name) => all.insert(language, name.to_owned()),
                None => all.remove(&language),
            };
        }
    }
    (!all.is_empty()).then(|| all.into_iter().collect())
}

/// The best one when none is given.
fn set_way(board: &Board<'_>, placed: &mut Placed, code: Option<&str>) {
    let widget = board.called.widgets.get(&placed.widget);
    let way = match code {
        Some(code) => Some(Way::read(code)),
        None => widget.and_then(|one| board.ways_to(one).into_iter().next()),
    };
    if let Some(way) = way {
        board.follow(placed, way);
    }
}

/// What it shows from now on, if anything is said of it: all, or some.
fn chosen(board: &Board<'_>, piece: &Piece, given: &Given) -> Option<Option<Vec<String>>> {
    let known = board.shown_by(piece)?;
    let key = some_key(piece).0;
    let list = given.get(key);
    let codes = || read::<Vec<String>>(given, key).unwrap_or_default();
    match (text(given, SHOWN), list) {
        (Some(CHOSEN_CODE), Some(_)) => Some(Some(codes())),
        (Some(CHOSEN_CODE), None) => match some(piece) {
            Some(_) => None,
            None => Some(serde_json::from_value(all_of(known)).ok()),
        },
        (Some(_), _) => Some(None),
        (None, Some(Value::Null)) => Some(None),
        (None, Some(_)) => Some(Some(codes())),
        (None, None) => None,
    }
}

/// What a grid gives: one that is not there was emptied.
pub fn whole(parameters: &[Parameter], values: &Given) -> Given {
    let asked = parameters.iter().filter(|one| !one.read_only);
    let empty = asked.map(|one| (one.key.clone(), Value::Null));
    let mut all: Map<String, Value> = empty.collect();
    all.extend(values.clone());
    all
}

/// The same refusal, by the key of what it is about, and with the name of the setting. None for
/// what is about the whole page.
pub fn told_at(sections: &[Section], error: &Error) -> Option<(String, String)> {
    let field = error.field()?;
    let mut found: Option<(usize, String)> = None;
    let mut look = |path: &str, key: &str| {
        let rest = field.strip_prefix(path);
        let is_it = rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']));
        if is_it
            && found
                .as_ref()
                .is_none_or(|(length, _)| path.len() > *length)
        {
            found = Some((path.len(), key.to_owned()));
        }
    };
    each_path(sections, &mut look);
    let (length, key) = found?;
    let rest = field[length..].trim_start_matches('.');
    let name = rest.split(['[', '.']).next().unwrap_or_default();
    let setting = match name {
        "" => "within",
        "widget" | "object" => "what",
        "from" => PATH_KEY,
        LABELS | TABS => rest,
        name => name,
    };
    Some((key, setting.to_owned()))
}

/// The paths that [`check::Layout`] tells, with the key of what is there.
fn each_path(sections: &[Section], look: &mut impl FnMut(&str, &str)) {
    fn section(one: &Section, path: &str, look: &mut impl FnMut(&str, &str)) {
        look(path, &one.key);
        for (i, item) in one.content.iter().enumerate() {
            if let crate::model::Item::Section(one) = item {
                section(one, &format!("{path}.content[{i}]"), look);
            }
        }
        for tab in one.tabs.iter().enumerate() {
            let path = format!("{path}.tabs[{}].sections", tab.0);
            for (i, one) in tab.1.sections.iter().enumerate() {
                section(one, &format!("{path}[{i}]"), look);
            }
        }
    }
    for (i, one) in sections.iter().enumerate() {
        section(one, &format!("sections[{i}]"), look);
    }
    check::each(sections, &mut |element, path| {
        look(
            path,
            match element {
                Element::Widget(one) => &one.key,
                Element::Supplied(one) => &one.key,
                Element::Link(one) => &one.key,
                Element::List(one) => &one.key,
                Element::Tab(one) => &one.key,
            },
        );
    });
}

/// Where something is on the page: « Ventes › Onglet 1 ».
pub fn place_name(board: &Board<'_>, sheet: &Sheet, key: &str) -> Labels {
    let around = sheet.around(key).into_iter().rev();
    let all = around.chain(sheet.find(key));
    let all: Vec<Labels> = all.map(|one| board.called.told(&one.piece)).collect();
    Labels::in_each(|language| {
        let all = all.iter();
        let all = all.map(|one| crate::widget_settings::said(one, language));
        all.collect::<Vec<_>>().join(" › ")
    })
}

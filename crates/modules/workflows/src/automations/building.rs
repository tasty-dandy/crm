//! What a program does with the automations of « Modules »: the same as with the workflows,
//! see [`crate::building`].

use std::collections::BTreeMap;

use crm_kernel::actions::Action;
use crm_kernel::building::{Built, Form, Parts, Site, Wrong};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{Detail, Element, Kind as Of, Section};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterKind};
use crm_kernel::views::{Column, Kind as Told, Line};
use crm_kernel::{Error, Result, TenantTx};
use crm_schemas::{
    BASE, CREATE_MODULES, ModuleAction, check_confirmed, confirmed, module_lock, naming, together,
};
use serde::Serialize;
use serde_json::{Value, json};
use ts_rs::TS;
use uuid::Uuid;

use super::drafting::{self as lines, ARROWS, BOX, BOXES, Draft, END, MAX, THEN, TO, WHEN};
use super::model::{Automation as Definition, Box, Limit, Outcome};
use super::store::{self, Automation, AutomationInput, AutomationUpdate};
use super::{running, words};
use crate::building::{
    Board, asked, choice, columns_of, form_of, id_of, listed, name_among, said, section, told_line,
    told_of,
};
use crate::building_words::{
    ABOUT, ABOUT_HELP, KEY, KEY_HELP, NAME, NEW_KEY_HELP, REMOVE_START, STARTS as STARTS_NAME,
    STILL_THERE, UNCHANGED, VALUES as VALUES_NAME, VERSION, WITHIN_REACH,
};
use crate::drafting::{Given, KEY as KEY_KEY, STARTS, VALUES, lines_of, start_key, text};
use crate::model::check_key;
use crate::wrongs::Wrongs;
use crate::{AUTOMATIONS, Reason};

/// What can be done with an automation: the buttons of its screen, and what a program is
/// given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AutomationDeed {
    Add,
    Change,
    Delete,
}

impl AutomationDeed {
    const ALL: [Self; 3] = [Self::Add, Self::Change, Self::Delete];

    const fn names(self) -> Names {
        match self {
            Self::Add => words::CREATE,
            Self::Change => words::CHANGE,
            Self::Delete => words::DELETE,
        }
    }
}

/// For the screens: the same for each automation.
pub async fn actions(tx: &mut TenantTx) -> Result<Vec<Action<AutomationDeed>>> {
    let lock = module_lock(tx).await?;
    let all = AutomationDeed::ALL.into_iter();
    Ok(all
        .map(|one| Action::new(one, one.names(), lock.as_ref()))
        .collect())
}

const ADD_AN_AUTOMATION: &str = "add_automation";
const ARRANGE: &str = "arrange";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const REMOVE: &str = "remove";
const ADD_A_START: &str = "add_start";
const ADD_A_BOX: &str = "add_box";
const LINK: &str = "link";
const START_HERE: &str = "start_here";

const OBJECT: &str = "object";
const AFTER: &str = "after";

// ---- What is inside an automation

/// Something in an automation. The ranks are those of its definition.
#[derive(Clone, Copy)]
enum At {
    Automation,
    Start(usize),
    Box(usize),
    Arrow(usize, Outcome),
}

struct Spot {
    automation: Automation,
    at: At,
}

/// Everything inside, with its kind and its key.
fn inside(definition: &Definition) -> Vec<(Of, String, At)> {
    let starts = 0..definition.starts.len();
    let mut all: Vec<_> = starts
        .map(|rank| (Of::Start, start_key(rank), At::Start(rank)))
        .collect();
    for (place, one) in definition.boxes.iter().enumerate() {
        all.push((Of::Box, one.key.clone(), At::Box(place)));
        for outcome in Outcome::ALL {
            if one.way(outcome).is_some() {
                let key = lines::arrow_key(&one.key, outcome);
                all.push((Of::Arrow, key, At::Arrow(place, outcome)));
            }
        }
    }
    all
}

async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Option<(Of, String, Spot)>> {
    for automation in store::all(tx).await? {
        let mut all = inside(&automation.definition).into_iter();
        let found = all.find(|(kind, key, _)| id_of(*kind, automation.id, key) == id);
        if let Some((kind, key, at)) = found {
            return Ok(Some((kind, key, Spot { automation, at })));
        }
    }
    Ok(None)
}

pub async fn element(tx: &mut TenantTx, id: Uuid) -> Result<Option<Element>> {
    let Some((kind, key, Spot { automation, at })) = find(tx, id).await? else {
        return Ok(None);
    };
    let board = load(tx, &automation.module, &automation.object).await?;
    Ok(Some(Element {
        id,
        table: None,
        kind,
        labels: name_of(&board, &automation, at),
        key: Some(key),
        module: Some(automation.module),
        supplied: false,
        archived_at: None,
    }))
}

async fn spot(tx: &mut TenantTx, site: &Site) -> Result<Option<Spot>> {
    match site {
        Site::Element(element) => spot_of(tx, element).await,
        _ => Ok(None),
    }
}

async fn spot_of(tx: &mut TenantTx, element: &Element) -> Result<Option<Spot>> {
    if element.archived_at.is_some() {
        return Ok(None);
    }
    if element.table == Some(AUTOMATIONS) {
        let automation = store::current(tx, element.id).await?;
        let at = At::Automation;
        return Ok(Some(Spot { automation, at }));
    }
    if !matches!(element.kind, Of::Start | Of::Box | Of::Arrow) {
        return Ok(None);
    }
    Ok(find(tx, element.id).await?.map(|(.., spot)| spot))
}

async fn load(tx: &mut TenantTx, module: &str, object: &str) -> Result<Board> {
    Board::for_boxes(tx, module, object, words::HOLES).await
}

/// « Envoyer un SMS (box_2) ».
fn box_name(board: &Board, one: &Box) -> Labels {
    let name = board.action(&one.action());
    Labels::in_each(|language| format!("{} ({})", said(&name, language), one.key))
}

fn outcome_name(outcome: Outcome) -> Names {
    match outcome {
        Outcome::Started => words::STARTED,
        Outcome::Succeeded => words::SUCCEEDED,
        Outcome::Failed => words::FAILED,
    }
}

/// As people read it.
fn name_of(board: &Board, automation: &Automation, at: At) -> Labels {
    let definition = &automation.definition;
    match at {
        At::Automation => automation.labels.clone(),
        At::Start(rank) => name_among(&board.events, &definition.starts[rank].event),
        At::Box(place) => box_name(board, &definition.boxes[place]),
        At::Arrow(place, outcome) => crate::building::of(
            &box_name(board, &definition.boxes[place]),
            &outcome_name(outcome).into(),
        ),
    }
}

// ---- What is asked

const OUTCOMES: [(&str, Names); 3] = [
    ("started", words::STARTED),
    ("succeeded", words::SUCCEEDED),
    ("failed", words::FAILED),
];

fn of_box(board: &Board) -> Vec<Parameter> {
    let mut all = board.of_action();
    all.retain(|one| lines::OF_BOX.contains(&one.key.as_str()));
    all
}

/// What an arrow says, once it is known where it leaves. `boxes`: those that there are, to
/// choose from.
fn of_arrow(boxes: Option<&[ParameterChoice]>) -> Vec<Parameter> {
    let to_box = |key: &str, names: Names, more: Option<ParameterChoice>| match boxes {
        Some(all) => {
            let all: Vec<_> = more.into_iter().chain(all.iter().cloned()).collect();
            choice(key, names, &all)
        }
        None => asked(key, names, ParameterKind::Text),
    };
    vec![
        to_box(TO, words::GOES_TO, None),
        asked(MAX, words::MAX, ParameterKind::Number).help(words::MAX_HELP),
        to_box(
            THEN,
            words::THEN,
            Some(ParameterChoice::new(END, words::END)),
        )
        .help(words::THEN_HELP),
    ]
}

fn boxes_of(board: &Board, definition: &Definition) -> Vec<ParameterChoice> {
    let all = definition.boxes.iter();
    all.map(|one| ParameterChoice::new(one.key.clone(), box_name(board, one)))
        .collect()
}

/// What nothing follows yet: « Envoyer un SMS (box_1) · Réussi ».
fn free_of(board: &Board, definition: &Definition) -> Vec<ParameterChoice> {
    let usual = [Outcome::Succeeded, Outcome::Failed, Outcome::Started];
    let all = definition.boxes.iter().flat_map(|one| {
        let free = usual
            .into_iter()
            .filter(|outcome| one.way(*outcome).is_none());
        free.map(|outcome| {
            let names = crate::building::of(&box_name(board, one), &outcome_name(outcome).into());
            ParameterChoice::new(lines::arrow_key(&one.key, outcome), names)
        })
    });
    all.collect()
}

fn values(board: &Board, told: Option<Labels>, of: Option<(&str, Names)>) -> Parameter {
    let mut all = board.values(told, of);
    // A box has a single moment.
    all.columns.retain(|one| one.key != "since");
    all
}

/// The whole of it.
fn tables(board: &Board, told: Option<Labels>) -> Vec<Parameter> {
    let key = |help: Names| asked(KEY_KEY, KEY, ParameterKind::Text).help(help);
    let table = |name: &str, names: Names, help: Names, columns: Vec<Parameter>| {
        asked(name, names, ParameterKind::Lines)
            .columns(columns)
            .help(help)
    };
    let mut starts = vec![key(KEY_HELP)];
    starts.extend(board.start());
    let mut boxes = vec![key(NEW_KEY_HELP)];
    boxes.extend(of_box(board));
    let mut arrows = vec![
        asked(BOX, words::BOX, ParameterKind::Text),
        listed(WHEN, words::WHEN, &OUTCOMES),
    ];
    arrows.extend(of_arrow(None));
    vec![
        table(STARTS, STARTS_NAME, words::STARTS_HELP, starts),
        table(BOXES, words::BOXES, words::BOXES_HELP, boxes),
        table(ARROWS, words::ARROWS, words::ARROWS_HELP, arrows),
        values(board, told, Some((BOX, words::BOX))),
    ]
}

/// A help told before the first thing that is asked.
fn advised(all: Vec<Parameter>) -> Vec<Parameter> {
    crate::building::advised(all, words::ONE_VERSION)
}

// ---- Opening one

/// One of the tables. `of`: only what is there.
fn table(
    board: &Board,
    automation: &Automation,
    (table, names): (&str, Names),
    of: &dyn Fn(&Given) -> bool,
) -> Section {
    let whole = lines::told_as_lines(&automation.definition);
    let kind = match table {
        STARTS => Some(Of::Start),
        BOXES => Some(Of::Box),
        ARROWS => Some(Of::Arrow),
        _ => None,
    };
    let inside = inside(&automation.definition);
    let found = lines_of(&whole, table).into_iter().filter(|line| of(line));
    let found = found.map(|line| {
        let key = text(&line, KEY_KEY).map(str::to_owned);
        let mut told = told_line(&line);
        let it = inside
            .iter()
            .find(|(of, one, _)| Some(*of) == kind && Some(one) == key.as_ref());
        if let Some((.., at)) = it {
            told.insert("name".to_owned(), json!(name_of(board, automation, *at)));
        }
        let id = kind.zip(key);
        Line {
            id: id.map(|(kind, key)| id_of(kind, automation.id, &key)),
            values: told,
        }
    });
    let found: Vec<Line> = found.collect();
    let asked = tables(board, None).into_iter().find(|one| one.key == table);
    let asked = asked.map(|one| one.columns).unwrap_or_default();
    let mut columns = columns_of(&asked);
    if table == ARROWS {
        columns.insert(0, Column::new(KEY_KEY, KEY, Told::Text));
    }
    if kind.is_some() {
        columns.insert(0, Column::new("name", NAME, Told::Labels));
    }
    let section = section(table, names, columns, found);
    match kind {
        Some(_) => section.opening(),
        None => section,
    }
}

pub async fn detail(tx: &mut TenantTx, element: &Element) -> Result<Option<Detail>> {
    let Some(Spot { automation, at }) = spot_of(tx, element).await? else {
        return Ok(None);
    };
    let board = load(tx, &automation.module, &automation.object).await?;
    let all = [
        (STARTS, STARTS_NAME),
        (BOXES, words::BOXES),
        (ARROWS, words::ARROWS),
        (VALUES, VALUES_NAME),
    ];
    if let At::Automation = at {
        let count = running::in_progress(tx, &automation).await?;
        let count = count.map(|all| all.into_iter().map(|(_, count)| count).sum::<i64>());
        let object = name_among(&board.objects, &automation.object);
        let values = json!({
            OBJECT: { "key": automation.object, "labels": object },
            "version": automation.version,
            "running": count,
        });
        let sections = all.map(|one| table(&board, &automation, one, &|_| true));
        return Ok(Some(Detail {
            columns: vec![
                Column::new(OBJECT, ABOUT, Told::Named),
                Column::new("version", VERSION, Told::Number),
                Column::new("running", words::RUNNING, Told::Number),
            ],
            values: values.as_object().cloned().unwrap_or_default(),
            sections: sections.into(),
            ..Detail::default()
        }));
    }
    let line = line_at(&automation.definition, at);
    let mut values = told_line(&line);
    let named = json!({ "key": automation.key, "labels": automation.labels });
    values.insert("automation_of".to_owned(), named);
    let mut columns = vec![Column::new(
        "automation_of",
        words::AUTOMATION_NAME,
        Told::Named,
    )];
    if let At::Arrow(..) = at {
        columns.push(Column::new(BOX, words::BOX, Told::Text));
        let when = asked(WHEN, words::WHEN, ParameterKind::Text);
        columns.extend(columns_of(&[when]));
    }
    columns.extend(columns_of(&parameters_at(&board, &automation, at)));
    let known: Vec<_> = columns.iter().map(|one| one.key.clone()).collect();
    values.retain(|key, _| known.contains(key));
    let sections = match at {
        At::Box(place) => {
            let key = &automation.definition.boxes[place].key;
            let is = |line: &Given| text(line, BOX) == Some(key.as_str());
            vec![
                table(&board, &automation, all[2], &is),
                table(&board, &automation, all[3], &is),
            ]
        }
        _ => Vec::new(),
    };
    Ok(Some(Detail {
        columns,
        values,
        sections,
        rows: vec![(AUTOMATIONS, automation.id)],
    }))
}

fn line_at(definition: &Definition, at: At) -> Given {
    match at {
        At::Automation => Given::new(),
        At::Start(rank) => crate::drafting::start_line(rank, &definition.starts[rank]),
        At::Box(place) => lines::box_line(&definition.boxes[place]),
        At::Arrow(place, outcome) => {
            let one = &definition.boxes[place];
            let way = one.way(outcome);
            way.map_or_else(Given::new, |way| lines::arrow_line(&one.key, outcome, way))
        }
    }
}

// ---- What can be done

pub async fn deeds(tx: &mut TenantTx, site: &Site) -> Result<Vec<Deed>> {
    let lock = module_lock(tx).await?;
    let is_allowed = tx.context().allows(CREATE_MODULES);
    let deed = |key: &str, names: Names, off: Option<&Error>| Deed {
        is_allowed,
        off: lock.as_ref().or(off).map(|off| Error::conflict(off.told())),
        ..Deed::new(key, names, None)
    };
    if let Site::Module { id, key } = site {
        let modules = crm_schemas::every_module(tx).await?;
        let mut modules = modules.iter();
        let is_open = modules.any(|one| one.id == *id && one.archived_at.is_none());
        let add = || deed(ADD_AN_AUTOMATION, AutomationDeed::Add.names(), None);
        return Ok((is_open && key != BASE).then(add).into_iter().collect());
    }
    let Some(Spot { automation, at }) = spot(tx, site).await? else {
        return Ok(Vec::new());
    };
    let update = deed(UPDATE, ModuleAction::Update.names(), None);
    Ok(match at {
        At::Automation => vec![
            deed(ARRANGE, words::ARRANGE, None),
            deed(UPDATE, AutomationDeed::Change.names(), None),
            deed(ADD_A_START, words::ADD_START, None),
            deed(ADD_A_BOX, words::ADD_BOX, None),
            deed(DELETE, AutomationDeed::Delete.names(), None),
        ],
        At::Start(_) => vec![update, deed(REMOVE, REMOVE_START, None)],
        At::Box(place) => {
            let mut all = vec![deed(LINK, words::LINK, None), update];
            if place > 0 {
                all.push(deed(START_HERE, words::START_HERE, None));
            }
            let is_last = automation.definition.boxes.len() == 1;
            let off = is_last.then(|| Error::conflict(Reason::BoxMissing));
            all.push(deed(DELETE, words::DELETE_BOX, off.as_ref()));
            all
        }
        At::Arrow(..) => vec![update, deed(REMOVE, words::REMOVE_ARROW, None)],
    })
}

/// What changes something that is there.
fn parameters_at(board: &Board, automation: &Automation, at: At) -> Vec<Parameter> {
    match at {
        At::Automation => crm_schemas::asked_names(&board.languages, false),
        At::Start(_) => board.start(),
        At::Box(_) => of_box(board),
        At::Arrow(..) => of_arrow(Some(&boxes_of(board, &automation.definition))),
    }
}

/// What each field of the boxes that are talked about takes, and where it can come from.
async fn told_fields(
    tx: &mut TenantTx,
    board: &Board,
    mut draft: Draft,
    given: &Given,
    always: Option<&str>,
) -> Result<Option<Labels>> {
    if board.object.is_empty() {
        return Ok(None);
    }
    draft.say(given, &board.about());
    let mut keys: Vec<String> = draft.said_boxes().map(str::to_owned).collect();
    let values = lines_of(given, VALUES);
    let of_values = values.iter().filter_map(|line| text(line, BOX));
    keys.extend(of_values.chain(always).map(str::to_owned));
    // With its arrows: they say whose results a box can use.
    told_of(tx, board, &draft.automation().as_steps(), &keys).await
}

pub async fn form(
    tx: &mut TenantTx,
    site: &Site,
    (action, given): (&str, &Given),
) -> Result<Option<Form>> {
    if let Site::Module { key, .. } = site {
        if action != ADD_AN_AUTOMATION {
            return Ok(None);
        }
        let object = text(given, OBJECT).unwrap_or_default();
        let board = load(tx, key, object).await?;
        let draft = Draft::of(&Definition::default());
        let told = told_fields(tx, &board, draft, given, None).await?;
        let mut all = crm_schemas::asked_names(&board.languages, true);
        all.push(crm_schemas::asked_key(true));
        all.push(
            choice(OBJECT, ABOUT, &board.objects)
                .required()
                .help(together(&[ABOUT_HELP.into(), WITHIN_REACH.into()])),
        );
        all.extend(tables(&board, told));
        return Ok(Some(form_of(all, Given::new(), None)));
    }
    let Some(Spot { automation, at }) = spot(tx, site).await? else {
        return Ok(None);
    };
    let board = load(tx, &automation.module, &automation.object).await?;
    let definition = &automation.definition;
    let version = Some(automation.version);
    let confirming = |going: Vec<Labels>| {
        let all = confirmed(&going).into_iter().collect();
        form_of(all, Given::new(), version)
    };
    Ok(Some(match (action, at) {
        (ARRANGE, At::Automation) => {
            let mut start: Given = crm_schemas::labels_told(&automation.labels).collect();
            start.extend(lines::told_as_lines(definition));
            let told = told_fields(tx, &board, Draft::of(definition), given, None).await?;
            let mut all = parameters_at(&board, &automation, at);
            all.extend(tables(&board, told));
            form_of(all, start, version)
        }
        (UPDATE, At::Automation) => {
            let start = crm_schemas::labels_told(&automation.labels).collect();
            form_of(parameters_at(&board, &automation, at), start, version)
        }
        (ADD_A_START, At::Automation) => form_of(advised(board.start()), Given::new(), None),
        (ADD_A_BOX, At::Automation) => {
            let whole = as_lines(definition, (action, at), given);
            let told = told_fields(tx, &board, Draft::of(definition), &whole, None).await?;
            let free = free_of(&board, definition);
            let mut all = vec![choice(AFTER, words::AFTER_BOX, &free).required()];
            all.extend(of_box(&board));
            all.push(asked(KEY_KEY, KEY, ParameterKind::Text).help(NEW_KEY_HELP));
            all.push(values(&board, told, None));
            form_of(advised(all), Given::new(), None)
        }
        (LINK, At::Box(_)) => {
            let when = listed(WHEN, words::WHEN, &OUTCOMES);
            let mut all = vec![when.required().help(words::LINK_HELP)];
            all.extend(of_arrow(Some(&boxes_of(&board, definition))));
            all[1].required = true;
            form_of(advised(all), Given::new(), None)
        }
        (UPDATE, _) => {
            let mut start = line_at(definition, at);
            let mut all = parameters_at(&board, &automation, at);
            if let At::Box(place) = at {
                let one = &definition.boxes[place];
                let whole = as_lines(definition, (action, at), given);
                let draft = Draft::of(definition);
                let told = told_fields(tx, &board, draft, &whole, Some(&one.key)).await?;
                all.push(values(&board, told, None));
                let values = lines::value_lines(one).into_iter().map(|mut line| {
                    line.remove(BOX);
                    Value::Object(line)
                });
                start.insert(VALUES.to_owned(), values.collect());
            }
            start.retain(|key, _| all.iter().any(|one| one.key == *key));
            form_of(advised(all), start, version)
        }
        (DELETE, At::Automation) => confirming(vec![deleting(tx, &automation).await?]),
        (DELETE, At::Box(place)) => confirming(leading_to(&board, definition, place)),
        (REMOVE, At::Start(_) | At::Arrow(..)) | (START_HERE, At::Box(1..)) => {
            form_of(Vec::new(), Given::new(), version)
        }
        _ => return Ok(None),
    }))
}

/// What people agree with before the automation goes away.
async fn deleting(tx: &mut TenantTx, automation: &Automation) -> Result<Labels> {
    let all = running::in_progress(tx, automation).await?;
    let count = all.map(|all| all.into_iter().map(|(_, count)| count).sum::<i64>());
    let count = count.map_or_else(|| "?".to_owned(), |count| count.to_string());
    Ok(Labels::in_each(|language| {
        words::DELETES.get(language).replace("{count}", &count)
    }))
}

/// The same for a box that others lead to.
fn leading_to(board: &Board, definition: &Definition, place: usize) -> Vec<Labels> {
    let key = &definition.boxes[place].key;
    let others = definition.boxes.iter().filter(|one| one.key != *key);
    let from = others.filter(|one| {
        let mut ways = Outcome::ALL.into_iter().filter_map(|way| one.way(way));
        ways.any(|way| way.leads_to(key))
    });
    let from: Vec<Labels> = from.map(|one| box_name(board, one)).collect();
    (!from.is_empty())
        .then(|| naming(words::DELETES_BOX, &from))
        .into_iter()
        .collect()
}

pub async fn confirmation(tx: &mut TenantTx, site: &Site, action: &str) -> Result<Option<Labels>> {
    if action != DELETE {
        return Ok(None);
    }
    let Some(Spot { automation, at }) = spot(tx, site).await? else {
        return Ok(None);
    };
    Ok(match at {
        At::Automation => Some(deleting(tx, &automation).await?),
        At::Box(place) => {
            let board = load(tx, &automation.module, &automation.object).await?;
            let going = leading_to(&board, &automation.definition, place);
            going.into_iter().next()
        }
        _ => None,
    })
}

/// What is said of a single thing, as the lines of a whole automation.
fn as_lines(definition: &Definition, (action, at): (&str, At), given: &Given) -> Given {
    let mut line = given.clone();
    let values = line.remove(VALUES);
    let there = line_at(definition, at);
    let mut whole = Given::new();
    let mut key = there.get(KEY_KEY).cloned();
    match (action, at) {
        (ADD_A_START, _) | (_, At::Start(_)) => {
            if let (UPDATE, Some(key)) = (action, &key) {
                line.insert(KEY_KEY.to_owned(), key.clone());
            }
            whole.insert(STARTS.to_owned(), json!([line]));
        }
        (LINK, _) => {
            line.insert(BOX.to_owned(), key.take().unwrap_or_default());
            whole.insert(ARROWS.to_owned(), json!([line]));
        }
        (_, At::Arrow(..)) => {
            for name in [BOX, WHEN] {
                line.insert(name.to_owned(), there[name].clone());
            }
            whole.insert(ARROWS.to_owned(), json!([line]));
        }
        (ADD_A_BOX, _) => {
            line.remove(AFTER);
            key = None;
            whole.insert(BOXES.to_owned(), json!([line]));
        }
        _ => {
            line.insert(KEY_KEY.to_owned(), key.clone().unwrap_or_default());
            whole.insert(BOXES.to_owned(), json!([line]));
        }
    }
    if let Some(values) = values {
        whole.insert(VALUES.to_owned(), values);
    }
    if let Some(Value::String(key)) = key {
        with_box(&mut whole, &key);
    }
    whole
}

/// Gives the values of a box its key.
fn with_box(whole: &mut Given, key: &str) {
    let values = whole.get_mut(VALUES).and_then(Value::as_array_mut);
    let lines = values.into_iter().flatten();
    for line in lines.filter_map(Value::as_object_mut) {
        line.insert(BOX.to_owned(), json!(key));
    }
}

// ---- Doing it

pub async fn build(
    tx: &mut TenantTx,
    site: &Site,
    (action, values): (&str, &Given),
) -> Result<Option<Built>> {
    if let Site::Module { key, .. } = site {
        if action != ADD_AN_AUTOMATION {
            return Ok(None);
        }
        crm_schemas::enter_module(tx).await?;
        return create(tx, key, values).await.map(Some);
    }
    let Some(Spot { automation, at }) = spot(tx, site).await? else {
        return Ok(None);
    };
    let is_known = match at {
        At::Automation => [ARRANGE, UPDATE, ADD_A_START, ADD_A_BOX, DELETE].contains(&action),
        At::Start(_) | At::Arrow(..) => [UPDATE, REMOVE].contains(&action),
        At::Box(_) => [LINK, UPDATE, START_HERE, DELETE].contains(&action),
    };
    if !is_known {
        return Ok(None);
    }
    // Nobody saves it between what is read and what is done.
    crm_schemas::enter_module(tx).await?;
    change(tx, automation, (action, at), values).await.map(Some)
}

/// What is refused in a form that has a single thing: `boxes[0].service` is `service`.
fn on_its_own(field: &str) -> &str {
    for table in [STARTS, BOXES, ARROWS] {
        let rest = field.strip_prefix(table);
        if let Some(rest) = rest.and_then(|rest| rest.strip_prefix("[0].")) {
            return rest;
        }
    }
    field
}

async fn create(tx: &mut TenantTx, module: &str, values: &Given) -> Result<Built> {
    let object = text(values, OBJECT).unwrap_or_default().to_owned();
    let labels = crate::drafting::names_in(values);
    let key = crm_schemas::object_key(labels.get(Language::En).unwrap_or_default());
    let board = load(tx, module, &object).await?;
    let before = Definition::default();
    let mut draft = Draft::of(&before);
    draft.say(values, &board.about());
    draft.fill(tx, values, &board.about()).await?;
    let found = refused(tx, (module, &object), &mut draft, (&labels, None)).await?;
    let definition = match found {
        Ok(definition) => definition,
        Err(wrong) => return Ok(Built::Wrong(wrong)),
    };
    let parts = parts(&before, &definition);
    let input = AutomationInput {
        key,
        labels,
        object,
        definition,
        places: Default::default(),
    };
    let made = store::create(tx, module.to_owned(), input).await?;
    let mut note = vec![version_note(made.version)];
    note.extend(remarks(&board, &made.definition));
    Ok(Built::Done {
        id: made.id,
        parts: Some(parts),
        note: Some(together(&note)),
    })
}

fn version_note(version: i32) -> Labels {
    let version = version.to_string();
    Labels::in_each(|language| {
        words::IS_VERSION
            .get(language)
            .replace("{version}", &version)
    })
}

/// What the screen tells to check: nothing is refused for it.
fn remarks(board: &Board, definition: &Definition) -> Vec<Labels> {
    let mut all = Vec::new();
    if definition.starts.is_empty() {
        all.push(words::WORKFLOW_OR_AUTOMATION.into());
    }
    for (one, other) in definition.unsure() {
        let (one, other) = (box_name(board, one), box_name(board, other));
        all.push(Labels::in_each(|language| {
            words::UNSURE
                .get(language)
                .replace("{box}", &said(&one, language))
                .replace("{other}", &said(&other, language))
        }));
    }
    let silent: Vec<_> = definition
        .silent()
        .map(|one| box_name(board, one))
        .collect();
    if !silent.is_empty() {
        all.push(naming(words::NOBODY, &silent));
    }
    all
}

async fn change(
    tx: &mut TenantTx,
    automation: Automation,
    (action, at): (&str, At),
    values: &Given,
) -> Result<Built> {
    let before = &automation.definition;
    let mut labels = automation.labels.clone();
    let board = load(tx, &automation.module, &automation.object).await?;
    let about = board.about();
    let is_whole = matches!(at, At::Automation) && matches!(action, ARRANGE | UPDATE);
    let mut draft = Draft::of(before);
    // What was there, or is there from now on.
    let mut made = None;
    match (action, at) {
        (DELETE, At::Automation) => {
            store::check_unused(tx, &automation).await?;
            let going = [deleting(tx, &automation).await?];
            if let Some(wrong) = check_confirmed(&going, values) {
                return Ok(wrong);
            }
            store::delete(tx, &automation.module, &automation.key).await?;
            return Ok(Built::Done {
                id: automation.id,
                parts: None,
                note: Some(going[0].clone()),
            });
        }
        _ if is_whole => {
            crate::drafting::relabel(&mut labels, values, "labels");
            draft.say(values, &about);
            draft.fill(tx, values, &about).await?;
        }
        (START_HERE, At::Box(place)) => {
            draft.start_with(place);
            made = Some((BOXES, before.boxes[place].key.clone()));
        }
        (REMOVE, At::Start(rank)) => {
            let mut left = before.clone();
            left.starts.remove(rank);
            draft = Draft::of(&left);
        }
        (REMOVE, At::Arrow(place, outcome)) => {
            let mut left = before.clone();
            left.boxes[place].set_way(outcome, None);
            draft = Draft::of(&left);
            made = Some((BOXES, before.boxes[place].key.clone()));
        }
        (DELETE, At::Box(place)) => {
            if before.boxes.len() == 1 {
                return Err(Error::conflict(Reason::BoxMissing));
            }
            let going = leading_to(&board, before, place);
            if let Some(wrong) = check_confirmed(&going, values) {
                return Ok(wrong);
            }
            draft = Draft::of(&without(before, place));
        }
        _ => {
            let key = text(values, KEY_KEY).filter(|_| action == ADD_A_BOX);
            if let Some(key) = key.filter(|key| before.find(key).is_some()) {
                let key = key.to_owned();
                let error = Error::conflict(Reason::BoxKeyTaken { key });
                let field = KEY_KEY.to_owned();
                return Ok(Built::Wrong(vec![Wrong { field, error }]));
            }
            let mut whole = as_lines(before, (action, at), values);
            if action == LINK {
                unlink(before, &mut draft, (at, values));
            }
            draft.say(&whole, &about);
            made = draft.only_one();
            if let (ADD_A_BOX, Some((_, key))) = (action, &made) {
                with_box(&mut whole, key);
                let after = text(values, AFTER).and_then(|after| after.rsplit_once('/'));
                if let Some((of, when)) = after {
                    let arrow = json!([{ BOX: of, WHEN: when, TO: key }]);
                    let arrow = Given::from_iter([(ARROWS.to_owned(), arrow)]);
                    draft.say(&arrow, &about);
                }
            }
            draft.fill(tx, &whole, &about).await?;
        }
    }
    let on = (automation.module.as_str(), automation.object.as_str());
    let found = refused(tx, on, &mut draft, (&labels, Some(automation.id))).await?;
    let definition = match found {
        Ok(definition) => definition,
        Err(mut wrong) => {
            if !is_whole {
                for one in &mut wrong {
                    one.field = on_its_own(&one.field).to_owned();
                }
            }
            return Ok(Built::Wrong(wrong));
        }
    };
    let became = parts(before, &definition);
    let kept = still_there(&board, before, values);
    let input = AutomationUpdate {
        version: automation.version,
        labels,
        definition,
        places: None,
    };
    let saved = store::update(tx, (&automation.module, &automation.key), input).await?;
    let mut note = Vec::new();
    if saved.version == automation.version {
        note.push(UNCHANGED.into());
    } else {
        note.push(version_note(saved.version));
        let all = running::in_progress(tx, &saved).await?.unwrap_or_default();
        let older = all.iter().filter(|(version, _)| *version < saved.version);
        let older: i64 = older.map(|(_, count)| count).sum();
        if older > 0 {
            let count = older.to_string();
            note.push(Labels::in_each(|language| {
                words::FINISH_THERE.get(language).replace("{count}", &count)
            }));
        }
    }
    if action == ARRANGE && !kept.is_empty() {
        note.push(naming(STILL_THERE, &kept));
    }
    note.extend(remarks(&board, &saved.definition));
    let now = made.map(|(table, key)| {
        let kind = match table {
            STARTS => Of::Start,
            ARROWS => Of::Arrow,
            _ => Of::Box,
        };
        (kind, key)
    });
    let all = inside(&saved.definition);
    let now = now.filter(|(kind, key)| all.iter().any(|(of, one, _)| of == kind && one == key));
    let id = now.map_or(saved.id, |(kind, key)| id_of(kind, saved.id, &key));
    Ok(Built::Done {
        id,
        parts: is_whole.then_some(became),
        note: Some(together(&note)),
    })
}

/// A new arrow says nothing of the one that it takes the place of.
fn unlink(before: &Definition, draft: &mut Draft, (at, values): (At, &Given)) {
    let when = text(values, WHEN).and_then(lines::outcome);
    if let (At::Box(place), Some(outcome)) = (at, when) {
        let mut left = before.clone();
        left.boxes[place].set_way(outcome, None);
        *draft = Draft::of(&left);
    }
}

/// Without a box, nor what led to it. What came after the last time of an arrow has to be
/// chosen again.
fn without(before: &Definition, place: usize) -> Definition {
    let mut left = before.clone();
    let gone = left.boxes.remove(place).key;
    for one in &mut left.boxes {
        for outcome in Outcome::ALL {
            let Some(mut way) = one.way(outcome).cloned() else {
                continue;
            };
            if way.to == gone {
                one.set_way(outcome, None);
                continue;
            }
            if way.leads_to(&gone) {
                let max = way.limit.and_then(|limit| limit.max);
                way.limit = Some(Limit { max, exit: None });
                one.set_way(outcome, Some(way));
            }
        }
    }
    left
}

/// What would be saved, or everything that is refused, where it was said.
async fn refused(
    tx: &mut TenantTx,
    (module, object): (&str, &str),
    draft: &mut Draft,
    (labels, id): (&Labels, Option<Uuid>),
) -> Result<std::result::Result<Definition, Vec<Wrong>>> {
    let reference = culture::reference(tx).await?.language();
    let mut names = Wrongs::default();
    let kept = labels.clone().validated("labels", reference);
    if let Some(labels) = names.keep(kept)? {
        names.keep(store::check_names(tx, module, &labels, id).await)?;
    }
    if id.is_none() {
        let key = crm_schemas::object_key(labels.get(Language::En).unwrap_or_default());
        names.keep(check_key(&key).map_err(|error| error.on(KEY_KEY)))?;
    }
    let mut cleaned = Wrongs::default();
    let definition = draft.automation().cleaned(&mut cleaned);
    let mut all = Wrongs::default();
    for one in cleaned.all() {
        all.add(one.within("definition"));
    }
    let steps = definition.as_steps();
    crate::store::find_lost(tx, module, (object, &steps), &mut all).await?;
    let mut wrong = draft.wrong();
    for error in names.all().into_iter().chain(all.all()) {
        let field = draft.told_at(error.field().unwrap_or_default());
        if !wrong.iter().any(|one| one.field == field) {
            wrong.push(Wrong { field, error });
        }
    }
    Ok(match wrong.is_empty() {
        true => Ok(definition),
        false => Err(wrong),
    })
}

/// What became of each thing inside, by key.
fn parts(before: &Definition, after: &Definition) -> Parts {
    let keyed = |definition: &Definition| -> BTreeMap<String, Given> {
        let whole = lines::told_as_lines(definition);
        let values = lines_of(&whole, VALUES);
        let all = [STARTS, BOXES, ARROWS].into_iter().flat_map(|table| {
            let all = lines_of(&whole, table).into_iter();
            all.map(move |line| (table, line))
        });
        let all = all.filter_map(|(table, mut line)| {
            let key = line.remove(KEY_KEY)?.as_str()?.to_owned();
            if table == BOXES {
                let own = values.iter().filter(|one| text(one, BOX) == Some(&key));
                let own: Vec<_> = own.cloned().collect();
                line.insert(VALUES.to_owned(), json!(own));
            }
            Some((format!("{table}.{key}"), line))
        });
        all.collect()
    };
    let (mut was, is) = (keyed(before), keyed(after));
    let mut parts = Parts::default();
    for (key, line) in is {
        let list = match was.remove(&key) {
            None => &mut parts.added,
            Some(old) if old == line => &mut parts.kept,
            Some(_) => &mut parts.changed,
        };
        list.push(key);
    }
    parts.removed = was.into_keys().collect();
    parts
}

/// The boxes that were not given, when some were.
fn still_there(board: &Board, before: &Definition, values: &Given) -> Vec<Labels> {
    let given = lines_of(values, BOXES);
    if given.is_empty() {
        return Vec::new();
    }
    let is_given = |one: &&Box| {
        given
            .iter()
            .any(|line| text(line, KEY_KEY) == Some(&one.key))
    };
    let left = before.boxes.iter().filter(|one| !is_given(one));
    left.map(|one| box_name(board, one)).collect()
}

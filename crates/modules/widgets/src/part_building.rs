//! What a program does on a page of « Modules »: it adds, sets, moves and takes away what is
//! there, or arranges the whole page at once. The screen does the same to its draft, and both
//! are saved by [`layout::save`], with the same refusals.

use std::collections::HashSet;

use crm_kernel::building::{Built, Form, Parts, Site, Wrong};
use crm_kernel::culture::{Labels, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{Detail, Element, Kind as Of, Section as Part, fixed_id};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterKind};
use crm_kernel::screens::ScreenType;
use crm_kernel::views::{Column, Kind as Told, Line, Lines, Table};
use crm_kernel::{Error, Reason as Common, Result, TenantTx, settings_lock, uses};
use crm_schemas::{GENERAL, ModuleAction, WRITE, block_of};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::component::Component;
use crate::model::{Arrangement, Layout, LayoutInput};
use crate::page_building::{content_columns, enumeration, line, map, page_of};
use crate::part_board::{Board, Called, NEW_CODE, sheet_of};
use crate::part_settings::{self as settings, ARRANGEMENT, POSITION};
use crate::part_words::*;
use crate::sheet::{Node, Piece, Sheet};
use crate::widget_building::{self, check_confirmed, confirmed};
use crate::widget_settings::{Given, said, text};
use crate::{LAYOUTS, Reason, check, layout, store};

pub const ADD_SECTION: &str = "add_section";
pub const ARRANGE: &str = "arrange";
const ADD: &str = "add";
const UPDATE: &str = "update";
const MOVE: &str = "move";
const DELETE: &str = "delete";
const REMOVE: &str = "remove";

const CONTENT_KEY: &str = "content";
const KEY_KEY: &str = "key";
const WHAT_KEY: &str = "what";
const WITHIN_KEY: &str = "within";

/// Where something on a page is.
struct Spot {
    screen: ScreenType,
    /// The page itself when none.
    key: Option<String>,
}

/// It is the same as long as its key is.
pub fn id_of(screen: &str, key: &str) -> Uuid {
    fixed_id(Of::Part.told().key, &format!("{screen}:{key}"))
}

/// What a section, a tab or what is in them is, on the page that has it.
async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Option<(ScreenType, String, Sheet)>> {
    let screens = tx.screens().await?;
    let saved = layout::all(tx).await?;
    for screen in screens.iter() {
        let whole = saved.iter().find(|one| one.screen == screen.screen.key);
        let whole = whole.and_then(layout::Saved::whole).unwrap_or_default();
        let sections = whole.sections.unwrap_or_else(|| layout::original(screen));
        let layout = Layout {
            id: None,
            sections,
            removed: whole.removed,
            version: None,
        };
        let sheet = sheet_of(screen, &layout);
        let mut all = sheet.in_order().into_iter();
        let found = all.find(|(one, _)| id_of(screen.screen.key, one.piece.key()) == id);
        if let Some(key) = found.map(|(one, _)| one.piece.key().to_owned()) {
            return Ok(Some((screen.clone(), key, sheet)));
        }
    }
    Ok(None)
}

pub async fn element(tx: &mut TenantTx, id: Uuid) -> Result<Option<Element>> {
    let Some((screen, key, sheet)) = find(tx, id).await? else {
        return Ok(None);
    };
    let widgets = widgets(tx).await?;
    let called = Called::on(tx, screen.screen.key, widgets).await?;
    let piece = sheet.find(&key).map(|one| &one.piece);
    let module = layout::module_of(&screen).or_else(|| screen.screen.object.map(block_of));
    Ok(Some(Element {
        id,
        table: None,
        kind: Of::Part,
        labels: piece.map(|one| called.told(one)).unwrap_or_default(),
        key: Some(key),
        module: module.map(str::to_owned),
        supplied: false,
        archived_at: None,
    }))
}

async fn widgets(
    tx: &mut TenantTx,
) -> Result<std::collections::HashMap<String, crate::model::Widget>> {
    let all = store::all(tx).await?.into_iter();
    Ok(all.map(|one| (one.key.clone(), one)).collect())
}

async fn spot(tx: &mut TenantTx, site: &Site) -> Result<Option<Spot>> {
    let Site::Element(element) = site else {
        return Ok(None);
    };
    if element.kind == Of::Part {
        let found = find(tx, element.id).await?;
        return Ok(found.map(|(screen, key, _)| Spot {
            screen,
            key: Some(key),
        }));
    }
    let Some(key) = page_of(tx, element).await? else {
        return Ok(None);
    };
    let screens = tx.screens().await?;
    // It is archived with its module, and nobody opens it.
    let screen = layout::screen(&screens, &key).ok().cloned();
    Ok(screen.map(|screen| Spot { screen, key: None }))
}

/// What would refuse any change there.
async fn lock(tx: &mut TenantTx, screen: &ScreenType) -> Result<Option<Error>> {
    if screen.page.is_some() {
        return crm_schemas::module_lock(tx).await;
    }
    if let Err(refused) = tx.context().require(WRITE) {
        return Ok(Some(refused));
    }
    let locked = settings_lock(tx).await?.any;
    Ok(locked.map(|_| Error::conflict(Common::SettingsLocked)))
}

async fn enter(tx: &mut TenantTx, screen: &ScreenType) -> Result<()> {
    match screen.page {
        Some(_) => crm_schemas::enter_module(tx).await,
        None => tx.context().require(WRITE),
    }
}

/// On the page, or on something there.
pub async fn deeds(tx: &mut TenantTx, site: &Site) -> Result<Vec<Deed>> {
    let Some(spot) = spot(tx, site).await? else {
        return Ok(Vec::new());
    };
    let lock = lock(tx, &spot.screen).await?;
    let reason = lock.as_ref().and_then(Error::reason);
    let is_allowed = reason.is_none_or(|one| one["reason"] != "missing_permission");
    let deed = |key: &str, names: Names| Deed {
        is_allowed,
        off: lock.as_ref().map(|one| Error::conflict(one.told())),
        ..Deed::new(key, names, None)
    };
    let Some(key) = spot.key else {
        return Ok(vec![
            deed(ADD_SECTION, ADDS_SECTION),
            deed(ARRANGE, ARRANGES),
        ]);
    };
    let layout = layout::get(tx, &spot.screen).await?;
    let sheet = sheet_of(&spot.screen, &layout);
    let Some(node) = sheet.find(&key) else {
        return Ok(Vec::new());
    };
    let update = deed(UPDATE, ModuleAction::Update.names());
    let moves = deed(MOVE, MOVES);
    Ok(match node.piece {
        Piece::Section(_) => vec![
            deed(ADD, ADDS_INSIDE),
            update,
            moves,
            deed(DELETE, DELETES_SECTION),
        ],
        Piece::Tab(_) => vec![
            deed(ADD, ADDS_INSIDE),
            update,
            moves,
            deed(DELETE, DELETES_TAB),
        ],
        _ => vec![update, moves, deed(REMOVE, REMOVES)],
    })
}

fn form_of(board: &Board<'_>, parameters: Vec<Parameter>, start: Given) -> Form {
    Form {
        groups: settings::groups(&parameters),
        parameters,
        start,
        version: Some(board.version.clone().unwrap_or_default()),
        ..Form::default()
    }
}

/// What was said so far, over what it has.
fn so_far(start: &Given, given: &Given) -> Given {
    let mut all = start.clone();
    all.extend(given.clone());
    all
}

pub async fn form(
    tx: &mut TenantTx,
    components: &[Component],
    site: &Site,
    (action, given): (&str, &Given),
) -> Result<Option<Form>> {
    let Some(spot) = spot(tx, site).await? else {
        return Ok(None);
    };
    let board = Board::load(tx, components, spot.screen.screen.key).await?;
    let Some(key) = spot.key else {
        return Ok(match action {
            ADD_SECTION => {
                let piece = Piece::section(board.sheet.free_key("section"));
                let start = settings::told(&board, &piece);
                let parameters = settings::asked(&board, &piece, None, &start);
                Some(Form {
                    version: None,
                    ..form_of(&board, parameters, start)
                })
            }
            ARRANGE => Some(whole_form(&board, given)),
            _ => None,
        });
    };
    let Some(node) = board.sheet.find(&key) else {
        return Ok(None);
    };
    match action {
        ADD => add_form(tx, components, &board, node, given)
            .await
            .map(Some),
        UPDATE => {
            let (parameters, start) = update_form(&board, node, given);
            Ok(Some(form_of(&board, parameters, start)))
        }
        MOVE => Ok(Some(move_form(&board, node, given))),
        DELETE | REMOVE => {
            let asked = confirmed(&going(&board, node));
            Ok(Some(form_of(
                &board,
                asked.into_iter().collect(),
                Given::new(),
            )))
        }
        _ => Ok(None),
    }
}

fn what(choices: Vec<ParameterChoice>) -> Parameter {
    Parameter::new(WHAT_KEY, WHAT, GENERAL, ParameterKind::Choice)
        .choices(choices)
        .help(WHAT_HELP)
}

/// What is added first, then what it asks for. A new widget asks for all that a widget does.
async fn add_form(
    tx: &mut TenantTx,
    components: &[Component],
    board: &Board<'_>,
    around: &Node,
    given: &Given,
) -> Result<Form> {
    let offers = board.offers_in(&around.piece);
    let mut start = Given::new();
    // In a section in tabs there is nothing to choose.
    let only = match offers.as_slice() {
        [only] if only.off.is_none() => Some(only.value.clone()),
        _ => None,
    };
    start.extend(only.clone().map(|only| (WHAT_KEY.to_owned(), json!(only))));
    let chosen = text(given, WHAT_KEY).map(str::to_owned).or(only);
    let mut parameters = vec![what(offers).required()];
    if chosen.as_deref() == Some(NEW_CODE) {
        let given = (widget_building::ADD, given);
        let of_widget = widget_building::form(tx, components, &module(board), given).await?;
        let of_widget = of_widget.ok_or(Error::NotFound)?;
        parameters.extend(of_widget.parameters);
        start.extend(of_widget.start);
        return Ok(Form {
            fields: of_widget.fields,
            version: None,
            ..form_of(board, parameters, start)
        });
    }
    let piece = chosen.and_then(|what| board.new_piece(&board.sheet, &what, None).ok());
    if let Some(piece) = piece {
        start.extend(of_piece(board, &piece, given));
        let now = so_far(&start, given);
        parameters.extend(settings::asked(board, &piece, Some(&around.piece), &now));
    }
    Ok(Form {
        version: None,
        ..form_of(board, parameters, start)
    })
}

/// What it has. All that it can show is told once some of it is to be chosen.
fn of_piece(board: &Board<'_>, piece: &Piece, given: &Given) -> Given {
    let mut start = settings::told(board, piece);
    if text(given, "shown") == Some("chosen") {
        settings::with_all(board, piece, &mut start);
    }
    start
}

/// That of the page, where a new widget is made.
fn module(board: &Board<'_>) -> Site {
    Site::Module {
        id: Uuid::nil(),
        key: board.module().to_owned(),
    }
}

fn update_form(board: &Board<'_>, node: &Node, given: &Given) -> (Vec<Parameter>, Given) {
    let start = of_piece(board, &node.piece, given);
    let now = so_far(&start, given);
    let around = node.within.as_deref().and_then(|key| board.sheet.find(key));
    let around = around.map(|one| &one.piece);
    let mut parameters = settings::asked(board, &node.piece, around, &now);
    parameters.extend(confirmed(&leaving_tabs(board, &[(node, &now)])));
    (parameters, start)
}

/// What the person has to agree with: the names of the tabs go away. `now`: what these sections
/// will have.
fn leaving_tabs(board: &Board<'_>, now: &[(&Node, &Given)]) -> Vec<Labels> {
    let mut now = now.iter();
    let leaves = now.any(|(node, now)| {
        let to = text(now, ARRANGEMENT);
        let has_tabs = board.sheet.has_tabs(node.piece.key());
        has_tabs && to.is_some_and(|to| to != "tabs")
    });
    leaves.then(|| LEAVES_TABS.into()).into_iter().collect()
}

fn move_form(board: &Board<'_>, node: &Node, given: &Given) -> Form {
    let sheet = &board.sheet;
    let places = sheet.places_for(&node.piece).into_iter().flatten();
    let places = places.map(|key| {
        let name = settings::place_name(board, sheet, key);
        ParameterChoice::new(key, name)
    });
    let within = Parameter::new(WITHIN_KEY, WITHIN, POSITION, ParameterKind::Choice);
    let within = within.choices(places.collect());
    let parameters = vec![
        match node.piece {
            Piece::Section(_) => within.help(WITHIN_HELP),
            _ => within.required(),
        },
        Parameter::new(POSITION, RANK, POSITION, ParameterKind::Number).help(RANK_HELP),
    ];
    let mut start = Given::new();
    start.extend((node.within.as_ref()).map(|within| (WITHIN_KEY.to_owned(), json!(within))));
    // Elsewhere, its place means nothing.
    let stays = given
        .get(WITHIN_KEY)
        .is_none_or(|to| *to == json!(node.within));
    if stays {
        let rank = sheet.rank(node.piece.key()) + 1;
        start.insert(POSITION.to_owned(), json!(rank));
    }
    form_of(board, parameters, start)
}

/// What leaves the page with a section or a tab, if it has anything.
fn going(board: &Board<'_>, node: &Node) -> Vec<Labels> {
    let inside = board.sheet.shown_in(node.piece.key());
    if inside.is_empty() {
        return Vec::new();
    }
    let sentence = if inside.len() > 1 {
        LEAVE_SEVERAL
    } else {
        LEAVES_ONE
    };
    let names = inside.iter().map(|one| board.called.told(&one.piece));
    vec![naming(sentence, &names.collect::<Vec<_>>())]
}

/// A sentence about several things: « Contacts, Effectif et Client depuis ».
fn naming(sentence: Names, all: &[Labels]) -> Labels {
    Labels::in_each(|language| {
        let all: Vec<_> = all.iter().map(|one| said(one, language)).collect();
        let sentence = sentence.get(language);
        sentence.replace("{names}", &enumeration(&all, language))
    })
}

/// The whole page, line by line.
fn whole_form(board: &Board<'_>, given: &Given) -> Form {
    let mut offers = board.offers_on_page();
    for piece in board.pieces() {
        let code = Board::code(piece);
        match offers.iter_mut().find(|one| one.value == code) {
            // It is there already, and can be told again.
            Some(known) => known.off = None,
            None => offers.push(ParameterChoice::new(code, board.called.told(piece))),
        }
    }
    let plain = |key: &str, names: Names, help: Names| {
        Parameter::new(key, names, GENERAL, ParameterKind::Text).help(help)
    };
    let mut columns = vec![
        plain(KEY_KEY, KEY, KEY_HELP),
        what(offers),
        plain(WITHIN_KEY, WITHIN, WITHIN_HELP),
    ];
    columns.extend(settings::columns(board));
    let content = Parameter::new(CONTENT_KEY, CONTENT, GENERAL, ParameterKind::Lines);
    let mut parameters = vec![content.columns(columns).help(CONTENT_HELP)];
    let now: Vec<(&Node, &Given)> = lines_of(given)
        .filter_map(|line| Some((board.sheet.find(text(line, KEY_KEY)?)?, line)))
        .collect();
    parameters.extend(confirmed(&leaving_tabs(board, &now)));
    let lines = board.sheet.in_order().into_iter();
    let lines = lines.map(|(node, _)| {
        let mut line = Given::new();
        line.insert(KEY_KEY.to_owned(), json!(node.piece.key()));
        line.insert(WHAT_KEY.to_owned(), json!(Board::code(&node.piece)));
        if let Some(within) = &node.within {
            line.insert(WITHIN_KEY.to_owned(), json!(within));
        }
        let mut told = settings::told(board, &node.piece);
        // Said by what it is.
        told.remove("widget");
        line.extend(told);
        Value::Object(line)
    });
    let mut start = Given::new();
    start.insert(CONTENT_KEY.to_owned(), lines.collect());
    form_of(board, parameters, start)
}

fn lines_of(given: &Given) -> impl Iterator<Item = &Given> {
    let lines = given.get(CONTENT_KEY).and_then(Value::as_array);
    lines.into_iter().flatten().filter_map(Value::as_object)
}

/// What is asked before.
pub async fn confirmation(
    tx: &mut TenantTx,
    components: &[Component],
    site: &Site,
    action: &str,
) -> Result<Option<Labels>> {
    if action != DELETE {
        return Ok(None);
    }
    let Some(Spot {
        screen,
        key: Some(key),
    }) = spot(tx, site).await?
    else {
        return Ok(None);
    };
    let board = Board::load(tx, components, screen.screen.key).await?;
    let node = board.sheet.find(&key);
    Ok(node.and_then(|node| going(&board, node).into_iter().next()))
}

/// Saves the page with these things on it.
async fn save(
    tx: &mut TenantTx,
    components: &[Component],
    board: &Board<'_>,
    (sheet, removed): (&Sheet, Vec<String>),
) -> Result<Layout> {
    let input = LayoutInput {
        version: board.version.clone(),
        sections: sheet.sections(),
        removed,
        widgets: Vec::new(),
    };
    layout::save(tx, components, board.screen(), input).await
}

/// The same refusal, on the setting of what is being changed.
fn told_on(sheet: &Sheet, key: &str, error: Error) -> Error {
    match settings::told_at(&sheet.sections(), &error) {
        Some((of, setting)) if of == key => error.on(setting),
        Some((of, setting)) => error.on(format!("{CONTENT_KEY}.{of}.{setting}")),
        None => error,
    }
}

pub async fn build(
    tx: &mut TenantTx,
    components: &[Component],
    site: &Site,
    (action, values): (&str, &Given),
) -> Result<Option<Built>> {
    if !matches!(
        action,
        ADD_SECTION | ARRANGE | ADD | UPDATE | MOVE | DELETE | REMOVE
    ) {
        return Ok(None);
    }
    let Some(Spot { screen, key }) = spot(tx, site).await? else {
        return Ok(None);
    };
    // Nobody saves it between what is read and what is done.
    uses::lock(tx).await?;
    enter(tx, &screen).await?;
    let board = Board::load(tx, components, screen.screen.key).await?;
    let on = (components, &board);
    let Some(key) = key else {
        return match (action, site) {
            (ADD_SECTION, _) => {
                let piece = Piece::section(board.sheet.free_key("section"));
                place(tx, on, None, piece, values).await.map(Some)
            }
            (ARRANGE, Site::Element(element)) => {
                arrange(tx, on, element.id, values).await.map(Some)
            }
            _ => Ok(None),
        };
    };
    let node = board.sheet.find(&key).ok_or(Error::NotFound)?;
    let id = id_of(screen.screen.key, &key);
    match action {
        ADD => add(tx, on, node, values).await.map(Some),
        UPDATE => {
            let (parameters, _) = update_form(&board, node, values);
            let agreed = check_confirmed(&leaving_tabs(&board, &[(node, values)]), values);
            if let Some(wrong) = agreed {
                return Ok(Some(wrong));
            }
            let mut sheet = board.sheet.clone();
            let mut piece = node.piece.clone();
            let given = settings::whole(&parameters, values);
            let to = settings::set(&board, &mut piece, &given)?;
            if let Some(node) = sheet.find_mut(&key) {
                node.piece = piece;
            }
            if let Some(to) = to {
                sheet.rearrange(&key, to, &FIRST_TAB.into());
            }
            let saved = save(tx, components, &board, (&sheet, board.removed.clone())).await;
            saved.map_err(|error| told_on(&sheet, &key, error))?;
            Ok(Some(id.into()))
        }
        MOVE => {
            let within = text(values, WITHIN_KEY);
            let place = board.sheet.check_place(&node.piece, within);
            place.map_err(|error| error.on(WITHIN_KEY))?;
            let rank = rank_of(values)?;
            let mut sheet = board.sheet.clone();
            sheet.put(&key, within, rank);
            let saved = save(tx, components, &board, (&sheet, board.removed.clone())).await;
            saved.map_err(|error| told_on(&sheet, &key, error))?;
            Ok(Some(id.into()))
        }
        _ => {
            if let Some(wrong) = check_confirmed(&going(&board, node), values) {
                return Ok(Some(wrong));
            }
            let mut sheet = board.sheet.clone();
            let mut removed = board.removed.clone();
            // What a module supplies would come back by itself otherwise.
            removed.extend(sheet.remove(&key).into_iter().filter_map(|one| {
                let Piece::Supplied(block) = one.piece else {
                    return None;
                };
                Some(block.key)
            }));
            save(tx, components, &board, (&sheet, removed)).await?;
            Ok(Some(id.into()))
        }
    }
}

/// From 0. None for the end.
fn rank_of(values: &Given) -> Result<Option<usize>> {
    let Some(rank) = values.get(POSITION).and_then(Value::as_f64) else {
        return Ok(None);
    };
    let max = check::MAX_ELEMENTS;
    let all = 1..=max;
    let found = all
        .into_iter()
        .find(|one| json!(one).as_f64() == Some(rank));
    let max = i64::try_from(max).unwrap_or(i64::MAX);
    let wrong = || Error::invalid(Common::OutOfRange { min: 1, max }).on(POSITION);
    Ok(Some(found.ok_or_else(wrong)? - 1))
}

type On<'a> = (&'a [Component], &'a Board<'a>);

/// Something more in a section or in a tab.
async fn add(
    tx: &mut TenantTx,
    (components, board): On<'_>,
    around: &Node,
    values: &Given,
) -> Result<Built> {
    let what = text(values, WHAT_KEY).unwrap_or_default();
    let within = Some(around.piece.key());
    if what != NEW_CODE {
        let piece = board.new_piece(&board.sheet, what, None)?;
        return place(tx, (components, board), within, piece, values).await;
    }
    let mut of_widget = values.clone();
    of_widget.remove(WHAT_KEY);
    let given = (widget_building::ADD, &of_widget);
    let made = widget_building::build(tx, components, &module(board), given).await?;
    let id = match made.ok_or(Error::NotFound)? {
        Built::Done { id, .. } => id,
        wrong @ Built::Wrong(_) => return Ok(wrong),
    };
    let widget = store::get(tx, id).await?;
    let board = Board::load(tx, components, board.screen().screen.key).await?;
    let piece = board.new_piece(&board.sheet, &widget.key, None);
    // It is its object that cannot be reached from there, and nothing is kept of it.
    let piece = piece.map_err(|error| error.on("object"))?;
    place(tx, (components, &board), within, piece, &Given::new()).await
}

/// At the end of a place, with what the grid gives.
async fn place(
    tx: &mut TenantTx,
    (components, board): On<'_>,
    within: Option<&str>,
    mut piece: Piece,
    values: &Given,
) -> Result<Built> {
    let to = settings::set(board, &mut piece, values)?;
    let can = board.sheet.check_place(&piece, within);
    can.map_err(|error| error.on(WHAT_KEY))?;
    let key = piece.key().to_owned();
    let mut sheet = board.sheet.clone();
    sheet.add(within, piece.clone());
    if let Some(to) = to {
        sheet.rearrange(&key, to, &FIRST_TAB.into());
    }
    let saved = save(tx, components, board, (&sheet, board.removed.clone())).await;
    saved.map_err(|error| told_on(&sheet, &key, error))?;
    let note = match piece {
        Piece::Section(_) => Some(EMPTY_SECTION.into()),
        Piece::Tab(_) => Some(EMPTY_TAB.into()),
        _ => None,
    };
    Ok(Built::Done {
        id: id_of(board.screen().screen.key, &key),
        parts: None,
        note,
    })
}

/// The whole page at once: all of it, or nothing.
async fn arrange(
    tx: &mut TenantTx,
    (components, board): On<'_>,
    page: Uuid,
    values: &Given,
) -> Result<Built> {
    let lines: Vec<&Given> = lines_of(values).collect();
    let now: Vec<(&Node, &Given)> = (lines.iter().copied())
        .filter_map(|line| Some((board.sheet.find(text(line, KEY_KEY)?)?, line)))
        .collect();
    if let Some(wrong) = check_confirmed(&leaving_tabs(board, &now), values) {
        return Ok(wrong);
    }
    let merged = Merged::of(board, &lines);
    if !merged.wrong.is_empty() {
        return Ok(Built::Wrong(merged.wrong));
    }
    let wrong = refused(tx, components, board, &merged).await?;
    if !wrong.is_empty() {
        return Ok(Built::Wrong(wrong));
    }
    let sheet = &merged.sheet;
    save(tx, components, board, (sheet, board.removed.clone())).await?;
    Ok(Built::Done {
        id: page,
        parts: Some(became(&board.sheet, sheet)),
        note: note(board, &merged),
    })
}

/// What people should know: what was left out is still there, and what is empty is not shown.
fn note(board: &Board<'_>, merged: &Merged) -> Option<Labels> {
    let left = board.pieces().filter(|one| {
        let is_given = merged.keys.iter().flatten().any(|key| key == one.key());
        !one.holds() && !is_given
    });
    let left: Vec<Labels> = left.map(|one| board.called.told(one)).collect();
    let empty = merged.sheet.empty().into_iter();
    let empty = empty.filter_map(|key| {
        let piece = &merged.sheet.find(key)?.piece;
        // Several sections can have no name.
        let named = board.called.name(piece);
        Some(named.unwrap_or_else(|| {
            Labels::in_each(|language| format!("{} ({key})", SECTION.get(language)))
        }))
    });
    let empty: Vec<Labels> = empty.collect();
    let all = [(KEPT_ONES, left), (EMPTY_ONES, empty)];
    let all = all.into_iter().filter(|(_, names)| !names.is_empty());
    let all: Vec<Labels> = all.map(|(one, names)| naming(one, &names)).collect();
    (!all.is_empty()).then(|| widget_building::together(&all))
}

/// Everything that saving refuses: once something is refused, the page is looked at again
/// without it.
async fn refused(
    tx: &mut TenantTx,
    components: &[Component],
    board: &Board<'_>,
    merged: &Merged,
) -> Result<Vec<Wrong>> {
    let mut trial = merged.sheet.clone();
    let mut wrong = Vec::new();
    let mut met: HashSet<String> = HashSet::new();
    loop {
        let mut sections = trial.sections();
        let error = match layout::check_all(tx, components, board.screen(), &mut sections).await {
            Ok(()) => return Ok(wrong),
            Err(Error::Database(error)) => return Err(Error::Database(error)),
            Err(error) => error,
        };
        // As it was told: what is checked may have been tidied.
        let Some((key, setting)) = settings::told_at(&trial.sections(), &error) else {
            // About the whole page.
            if wrong.is_empty() {
                let field = CONTENT_KEY.to_owned();
                wrong.push(Wrong { field, error });
            }
            return Ok(wrong);
        };
        // Nothing more can be taken out of it.
        if !met.insert(key.clone()) {
            return Ok(wrong);
        }
        let line = merged
            .keys
            .iter()
            .position(|one| one.as_ref() == Some(&key));
        wrong.push(Wrong {
            field: match line {
                Some(at) => format!("{CONTENT_KEY}[{at}].{setting}"),
                None => format!("{CONTENT_KEY}.{key}.{setting}"),
            },
            error,
        });
        let name = Labels::in_every_language(&key);
        match trial.find_mut(&key).map(|one| &mut one.piece) {
            Some(Piece::Section(one)) => one.labels = None,
            Some(Piece::Tab(one)) => (one.labels, one.guard) = (name, None),
            _ => {
                trial.remove(&key);
            }
        }
    }
}

/// What became of each thing that was there.
fn became(before: &Sheet, after: &Sheet) -> Parts {
    let mut parts = Parts::default();
    let key = |one: &Node| one.piece.key().to_owned();
    for (one, _) in after.in_order() {
        let Some(was) = before.find(one.piece.key()) else {
            parts.added.push(key(one));
            continue;
        };
        let within = one.within.as_deref();
        // Among those that were already there, and still are.
        let both = |sheet: &Sheet, other: &Sheet| {
            let mut all = sheet.keys_in(within);
            all.retain(|key| {
                let there = other.find(key);
                there.is_some_and(|there| there.within.as_deref() == within)
            });
            all.iter().position(|one_key| one_key == one.piece.key())
        };
        let is_same = was == one && both(before, after) == both(after, before);
        if is_same {
            parts.kept.push(key(one));
        } else {
            parts.changed.push(key(one));
        }
    }
    let gone = before.in_order().into_iter();
    let gone = gone.filter(|(one, _)| after.find(one.piece.key()).is_none());
    parts.removed.extend(gone.map(|(one, _)| key(one)));
    parts
}

/// The page with what each line says of it.
struct Merged {
    sheet: Sheet,
    /// What each line is about, when it is known.
    keys: Vec<Option<String>>,
    wrong: Vec<Wrong>,
}

impl Merged {
    fn of(board: &Board<'_>, lines: &[&Given]) -> Self {
        let mut all = Self {
            sheet: board.sheet.clone(),
            keys: vec![None; lines.len()],
            wrong: Vec::new(),
        };
        let mut wanted = Vec::new();
        // Those that have a key first: nothing else takes it.
        let (named, others): (Vec<usize>, Vec<usize>) =
            (0..lines.len()).partition(|at| text(lines[*at], KEY_KEY).is_some());
        for at in named.into_iter().chain(others) {
            match all.line(board, at, lines[at]) {
                Ok(Some(to)) => wanted.push((at, to)),
                Ok(None) => {}
                Err(error) => all.refuse(at, error),
            }
        }
        if !all.wrong.is_empty() {
            return all.sorted();
        }
        all.rearrange(lines, &wanted);
        all.check_places(lines);
        if !all.wrong.is_empty() {
            return all.sorted();
        }
        all.in_order(lines);
        all
    }

    /// As the lines are.
    fn sorted(mut self) -> Self {
        let line = |one: &Wrong| {
            let at = one.field.split(['[', ']']).nth(1);
            at.and_then(|at| at.parse::<usize>().ok())
        };
        self.wrong.sort_by_key(line);
        self
    }

    fn refuse(&mut self, at: usize, error: Error) {
        let setting = error.field().unwrap_or(WHAT_KEY);
        self.wrong.push(Wrong {
            field: format!("{CONTENT_KEY}[{at}].{setting}"),
            error,
        });
    }

    /// Returns the way to arrange a section that had another one.
    fn line(&mut self, board: &Board<'_>, at: usize, line: &Given) -> Result<Option<Arrangement>> {
        let (key, what) = (text(line, KEY_KEY), text(line, WHAT_KEY));
        let twice = |on: &str| {
            let key = key.unwrap_or_default().to_owned();
            Error::invalid(Reason::ElementTwice { key }).on(on)
        };
        if key.is_some_and(|key| self.keys.iter().flatten().any(|one| one == key)) {
            return Err(twice(KEY_KEY));
        }
        let known = key.and_then(|key| board.sheet.find(key));
        let (mut piece, mut within) = match known {
            Some(node) => {
                if what.is_some_and(|what| what != Board::code(&node.piece)) {
                    return Err(twice(WHAT_KEY));
                }
                (node.piece.clone(), node.within.clone())
            }
            None => {
                let what = what.ok_or_else(|| Error::invalid(Common::Required).on(WHAT_KEY))?;
                let piece = board.new_piece(&self.sheet, what, key)?;
                let is_supplied = matches!(piece, Piece::Supplied(_));
                if !is_supplied && !crm_schemas::is_key(piece.key()) {
                    return Err(Error::invalid(Reason::ElementKeyFormat).on(KEY_KEY));
                }
                (piece, None)
            }
        };
        self.keys[at] = Some(piece.key().to_owned());
        if line.contains_key(WITHIN_KEY) {
            within = text(line, WITHIN_KEY).map(str::to_owned);
        }
        let required = match &piece {
            Piece::Link(link) if link.page.is_empty() => text(line, "page").is_none(),
            _ => false,
        };
        if required {
            return Err(Error::invalid(Common::Required).on("page"));
        }
        let to = settings::set(board, &mut piece, line)?;
        match self.sheet.find_mut(piece.key()) {
            Some(node) => (node.within, node.piece) = (within, piece),
            None => self.sheet.add(within.as_deref(), piece),
        }
        Ok(to)
    }

    /// What was in a section and is not placed by a line goes in a first tab, or out of the tabs.
    fn rearrange(&mut self, lines: &[&Given], wanted: &[(usize, Arrangement)]) {
        for (at, to) in wanted {
            let Some(key) = self.keys[*at].clone() else {
                continue;
            };
            // What a line puts right there has to go with the new arrangement.
            let explicit: Vec<(String, Node)> = lines
                .iter()
                .zip(&self.keys)
                .filter(|(line, _)| text(line, WITHIN_KEY) == Some(&key))
                .filter_map(|(_, one)| {
                    let node = self.sheet.find(one.as_deref()?)?;
                    Some((one.clone()?, node.clone()))
                })
                .filter(|(_, node)| !matches!(node.piece, Piece::Tab(_)))
                .filter(|_| *to == Arrangement::Tabs)
                .collect();
            for (one, _) in &explicit {
                if let Some(node) = self.sheet.find_mut(one) {
                    node.within = Some(String::new());
                }
            }
            self.sheet.rearrange(&key, *to, &FIRST_TAB.into());
            for (one, _) in explicit {
                if let Some(node) = self.sheet.find_mut(&one) {
                    node.within = Some(key.clone());
                }
            }
        }
    }

    fn check_places(&mut self, lines: &[&Given]) {
        for at in 0..lines.len() {
            let Some(key) = self.keys[at].clone() else {
                continue;
            };
            let checked = match self.sheet.find(&key) {
                Some(node) => self.sheet.check_place(&node.piece, node.within.as_deref()),
                // A tab of a section that is no longer in tabs.
                None => Err(Error::invalid(Reason::UnsuitedContainer)),
            };
            if let Err(error) = checked {
                self.refuse(at, error.on(WITHIN_KEY));
            }
        }
    }

    /// Those that are given follow each other as the lines do. Each of the others stays after the
    /// one that it followed.
    fn in_order(&mut self, lines: &[&Given]) {
        let keys = self.keys[..lines.len()].iter().flatten();
        let given: Vec<(String, Option<String>)> = keys
            .filter_map(|key| {
                let node = self.sheet.find(key)?;
                Some((key.clone(), node.within.clone()))
            })
            .collect();
        let mut done: Vec<&Option<String>> = Vec::new();
        for (_, within) in &given {
            if done.contains(&within) {
                continue;
            }
            done.push(within);
            let here = given.iter().filter(|(_, one)| one == within);
            let here: Vec<String> = here.map(|(key, _)| key.clone()).collect();
            let now = self.sheet.keys_in(within.as_deref());
            let all = crm_schemas::in_given_order(&now, &here);
            self.sheet.arrange(within.as_deref(), &all);
        }
    }
}

/// The lines of a page, or of a section, from top to bottom.
pub fn lines(called: &Called, all: &[(&Node, usize)]) -> Part {
    let screen = called.screen.screen.key;
    let lines: Vec<Line> = all
        .iter()
        .map(|(node, level)| {
            let piece = &node.piece;
            let name = called.name(piece);
            let at = (node.within.as_deref(), *level);
            let id = id_of(screen, piece.key());
            line(id, (piece.kind(), piece.key()), name, at, &plain(piece))
        })
        .collect();
    let total = i64::try_from(lines.len()).unwrap_or(i64::MAX);
    Part {
        key: CONTENT_KEY.to_owned(),
        names: CONTENT.into(),
        table: Table {
            object: None,
            columns: content_columns(),
            lines: Lines { lines, total },
        },
        opens: true,
        on_request: false,
    }
}

/// As it is saved.
fn plain(piece: &Piece) -> Value {
    match piece {
        Piece::Section(one) => json!(one),
        Piece::Tab(one) => json!(one),
        Piece::Widget(one) => json!(one),
        Piece::Supplied(one) => json!(one),
        Piece::List(one) => json!(one),
        Piece::Link(one) => json!(one),
    }
}

/// What something has on its page, then what is in it, or the widget that is there.
pub async fn detail(tx: &mut TenantTx, element: &Element) -> Result<Option<Detail>> {
    if element.kind != Of::Part {
        return Ok(None);
    }
    let Some((screen, key, _)) = find(tx, element.id).await? else {
        return Ok(None);
    };
    let widgets = widgets(tx).await?;
    let called = Called::on(tx, screen.screen.key, widgets).await?;
    let layout = layout::get(tx, &screen).await?;
    let sheet = sheet_of(&screen, &layout);
    let node = sheet.find(&key).ok_or(Error::NotFound)?;
    let at = (node.within.as_deref(), 1);
    let Line { mut values, .. } = line(
        element.id,
        (node.piece.kind(), &key),
        None,
        at,
        &plain(&node.piece),
    );
    for told in ["name", "key", "level"] {
        values.remove(told);
    }
    let names: Labels = screen.screen.names.into();
    values.insert(
        "page".to_owned(),
        json!({ "key": screen.screen.key, "labels": names }),
    );
    let mut columns = vec![Column::new("page", PAGE, Told::Named)];
    let told = content_columns().into_iter();
    columns.extend(told.filter(|one| values.contains_key(one.key.as_str())));
    let mut sections = Vec::new();
    if node.piece.holds() {
        let inside = sheet.inside(&key).into_iter();
        let inside: Vec<(&Node, usize)> = inside
            .map(|one| (one, sheet.around(one.piece.key()).len() + 1))
            .collect();
        sections.push(lines(&called, &inside));
    }
    if let Piece::Widget(placed) = &node.piece {
        sections.extend(called.widgets.get(&placed.widget).map(|widget| {
            let name = Column::new("name", WIDGET, Told::Labels);
            Part {
                key: "widget".to_owned(),
                names: WIDGET.into(),
                table: Table {
                    object: None,
                    columns: vec![name, Column::new("key", KEY, Told::Text)],
                    lines: Lines {
                        lines: vec![Line {
                            id: Some(widget.id),
                            values: map(json!({ "name": widget.labels, "key": widget.key })),
                        }],
                        total: 1,
                    },
                },
                opens: true,
                on_request: false,
            }
        }));
    }
    Ok(Some(Detail {
        columns,
        values,
        sections,
        rows: layout.id.map(|id| (LAYOUTS, id)).into_iter().collect(),
    }))
}

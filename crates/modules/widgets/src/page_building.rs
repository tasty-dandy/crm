//! The pages of « Modules », as a program makes, opens and sets them: what the grid of the
//! screen asks is told here too. What is on a page is told as it is arranged.

use std::collections::HashMap;

use crm_kernel::building::{Built, Form, Site};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{Detail, Element, Kind as Of, Section as Part};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterGroup, ParameterKind};
use crm_kernel::screens::ScreenType;
use crm_kernel::structure::Choice;
use crm_kernel::views::{self, Column, Kind as Told, Line, Lines, Table};
use crm_kernel::{Error, Result, TenantTx, auth, uses};
use crm_schemas::{ActionForm, GENERAL, ModuleAction};
use serde::Serialize;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::model::{Item, Section, Widget};
use crate::pages::{self, Kind, Page, PageInput, Settings};
use crate::{LAYOUTS, PAGES, does, layout, reading};

const ADD: &str = "add_page";
const UPDATE: &str = "update";
const DELETE: &str = "delete";

const KEY: &str = "key";
const KIND: &str = "kind";
const IN_MENU: &str = "in_menu";
const UNDER: &str = "under";
const FOLLOWS: &str = "follows";
/// Before the id of each role.
const ROLE: &str = "roles.";

const MENU: &str = "menu";
const ROLES: &str = "roles";

type Given = Map<String, Value>;

fn text<'a>(given: &'a Given, key: &str) -> Option<&'a str> {
    let text = given.get(key)?.as_str()?;
    (!text.is_empty()).then_some(text)
}

/// The page that someone made, or nothing for that of the records of a type.
async fn own_page(tx: &mut TenantTx, element: &Element) -> Result<Option<Page>> {
    if element.kind != Of::Page || element.table != Some(PAGES) {
        return Ok(None);
    }
    let mut all = pages::find_all(tx).await?.into_iter();
    Ok(all.find(|page| page.id == element.id))
}

/// Key of the screen of the records of a type, when it is its page.
fn screen_of(element: &Element) -> Option<&str> {
    let of_records = element.kind == Of::Page && element.table.is_none();
    element.key.as_deref().filter(|_| of_records)
}

pub async fn deeds(tx: &mut TenantTx, site: &Site) -> Result<Vec<Deed>> {
    match site {
        Site::Modules => Ok(Vec::new()),
        Site::Module { id, .. } => {
            let modules = crm_schemas::every_module(tx).await?;
            let mut modules = modules.iter();
            if !modules.any(|one| one.id == *id && one.archived_at.is_none()) {
                return Ok(Vec::new());
            }
            let lock = crm_schemas::module_lock(tx).await?;
            Ok(vec![crm_schemas::module_deed(
                ModuleAction::AddPage.told(lock.as_ref()),
            )])
        }
        Site::Element(element) => {
            if let Some(page) = own_page(tx, element).await? {
                let lock = crm_schemas::module_lock(tx).await?;
                let all = pages::actions(page.kind, lock.as_ref());
                return Ok(all.map(crm_schemas::module_deed).into());
            }
            let Some(key) = screen_of(element).filter(|_| element.archived_at.is_none()) else {
                return Ok(Vec::new());
            };
            let screens = tx.screens().await?;
            let layout = layout::get(tx, layout::screen(&screens, key)?).await?;
            let (_, reset) = does::of_layout(tx, &layout).await?;
            Ok(reset.into_iter().collect())
        }
    }
}

/// What can be chosen once the rest is.
struct Chosen {
    in_menu: bool,
    under: Option<String>,
}

impl Chosen {
    /// What a page has, with what was said since.
    fn of(page: &Page, given: &Given) -> Self {
        let in_menu = given.get(IN_MENU).and_then(Value::as_bool);
        let under = match given.contains_key(UNDER) {
            true => text(given, UNDER).map(str::to_owned),
            false => page.under.clone(),
        };
        Self {
            in_menu: page.kind == Kind::Title || in_menu.unwrap_or(page.in_menu),
            under,
        }
    }
}

pub async fn form(
    tx: &mut TenantTx,
    site: &Site,
    key: &str,
    given: &Given,
) -> Result<Option<Form>> {
    match (key, site) {
        (ADD, Site::Module { .. }) => {
            let kind = match text(given, KIND) {
                Some("title") => Kind::Title,
                _ => Kind::Widgets,
            };
            let parameters = for_new(tx, kind).await?;
            let key = text(given, "labels.en").map(crm_schemas::object_key);
            let start = [
                (KEY, json!(key)),
                (KIND, json!(Kind::Widgets)),
                (IN_MENU, json!(false)),
            ];
            Ok(Some(Form {
                groups: groups(&parameters),
                parameters,
                start: start
                    .map(|(key, value)| (key.to_owned(), value))
                    .into_iter()
                    .collect(),
                ..Form::default()
            }))
        }
        (UPDATE, Site::Element(element)) => {
            let Some(page) = own_page(tx, element).await? else {
                return Ok(None);
            };
            let (roles, version) = pages::seen_by(tx, &page).await?;
            let chosen = Chosen::of(&page, given);
            let parameters = for_page(tx, &page, &chosen).await?;
            // The others there are not the same.
            let follows = page.follows.as_ref().filter(|_| chosen.under == page.under);
            let start = [
                (KEY, json!(page.key)),
                (IN_MENU, json!(page.in_menu)),
                (UNDER, json!(page.under)),
                (FOLLOWS, json!(follows)),
            ];
            let start = start
                .map(|(key, value)| (key.to_owned(), value))
                .into_iter();
            let of_roles = auth::role_names(tx).await?.into_iter().map(|role| {
                let sees = role.is_admin || roles.contains(&role.id);
                (format!("{ROLE}{}", role.id), json!(sees))
            });
            let start = start.chain(crm_schemas::labels_told(&page.labels));
            Ok(Some(Form {
                groups: groups(&parameters),
                parameters,
                start: start.chain(of_roles).collect(),
                version: Some(version),
                ..Form::default()
            }))
        }
        (DELETE, Site::Element(element)) => {
            let page = own_page(tx, element).await?;
            Ok(page.map(|_| Form::default()))
        }
        (does::RESET, Site::Element(element)) => {
            let Some(key) = screen_of(element) else {
                return Ok(None);
            };
            let screens = tx.screens().await?;
            let layout = layout::get(tx, layout::screen(&screens, key)?).await?;
            Ok(Some(Form {
                version: layout.version,
                ..Form::default()
            }))
        }
        _ => Ok(None),
    }
}

/// What is asked to make a page, or a title, as its grid has it.
pub async fn new_form(tx: &mut TenantTx, module: &str, kind: Kind) -> Result<ActionForm> {
    crm_schemas::check_module(tx, module).await?;
    let lock = crm_schemas::module_lock(tx).await?;
    let mut parameters = for_new(tx, kind).await?;
    // Each has its own address on the screen.
    parameters.retain(|one| one.key != KIND);
    let action = ModuleAction::AddPage.told(lock.as_ref());
    Ok(ActionForm::with(action, groups(&parameters), parameters))
}

/// The same for one that exists. `in_menu` and `under`: as they are chosen so far.
pub async fn page_form(
    tx: &mut TenantTx,
    (module, key): (&str, &str),
    in_menu: bool,
    under: Option<String>,
) -> Result<ActionForm> {
    let page = pages::find(tx, module, key).await?;
    let lock = crm_schemas::module_lock(tx).await?;
    let chosen = Chosen {
        in_menu: page.kind == Kind::Title || in_menu,
        under: under.filter(|one| !one.is_empty()),
    };
    let parameters = for_page(tx, &page, &chosen).await?;
    let [update, _] = pages::actions(page.kind, lock.as_ref());
    Ok(ActionForm::with(update, groups(&parameters), parameters))
}

async fn for_new(tx: &mut TenantTx, kind: Kind) -> Result<Vec<Parameter>> {
    let languages = culture::languages(tx).await?;
    let mut all = crm_schemas::asked_names(&languages, true);
    all.push(crm_schemas::asked_key(true));
    let choices = KINDS
        .iter()
        .map(|one| ParameterChoice::new(one.key, one.names));
    all.push(
        Parameter::new(KIND, KIND_NAMES, GENERAL, ParameterKind::Choice)
            .choices(choices.collect())
            .help(KIND_HELP),
    );
    if kind == Kind::Widgets {
        all.push(in_menu());
    }
    Ok(all)
}

fn in_menu() -> Parameter {
    Parameter::new(IN_MENU, IN_MENU_NAMES, MENU, ParameterKind::YesNo).required()
}

async fn for_page(tx: &mut TenantTx, page: &Page, chosen: &Chosen) -> Result<Vec<Parameter>> {
    let languages = culture::languages(tx).await?;
    let mut all = crm_schemas::asked_names(&languages, false);
    all.push(crm_schemas::asked_key(false));
    let is_title = page.kind == Kind::Title;
    if !is_title {
        all.push(in_menu());
    }
    if chosen.in_menu {
        let screen = page.screen();
        let entries = entries(tx).await?;
        let holds = entries
            .iter()
            .any(|one| one.under.as_ref() == Some(&screen));
        let among = |under: Option<&String>, now: Option<&String>| {
            let all = entries.iter();
            let all = all.filter(|one| one.name != screen && one.under.as_ref() == under);
            let choice = |one: &Entry| ParameterChoice::new(one.name.clone(), one.labels.clone());
            let mut all: Vec<_> = all.map(choice).collect();
            // What is set may not be known to this person.
            if let Some(now) = now.filter(|now| !all.iter().any(|one| one.value == **now)) {
                all.push(ParameterChoice::new(
                    now.clone(),
                    Labels::in_every_language(now),
                ));
            }
            all
        };
        if !is_title {
            let under = Parameter::new(UNDER, UNDER_NAMES, MENU, ParameterKind::Choice);
            let under = under.choices(among(None, chosen.under.as_ref()));
            all.push(match holds {
                true => under.read_only().help(HOLDS),
                false => under.help(UNDER_HELP),
            });
        }
        let now = page.follows.as_ref();
        let now = now.filter(|_| chosen.under == page.under);
        all.push(
            Parameter::new(FOLLOWS, FOLLOWS_NAMES, MENU, ParameterKind::Choice)
                .choices(among(chosen.under.as_ref(), now)),
        );
    }
    if !is_title {
        all.extend(auth::role_names(tx).await?.into_iter().map(|role| {
            let help = match (role.is_admin, role.is_default) {
                (true, _) => Some(ADMINISTRATOR),
                (_, true) => Some(MEMBER),
                _ => None,
            };
            let key = format!("{ROLE}{}", role.id);
            let one = Parameter::new(key, role.labels(), ROLES, ParameterKind::Check);
            match help {
                Some(help) => one.read_only().help(help),
                None => one,
            }
        }));
    }
    Ok(all)
}

fn groups(parameters: &[Parameter]) -> Vec<ParameterGroup> {
    let mut all = crm_schemas::asked_groups(parameters);
    let ours = [
        ParameterGroup {
            key: MENU,
            names: MENU_NAMES,
            help: None,
        },
        ParameterGroup {
            key: ROLES,
            names: ROLES_NAMES,
            help: Some(ROLES_HELP),
        },
    ];
    let used = |group: &ParameterGroup| parameters.iter().any(|one| one.group == group.key);
    // After the general one.
    let at = all.len().min(1);
    all.splice(at..at, ours.into_iter().filter(used));
    all
}

/// An entry of the menu of the company.
struct Entry {
    /// What others are under, or come after: a type of record, or the screen of a page.
    name: String,
    labels: Labels,
    under: Option<String>,
    follows: Option<String>,
}

/// In the order that they are seen.
async fn entries(tx: &mut TenantTx) -> Result<Vec<Entry>> {
    let ctx = tx.context().clone();
    let records = tx.records().await?;
    let all = views::in_menu(tx).into_iter().filter_map(|object| {
        let record = records.iter().find(|one| one.object.name == object)?;
        ctx.allows(record.table.read).then(|| Entry {
            name: object.to_owned(),
            labels: record.table.names.into(),
            under: None,
            follows: None,
        })
    });
    let mut all: Vec<_> = all.collect();
    let pages = pages::find_all(tx).await?.into_iter();
    let pages = pages.filter(|page| page.in_menu || page.kind == Kind::Title);
    all.extend(pages.map(|page| Entry {
        name: page.screen(),
        labels: page.labels,
        under: page.under,
        follows: page.follows,
    }));
    Ok(reading::in_order(
        all,
        |one| &one.name,
        |one| one.follows.as_deref(),
    ))
}

/// Tries to delete it, to tell what refuses it.
pub async fn confirmation(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Labels>> {
    let Site::Element(element) = site else {
        return Ok(None);
    };
    if key == does::RESET && screen_of(element).is_some() {
        return Ok(Some(does::RESETS_ALL.into()));
    }
    let Some(page) = own_page(tx, element).await?.filter(|_| key == DELETE) else {
        return Ok(None);
    };
    let (roles, _) = pages::seen_by(tx, &page).await?;
    pages::delete(tx, &page.module, &page.key).await?;
    if page.kind == Kind::Title {
        return Ok(Some(TITLE_GOES.into()));
    }
    let mut names = auth::role_names(tx).await?;
    names.retain(|one| one.is_admin || roles.contains(&one.id));
    let names: Vec<_> = names.iter().map(auth::RoleName::labels).collect();
    let [one, several] = if page.in_menu { LEAVES } else { HIDDEN };
    let going = if names.len() > 1 { several } else { one };
    Ok(Some(Labels::in_each(|language| {
        let names = names
            .iter()
            .map(|name| name.get(language).unwrap_or_default());
        let names = enumeration(&names.collect::<Vec<_>>(), language);
        let going = going.get(language).replace("{roles}", &names);
        format!("{going} {}", WIDGETS_STAY.get(language))
    })))
}

/// As people list things: « Administrateur et Commercial ».
fn enumeration(names: &[&str], language: Language) -> String {
    let and = match language {
        Language::Fr => "et",
        Language::En => "and",
        Language::Es => "y",
        Language::De => "und",
        Language::It => "e",
    };
    match names {
        [] => String::new(),
        [only] => (*only).to_owned(),
        [all @ .., last] => format!("{} {and} {last}", all.join(", ")),
    }
}

pub async fn build(
    tx: &mut TenantTx,
    site: &Site,
    key: &str,
    values: &Given,
) -> Result<Option<Built>> {
    match (key, site) {
        (ADD, Site::Module { key: module, .. }) => {
            crm_schemas::enter_module(tx).await?;
            let languages = culture::languages(tx).await?;
            let kind = match text(values, KIND) {
                Some("title") => Kind::Title,
                _ => Kind::Widgets,
            };
            let in_menu = values.get(IN_MENU) == Some(&json!(true));
            let english = text(values, "labels.en").unwrap_or_default();
            let input = PageInput {
                key: crm_schemas::object_key(english),
                labels: crm_schemas::given_texts(values, "labels", &languages),
                kind,
                in_menu,
            };
            let page = pages::create(tx, module.clone(), input).await?;
            Ok(Some(Built::Done {
                id: page.id,
                parts: None,
                note: Some(match (kind, in_menu) {
                    (Kind::Title, _) => NEW_TITLE,
                    (Kind::Widgets, true) => NEW_IN_MENU,
                    (Kind::Widgets, false) => NEW_PAGE,
                }),
            }))
        }
        (UPDATE, Site::Element(element)) => {
            // Nobody puts something under it, nor deletes what it is under, meanwhile.
            uses::lock(tx).await?;
            let Some(page) = own_page(tx, element).await? else {
                return Ok(None);
            };
            crm_schemas::enter_module(tx).await?;
            let chosen = Chosen::of(&page, values);
            let sees = values.iter().filter(|(_, value)| **value == json!(true));
            let sees = sees.filter_map(|(key, _)| key.strip_prefix(ROLE)?.parse().ok());
            let sees: Vec<Uuid> = sees.collect();
            let known = auth::role_names(tx).await?.into_iter();
            let known = known.filter(|one| !one.is_admin && !one.is_default);
            let settings = Settings {
                labels: crm_schemas::given_texts(values, "labels", &Language::ALL),
                in_menu: chosen.in_menu,
                under: chosen.under,
                follows: text(values, FOLLOWS).map(str::to_owned),
                roles: match page.kind {
                    Kind::Title => Vec::new(),
                    Kind::Widgets => {
                        let all = known.map(|one| one.id);
                        all.filter(|id| sees.contains(id)).collect()
                    }
                },
            };
            pages::set(tx, &page, settings).await?;
            Ok(Some(page.id.into()))
        }
        (DELETE, Site::Element(element)) => {
            let Some(page) = own_page(tx, element).await? else {
                return Ok(None);
            };
            crm_schemas::enter_module(tx).await?;
            pages::delete(tx, &page.module, &page.key).await?;
            Ok(Some(page.id.into()))
        }
        (does::RESET, Site::Element(element)) => {
            let Some(key) = screen_of(element) else {
                return Ok(None);
            };
            tx.context().require(crm_schemas::WRITE)?;
            let screens = tx.screens().await?;
            let screen = layout::screen(&screens, key)?;
            let version = layout::get(tx, screen).await?.version;
            layout::reset(tx, screen, version.ok_or(Error::NotFound)?).await?;
            Ok(Some(element.id.into()))
        }
        _ => Ok(None),
    }
}

/// What a page has: its settings, then what is on it.
pub async fn detail(tx: &mut TenantTx, element: &Element) -> Result<Option<Detail>> {
    let (screen, mut columns, mut values) = if let Some(page) = own_page(tx, element).await? {
        let (roles, _) = pages::seen_by(tx, &page).await?;
        let mut names = auth::role_names(tx).await?;
        names.retain(|one| roles.contains(&one.id));
        let names = names
            .iter()
            .map(|one| json!({ "key": one.id, "name": one.name }));
        let columns = vec![
            Column::new(KIND, KIND_NAMES, Told::Choice(&KINDS)),
            Column::new(IN_MENU, IN_MENU_COLUMN, Told::Boolean),
            Column::new(UNDER, UNDER_NAMES, Told::Named),
            Column::new(FOLLOWS, FOLLOWS_NAMES, Told::Named),
            Column::new(ROLES, ROLES_NAMES, Told::Raw),
        ];
        let entries = entries(tx).await?;
        let place = |name: Option<&String>| {
            let name = name?;
            let known = entries.iter().find(|one| one.name == *name);
            let labels = known.map(|one| one.labels.clone());
            let labels = labels.unwrap_or_else(|| Labels::in_every_language(name));
            Some(json!({ "key": name, "labels": labels }))
        };
        let values = json!({
            "kind": page.kind, "in_menu": page.in_menu, "under": place(page.under.as_ref()),
            "follows": place(page.follows.as_ref()), "roles": names.collect::<Vec<_>>(),
        });
        if page.kind == Kind::Title {
            return Ok(Some(Detail {
                columns,
                values: map(values),
                ..Detail::default()
            }));
        }
        (page.screen(), columns, map(values))
    } else if let Some(key) = screen_of(element) {
        (key.to_owned(), Vec::new(), Map::new())
    } else {
        return Ok(None);
    };
    let screens = tx.screens().await?;
    // It is archived with its module, and nobody opens it.
    let Ok(screen) = layout::screen(&screens, &screen) else {
        return Ok(Some(Detail {
            columns,
            values,
            ..Detail::default()
        }));
    };
    let layout = layout::get(tx, screen).await?;
    if let Some(object) = screen.screen.object {
        columns.push(Column::new("object", Of::Object.names(), Told::Text));
        columns.push(Column::new("arranged", ARRANGED, Told::Boolean));
        values.insert("object".to_owned(), json!(object));
        values.insert("arranged".to_owned(), json!(layout.id.is_some()));
    }
    let widgets = layout::widgets_of(tx, &layout.sections).await?;
    let records = tx.records().await?;
    let records = records.iter();
    let content = Content {
        screen,
        screens: &screens,
        widgets,
        objects: records
            .map(|record| (record.object.name, record.table.names))
            .collect(),
    };
    let mut lines = Vec::new();
    content.sections(&layout.sections, (None, 1), &mut lines);
    // What nobody placed is shown at the end.
    for item in layout::left_out(screen, &layout) {
        content.item(&item, (None, 1), &mut lines);
    }
    let total = i64::try_from(lines.len()).unwrap_or(i64::MAX);
    Ok(Some(Detail {
        columns,
        values,
        sections: vec![Part {
            key: "content".to_owned(),
            names: CONTENT.into(),
            table: Table {
                object: None,
                columns: content_columns(),
                lines: Lines { lines, total },
            },
            opens: false,
            on_request: false,
        }],
        rows: layout.id.map(|id| (LAYOUTS, id)).into_iter().collect(),
    }))
}

fn map(values: Value) -> Given {
    match values {
        Value::Object(values) => values,
        _ => Map::new(),
    }
}

/// To tell what is on a page, from top to bottom, each after what contains it.
struct Content<'a> {
    screen: &'a ScreenType,
    /// All of them.
    screens: &'a [ScreenType],
    widgets: HashMap<String, Widget>,
    /// What people call the records of each type.
    objects: HashMap<&'static str, Names>,
}

/// Key of what it is in, and how deep.
type At<'a> = (Option<&'a str>, usize);

impl Content<'_> {
    fn sections(&self, sections: &[Section], at: At<'_>, lines: &mut Vec<Line>) {
        for section in sections {
            self.section(section, at, lines);
        }
    }

    fn section(&self, section: &Section, at: At<'_>, lines: &mut Vec<Line>) {
        let labels = section.labels.clone();
        lines.push(line(("section", &section.key), labels, at, section));
        let inside = (Some(section.key.as_str()), at.1 + 1);
        for item in &section.content {
            self.item(item, inside, lines);
        }
        for tab in &section.tabs {
            let labels = Some(tab.labels.clone());
            lines.push(line(("tab", &tab.key), labels, inside, tab));
            self.sections(&tab.sections, (Some(&tab.key), inside.1 + 1), lines);
        }
    }

    fn item(&self, item: &Item, at: At<'_>, lines: &mut Vec<Line>) {
        lines.push(match item {
            Item::Section(section) => return self.section(section, at, lines),
            Item::Widget(placed) => {
                let widget = self.widgets.get(&placed.widget);
                let labels = widget.map(|widget| widget.labels.clone());
                line(("widget", &placed.key), labels, at, placed)
            }
            Item::Supplied(block) => {
                let mut supplied = self.screen.supplied.iter();
                let supplied = supplied.find(|one| one.key == block.key);
                let labels = block.labels.clone();
                let labels = labels.or_else(|| Some(supplied?.names.into()));
                line(("supplied", &block.key), labels, at, block)
            }
            Item::List(list) => {
                let names = self.objects.get(list.object.as_str());
                let labels = names.map(|names| (*names).into());
                line(("list", &list.key), labels, at, list)
            }
            Item::Link(link) => {
                let page = layout::screen(self.screens, &link.page);
                let labels = link.labels.clone();
                let labels = labels.or_else(|| Some(page.ok()?.screen.names.into()));
                line(("link", &link.key), labels, at, link)
            }
        });
    }
}

fn line(
    (kind, key): (&str, &str),
    labels: Option<Labels>,
    (within, level): At<'_>,
    settings: &impl Serialize,
) -> Line {
    let mut settings = map(serde_json::to_value(settings).unwrap_or_default());
    // What is told beside, and what has lines of its own.
    for told in ["key", "labels", "content", "sections"] {
        settings.remove(told);
    }
    if kind == "section" {
        settings.remove("tabs");
    }
    Line {
        id: None,
        values: map(json!({
            "name": labels, "key": key, "type": kind, "within": within, "level": level,
            "settings": settings,
        })),
    }
}

fn content_columns() -> Vec<Column> {
    vec![
        Column::new(
            "name",
            Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
            Told::Labels,
        ),
        Column::new(
            "key",
            Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
            Told::Text,
        ),
        Column::new(
            "type",
            Names::new("Type", "Type", "Tipo", "Typ", "Tipo"),
            Told::Choice(&PARTS),
        ),
        Column::new(
            "within",
            Names::new("Dans", "In", "En", "In", "In"),
            Told::Text,
        ),
        Column::new(
            "level",
            Names::new("Niveau", "Level", "Nivel", "Ebene", "Livello"),
            Told::Number,
        ),
        Column::new(
            "settings",
            Names::new(
                "Réglages",
                "Settings",
                "Ajustes",
                "Einstellungen",
                "Impostazioni",
            ),
            Told::Raw,
        ),
    ]
}

static KINDS: [Choice; 2] = [
    Choice {
        key: "widgets",
        names: Names::new("Page", "Page", "Página", "Seite", "Pagina"),
    },
    Choice {
        key: "title",
        names: Names::new(
            "Titre du menu",
            "Menu title",
            "Título del menú",
            "Menütitel",
            "Titolo del menu",
        ),
    },
];

static PARTS: [Choice; 6] = [
    Choice {
        key: "section",
        names: Names::new("Section", "Section", "Sección", "Abschnitt", "Sezione"),
    },
    Choice {
        key: "tab",
        names: Names::new("Onglet", "Tab", "Pestaña", "Registerkarte", "Scheda"),
    },
    Choice {
        key: "widget",
        names: Names::new("Widget", "Widget", "Widget", "Widget", "Widget"),
    },
    Choice {
        key: "supplied",
        names: Names::new(
            "Bloc fourni par le CRM",
            "Block from the CRM",
            "Bloque del CRM",
            "Block vom CRM",
            "Blocco fornito dal CRM",
        ),
    },
    Choice {
        key: "list",
        names: Names::new(
            "Liste de fiches",
            "List of records",
            "Lista de fichas",
            "Liste von Einträgen",
            "Elenco di schede",
        ),
    },
    Choice {
        key: "link",
        names: Names::new(
            "Lien vers une page",
            "Link to a page",
            "Enlace a una página",
            "Link zu einer Seite",
            "Link a una pagina",
        ),
    },
];

const CONTENT: Names = Names::new("Contenu", "Content", "Contenido", "Inhalt", "Contenuto");
const ARRANGED: Names = Names::new(
    "Personnalisée",
    "Customised",
    "Personalizada",
    "Angepasst",
    "Personalizzata",
);
const KIND_NAMES: Names = Names::new("Sorte", "Kind", "Clase", "Art", "Tipo");
const KIND_HELP: Names = Names::new(
    "Un titre range d'autres pages sous lui, dans le menu. Il ne s'ouvre pas.",
    "A title groups other pages under it in the menu. It does not open.",
    "Un título agrupa otras páginas debajo de él en el menú. No se abre.",
    "Ein Titel ordnet andere Seiten im Menü unter sich. Er lässt sich nicht öffnen.",
    "Un titolo raggruppa altre pagine sotto di sé nel menu. Non si apre.",
);
const MENU_NAMES: Names = Names::new(
    "Menu de gauche",
    "Left menu",
    "Menú de la izquierda",
    "Menü links",
    "Menu di sinistra",
);
const IN_MENU_NAMES: Names = Names::new(
    "Y figurer",
    "Shown there",
    "Aparecer en él",
    "Dort anzeigen",
    "Mostrarla",
);
const IN_MENU_COLUMN: Names = Names::new(
    "Dans le menu de gauche",
    "In the left menu",
    "En el menú de la izquierda",
    "Im Menü links",
    "Nel menu di sinistra",
);
const UNDER_NAMES: Names = Names::new(
    "Placée sous",
    "Placed under",
    "Situada bajo",
    "Platziert unter",
    "Posizionata sotto",
);
const UNDER_HELP: Names = Names::new(
    "Une entrée du menu, ou un titre. Un titre se crée depuis « Nouvelle page ».",
    "An entry of the menu, or a title. A title is made from “New page”.",
    "Una entrada del menú o un título. Un título se crea desde «Nueva página».",
    "Ein Menüeintrag oder ein Titel. Ein Titel wird über „Neue Seite“ erstellt.",
    "Una voce del menu o un titolo. Un titolo si crea da «Nuova pagina».",
);
const HOLDS: Names = Names::new(
    "D'autres pages sont placées sous celle-ci : elle reste au premier niveau.",
    "Other pages are placed under this one: it stays on the first level.",
    "Hay otras páginas situadas bajo esta: se queda en el primer nivel.",
    "Andere Seiten stehen unter dieser: Sie bleibt auf der ersten Ebene.",
    "Altre pagine sono posizionate sotto questa: resta al primo livello.",
);
const FOLLOWS_NAMES: Names = Names::new(
    "Placée après",
    "Placed after",
    "Situada después de",
    "Platziert nach",
    "Posizionata dopo",
);
const ROLES_NAMES: Names = Names::new(
    "Qui la voit",
    "Who sees it",
    "Quién la ve",
    "Wer sie sieht",
    "Chi la vede",
);
const ROLES_HELP: Names = Names::new(
    "Chacun n'y voit que les fiches auxquelles il a droit.",
    "People only see the records that they have access to.",
    "Cada uno solo ve las fichas a las que tiene derecho.",
    "Jeder sieht dort nur die Einträge, auf die er Zugriff hat.",
    "Ognuno vede solo le schede a cui ha diritto.",
);
const ADMINISTRATOR: Names = Names::new(
    "Il voit toutes les pages.",
    "They see every page.",
    "Ve todas las páginas.",
    "Er sieht alle Seiten.",
    "Vede tutte le pagine.",
);
const MEMBER: Names = Names::new(
    "Ce rôle ne change jamais.",
    "This role never changes.",
    "Este rol no cambia nunca.",
    "Diese Rolle ändert sich nie.",
    "Questo ruolo non cambia mai.",
);
const NEW_PAGE: Names = Names::new(
    "La page est vide. Seul l'administrateur la voit, et elle n'est pas dans le menu.",
    "The page is empty. Only the administrator sees it, and it is not in the menu.",
    "La página está vacía. Solo el administrador la ve, y no está en el menú.",
    "Die Seite ist leer. Nur der Administrator sieht sie, und sie steht nicht im Menü.",
    "La pagina è vuota. Solo l'amministratore la vede e non è nel menu.",
);
const NEW_IN_MENU: Names = Names::new(
    "La page est vide, et dans le menu. Seul l'administrateur la voit.",
    "The page is empty, and in the menu. Only the administrator sees it.",
    "La página está vacía y en el menú. Solo el administrador la ve.",
    "Die Seite ist leer und steht im Menü. Nur der Administrator sieht sie.",
    "La pagina è vuota e nel menu. Solo l'amministratore la vede.",
);
const NEW_TITLE: Names = Names::new(
    "Le titre est créé. Il se voit une fois qu'une page est placée dessous.",
    "The title is made. It is seen once a page is placed under it.",
    "El título se ha creado. Se ve cuando hay una página situada debajo.",
    "Der Titel ist erstellt. Man sieht ihn, sobald eine Seite darunter steht.",
    "Il titolo è creato. Si vede quando una pagina è posizionata sotto.",
);
/// The same as on the screen: see `web/src/i18n/fr/pages.ts`.
const TITLE_GOES: Names = Names::new(
    "Les pages placées dessous reviennent au premier niveau du menu.",
    "The pages placed under it go back to the first level of the menu.",
    "Las páginas situadas debajo vuelven al primer nivel del menú.",
    "Die Seiten darunter kehren auf die erste Ebene des Menüs zurück.",
    "Le pagine posizionate sotto tornano al primo livello del menu.",
);
/// For one role, then for several.
const LEAVES: [Names; 2] = [
    Names::new(
        "Elle quitte le menu du rôle {roles}.",
        "It leaves the menu of the role {roles}.",
        "Sale del menú del rol {roles}.",
        "Sie verschwindet aus dem Menü der Rolle {roles}.",
        "Lascia il menu del ruolo {roles}.",
    ),
    Names::new(
        "Elle quitte le menu des rôles {roles}.",
        "It leaves the menu of the roles {roles}.",
        "Sale del menú de los roles {roles}.",
        "Sie verschwindet aus dem Menü der Rollen {roles}.",
        "Lascia il menu dei ruoli {roles}.",
    ),
];
const HIDDEN: [Names; 2] = [
    Names::new(
        "Le rôle {roles} ne la verra plus.",
        "The role {roles} will no longer see it.",
        "El rol {roles} ya no la verá.",
        "Die Rolle {roles} sieht sie nicht mehr.",
        "Il ruolo {roles} non la vedrà più.",
    ),
    Names::new(
        "Les rôles {roles} ne la verront plus.",
        "The roles {roles} will no longer see it.",
        "Los roles {roles} ya no la verán.",
        "Die Rollen {roles} sehen sie nicht mehr.",
        "I ruoli {roles} non la vedranno più.",
    ),
];
const WIDGETS_STAY: Names = Names::new(
    "Ses widgets restent dans le module.",
    "Its widgets stay in the module.",
    "Sus widgets quedan en el módulo.",
    "Ihre Widgets bleiben im Modul.",
    "I suoi widget restano nel modulo.",
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_listed_as_people_do() {
        let told = |names: &[&str]| enumeration(names, Language::Fr);
        assert_eq!(told(&["Administrateur"]), "Administrateur");
        assert_eq!(told(&["A", "B"]), "A et B");
        assert_eq!(told(&["A", "B", "C"]), "A, B et C");
    }
}

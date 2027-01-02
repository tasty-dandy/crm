//! A page as someone arranges it: what is on it, what each thing there is called, and what can
//! go there or not. The screen follows the same rules: see
//! `web/src/modules/widgets/arrange/ways.ts` and `editor.ts`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crm_guards::{Catalogue, Link, Via};
use crm_kernel::auth::{self, RoleName};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::parameters::ParameterChoice;
use crm_kernel::records::RecordType;
use crm_kernel::screens::ScreenType;
use crm_kernel::{Context, Error, OWN_PREFIX, Result, TenantTx, conditions};
use crm_schemas::{Field, block_of};

use crate::Reason;
use crate::check;
use crate::component::Component;
use crate::layout;
use crate::model::{
    Arrangement, Item, Layout, PageLink, Placed, RecordList, Size, Step, Steps, Widget,
};
use crate::part_words::*;
use crate::path::MAX_RELATIONS;
use crate::reach;
use crate::sheet::{self, Piece, Sheet};
use crate::store;
use crate::widget_settings::about;

pub const SECTION_CODE: &str = "section";
pub const TAB_CODE: &str = "tab";
pub const LINK_CODE: &str = "link";
/// It is made in the module first.
pub const NEW_CODE: &str = "new_widget";
/// Before what it is.
const LIST_CODE: &str = "list:";
const WIDGET_CODE: &str = "widget:";
const SUPPLIED_CODE: &str = "supplied:";

/// What is on a screen, and what nobody placed in a section at the end: the same as the draft of
/// the screen, see `web/src/modules/widgets/arrange/draft.ts`.
pub fn sheet_of(screen: &ScreenType, layout: &Layout) -> Sheet {
    let mut sheet = Sheet::of(&layout.sections);
    let left = layout::left_out(screen, layout);
    if !left.is_empty() {
        let more = sheet.free_key("more");
        sheet.add(None, Piece::section(more.clone()));
        for item in left {
            if let Item::Supplied(block) = item {
                sheet.add(Some(&more), Piece::Supplied(block));
            }
        }
    }
    sheet
}

/// What things are called on a screen.
pub struct Called {
    pub screen: ScreenType,
    screens: Arc<[ScreenType]>,
    pub widgets: HashMap<String, Widget>,
    /// The records of each type.
    objects: HashMap<&'static str, Names>,
}

impl Called {
    /// Not found when the screen is archived with its module.
    pub async fn on(
        tx: &mut TenantTx,
        screen: &str,
        widgets: HashMap<String, Widget>,
    ) -> Result<Self> {
        let screens = tx.screens().await?;
        let records = tx.records().await?;
        let objects = records.iter();
        Ok(Self {
            screen: layout::screen(&screens, screen)?.clone(),
            objects: objects
                .map(|record| (record.object.name, record.table.names))
                .collect(),
            screens,
            widgets,
        })
    }

    /// None for a section without a name.
    pub fn name(&self, piece: &Piece) -> Option<Labels> {
        match piece {
            Piece::Section(one) => one.labels.clone(),
            Piece::Tab(one) => Some(one.labels.clone()),
            Piece::Widget(placed) => {
                let widget = self.widgets.get(&placed.widget)?;
                Some(widget.labels.clone())
            }
            Piece::Supplied(block) => {
                let mut supplied = self.screen.supplied.iter();
                let supplied = supplied.find(|one| one.key == block.key);
                let labels = block.labels.clone();
                labels.or_else(|| Some(supplied?.names.into()))
            }
            Piece::List(list) => {
                let names = self.objects.get(list.object.as_str());
                names.map(|names| (*names).into())
            }
            Piece::Link(link) => {
                let labels = link.labels.clone();
                labels.or_else(|| self.page(&link.page))
            }
        }
    }

    /// Those of these pages that are still there.
    pub fn pages_named<'a>(
        &self,
        keys: impl IntoIterator<Item = &'a str>,
    ) -> Vec<(&'static str, Labels)> {
        let all = keys.into_iter();
        all.filter_map(|key| {
            let page = layout::screen(&self.screens, key).ok()?;
            Some((page.screen.key, page.screen.names.into()))
        })
        .collect()
    }

    fn page(&self, screen: &str) -> Option<Labels> {
        let page = layout::screen(&self.screens, screen).ok()?;
        Some(page.screen.names.into())
    }

    /// What people can tell it by, whatever it is.
    pub fn told(&self, piece: &Piece) -> Labels {
        let named = self.name(piece);
        named.unwrap_or_else(|| match piece {
            Piece::Section(_) => SECTION.into(),
            _ => Labels::in_every_language(piece.key()),
        })
    }
}

/// From a type of record to another, one relation after the other.
struct Node {
    from: &'static str,
    path: Vec<&'static str>,
    object: &'static str,
    many: bool,
}

/// How a widget can go on the page.
pub struct Way {
    from: String,
    path: Vec<String>,
}

impl Way {
    pub fn code(&self) -> String {
        let all = [&self.from].into_iter().chain(&self.path);
        all.map(String::as_str).collect::<Vec<_>>().join("/")
    }

    pub fn read(code: &str) -> Self {
        let mut all = code.split('/').map(str::to_owned);
        Self {
            from: all.next().unwrap_or_default(),
            path: all.collect(),
        }
    }
}

pub struct Board<'a> {
    pub called: Called,
    pub version: Option<String>,
    pub sheet: Sheet,
    /// Keys of what the modules supply and people took off the page.
    pub removed: Vec<String>,
    pub languages: Vec<Language>,
    /// Those on the record of the page, if it has one.
    pub guards: Vec<(String, Labels)>,
    /// Besides the administrators, who see everything.
    pub roles: Vec<RoleName>,
    /// Of the tenant, by target.
    properties: HashMap<String, Vec<Field>>,
    components: &'a [Component],
    catalogue: Catalogue,
    modules: HashMap<String, Labels>,
    /// Module of the tenant that the page comes with: it only shows what this one needs.
    home: Option<&'static str>,
    needs: Vec<String>,
    /// The widgets whose form does not go with their object.
    unsuited: HashSet<String>,
    /// Why nobody makes a widget in the module now.
    lock: Option<Error>,
    ctx: Context,
    nodes: Vec<Node>,
}

impl<'a> Board<'a> {
    pub async fn load(
        tx: &mut TenantTx,
        components: &'a [Component],
        screen: &str,
    ) -> Result<Self> {
        let widgets = store::all(tx).await?;
        let mut unsuited = HashSet::new();
        for widget in &widgets {
            let (object, form) = (&widget.object, &widget.component);
            if block_of(form) != block_of(object) && !reach::allows(tx, object, form, None).await? {
                unsuited.insert(widget.key.clone());
            }
        }
        let catalogue = Catalogue::load(tx).await?;
        let widgets = widgets.into_iter().map(|one| (one.key.clone(), one));
        let called = Called::on(tx, screen, widgets.collect()).await?;
        let layout = layout::get(tx, &called.screen).await?;
        let home = layout::module_of(&called.screen);
        let blocks = tx.blocks().into_iter();
        let mut modules: HashMap<String, Labels> = blocks
            .map(|block| (block.key.to_owned(), block.names.into()))
            .collect();
        modules.extend(crm_schemas::module_names(tx).await?);
        let mut roles = auth::role_names(tx).await?;
        roles.retain(|one| !one.is_admin);
        let mut board = Self {
            sheet: sheet_of(&called.screen, &layout),
            version: layout.version,
            removed: layout.removed,
            languages: culture::languages(tx).await?,
            roles,
            guards: match called.screen.screen.object {
                Some(object) => conditions::about(tx, object).await?,
                None => Vec::new(),
            },
            properties: crm_schemas::fields_by_target(tx).await?,
            components,
            catalogue,
            modules,
            home,
            needs: match home {
                Some(home) => crm_schemas::needs_of(tx, home).await?,
                None => Vec::new(),
            },
            unsuited,
            lock: crm_schemas::lock_of(tx, module_for(&called.screen)).await?,
            ctx: tx.context().clone(),
            nodes: Vec::new(),
            called,
        };
        board.nodes = board.reached();
        Ok(board)
    }

    pub const fn screen(&self) -> &ScreenType {
        &self.called.screen
    }

    /// The language that names are sorted in.
    fn language(&self) -> Language {
        self.languages.first().copied().unwrap_or(Language::En)
    }

    fn sorted(&self, name: &Labels) -> String {
        name.get(self.language()).unwrap_or_default().to_lowercase()
    }

    fn record(&self, object: &str) -> Option<&RecordType> {
        let record = self.catalogue.record(object).ok()?;
        self.ctx.allows(crm_guards::read(record)).then_some(record)
    }

    fn needs(&self, module: &str) -> bool {
        let is = |home| home == module || self.needs.iter().any(|one| one == module);
        self.home.is_none_or(is)
    }

    /// Everything that can be reached, the shortest ways first.
    fn reached(&self) -> Vec<Node> {
        let roots: Vec<&RecordType> = match self.screen().screen.object {
            Some(object) => self.record(object).into_iter().collect(),
            None => {
                let mut all: Vec<_> = (self.catalogue.records().iter())
                    .filter(|one| self.record(one.object.name).is_some())
                    .filter(|one| self.needs(block_of(one.object.name)))
                    .collect();
                all.sort_by_key(|one| self.sorted(&one.table.names.into()));
                all
            }
        };
        let many = self.screen().screen.object.is_none();
        let mut all: Vec<Node> = roots
            .into_iter()
            .map(|one| Node {
                from: one.object.name,
                path: Vec::new(),
                object: one.object.name,
                many,
            })
            .collect();
        let mut at = 0;
        while let Some(node) = all.get(at) {
            at += 1;
            if node.path.len() == MAX_RELATIONS {
                continue;
            }
            let ways = self.catalogue.ways(node.object);
            let next: Vec<Node> = ways
                .filter(|way| !way.archived)
                .filter_map(|way| {
                    let Via::Records { object, .. } = way.via else {
                        return None;
                    };
                    let is_there = self.record(object).is_some() && self.needs(block_of(object));
                    is_there.then(|| Node {
                        from: node.from,
                        path: node.path.iter().copied().chain([way.key]).collect(),
                        object,
                        many: node.many || way.many,
                    })
                })
                .collect();
            all.extend(next);
        }
        all
    }

    fn component(&self, widget: &Widget) -> Option<&Component> {
        check::find(self.components, &widget.component).ok()
    }

    /// The same as `formInReach` on the screen.
    fn suits(&self, widget: &Widget) -> bool {
        let form = self.component(widget).and_then(|one| one.form.as_ref());
        let of_program = !widget.object.starts_with(OWN_PREFIX);
        let needed = form.is_none_or(|form| !of_program || self.needs(&form.module));
        needed && !self.unsuited.contains(&widget.key)
    }

    /// The ways from the record of the page to those of a widget, the best first.
    pub fn ways_to(&self, widget: &Widget) -> Vec<Way> {
        let Some(component) = self.component(widget) else {
            return Vec::new();
        };
        if !self.needs(block_of(&widget.object)) || !self.suits(widget) {
            return Vec::new();
        }
        let one = check::needs_one(component, &widget.definition);
        let suited = |node: &&Node| node.object == widget.object && !(one && node.many);
        let mut ways: Vec<&Node> = self.nodes.iter().filter(suited).collect();
        if !one {
            ways.sort_by_key(|node| !node.many);
        }
        let way = |node: &Node| Way {
            from: node.from.to_owned(),
            path: node.path.iter().map(|&key| key.to_owned()).collect(),
        };
        ways.into_iter().map(way).collect()
    }

    fn module_name(&self, key: &str) -> Labels {
        let known = self.modules.get(key).cloned();
        known.unwrap_or_else(|| Labels::in_every_language(key))
    }

    /// What keeps a widget away from the page, and what to do about it. None when it can go
    /// there.
    fn refusal(&self, widget: &Widget) -> Option<Error> {
        if !self.ways_to(widget).is_empty() {
            return None;
        }
        let away = |sentence: Names, module: &str| {
            let home = self.home.map(|key| self.module_name(key));
            let told = about(sentence, "{module}", &self.module_name(module));
            with(&told, "{home}", &home.unwrap_or_default())
        };
        let module = block_of(&widget.object);
        let form = self.component(widget).and_then(|one| one.form.as_ref());
        let otherwise = match (self.record(&widget.object), form) {
            (None, _) => HIDDEN.into(),
            (Some(_), _) if !self.needs(module) => away(OBJECT_AWAY, module),
            (Some(_), Some(form)) if !self.suits(widget) && self.home.is_some() => {
                away(FORM_AWAY, &form.module)
            }
            (Some(record), _) => {
                let mut nodes = self.nodes.iter();
                if !nodes.any(|node| node.object == widget.object) {
                    about(APART, "{object}", &record.table.names.into())
                } else if self.screen().page.is_some() {
                    SINGLE_ON_PAGE.into()
                } else {
                    SINGLE.into()
                }
            }
        };
        Some(Error::invalid(Reason::WidgetKeptAway { otherwise }))
    }

    /// « Compte › Contacts ». The keys when something on the way is gone.
    pub fn way_name(&self, way: &Way) -> Labels {
        let Ok(start) = self.catalogue.record(&way.from) else {
            return Labels::in_every_language(&way.code());
        };
        let mut names = vec![match self.screen().screen.object {
            Some(_) => start.object.names.into(),
            None => start.table.names.into(),
        }];
        let mut object = start.object.name;
        for key in &way.path {
            let next = self.catalogue.way(object, key).ok().and_then(|link| {
                let Via::Records { object, .. } = link.via else {
                    return None;
                };
                Some((object, link, self.catalogue.record(object).ok()?))
            });
            let Some((to, link, record)) = next else {
                return Labels::in_every_language(&way.code());
            };
            names.push(relation_name(link, record));
            object = to;
        }
        Labels::in_each(|language| {
            let all = names.iter();
            let all = all.map(|one| one.get(language).unwrap_or_default());
            all.collect::<Vec<_>>().join(" › ")
        })
    }

    pub fn way_of(&self, placed: &Placed) -> Way {
        let from = self.screen().screen.object;
        Way {
            from: from
                .or(placed.from.as_deref())
                .unwrap_or_default()
                .to_owned(),
            path: placed.path.clone(),
        }
    }

    /// The pages that a link can lead to.
    pub fn pages(&self) -> Vec<(&'static str, Labels)> {
        let here = self.screen().screen.key;
        let all = self.called.screens.iter();
        let all = all.filter(|one| {
            let module = one.page.map(|page| page.module);
            one.screen.key != here && module.is_some_and(|module| self.needs(module))
        });
        let mut all: Vec<(&str, Labels)> = all
            .map(|one| (one.screen.key, one.screen.names.into()))
            .collect();
        all.sort_by_key(|(_, names)| self.sorted(names));
        all
    }

    /// The properties that something shows, of which some can be chosen: what a module supplies,
    /// or a list. Archived ones are only there for what has them already.
    pub fn shown_by(&self, piece: &Piece) -> Option<Vec<(String, Labels, bool)>> {
        let of = |target: Option<&str>| {
            let fields = target.and_then(|target| self.properties.get(target));
            let fields = fields.into_iter().flatten();
            fields.map(|one| {
                let is_there = one.archived_at.is_none();
                (one.key.clone(), one.labels.clone(), is_there)
            })
        };
        match piece {
            Piece::Supplied(block) => {
                let target = check::fields_of(self.screen(), &block.key)?;
                Some(of(Some(target)).collect())
            }
            Piece::List(list) => {
                let record = self.catalogue.record(&list.object).ok();
                let target = record.and_then(|one| Some(one.object.properties.as_ref()?.target));
                let names = [crm_kernel::IN_CHARGE.names, CREATED, UPDATED];
                let others = check::LISTED.into_iter().zip(names);
                let others = others.map(|(key, names)| (key.to_owned(), names.into(), true));
                let known = self.catalogue.known_of(&list.object).iter();
                let measured = known.filter(|one| one.is_measure());
                let measured = measured.map(|one| (one.key.clone(), one.labels.clone(), true));
                Some(of(target).chain(others).chain(measured).collect())
            }
            _ => None,
        }
    }

    pub fn pieces(&self) -> impl Iterator<Item = &Piece> {
        let all = self.sheet.in_order().into_iter();
        all.map(|(one, _)| &one.piece)
    }

    /// What can be added and shows some properties.
    pub fn can_choose(&self) -> Vec<Piece> {
        let (offered, _) = self.offers();
        let codes = offered.iter().map(|one| one.value.as_str());
        let codes = codes.filter(|code| !code.starts_with(WIDGET_CODE));
        codes
            .filter_map(|code| self.new_piece(&self.sheet, code, None).ok())
            .collect()
    }

    /// Of what is on the page, as `what` names it.
    pub fn code(piece: &Piece) -> String {
        match piece {
            Piece::Section(_) => SECTION_CODE.to_owned(),
            Piece::Tab(_) => TAB_CODE.to_owned(),
            Piece::Link(_) => LINK_CODE.to_owned(),
            Piece::Widget(one) => format!("{WIDGET_CODE}{}", one.widget),
            Piece::Supplied(one) => format!("{SUPPLIED_CODE}{}", one.key),
            Piece::List(one) => format!("{LIST_CODE}{}", one.object),
        }
    }

    /// What the « + » of a section or of a tab has, and then what cannot go there.
    pub fn offers_in(&self, around: &Piece) -> Vec<ParameterChoice> {
        let in_tabs = |one: &crate::model::Section| one.arrangement == Arrangement::Tabs;
        match around {
            Piece::Section(one) if in_tabs(one) => {
                return vec![ParameterChoice::new(TAB_CODE, TAB)];
            }
            Piece::Section(_) | Piece::Tab(_) => {}
            _ => return Vec::new(),
        }
        let new = Piece::section(self.sheet.free_key(SECTION_CODE));
        let too_deep = self.sheet.check_place(&new, Some(around.key())).err();
        let mut all = vec![ParameterChoice::new(SECTION_CODE, SECTION).off(too_deep.as_ref())];
        if matches!(around, Piece::Section(_)) {
            let (offered, refused) = self.offers();
            all.extend(offered);
            let new = ParameterChoice::new(NEW_CODE, NEW_WIDGET).help(NEW_WIDGET_HELP);
            all.push(new.off(self.lock.as_ref()));
            all.extend(self.link_offer());
            all.extend(refused);
        }
        all
    }

    /// The same for the whole page, where anything can be told. A new widget has to be made
    /// first.
    pub fn offers_on_page(&self) -> Vec<ParameterChoice> {
        let (offered, refused) = self.offers();
        let mut all = vec![
            ParameterChoice::new(SECTION_CODE, SECTION),
            ParameterChoice::new(TAB_CODE, TAB),
        ];
        all.extend(offered);
        all.extend(self.link_offer());
        all.extend(refused);
        all
    }

    fn link_offer(&self) -> Option<ParameterChoice> {
        let has_pages = !self.pages().is_empty();
        has_pages.then(|| ParameterChoice::new(LINK_CODE, LINK_TO))
    }

    /// The lists and the widgets module by module, then what people took off. Then the widgets
    /// that cannot go there.
    fn offers(&self) -> (Vec<ParameterChoice>, Vec<ParameterChoice>) {
        // By the name of the module, lists first, then by name.
        let mut offered = Vec::new();
        let mut refused = Vec::new();
        let records = self.catalogue.records().iter();
        let listed = records.filter(|one| {
            let object = one.object.name;
            let is_own = object.starts_with(OWN_PREFIX);
            self.screen().page.is_some()
                && is_own
                && self.needs(block_of(object))
                && self.record(object).is_some()
        });
        for record in listed {
            let module = self.module_name(block_of(record.object.name));
            let names = Labels::from(record.table.names);
            let choice = ParameterChoice::new(
                format!("{LIST_CODE}{}", record.object.name),
                about(LIST_OF, "{name}", &names),
            );
            let choice = choice.group(module.clone()).help(LIST_DETAIL);
            offered.push(((self.sorted(&module), 0, self.sorted(&names)), choice));
        }
        for widget in self.called.widgets.values() {
            let module = self.module_name(block_of(&widget.object));
            let code = format!("{WIDGET_CODE}{}", widget.key);
            let choice = ParameterChoice::new(code, widget.labels.clone()).group(module.clone());
            let choice = match self.component(widget) {
                Some(component) => choice.help(component.names.clone()),
                None => choice,
            };
            let place = (self.sorted(&module), 1, self.sorted(&widget.labels));
            match self.refusal(widget) {
                None => offered.push((place, choice)),
                Some(error) => refused.push((place, choice.off(Some(&error)))),
            }
        }
        let in_order = |mut all: Vec<((String, u8, String), ParameterChoice)>| {
            all.sort_by(|(one, a), (other, b)| (one, &a.value).cmp(&(other, &b.value)));
            all.into_iter().map(|(_, choice)| choice)
        };
        let supplied = self.screen().supplied.iter();
        let supplied = supplied.filter(|one| self.sheet.find(one.key).is_none());
        let supplied = supplied.map(|one| {
            let code = format!("{SUPPLIED_CODE}{}", one.key);
            ParameterChoice::new(code, one.names).group(SUPPLIED)
        });
        let offered = in_order(offered).chain(supplied).collect();
        (offered, in_order(refused).collect())
    }

    /// What is added as `what` says it, as the « + » of the screen does. `key`: the one that it
    /// is given, if it is. `sheet`: what is there by now.
    pub fn new_piece(&self, sheet: &Sheet, what: &str, key: Option<&str>) -> Result<Piece> {
        let free = |base: &str| key.map_or_else(|| sheet.free_key(base), str::to_owned);
        let refused = |reason: Reason| Err(Error::invalid(reason).on("what"));
        match what {
            SECTION_CODE => return Ok(Piece::section(free(SECTION_CODE))),
            TAB_CODE => return Ok(Piece::tab(free(TAB_CODE), Labels::default())),
            LINK_CODE => {
                return Ok(Piece::Link(PageLink {
                    key: free(LINK_CODE),
                    page: String::new(),
                    labels: None,
                }));
            }
            _ => {}
        }
        if let Some(block) = what.strip_prefix(SUPPLIED_CODE) {
            let mut supplied = self.screen().supplied.iter();
            let known = supplied.any(|one| one.key == block);
            // It has no other key than its own.
            let wrong = key.filter(|key| *key != block);
            if !known || wrong.is_some() {
                let key = wrong.unwrap_or(block).to_owned();
                return Err(Error::invalid(Reason::UnknownSupplied { key }).on("key"));
            }
            if sheet.find(block).is_some() {
                let key = block.to_owned();
                return refused(Reason::ElementTwice { key });
            }
            return Ok(sheet::supplied(block));
        }
        if let Some(object) = what.strip_prefix(LIST_CODE) {
            return Ok(Piece::List(RecordList {
                key: free("list"),
                object: object.to_owned(),
                columns: None,
            }));
        }
        let widget = what.strip_prefix(WIDGET_CODE).unwrap_or(what);
        let Some(widget) = self.called.widgets.get(widget) else {
            let key = widget.to_owned();
            return refused(Reason::UnknownWidget { key });
        };
        if let Some(error) = self.refusal(widget) {
            return Err(error.on("what"));
        }
        let mut placed = Placed {
            key: free("widget"),
            widget: widget.key.clone(),
            from: None,
            path: Vec::new(),
            size: match widget.component.as_str() {
                "number" => Size::Small,
                _ => Size::Medium,
            },
            guard: None,
            hide_when_empty: false,
            awaited: widget.definition.button.is_some(),
            roles: Vec::new(),
            add_guard: None,
            add_otherwise: None,
            tabs: std::collections::BTreeMap::default(),
        };
        if let Some(way) = self.ways_to(widget).into_iter().next() {
            self.follow(&mut placed, way);
        }
        Ok(Piece::Widget(placed))
    }

    /// `from` is only said on a page without a record.
    pub fn follow(&self, placed: &mut Placed, way: Way) {
        placed.from = self.screen().screen.object.is_none().then_some(way.from);
        placed.path = way.path;
    }

    /// Key of the module where a new widget is made.
    pub fn module(&self) -> &'static str {
        module_for(self.screen())
    }

    /// The steps of a widget, which can each open a tab of the page.
    pub fn steps(&self, widget: &str) -> &[Step] {
        let widget = self.called.widgets.get(widget);
        match widget.and_then(|one| one.definition.steps.as_ref()) {
            Some(Steps::Guards { steps, .. }) => steps,
            _ => &[],
        }
    }

    /// Whether the section around lets each thing have its size.
    pub fn has_sizes(around: Option<&Piece>) -> bool {
        let left = |one: &crate::model::Section| one.arrangement == Arrangement::Left;
        matches!(around, Some(Piece::Section(one)) if left(one))
    }
}

fn module_for(screen: &ScreenType) -> &'static str {
    let object = screen.screen.object.map(block_of);
    let home = layout::module_of(screen);
    home.or(object).unwrap_or(crm_schemas::BASE)
}

/// The same sentence, with a name in place of its hole.
fn with(sentence: &Labels, hole: &str, name: &Labels) -> Labels {
    Labels::in_each(|language| {
        let name = name.get(language).unwrap_or_default();
        let sentence = sentence.get(language).unwrap_or_default();
        sentence.replace(hole, name)
    })
}

/// « Responsable · Utilisateur »: a relation with a name of its own also tells what it leads to.
fn relation_name(link: &Link, to: &RecordType) -> Labels {
    let (one, several) = (Labels::from(to.object.names), Labels::from(to.table.names));
    Labels::in_each(|language| {
        let of = |labels: &Labels| labels.get(language).unwrap_or_default().trim().to_owned();
        let own = match of(&link.labels) {
            own if own.is_empty() => {
                let mut all = link.labels.iter();
                all.next()
                    .map(|(_, name)| name.to_owned())
                    .unwrap_or_default()
            }
            own => own,
        };
        let same = |name: &str| name.to_lowercase() == own.to_lowercase();
        match same(&of(&one)) || same(&of(&several)) {
            true => own,
            false => format!("{own} · {}", of(&one)),
        }
    })
}

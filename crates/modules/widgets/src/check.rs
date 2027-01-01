//! Checks that widgets and layouts mean something, and tells what does not.

use std::collections::{HashMap, HashSet};

use crm_guards::{Catalogue, Kind};
use crm_kernel::culture::{Labels, Language};
use crm_kernel::screens::ScreenType;
use crm_kernel::{Error, OWN_PREFIX, Reason as Common, Result};
use crm_schemas::{Field, is_key};

use crate::Reason;
use crate::component::{Accepted, Component, Reading};
use crate::model::{
    Arrangement, Calculation, Definition, Item, PageLink, Placed, Plug, RecordList, Section, Sort,
    Steps, Widget,
};
use crate::offer::{self, Offer};
use crate::path::Path;

pub const MAX_LEVELS: usize = 4;
/// Sections, tabs and widgets of a screen.
const MAX_ELEMENTS: usize = 200;
pub const MAX_RECORDS: u32 = 50;
/// What a list can tell of any record, besides its name and its properties. The key
/// of a property has no dot.
pub const LISTED: [&str; 3] = [
    "record.assigned_user_id",
    "record.created_at",
    "record.updated_at",
];
const MIN_STEPS: usize = 2;
const MAX_STEPS: usize = 10;

pub fn find<'a>(components: &'a [Component], key: &str) -> Result<&'a Component> {
    let mut components = components.iter();
    let found = components.find(|component| component.key == key);
    found.ok_or_else(|| {
        let key = key.to_owned();
        Error::invalid(Reason::UnknownComponent { key }).on("component")
    })
}

/// What a widget of this type of record shows, except its guards. Cleans it up.
pub fn definition(
    component: &Component,
    object: &str,
    offers: &[Offer],
    definition: &mut Definition,
    language: Language,
) -> Result<()> {
    let refuse = |field: &str, reason: Reason| {
        let path = format!("definition.{field}");
        Err(Error::invalid(reason).on(path))
    };
    for key in definition.places.keys() {
        if !component.places.iter().any(|place| place.key == *key) {
            let key = key.clone();
            return refuse(&format!("places.{key}"), Reason::UnknownPlace { key });
        }
    }
    definition.places.retain(|_, plugs| !plugs.is_empty());
    for place in &component.places {
        let path = format!("places.{}", place.key);
        let plugs = definition.places.get_mut(&place.key);
        let plugs = plugs.map_or(&mut [][..], |plugs| plugs.as_mut_slice());
        if plugs.len() < place.least {
            return refuse(&path, Reason::PlaceEmpty);
        }
        if plugs.len() > place.most {
            return refuse(&path, Reason::TooManyInPlace { max: place.most });
        }
        for (i, plug) in plugs.iter_mut().enumerate() {
            let path = format!("definition.{path}[{i}]");
            plugged(place.accepts, offers, plug, language).map_err(|error| error.within(&path))?;
        }
    }
    let ordered = component.reading == Reading::Many;
    if let Some(Sort { information, .. }) = &definition.sort {
        if !ordered {
            return refuse("sort", Reason::UnsuitedSetting);
        }
        let path = "definition.sort.information";
        let offer = offer::find(offers, information);
        if !sortable(offer.map_err(|reason| Error::invalid(reason).on(path))?) {
            return Err(Error::invalid(Reason::UnsuitedOrder).on(path));
        }
    }
    if let Some(limit) = definition.limit {
        if !ordered {
            return refuse("limit", Reason::UnsuitedSetting);
        }
        if !(1..=MAX_RECORDS).contains(&limit) {
            let (min, max) = (1, i64::from(MAX_RECORDS));
            return Err(Error::invalid(Common::OutOfRange { min, max }).on("definition.limit"));
        }
    }
    if definition.opens && !component.opens {
        return refuse("opens", Reason::UnsuitedSetting);
    }
    if let Some(adds) = &mut definition.adds {
        // Only the page that makes those of the tenant knows what they are linked to.
        if !ordered || crm_schemas::module_of(object).is_none() {
            return refuse("adds", Reason::UnsuitedSetting);
        }
        let labels = std::mem::take(&mut adds.labels).validated("labels", language);
        adds.labels = labels.map_err(|error| error.within("definition.adds"))?;
    }
    if component.reading == Reading::Button {
        if definition.guard.is_some() {
            return refuse("guard", Reason::UnsuitedSetting);
        }
        if definition.button.is_none() {
            return refuse("button", Reason::ButtonNeeded);
        }
    } else if definition.button.is_some() {
        return refuse("button", Reason::UnsuitedSetting);
    }
    match (&mut definition.steps, component.reading) {
        (None, Reading::Steps) => refuse("steps", Reason::StepsNeeded),
        (None, _) => Ok(()),
        (Some(steps), Reading::Steps) => check_steps(offers, steps, language),
        (Some(_), _) => refuse("steps", Reason::UnsuitedSetting),
    }
}

/// Texts, numbers and dates have an order that people expect.
pub fn sortable(offer: &Offer) -> bool {
    !offer.several() && matches!(offer.kind, Kind::Text | Kind::Number | Kind::Date)
}

/// Whether something goes in a place that accepts these.
pub fn plugged(
    accepts: &[Accepted],
    offers: &[Offer],
    plug: &mut Plug,
    language: Language,
) -> Result<()> {
    match plug {
        Plug::Information { key } => {
            let offer = offer::find(offers, key).map_err(|r| Error::invalid(r).on("key"))?;
            if !accepts.contains(&Accepted::Information(offer.kind)) {
                return Err(Error::invalid(Reason::UnsuitedInformation).on("key"));
            }
        }
        Plug::Calculation { calculation, of } => {
            if !accepts.contains(&Accepted::Calculation) {
                return Err(Error::invalid(Reason::UnsuitedInformation).on("calculation"));
            }
            let number = match of {
                Some(key) => {
                    let offer = offer::find(offers, key).map_err(|r| Error::invalid(r).on("of"))?;
                    offer.kind == Kind::Number && !offer.several()
                }
                None => false,
            };
            let suited = match calculation {
                Calculation::Count => of.is_none(),
                Calculation::Sum | Calculation::Average => number,
            };
            if !suited {
                return Err(Error::invalid(Reason::UnsuitedCalculation).on("of"));
            }
        }
        Plug::Text { labels } => {
            if !accepts.contains(&Accepted::Text) {
                return Err(Error::invalid(Reason::UnsuitedInformation).on("labels"));
            }
            *labels = std::mem::take(labels).validated("labels", language)?;
        }
    }
    Ok(())
}

fn check_steps(offers: &[Offer], steps: &mut Steps, language: Language) -> Result<()> {
    match steps {
        Steps::Choice { information } => {
            let path = "definition.steps.information";
            let offer = offer::find(offers, information);
            let offer = offer.map_err(|reason| Error::invalid(reason).on(path))?;
            // The values of a tree are not one after the other.
            if offer.several() || !matches!(offer.kind, Kind::Choice | Kind::List) {
                return Err(Error::invalid(Reason::UnsuitedInformation).on(path));
            }
            Ok(())
        }
        Steps::Guards { steps, .. } => {
            let path = "definition.steps.steps";
            if !(MIN_STEPS..=MAX_STEPS).contains(&steps.len()) {
                let (min, max) = (MIN_STEPS, MAX_STEPS);
                return Err(Error::invalid(Reason::StepCount { min, max }).on(path));
            }
            let mut keys = HashSet::new();
            for (i, step) in steps.iter_mut().enumerate() {
                let path = format!("{path}[{i}]");
                key(&step.key, &mut keys).map_err(|error| error.within(&path))?;
                let labels = std::mem::take(&mut step.labels).validated("labels", language);
                step.labels = labels.map_err(|error| error.within(&path))?;
            }
            Ok(())
        }
    }
}

/// The key of an element, that no other has.
fn key(key: &str, known: &mut HashSet<String>) -> Result<()> {
    if !is_key(key) {
        return Err(Error::invalid(Reason::ElementKeyFormat).on("key"));
    }
    if !known.insert(key.to_owned()) {
        let key = key.to_owned();
        return Err(Error::invalid(Reason::ElementTwice { key }).on("key"));
    }
    Ok(())
}

/// Where the path of a placed widget starts from. `central`: type of the record that
/// the screen shows.
pub fn start<'a>(central: Option<&'a str>, placed: &'a Placed) -> Result<&'a str> {
    match (central, &placed.from) {
        (Some(object), None) => Ok(object),
        (Some(object), Some(from)) if from == object => Ok(object),
        (Some(_), Some(_)) => Err(Error::invalid(Reason::PathNotFromCentral).on("from")),
        (None, Some(from)) => Ok(from),
        (None, None) => Err(Error::invalid(Reason::PathStartNeeded).on("from")),
    }
}

/// The path of a widget on a screen, if they go together.
pub fn path<'a>(
    catalogue: &'a Catalogue,
    components: &[Component],
    central: Option<&str>,
    placed: &Placed,
    widget: &Widget,
) -> Result<Path<'a>> {
    let from = start(central, placed)?;
    let path = Path::new(catalogue, from, &placed.path).map_err(|error| error.on("path"))?;
    if path.object != widget.object {
        return Err(Error::invalid(Reason::PathLeadsElsewhere).on("path"));
    }
    // Without any record to start from, there are several everywhere.
    let several = path.is_many() || central.is_none();
    if several && needs_one(find(components, &widget.component)?, &widget.definition) {
        return Err(Error::invalid(Reason::SingleRecordNeeded).on("path"));
    }
    Ok(path)
}

/// Whether what it shows only means something for a single record.
fn needs_one(component: &Component, definition: &Definition) -> bool {
    let of_record = |plug: &Plug| matches!(plug, Plug::Information { .. });
    match component.reading {
        Reading::Steps | Reading::Button => true,
        Reading::One => definition.places.values().flatten().any(of_record),
        Reading::Many | Reading::Groups => false,
    }
}

/// Checks the sections of a screen, except the guards that they name.
pub struct Layout<'a> {
    pub catalogue: &'a Catalogue,
    pub components: &'a [Component],
    pub screen: &'a ScreenType,
    /// By key.
    pub widgets: &'a HashMap<String, Widget>,
    /// Keys of the screens of the pages that the tenant made.
    pub pages: &'a HashSet<&'a str>,
    /// Those of the tenant, by target, archived ones included.
    pub properties: &'a HashMap<String, Vec<Field>>,
    pub language: Language,
}

/// What was met on the way.
#[derive(Default)]
struct Seen {
    keys: HashSet<String>,
    supplied: HashSet<String>,
    /// The sections around.
    around: Vec<String>,
    /// Those that a click on a step opens, and where it is told.
    opened: Vec<(String, String)>,
    tabs: HashSet<String>,
}

impl Seen {
    fn count(&self) -> Result<()> {
        if self.keys.len() + self.supplied.len() > MAX_ELEMENTS {
            let max = MAX_ELEMENTS;
            return Err(Error::invalid(Reason::TooManyElements { max }).on("sections"));
        }
        Ok(())
    }
}

impl Layout<'_> {
    pub fn check(&self, sections: &mut [Section]) -> Result<()> {
        let mut seen = Seen::default();
        self.sections(sections, "sections", 1, &mut seen)?;
        for (path, key) in seen.opened {
            if !seen.tabs.contains(&key) {
                return Err(Error::invalid(Reason::UnknownTab { key }).on(path));
            }
        }
        Ok(())
    }

    /// `level` is that of these sections.
    fn sections(
        &self,
        sections: &mut [Section],
        path: &str,
        level: usize,
        seen: &mut Seen,
    ) -> Result<()> {
        for (i, section) in sections.iter_mut().enumerate() {
            self.section(section, &format!("{path}[{i}]"), level, seen)?;
        }
        Ok(())
    }

    fn section(
        &self,
        section: &mut Section,
        path: &str,
        level: usize,
        seen: &mut Seen,
    ) -> Result<()> {
        if seen.around.contains(&section.key) {
            let key = section.key.clone();
            return Err(Error::invalid(Reason::SectionInsideItself { key }).on(path));
        }
        if level > MAX_LEVELS {
            let max = MAX_LEVELS;
            return Err(Error::invalid(Reason::TooManySectionLevels { max }).on(path));
        }
        key(&section.key, &mut seen.keys).map_err(|error| error.within(path))?;
        seen.count()?;
        // Without any name, nothing is shown.
        let named = |labels: &Labels| labels.iter().any(|(_, name)| !name.trim().is_empty());
        if let Some(labels) = section.labels.take().filter(named) {
            let labels = labels.validated("labels", self.language);
            section.labels = Some(labels.map_err(|error| error.within(path))?);
        }
        let unused = match section.arrangement {
            Arrangement::Tabs => section.content.is_empty(),
            Arrangement::Left | Arrangement::Top => section.tabs.is_empty(),
        };
        if !unused {
            return Err(Error::invalid(Reason::TabsOrContent).on(path));
        }
        seen.around.push(section.key.clone());
        for (i, item) in section.content.iter_mut().enumerate() {
            let path = format!("{path}.content[{i}]");
            match item {
                Item::Section(section) => self.section(section, &path, level + 1, seen)?,
                Item::Widget(placed) => self.placed(placed, &path, seen)?,
                Item::Supplied { key, .. } => self.supplied(key, &path, seen)?,
                Item::Link(link) => self.link(link, &path, seen)?,
                Item::List(list) => self.list(list, &path, seen)?,
            }
        }
        for (i, tab) in section.tabs.iter_mut().enumerate() {
            let path = format!("{path}.tabs[{i}]");
            key(&tab.key, &mut seen.keys).map_err(|error| error.within(&path))?;
            seen.tabs.insert(tab.key.clone());
            let labels = std::mem::take(&mut tab.labels).validated("labels", self.language);
            tab.labels = labels.map_err(|error| error.within(&path))?;
            self.guard(tab.guard.is_some(), &path)?;
            // A tab is not a level.
            let sections = format!("{path}.sections");
            self.sections(&mut tab.sections, &sections, level + 1, seen)?;
        }
        seen.around.pop();
        Ok(())
    }

    fn placed(&self, placed: &Placed, path: &str, seen: &mut Seen) -> Result<()> {
        key(&placed.key, &mut seen.keys).map_err(|error| error.within(path))?;
        seen.count()?;
        let Some(widget) = self.widgets.get(&placed.widget) else {
            let key = placed.widget.clone();
            return Err(Error::invalid(Reason::UnknownWidget { key }).on(format!("{path}.widget")));
        };
        let central = self.screen.screen.object;
        self::path(self.catalogue, self.components, central, placed, widget)
            .map_err(|error| error.within(path))?;
        self.guard(placed.guard.is_some(), path)?;
        for (step, tab) in &placed.tabs {
            let path = format!("{path}.tabs.{step}");
            let known = match &widget.definition.steps {
                Some(Steps::Guards { steps, .. }) => steps.iter().any(|known| known.key == *step),
                // Values come and go.
                Some(Steps::Choice { .. }) => true,
                None => false,
            };
            if !known {
                let key = step.clone();
                return Err(Error::invalid(Reason::UnknownStep { key }).on(path));
            }
            seen.opened.push((path, tab.clone()));
        }
        Ok(())
    }

    fn supplied(&self, key: &str, path: &str, seen: &mut Seen) -> Result<()> {
        let mut supplied = self.screen.supplied.iter();
        let owned = key.to_owned();
        let reason = if !supplied.any(|supplied| supplied.key == key) {
            Reason::UnknownSupplied { key: owned }
        } else if !seen.supplied.insert(owned.clone()) {
            Reason::ElementTwice { key: owned }
        } else {
            return seen.count();
        };
        Err(Error::invalid(reason).on(format!("{path}.key")))
    }

    fn link(&self, link: &mut PageLink, path: &str, seen: &mut Seen) -> Result<()> {
        key(&link.key, &mut seen.keys).map_err(|error| error.within(path))?;
        seen.count()?;
        if !self.pages.contains(link.page.as_str()) {
            let key = link.page.clone();
            return Err(Error::invalid(Reason::UnknownPage { key }).on(format!("{path}.page")));
        }
        if let Some(labels) = link.labels.take() {
            let labels = labels.validated("labels", self.language);
            link.labels = Some(labels.map_err(|error| error.within(path))?);
        }
        Ok(())
    }

    fn list(&self, list: &RecordList, path: &str, seen: &mut Seen) -> Result<()> {
        key(&list.key, &mut seen.keys).map_err(|error| error.within(path))?;
        seen.count()?;
        if self.screen.page.is_none() {
            return Err(Error::invalid(Reason::UnsuitedSetting).on(path));
        }
        let record = self.catalogue.record(&list.object).ok();
        let Some(record) = record.filter(|_| list.object.starts_with(OWN_PREFIX)) else {
            let error = Error::invalid(crm_schemas::Reason::UnknownObject);
            return Err(error.on(format!("{path}.object")));
        };
        let target = record.object.properties.as_ref().map(|all| all.target);
        let properties = target.and_then(|target| self.properties.get(target));
        let mut met = HashSet::new();
        for (i, column) in list.columns.iter().flatten().enumerate() {
            let mut of_it = properties.into_iter().flatten();
            let known =
                LISTED.contains(&column.as_str()) || of_it.any(|field| field.key == *column);
            let key = column.clone();
            let refused = if !known {
                Error::invalid(crm_guards::Reason::UnknownInformation { key })
            } else if !met.insert(column) {
                Error::invalid(Reason::ElementTwice { key })
            } else {
                continue;
            };
            return Err(refused.on(format!("{path}.columns[{i}]")));
        }
        Ok(())
    }

    fn guard(&self, has_one: bool, path: &str) -> Result<()> {
        if has_one && self.screen.screen.object.is_none() {
            return Err(Error::invalid(Reason::NoCentralRecord).on(format!("{path}.guard")));
        }
        Ok(())
    }
}

/// Goes through all that is placed, whatever contains it.
pub fn each<'a>(sections: &'a [Section], visit: &mut impl FnMut(Element<'a>, &str)) {
    walk(sections, "sections", visit);
}

pub enum Element<'a> {
    Widget(&'a Placed),
    Supplied(&'a str),
    Link(&'a PageLink),
    List(&'a RecordList),
    Tab(&'a crate::model::Tab),
}

fn walk<'a>(sections: &'a [Section], path: &str, visit: &mut impl FnMut(Element<'a>, &str)) {
    for (i, section) in sections.iter().enumerate() {
        one(section, &format!("{path}[{i}]"), visit);
    }
}

fn one<'a>(section: &'a Section, path: &str, visit: &mut impl FnMut(Element<'a>, &str)) {
    for (i, item) in section.content.iter().enumerate() {
        let path = format!("{path}.content[{i}]");
        match item {
            Item::Section(section) => one(section, &path, visit),
            Item::Widget(placed) => visit(Element::Widget(placed), &path),
            Item::Supplied { key, .. } => visit(Element::Supplied(key), &path),
            Item::Link(link) => visit(Element::Link(link), &path),
            Item::List(list) => visit(Element::List(list), &path),
        }
    }
    for (i, tab) in section.tabs.iter().enumerate() {
        let path = format!("{path}.tabs[{i}]");
        visit(Element::Tab(tab), &path);
        walk(&tab.sections, &format!("{path}.sections"), visit);
    }
}

//! What leaves the screens when something is archived, and goes back there with it.
//!
//! The screen keeps the place in its own settings: what is archived is only marked,
//! and people go on arranging the rest meanwhile. What comes back goes where it
//! was, next to what was around it, and never moves anything.

use std::collections::BTreeSet;

use crm_guards::way_back_from;
use crm_kernel::screens::ScreenType;
use crm_kernel::{
    Error, OWN_PREFIX, Result, SettingsState, TenantTx, Whole, grant_permissions_again,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::check::{self, Element};
use crate::component::Component;
use crate::model::{Arrangement, Aside, Item, Kept, Section, Spot, Width};
use crate::{LAYOUTS, PAGES, WIDGETS, layout, model, pages, reach, store};

/// Starts the key of the widget that the program supplies for a linked table.
const LINKED: &str = "linked.";

/// What is no longer there for any screen.
pub struct Gone<'a> {
    whole: &'a Whole,
    /// Keys of its widgets.
    widgets: BTreeSet<String>,
    /// Screens of its pages.
    pages: BTreeSet<String>,
}

impl<'a> Gone<'a> {
    pub fn of(state: &SettingsState, whole: &'a Whole) -> Self {
        let mut gone = Self {
            whole,
            widgets: BTreeSet::new(),
            pages: BTreeSet::new(),
        };
        let pages = state.get(PAGES).into_iter().flatten();
        let pages = pages.filter(|page| pages::is_gone(page, whole));
        gone.pages = pages.map(pages::screen_of).collect();
        let widgets = state.get(WIDGETS).into_iter().flatten();
        let widgets = widgets.filter(|widget| gone.is_widget(widget));
        let keys = widgets.filter_map(|widget| widget["key"].as_str().map(str::to_owned));
        gone.widgets = keys.collect();
        gone
    }

    /// Whether the widget with this row goes with it: by its records, its form,
    /// or the event that it sends.
    pub fn is_widget(&self, widget: &Value) -> bool {
        let names = [widget["object"].as_str(), widget["component"].as_str()];
        let mut names = names.into_iter().chain([reach::event_of(widget)]).flatten();
        names.any(|name| self.whole.has(name))
    }

    fn has(&self, item: &Item) -> bool {
        match item {
            Item::Widget(placed) => {
                let from = placed.from.as_deref();
                self.widgets.contains(&placed.widget)
                    || from.is_some_and(|from| self.whole.has(from))
                    || (placed.path.iter())
                        .filter_map(|key| way_back_from(key))
                        .any(|object| self.whole.has(object))
            }
            Item::Supplied(block) => self.has_supplied(&block.key),
            Item::Link(link) => self.pages.contains(&link.page),
            Item::List(list) => self.whole.has(&list.object),
            Item::Section(_) => false,
        }
    }

    fn has_supplied(&self, key: &str) -> bool {
        let table = key.strip_prefix(LINKED);
        table.is_some_and(|table| self.whole.has(table))
    }

    /// Whether a permission opens one of its pages.
    pub fn opens(&self, permission: &str) -> bool {
        let page = permission.strip_suffix(".read");
        page.is_some_and(|page| self.pages.contains(page))
    }

    /// Takes it off a screen. Tells what it was, with its place.
    fn leave(&self, screen: &mut model::Whole) -> Vec<Aside> {
        let mut left = Vec::new();
        if let Some(sections) = &mut screen.sections {
            self.leave_sections(sections, &mut left);
        }
        let (gone, stay) = std::mem::take(&mut screen.removed)
            .into_iter()
            .partition(|key| self.has_supplied(key));
        screen.removed = stay;
        let gone: Vec<String> = gone;
        left.extend(gone.into_iter().map(|key| Aside {
            item: Item::Supplied(model::Block {
                key,
                ..Default::default()
            }),
            spot: None,
        }));
        left
    }

    fn leave_sections(&self, sections: &mut [Section], left: &mut Vec<Aside>) {
        for section in sections {
            let keys: Vec<String> = section.content.iter().map(|i| i.key().to_owned()).collect();
            let content = std::mem::take(&mut section.content).into_iter();
            for (i, mut item) in content.enumerate() {
                if self.has(&item) {
                    let spot = Spot {
                        section: section.key.clone(),
                        before: keys[..i].to_vec(),
                        after: keys[i + 1..].to_vec(),
                    };
                    left.push(Aside {
                        item,
                        spot: Some(spot),
                    });
                    continue;
                }
                if let Item::Section(inner) = &mut item {
                    self.leave_sections(std::slice::from_mut(inner), left);
                }
                section.content.push(item);
            }
            for tab in &mut section.tabs {
                self.leave_sections(&mut tab.sections, left);
            }
        }
    }
}

/// The screen of this row. One that cannot be read is told when it opens.
fn read(layout: &Value) -> Option<model::Whole> {
    let kept = Kept::deserialize(&layout["definition"]).ok()?;
    Some(kept.whole())
}

fn screen_of(layout: &Value) -> &str {
    layout["screen"].as_str().unwrap_or_default()
}

/// Takes it off all the screens for good, even where it only had a place.
pub fn take_away(state: &mut SettingsState, gone: &Gone<'_>) {
    let Some(layouts) = state.get_mut(LAYOUTS) else {
        return;
    };
    layouts.retain_mut(|layout| {
        let Some(mut screen) = read(layout) else {
            return true;
        };
        let count = screen.aside.len();
        screen.aside.retain(|aside| !gone.has(&aside.item));
        let left = gone.leave(&mut screen);
        if left.is_empty() && screen.aside.len() == count {
            return true;
        }
        let stays = screen.sections.is_some() || !screen.aside.is_empty();
        layout["definition"] = json!(Kept::from(screen));
        stays
    });
}

/// Keeps the places that something archived had on the screens. `before`: when it
/// was still there.
pub fn put_aside(state: &mut SettingsState, before: &SettingsState, whole: &Whole) {
    let gone = Gone::of(before, whole);
    grant_permissions_again(state, before, |permission| gone.opens(permission));
    for layout in before.get(LAYOUTS).into_iter().flatten() {
        let screen = screen_of(layout);
        if whole.has(screen) {
            continue;
        }
        let Some(left) = read(layout).map(|mut was| gone.leave(&mut was)) else {
            continue;
        };
        if left.is_empty() || !is_there(state, screen) {
            continue;
        }
        let layouts = state.entry(LAYOUTS.to_owned()).or_default();
        let known = layouts.iter().position(|one| screen_of(one) == screen);
        let place = known.unwrap_or_else(|| {
            // Back to how it comes since.
            let mut empty = layout.clone();
            empty["definition"] = json!(Kept::from(model::Whole::default()));
            layouts.push(empty);
            layouts.len() - 1
        });
        add(&mut layouts[place], left);
        layouts.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    }
    // A screen that comes back into the settings can have something archived.
    for other in crm_schemas::archived(state) {
        let gone = Gone::of(state, &other);
        for layout in state.get_mut(LAYOUTS).into_iter().flatten() {
            if other.has(screen_of(layout)) {
                continue;
            }
            let Some(mut screen) = read(layout) else {
                continue;
            };
            let left = gone.leave(&mut screen);
            if !left.is_empty() {
                screen.aside.extend(left);
                layout["definition"] = json!(Kept::from(screen));
            }
        }
    }
}

fn add(layout: &mut Value, left: Vec<Aside>) {
    let Some(mut screen) = read(layout) else {
        return;
    };
    let mut there: Vec<String> = Vec::new();
    check::each(
        screen.sections.as_deref().unwrap_or_default(),
        &mut |element, _| match element {
            Element::Widget(placed) => there.push(placed.key.clone()),
            Element::Supplied(block) => there.push(block.key.clone()),
            Element::Link(link) => there.push(link.key.clone()),
            Element::List(list) => there.push(list.key.clone()),
            Element::Tab(_) => {}
        },
    );
    let known = |aside: &Aside, all: &[Aside]| {
        let mut items = all.iter().map(|one| &one.item);
        items.any(|item| *item == aside.item)
    };
    for aside in left {
        let shown = matches!(aside.item, Item::Supplied(_))
            && there.iter().any(|key| key == aside.item.key());
        if !shown && !known(&aside, &screen.aside) {
            screen.aside.push(aside);
        }
    }
    layout["definition"] = json!(Kept::from(screen));
}

/// Whether some settings still have a screen. Those of the program always are.
fn is_there(state: &SettingsState, screen: &str) -> bool {
    if !screen.starts_with(OWN_PREFIX) {
        return true;
    }
    match pages::is_page(screen) {
        true => pages::is_in(state, screen),
        false => crm_schemas::object_in(state, screen).is_some(),
    }
}

/// Something is no longer archived: it goes back to its place on the screens. What
/// cannot any more, since what it follows is gone or not in reach, is left out:
/// people place it again.
pub async fn come_back(tx: &mut TenantTx, components: &[Component]) -> Result<()> {
    let screens = tx.screens().await?;
    let widgets = store::all(tx).await?;
    let catalogue = crm_guards::Catalogue::load(tx).await?;
    for saved in layout::all(tx).await? {
        let (Some(mut whole), Ok(screen)) =
            (saved.whole(), layout::screen(&screens, &saved.screen))
        else {
            continue;
        };
        let is_back = |item: &Item| match item {
            Item::Widget(placed) => {
                let from = placed.from.as_deref();
                let through = placed.path.iter().filter_map(|key| way_back_from(key));
                widgets.iter().any(|widget| widget.key == placed.widget)
                    && from
                        .into_iter()
                        .chain(through)
                        .all(|object| catalogue.record(object).is_ok())
            }
            Item::Supplied(block) => screen.supplied.iter().any(|one| one.key == block.key),
            Item::Link(link) => screens
                .iter()
                .any(|one| one.page.is_some() && one.screen.key == link.page),
            Item::List(list) => catalogue.record(&list.object).is_ok(),
            Item::Section(_) => false,
        };
        let (back, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut whole.aside)
            .into_iter()
            .partition(|aside| is_back(&aside.item));
        if back.is_empty() {
            continue;
        }
        whole.aside = waiting;
        for Aside { item, spot } in back {
            let mut now = match (&whole.sections, &item) {
                (Some(sections), _) => sections.clone(),
                // As it comes, it has what the modules supply already.
                (None, Item::Supplied(_)) => continue,
                (None, _) => layout::original(screen),
            };
            let Some(spot) = spot else {
                whole.removed.push(item.key().to_owned());
                whole.removed.sort();
                whole.removed.dedup();
                continue;
            };
            let mut then = now.clone();
            put_back(&mut then, item, &spot);
            // A screen that was wrong without it says nothing against it.
            if holds(tx, components, screen, &mut then).await?
                || !holds(tx, components, screen, &mut now).await?
            {
                whole.sections = Some(then);
            }
        }
        if whole.sections.is_none() && whole.aside.is_empty() {
            layout::forget(tx, saved.id).await?;
            continue;
        }
        layout::keep(tx, &saved.screen, whole).await?;
    }
    Ok(())
}

async fn holds(
    tx: &mut TenantTx,
    components: &[Component],
    screen: &ScreenType,
    sections: &mut [Section],
) -> Result<bool> {
    match layout::check_all(tx, components, screen, sections).await {
        Ok(()) => Ok(true),
        Err(Error::Database(error)) => Err(Error::Database(error)),
        Err(_) => Ok(false),
    }
}

/// Next to what was around, in the same section if there still is one. Otherwise in
/// the section that has some of it now, or at the end of the first one.
fn put_back(sections: &mut Vec<Section>, mut item: Item, spot: &Spot) {
    let mut keys = BTreeSet::new();
    let mut tabs = BTreeSet::new();
    let mut open = Vec::new();
    survey(sections, &mut keys, &mut tabs, &mut open);
    match &mut item {
        Item::Widget(placed) => {
            placed.key = free(&placed.key, &keys);
            placed.tabs.retain(|_, tab| tabs.contains(tab));
        }
        Item::Link(link) => link.key = free(&link.key, &keys),
        Item::List(list) => list.key = free(&list.key, &keys),
        Item::Section(_) | Item::Supplied(_) => {}
    }
    let around = |section: &(String, Vec<String>)| {
        let mut around = spot.before.iter().chain(&spot.after);
        around.any(|key| section.1.contains(key))
    };
    let found = open.iter().find(|(key, _)| *key == spot.section);
    let found = found.or_else(|| open.iter().find(|section| around(section)));
    let Some((key, _)) = found.or(open.first()) else {
        sections.push(Section {
            key: free("section", &keys),
            labels: None,
            width: Width::Full,
            arrangement: Arrangement::Top,
            content: vec![item],
            tabs: Vec::new(),
        });
        return;
    };
    let mut item = Some(item);
    insert(sections, key, &mut item, spot);
}

/// All the keys, those of the tabs, and the sections that have no tabs, each with
/// what is directly in it.
fn survey(
    sections: &[Section],
    keys: &mut BTreeSet<String>,
    tabs: &mut BTreeSet<String>,
    open: &mut Vec<(String, Vec<String>)>,
) {
    for section in sections {
        keys.insert(section.key.clone());
        if section.arrangement != Arrangement::Tabs {
            let content = section.content.iter().map(|item| item.key().to_owned());
            open.push((section.key.clone(), content.collect()));
        }
        for item in &section.content {
            keys.insert(item.key().to_owned());
            if let Item::Section(inner) = item {
                survey(std::slice::from_ref(inner), keys, tabs, open);
            }
        }
        for tab in &section.tabs {
            keys.insert(tab.key.clone());
            tabs.insert(tab.key.clone());
            survey(&tab.sections, keys, tabs, open);
        }
    }
}

fn free(key: &str, known: &BTreeSet<String>) -> String {
    let others = (2..).map(|n| format!("{key}_{n}"));
    let mut names = std::iter::once(key.to_owned()).chain(others);
    let found = names.find(|name| !known.contains(name));
    found.unwrap_or_default()
}

fn insert(sections: &mut [Section], within: &str, item: &mut Option<Item>, spot: &Spot) {
    for section in sections {
        if section.key == within {
            if let Some(item) = item.take() {
                let index = index_in(&section.content, spot);
                section.content.insert(index, item);
            }
            return;
        }
        for inner in &mut section.content {
            if let Item::Section(inner) = inner {
                insert(std::slice::from_mut(inner), within, item, spot);
            }
        }
        for tab in &mut section.tabs {
            insert(&mut tab.sections, within, item, spot);
        }
    }
}

/// After the closest of what came before it, or before the closest of what came
/// after. At the end if nothing is left of it.
fn index_in(content: &[Item], spot: &Spot) -> usize {
    let place = |key: &String| content.iter().position(|item| item.key() == key);
    let before = spot.before.iter().rev().find_map(place);
    let after = || spot.after.iter().find_map(place);
    before
        .map(|index| index + 1)
        .or_else(after)
        .unwrap_or(content.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placed(key: &str, widget: &str) -> Value {
        json!({ "type": "widget", "key": key, "widget": widget, "path": [], "size": "small" })
    }

    fn section(key: &str, content: &[Value]) -> Value {
        json!({ "key": key, "width": "full", "arrangement": "top", "content": content })
    }

    fn sections(all: Value) -> Vec<Section> {
        serde_json::from_value(all).unwrap()
    }

    /// Each section that has no tabs, with what is in it.
    fn told(sections: &[Section]) -> Vec<String> {
        let mut open = Vec::new();
        survey(
            sections,
            &mut BTreeSet::new(),
            &mut BTreeSet::new(),
            &mut open,
        );
        let open = open.into_iter();
        open.map(|(key, content)| format!("{key}: {}", content.join(" ")))
            .collect()
    }

    fn state(sections: &Value) -> SettingsState {
        let widget = |key: &str, object: &str| json!({ "key": key, "component": "number", "object": object });
        SettingsState::from([
            (
                WIDGETS.to_owned(),
                vec![widget("deals", "m_sales:deal"), widget("people", "contact")],
            ),
            (
                LAYOUTS.to_owned(),
                vec![json!({ "id": "1", "screen": "account", "definition": sections })],
            ),
        ])
    }

    /// What is left of the screen, and what waits.
    fn away(before: &Value) -> (Vec<Section>, Vec<Aside>) {
        let before = state(before);
        let whole = Whole::module("sales");
        let mut after = before.clone();
        take_away(&mut after, &Gone::of(&before, &whole));
        put_aside(&mut after, &before, &whole);
        let screen = read(&after[LAYOUTS][0]).unwrap();
        (screen.sections.unwrap(), screen.aside)
    }

    fn back(mut sections: Vec<Section>, aside: Vec<Aside>) -> Vec<String> {
        for Aside { item, spot } in aside {
            put_back(&mut sections, item, &spot.unwrap());
        }
        told(&sections)
    }

    #[test]
    fn it_goes_back_where_it_was() {
        let content = [
            placed("a", "people"),
            placed("b", "deals"),
            placed("c", "deals"),
            placed("d", "people"),
        ];
        let before = json!([section("main", &content)]);
        let (left, aside) = away(&before);
        assert_eq!(told(&left), ["main: a d"]);
        assert_eq!(back(left, aside), ["main: a b c d"]);
    }

    #[test]
    fn it_finds_its_place_on_a_screen_that_changed() {
        let content = [
            placed("a", "people"),
            placed("b", "deals"),
            placed("d", "people"),
        ];
        let (_, aside) = away(&json!([section("main", &content), section("more", &[])]));
        let x = || placed("x", "people");
        let (a, d) = (|| placed("a", "people"), || placed("d", "people"));
        for (now, expected) in [
            // What was before it is gone, or something came in between.
            (json!([section("main", &[x(), d()])]), vec!["main: x b d"]),
            (
                json!([section("main", &[a(), x(), d()])]),
                vec!["main: a b x d"],
            ),
            (json!([section("main", &[x()])]), vec!["main: x b"]),
            // Its section is gone: with those that it was next to, or in the first.
            (
                json!([section("one", &[x()]), section("two", &[d()])]),
                vec!["one: x", "two: b d"],
            ),
            (json!([section("one", &[x()])]), vec!["one: x b"]),
            // Its section has tabs now.
            (
                json!([{ "key": "main", "width": "full", "arrangement": "tabs", "tabs": [
                    { "key": "tab", "labels": { "fr": "Un" },
                      "sections": [section("inside", &[a()])] }] }]),
                vec!["inside: a b"],
            ),
            (json!([]), vec!["section: b"]),
            // Something took its key.
            (
                json!([section("main", &[a(), placed("b", "people")])]),
                vec!["main: a b_2 b"],
            ),
        ] {
            assert_eq!(
                back(sections(now.clone()), aside.clone()),
                expected,
                "{now}"
            );
        }
    }

    #[test]
    fn a_screen_back_to_how_it_comes_keeps_the_place() {
        let before = state(&json!([section("main", &[placed("b", "deals")])]));
        let whole = Whole::module("sales");
        let mut after = before.clone();
        after.get_mut(LAYOUTS).unwrap().clear();
        put_aside(&mut after, &before, &whole);
        let screen = read(&after[LAYOUTS][0]).unwrap();
        assert!(screen.sections.is_none());
        assert_eq!(screen.aside.len(), 1);

        // Erased for good, nothing is left of it.
        take_away(&mut after, &Gone::of(&before, &whole));
        assert_eq!(after[LAYOUTS], Vec::<Value>::new());
    }
}

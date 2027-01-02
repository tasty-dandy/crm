//! What is on a page, one beside the other, each with what it is in: this is easier to change
//! than sections inside sections. The screen does the same to its draft: see
//! `web/src/modules/widgets/arrange/sections.ts`.

use crm_kernel::culture::Labels;
use crm_kernel::{Error, Result};

use crate::Reason;
use crate::check::MAX_LEVELS;
use crate::model::{
    Arrangement, Block, Item, PageLink, Placed, RecordList, Section, Size, Tab, Width,
};

/// Something on a page, without what it holds.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Section(Section),
    Tab(Tab),
    Widget(Placed),
    Supplied(Block),
    List(RecordList),
    Link(PageLink),
}

impl Piece {
    pub fn key(&self) -> &str {
        match self {
            Self::Section(one) => &one.key,
            Self::Tab(one) => &one.key,
            Self::Widget(one) => &one.key,
            Self::Supplied(one) => &one.key,
            Self::List(one) => &one.key,
            Self::Link(one) => &one.key,
        }
    }

    /// As programs name it.
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Section(_) => "section",
            Self::Tab(_) => "tab",
            Self::Widget(_) => "widget",
            Self::Supplied(_) => "supplied",
            Self::List(_) => "list",
            Self::Link(_) => "link",
        }
    }

    pub const fn holds(&self) -> bool {
        matches!(self, Self::Section(_) | Self::Tab(_))
    }

    /// As the « + » of the screen makes it.
    pub fn section(key: String) -> Self {
        Self::Section(Section {
            key,
            labels: None,
            width: Width::Full,
            arrangement: Arrangement::Top,
            content: Vec::new(),
            tabs: Vec::new(),
        })
    }

    pub fn tab(key: String, labels: Labels) -> Self {
        Self::Tab(Tab {
            key,
            labels,
            guard: None,
            sections: Vec::new(),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Key of the section or of the tab around. None for the page itself.
    pub within: Option<String>,
    pub piece: Piece,
}

/// Only the order of those that are in the same place counts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet(Vec<Node>);

impl Sheet {
    pub fn of(sections: &[Section]) -> Self {
        let mut sheet = Self::default();
        for section in sections {
            sheet.read(section, None);
        }
        sheet
    }

    fn read(&mut self, section: &Section, within: Option<&str>) {
        let alone = Section {
            content: Vec::new(),
            tabs: Vec::new(),
            ..section.clone()
        };
        self.add(within, Piece::Section(alone));
        let here = Some(section.key.as_str());
        for item in &section.content {
            let piece = match item {
                Item::Section(section) => {
                    self.read(section, here);
                    continue;
                }
                Item::Widget(one) => Piece::Widget(one.clone()),
                Item::Supplied(one) => Piece::Supplied(one.clone()),
                Item::List(one) => Piece::List(one.clone()),
                Item::Link(one) => Piece::Link(one.clone()),
            };
            self.add(here, piece);
        }
        for tab in &section.tabs {
            let alone = Tab {
                sections: Vec::new(),
                ..tab.clone()
            };
            self.add(here, Piece::Tab(alone));
            for section in &tab.sections {
                self.read(section, Some(&tab.key));
            }
        }
    }

    /// What is saved.
    pub fn sections(&self) -> Vec<Section> {
        self.sections_in(None)
    }

    fn sections_in(&self, within: Option<&str>) -> Vec<Section> {
        let here = self.within(within);
        here.filter_map(|one| match &one.piece {
            Piece::Section(section) => Some(self.whole(section)),
            _ => None,
        })
        .collect()
    }

    fn whole(&self, section: &Section) -> Section {
        let mut whole = section.clone();
        for one in self.within(Some(&section.key)) {
            match &one.piece {
                Piece::Section(one) => whole.content.push(Item::Section(self.whole(one))),
                Piece::Tab(tab) => whole.tabs.push(Tab {
                    sections: self.sections_in(Some(&tab.key)),
                    ..tab.clone()
                }),
                Piece::Widget(one) => whole.content.push(Item::Widget(one.clone())),
                Piece::Supplied(one) => whole.content.push(Item::Supplied(one.clone())),
                Piece::List(one) => whole.content.push(Item::List(one.clone())),
                Piece::Link(one) => whole.content.push(Item::Link(one.clone())),
            }
        }
        whole
    }

    fn within<'a>(&'a self, within: Option<&'a str>) -> impl Iterator<Item = &'a Node> {
        let all = self.0.iter();
        all.filter(move |one| one.within.as_deref() == within)
    }

    /// From top to bottom, each before what it holds, with how deep it is.
    pub fn in_order(&self) -> Vec<(&Node, usize)> {
        let mut all = Vec::with_capacity(self.0.len());
        self.walk(None, 1, &mut all);
        all
    }

    fn walk<'a>(&'a self, within: Option<&str>, depth: usize, all: &mut Vec<(&'a Node, usize)>) {
        let here = self.0.iter();
        for node in here.filter(|one| one.within.as_deref() == within) {
            all.push((node, depth));
            if node.piece.holds() {
                self.walk(Some(node.piece.key()), depth + 1, all);
            }
        }
    }

    pub fn find(&self, key: &str) -> Option<&Node> {
        self.0.iter().find(|one| one.piece.key() == key)
    }

    pub fn find_mut(&mut self, key: &str) -> Option<&mut Node> {
        self.0.iter_mut().find(|one| one.piece.key() == key)
    }

    /// Keys of what is directly in a place, in order.
    pub fn keys_in(&self, within: Option<&str>) -> Vec<String> {
        let here = self.within(within);
        here.map(|one| one.piece.key().to_owned()).collect()
    }

    /// The place that something has among what is around it, from 0.
    pub fn rank(&self, key: &str) -> usize {
        let Some(node) = self.find(key) else {
            return 0;
        };
        let mut here = self.within(node.within.as_deref());
        here.position(|one| one.piece.key() == key).unwrap_or(0)
    }

    /// Everything around, the closest first. It ends even when something is in itself.
    pub fn around(&self, key: &str) -> Vec<&Node> {
        let mut around: Vec<&Node> = Vec::new();
        let mut next = self.find(key).and_then(|one| one.within.as_deref());
        while let Some(node) = next.and_then(|key| self.find(key)) {
            if around.contains(&node) {
                break;
            }
            around.push(node);
            next = node.within.as_deref();
        }
        around
    }

    /// What is in something, at any level, from top to bottom.
    pub fn inside(&self, key: &str) -> Vec<&Node> {
        let mut all = Vec::new();
        self.walk(Some(key), 1, &mut all);
        all.into_iter().map(|(node, _)| node).collect()
    }

    /// The same, without the sections and the tabs: what people see there.
    pub fn shown_in(&self, key: &str) -> Vec<&Node> {
        let mut all = self.inside(key);
        all.retain(|one| !one.piece.holds());
        all
    }

    /// A key that nothing has.
    pub fn free_key(&self, base: &str) -> String {
        let mut key = base.to_owned();
        let mut count = 2;
        while self.find(&key).is_some() {
            key = format!("{base}_{count}");
            count += 1;
        }
        key
    }

    /// Level of the sections that are directly there. A tab is not a level.
    fn level_in(&self, within: Option<&str>) -> usize {
        let Some(node) = within.and_then(|key| self.find(key)) else {
            return 1;
        };
        let around = self.around(node.piece.key()).into_iter().chain([node]);
        let sections = around.filter(|one| matches!(one.piece, Piece::Section(_)));
        1 + sections.count()
    }

    /// How many levels of sections it has, itself included.
    fn height(&self, piece: &Piece) -> usize {
        let inside = self.within(Some(piece.key()));
        let inside = inside.map(|one| self.height(&one.piece)).max().unwrap_or(0);
        inside + usize::from(matches!(piece, Piece::Section(_)))
    }

    /// Refuses what cannot be there: in itself, too deep, or beside what does not go with it.
    pub fn check_place(&self, piece: &Piece, within: Option<&str>) -> Result<()> {
        let around = match within {
            None => None,
            Some(key) => Some(self.find(key).ok_or_else(|| {
                let key = key.to_owned();
                Error::invalid(Reason::UnknownContainer { key })
            })?),
        };
        let in_tabs = |one: &Section| one.arrangement == Arrangement::Tabs;
        let suits = match (piece, around.map(|one| &one.piece)) {
            (Piece::Section(_), None | Some(Piece::Tab(_))) => true,
            (Piece::Tab(_), Some(Piece::Section(one))) => in_tabs(one),
            (Piece::Tab(_), _) => false,
            (_, Some(Piece::Section(one))) => !in_tabs(one),
            _ => false,
        };
        if !suits {
            return Err(Error::invalid(Reason::UnsuitedContainer));
        }
        if !matches!(piece, Piece::Section(_)) {
            return Ok(());
        }
        let key = piece.key();
        let is_itself = within == Some(key);
        let mut around = within.map(|one| self.around(one)).unwrap_or_default();
        around.retain(|one| one.piece.key() == key);
        if is_itself || !around.is_empty() {
            let key = key.to_owned();
            return Err(Error::invalid(Reason::SectionInsideItself { key }));
        }
        if self.level_in(within) + self.height(piece) - 1 > MAX_LEVELS {
            let max = MAX_LEVELS;
            return Err(Error::invalid(Reason::TooManySectionLevels { max }));
        }
        Ok(())
    }

    /// The places where something can go, from top to bottom.
    pub fn places_for(&self, piece: &Piece) -> Vec<Option<&str>> {
        let inside = self.in_order().into_iter();
        let inside = inside.filter(|(one, _)| one.piece.holds());
        let inside = inside.map(|(one, _)| Some(one.piece.key()));
        let all = [None].into_iter().chain(inside);
        all.filter(|place| self.check_place(piece, *place).is_ok())
            .collect()
    }

    /// At the end of a place.
    pub fn add(&mut self, within: Option<&str>, piece: Piece) {
        self.0.push(Node {
            within: within.map(str::to_owned),
            piece,
        });
    }

    /// Somewhere else, with all that it holds. `rank`: among the others that are there, at the
    /// end if none.
    pub fn put(&mut self, key: &str, within: Option<&str>, rank: Option<usize>) {
        let Some(node) = self.find_mut(key) else {
            return;
        };
        node.within = within.map(str::to_owned);
        let mut keys = self.keys_in(within);
        keys.retain(|one| one != key);
        let rank = rank.map_or(keys.len(), |rank| rank.min(keys.len()));
        keys.insert(rank, key.to_owned());
        self.arrange(within, &keys);
    }

    /// Puts what is in a place in this order. `keys`: all of it.
    pub fn arrange(&mut self, within: Option<&str>, keys: &[String]) {
        for key in keys {
            let here = |one: &Node| one.within.as_deref() == within && one.piece.key() == key;
            if let Some(at) = self.0.iter().position(here) {
                let node = self.0.remove(at);
                self.0.push(node);
            }
        }
    }

    /// With all that it holds, which is returned with it.
    pub fn remove(&mut self, key: &str) -> Vec<Node> {
        let mut going: Vec<Node> = self.inside(key).into_iter().cloned().collect();
        going.extend(self.find(key).cloned());
        let keys: Vec<&str> = going.iter().map(|one| one.piece.key()).collect();
        self.0.retain(|one| !keys.contains(&one.piece.key()));
        self.unlink();
        going
    }

    /// No step opens a tab that is gone.
    fn unlink(&mut self) {
        let tabs = self.tabs().into_iter().map(|one| one.key.clone());
        let tabs: Vec<String> = tabs.collect();
        for node in &mut self.0 {
            if let Piece::Widget(placed) = &mut node.piece {
                placed.tabs.retain(|_, tab| tabs.contains(tab));
            }
        }
    }

    pub fn tabs(&self) -> Vec<&Tab> {
        let all = self.in_order().into_iter();
        all.filter_map(|(one, _)| match &one.piece {
            Piece::Tab(tab) => Some(tab),
            _ => None,
        })
        .collect()
    }

    fn is_in(&self, key: &str, is: impl Fn(&Piece) -> bool) -> bool {
        self.within(Some(key)).any(|one| is(&one.piece))
    }

    pub fn has_tabs(&self, key: &str) -> bool {
        self.is_in(key, |one| matches!(one, Piece::Tab(_)))
    }

    /// Something besides tabs.
    pub fn has_content(&self, key: &str) -> bool {
        self.is_in(key, |one| !matches!(one, Piece::Tab(_)))
    }

    /// Another way to arrange a section, with the same content in the same order. In tabs, it all
    /// goes in a first one, called `first`.
    pub fn rearrange(&mut self, key: &str, to: Arrangement, first: &Labels) {
        let Some(Node {
            piece: Piece::Section(section),
            ..
        }) = self.find_mut(key)
        else {
            return;
        };
        let before = std::mem::replace(&mut section.arrangement, to);
        if to == Arrangement::Tabs && (self.has_content(key) || !self.has_tabs(key)) {
            let mut left = self.keys_in(Some(key));
            left.retain(|one| !self.is_tab(one));
            self.in_first_tab(key, left, before, first);
        } else if to != Arrangement::Tabs && self.has_tabs(key) {
            self.without_tabs(key);
        }
    }

    fn is_tab(&self, key: &str) -> bool {
        let one = self.find(key);
        one.is_some_and(|one| matches!(one.piece, Piece::Tab(_)))
    }

    /// Before the others, when someone gave some. `content`: what goes there.
    fn in_first_tab(
        &mut self,
        key: &str,
        content: Vec<String>,
        before: Arrangement,
        first: &Labels,
    ) {
        let is_section = |one: &String| {
            let one = self.find(one);
            one.is_some_and(|one| matches!(one.piece, Piece::Section(_)))
        };
        let only_sections = content.iter().all(is_section);
        let tab = self.free_key("tab");
        self.add(Some(key), Piece::tab(tab.clone(), first.clone()));
        self.put(&tab, Some(key), Some(0));
        let into = if only_sections {
            tab
        } else {
            let inner = self.free_key("section");
            let mut piece = Piece::section(inner.clone());
            if let (Piece::Section(one), true) = (&mut piece, before != Arrangement::Tabs) {
                one.arrangement = before;
            }
            self.add(Some(&tab), piece);
            inner
        };
        for one in content {
            self.put(&one, Some(&into), None);
        }
    }

    /// The content of the tabs follows on, in their order.
    fn without_tabs(&mut self, key: &str) {
        for tab in self.keys_in(Some(key)) {
            if !self.is_tab(&tab) {
                continue;
            }
            for one in self.keys_in(Some(&tab)) {
                self.put(&one, Some(key), None);
            }
            self.remove(&tab);
        }
    }

    /// Keys of the sections and of the tabs where people see nothing.
    pub fn empty(&self) -> Vec<&str> {
        let all = self.in_order().into_iter().map(|(one, _)| &one.piece);
        let all = all.filter(|one| one.holds() && self.shown_in(one.key()).is_empty());
        all.map(Piece::key).collect()
    }
}

/// A block that a module supplies, as the « + » of the screen puts it back.
pub fn supplied(key: &str) -> Piece {
    Piece::Supplied(Block {
        key: key.to_owned(),
        size: Size::Medium,
        ..Block::default()
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn read(value: Value) -> Vec<Section> {
        serde_json::from_value(value).unwrap()
    }

    fn block(key: &str) -> Value {
        json!({ "type": "supplied", "key": key })
    }

    fn section(key: &str, content: Value) -> Value {
        json!({ "type": "section", "key": key, "width": "full", "arrangement": "top",
                "content": content })
    }

    fn sheet(mut sections: Value) -> Sheet {
        for one in sections.as_array_mut().unwrap() {
            one.as_object_mut().unwrap().remove("type");
        }
        Sheet::of(&read(sections))
    }

    fn told(sheet: &Sheet) -> String {
        let all = sheet.in_order().into_iter();
        let all = all.map(|(one, depth)| format!("{}{}", "-".repeat(depth - 1), one.piece.key()));
        all.collect::<Vec<_>>().join(" ")
    }

    fn page() -> Sheet {
        let inner = section("inner", json!([block("a.two")]));
        sheet(json!([
            section("top", json!([block("a.one"), inner, block("a.three")])),
            section("end", json!([])),
        ]))
    }

    fn named() -> Labels {
        Labels::in_every_language("Onglet 1")
    }

    #[test]
    fn what_is_read_is_what_is_saved() {
        let sections = read(json!([
            { "key": "top", "width": "half", "arrangement": "tabs", "tabs": [
                { "key": "tab", "labels": { "fr": "Un" }, "sections": [
                    { "key": "in", "width": "full", "arrangement": "left",
                      "content": [block("a.one"), section("deep", json!([]))] }] },
                { "key": "tab_2", "labels": { "fr": "Deux" }, "sections": [] }] },
            { "key": "end", "width": "third", "arrangement": "top" }
        ]));
        let sheet = Sheet::of(&sections);
        assert_eq!(sheet.sections(), sections);
        assert_eq!(told(&sheet), "top -tab --in ---a.one ---deep -tab_2 end");
        assert_eq!(sheet.empty(), ["deep", "tab_2", "end"]);
    }

    #[test]
    fn what_moves_takes_what_it_holds() {
        let mut page = page();
        page.put("inner", None, Some(0));
        assert_eq!(told(&page), "inner -a.two top -a.one -a.three end");
        page.put("a.three", Some("inner"), Some(0));
        page.put("top", Some("end"), None);
        assert_eq!(told(&page), "inner -a.three -a.two end -top --a.one");
        assert_eq!(page.rank("a.two"), 1);
    }

    #[test]
    fn what_goes_away_takes_it_too() {
        let mut page = page();
        let gone = page.remove("top");
        let mut gone: Vec<_> = gone.iter().map(|one| one.piece.key()).collect();
        gone.sort_unstable();
        assert_eq!(gone, ["a.one", "a.three", "a.two", "inner", "top"]);
        assert_eq!(told(&page), "end");
    }

    #[test]
    fn a_place_suits_or_not() {
        let mut page = page();
        let places = |page: &Sheet, key: &str| {
            let piece = page.find(key).unwrap().piece.clone();
            let all = page.places_for(&piece).into_iter();
            all.map(|one| one.unwrap_or("page").to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(places(&page, "a.one"), ["top", "inner", "end"]);
        // Never in itself.
        assert_eq!(places(&page, "top"), ["page", "end"]);
        // Four levels at most: what it holds counts.
        page.add(Some("end"), Piece::section("two".to_owned()));
        page.add(Some("two"), Piece::section("three".to_owned()));
        assert_eq!(places(&page, "top"), ["page", "end", "two"]);
        assert_eq!(places(&page, "inner").last().unwrap(), "three");
        // Only tabs go in a section with tabs, and only sections in a tab.
        page.rearrange("end", Arrangement::Tabs, &named());
        assert_eq!(places(&page, "a.one"), ["top", "inner", "two", "three"]);
        assert_eq!(
            places(&page, "inner"),
            ["page", "top", "tab", "two", "three"]
        );
        let tab = Piece::tab("new".to_owned(), named());
        assert_eq!(page.places_for(&tab), [Some("end")]);
        let unknown = page.check_place(&tab, Some("gone")).unwrap_err();
        assert_eq!(unknown.reason().unwrap()["reason"], "unknown_container");
    }

    #[test]
    fn tabs_come_and_go_with_the_content() {
        let mut page = page();
        // Everything beside each other: it needs a section in the tab.
        page.rearrange("top", Arrangement::Tabs, &named());
        assert_eq!(
            told(&page),
            "top -tab --section ---a.one ---inner ----a.two ---a.three end"
        );
        page.rearrange("top", Arrangement::Left, &named());
        assert_eq!(
            told(&page),
            "top -section --a.one --inner ---a.two --a.three end"
        );
        // Only sections: they go straight in it.
        page.rearrange("top", Arrangement::Tabs, &named());
        assert!(told(&page).starts_with("top -tab --section ---a.one"));
        page.rearrange("end", Arrangement::Tabs, &named());
        assert!(told(&page).ends_with("end -tab_2"));
    }

    #[test]
    fn what_is_left_goes_before_the_tabs_that_are_given() {
        let mut page = page();
        page.add(Some("top"), Piece::tab("given".into(), named()));
        page.rearrange("top", Arrangement::Tabs, &named());
        assert_eq!(page.keys_in(Some("top")), ["tab", "given"]);
        assert!(page.has_content("tab"));
        assert!(!page.has_content("top"));
    }

    #[test]
    fn a_step_opens_no_tab_that_is_gone() {
        let steps = json!({ "type": "widget", "key": "steps", "widget": "steps",
                            "tabs": { "one": "tab", "two": "tab_2" } });
        let tab = |key: &str| json!({ "key": key, "labels": { "fr": key }, "sections": [] });
        let mut page = sheet(json!([
            section("top", json!([steps])),
            { "key": "end", "width": "full", "arrangement": "tabs",
              "tabs": [tab("tab"), tab("tab_2")] },
        ]));
        page.remove("tab");
        let Piece::Widget(placed) = &page.find("steps").unwrap().piece else {
            panic!("not a widget");
        };
        assert_eq!(placed.tabs.len(), 1);
        assert_eq!(placed.tabs["two"], "tab_2");
    }
}

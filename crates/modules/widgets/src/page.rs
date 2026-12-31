//! A screen as it is for one person and one record: without what they may not see,
//! nor what is hidden for this record. What the widgets show is read apart, once
//! they are on the screen: a slow one holds nothing back, and nothing is read for a
//! tab before it is opened.

use std::collections::{BTreeMap, HashMap, HashSet};

use crm_guards::{Catalogue, Conditions};
use crm_kernel::culture::Labels;
use crm_kernel::screens::ScreenType;
use crm_kernel::{Context, Error, Permission, Result, TenantTx};
use serde::Serialize;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::component::Component;
use crate::model::{
    Arrangement, Item, PageLink, Placed, RecordList, Section, Size, Tab, Widget, WidgetDraft, Width,
};
use crate::{check, data, layout, offer, pages, store};

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ScreenPage")]
pub struct Page {
    sections: Vec<SectionView>,
    /// Something is placed there, even if this person sees none of it.
    placed: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct SectionView {
    key: String,
    width: Width,
    arrangement: Arrangement,
    content: Vec<ItemView>,
    tabs: Vec<TabView>,
}

#[derive(Debug, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
enum ItemView {
    Section(SectionView),
    Widget(WidgetView),
    Supplied {
        key: String,
        size: Size,
    },
    Link(LinkView),
    /// Its records are read apart, with the rights of the person.
    List(RecordList),
}

/// It leads to a page that this person can open.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct LinkView {
    key: String,
    /// The name of the page, unless it has another text.
    labels: Labels,
    /// Key of the module of the page.
    module: String,
    /// Its key in this module.
    page: String,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct TabView {
    key: String,
    labels: Labels,
    sections: Vec<SectionView>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct WidgetView {
    /// To read what it shows.
    key: String,
    labels: Labels,
    component: String,
    /// The form that the component is, when a tenant wrote it: its code is read apart.
    form: Option<Uuid>,
    /// Type of its records.
    object: String,
    /// A click opens a record.
    opens: bool,
    size: Size,
    /// The tab that each step opens, among those shown.
    tabs: BTreeMap<String, String>,
}

/// What the person needs to open a screen.
fn to_open(catalogue: &Catalogue, screen: &ScreenType) -> Permission {
    match screen.page {
        Some(page) => page.read,
        None => permission(catalogue, screen.screen.object),
    }
}

/// What the person needs to see a type of record, when there is one.
fn permission(catalogue: &Catalogue, central: Option<&str>) -> Permission {
    let record = central.map(|object| catalogue.record(object));
    match record {
        Some(Ok(record)) => crm_guards::read(record),
        _ => Permission::Member,
    }
}

/// `past`: the record is shown as it was at some time. Only what can do so is there.
pub async fn of(
    tx: &mut TenantTx,
    ctx: &Context,
    components: &[Component],
    screen: &ScreenType,
    record: Option<Uuid>,
    past: bool,
) -> Result<Page> {
    let catalogue = Catalogue::load(tx).await?;
    ctx.require(to_open(&catalogue, screen))?;
    let layout = layout::get(tx, screen).await?;
    let left_out = layout::left_out(screen, &layout);
    let placed = !layout::placed(&layout.sections).is_empty()
        || !layout::linked(&layout.sections).is_empty()
        || !layout::listed(&layout.sections).is_empty()
        || !screen.supplied.is_empty();
    let mut sections = layout.sections;
    if !left_out.is_empty() {
        sections.push(Section {
            key: "left-out".to_owned(),
            name: None,
            width: Width::Full,
            arrangement: Arrangement::Top,
            content: left_out,
            tabs: Vec::new(),
        });
    }
    let widgets = layout::widgets_of(tx, &sections).await?;
    let met = met(tx, ctx, &catalogue, screen.screen.object, record, &sections).await?;
    let screens = tx.screens().await?;
    let mut shown = Shown {
        ctx,
        catalogue: &catalogue,
        screens: &screens,
        components,
        screen,
        past,
        met,
        widgets: &widgets,
        hidden: HashSet::new(),
        tabs: HashSet::new(),
    };
    let meant = layout::placed(&sections).into_iter();
    let meant: Vec<_> = meant.filter(|placed| shown.is_meant(placed)).collect();
    let mut asked = Vec::new();
    for one in meant {
        // One that means nothing any more says so by itself.
        let widget = &widgets[&one.widget];
        let Ok(path) = check::path(&catalogue, components, screen.screen.object, one, widget)
        else {
            continue;
        };
        if !path.is_seen(ctx) {
            shown.hidden.insert(one.key.clone());
        } else if one.hide_when_empty {
            asked.push((one, widget, path));
        }
    }
    // A single light question for all of them, even in closed tabs.
    let guards: Vec<_> = asked
        .iter()
        .filter_map(|(_, widget, _)| widget.definition.guard.clone())
        .collect();
    let (keys, filled, input) = {
        let conditions = Conditions::load(tx, ctx, &catalogue, &guards, 1).await?;
        let mut keys = Vec::new();
        let mut filled = Vec::new();
        for (one, widget, path) in &asked {
            let offers = offer::along(&catalogue, path, record);
            let component = check::find(components, &widget.component)?;
            let sql = data::records(path, record, widget, &conditions)
                .and_then(|records| data::filled(component, widget, &offers, &records));
            if let Ok(sql) = sql {
                keys.push(one.key.clone());
                filled.push(sql);
            }
        }
        (keys, filled, conditions.input())
    };
    if !filled.is_empty() {
        let sql = format!(
            "SELECT ARRAY[{}] WHERE $1::jsonb IS NOT NULL",
            filled.join(", ")
        );
        let filled: Vec<bool> = sqlx::query_scalar(AssertSqlSafe(sql))
            .bind(input)
            .fetch_one(tx.conn())
            .await?;
        let empty = keys.into_iter().zip(filled).filter(|(_, filled)| !filled);
        shown.hidden.extend(empty.map(|(key, _)| key));
    }
    let mut sections = shown.sections(sections);
    shown.link_tabs(&mut sections);
    Ok(Page { sections, placed })
}

/// The guards of the layout that the record of the screen meets. Fails if the
/// person does not see this record.
async fn met(
    tx: &mut TenantTx,
    ctx: &Context,
    catalogue: &Catalogue,
    central: Option<&str>,
    record: Option<Uuid>,
    sections: &[Section],
) -> Result<HashSet<String>> {
    let Some(object) = central else {
        return Ok(HashSet::new());
    };
    let id = record.ok_or(Error::NotFound)?;
    let mut keys: Vec<_> = layout::guards(sections)
        .iter()
        .map(|(_, key)| (*key).to_owned())
        .collect();
    keys.sort();
    keys.dedup();
    let table = catalogue.record(object).map_err(Error::conflict)?;
    let table = table.object.table;
    let (known, sql, input) = {
        let conditions = Conditions::load(tx, ctx, catalogue, &keys, 2).await?;
        let mut known = Vec::new();
        let mut met = Vec::new();
        for key in keys {
            // One that means nothing any more is not met.
            if let Ok(sql) = conditions.sql(&key, object, "t") {
                known.push(key);
                met.push(sql);
            }
        }
        let seen = catalogue.seen(table, "t").unwrap_or("true".to_owned());
        let sql = format!(
            "SELECT ARRAY[{}]::boolean[] FROM {table} t
             WHERE t.id = $1 AND $2::jsonb IS NOT NULL AND {seen}",
            met.join(", ")
        );
        (known, sql, conditions.input())
    };
    let met: Vec<bool> = sqlx::query_scalar(AssertSqlSafe(sql))
        .bind(id)
        .bind(input)
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)?;
    let met = known.into_iter().zip(met).filter(|(_, met)| *met);
    Ok(met.map(|(key, _)| key).collect())
}

struct Shown<'a> {
    ctx: &'a Context,
    catalogue: &'a Catalogue,
    components: &'a [Component],
    screen: &'a ScreenType,
    /// All of them.
    screens: &'a [ScreenType],
    past: bool,
    /// Keys of the guards.
    met: HashSet<String>,
    widgets: &'a HashMap<String, Widget>,
    /// Keys of what is placed and must not be shown.
    hidden: HashSet<String>,
    /// Those that are left.
    tabs: HashSet<String>,
}

impl Shown<'_> {
    /// Whether the record of the screen lets it be shown, whatever it has to show.
    fn is_meant(&self, placed: &Placed) -> bool {
        // None of them knows how records were.
        !self.past && self.widgets.contains_key(&placed.widget) && self.passes(&placed.guard)
    }

    fn passes(&self, guard: &Option<String>) -> bool {
        guard.as_ref().is_none_or(|key| self.met.contains(key))
    }

    /// Those that still have something inside.
    fn sections(&mut self, sections: Vec<Section>) -> Vec<SectionView> {
        let sections = sections.into_iter();
        sections
            .filter_map(|section| self.section(section))
            .collect()
    }

    fn section(&mut self, section: Section) -> Option<SectionView> {
        let content = section.content.into_iter();
        let content: Vec<_> = content.filter_map(|item| self.item(item)).collect();
        let tabs = section.tabs.into_iter();
        let tabs: Vec<_> = tabs.filter_map(|tab| self.tab(tab)).collect();
        let empty = content.is_empty() && tabs.is_empty();
        (!empty).then_some(SectionView {
            key: section.key,
            width: section.width,
            arrangement: section.arrangement,
            content,
            tabs,
        })
    }

    fn item(&mut self, item: Item) -> Option<ItemView> {
        match item {
            Item::Section(section) => self.section(section).map(ItemView::Section),
            Item::Supplied { key, size } => {
                let mut supplied = self.screen.supplied.iter();
                let supplied = supplied.find(|supplied| supplied.key == key)?;
                let allowed = supplied.read.is_none_or(|read| self.ctx.allows(read));
                (allowed && (!self.past || supplied.past))
                    .then_some(ItemView::Supplied { key, size })
            }
            Item::Link(link) => self.link(link).map(ItemView::Link),
            Item::List(list) => {
                let record = self.catalogue.record(&list.object).ok()?;
                let allowed = self.ctx.allows(crm_guards::read(record));
                (allowed && !self.past).then_some(ItemView::List(list))
            }
            Item::Widget(placed) => {
                if !self.is_meant(&placed) || self.hidden.contains(&placed.key) {
                    return None;
                }
                let widget = &self.widgets[&placed.widget];
                Some(ItemView::Widget(WidgetView {
                    key: placed.key,
                    labels: widget.labels.clone(),
                    component: widget.component.clone(),
                    form: check::find(self.components, &widget.component)
                        .ok()
                        .and_then(|component| Some(component.form.as_ref()?.id)),
                    object: widget.object.clone(),
                    opens: widget.definition.opens,
                    size: placed.size,
                    tabs: placed.tabs,
                }))
            }
        }
    }

    /// Not to a page that is gone, nor to one that this person cannot open.
    fn link(&self, link: PageLink) -> Option<LinkView> {
        let target = layout::screen(self.screens, &link.page).ok()?;
        let page = target.page.filter(|page| self.ctx.allows(page.read))?;
        if self.past {
            return None;
        }
        Some(LinkView {
            key: link.key,
            labels: link.labels.unwrap_or_else(|| page.screen.names.into()),
            module: page.module.to_owned(),
            page: pages::key_of(page).to_owned(),
        })
    }

    fn tab(&mut self, tab: Tab) -> Option<TabView> {
        if !self.passes(&tab.guard) {
            return None;
        }
        let sections = self.sections(tab.sections);
        if sections.is_empty() {
            return None;
        }
        self.tabs.insert(tab.key.clone());
        Some(TabView {
            key: tab.key,
            labels: tab.labels,
            sections,
        })
    }

    /// A step only opens a tab that is there.
    fn link_tabs(&self, sections: &mut [SectionView]) {
        for section in sections {
            for item in &mut section.content {
                match item {
                    ItemView::Section(section) => self.link_tabs(std::slice::from_mut(section)),
                    ItemView::Widget(widget) => {
                        widget.tabs.retain(|_, tab| self.tabs.contains(tab));
                    }
                    ItemView::Supplied { .. } | ItemView::Link(_) | ItemView::List(_) => {}
                }
            }
            for tab in &mut section.tabs {
                self.link_tabs(&mut tab.sections);
            }
        }
    }
}

/// What a widget of a screen shows. A tab protects nothing: only permissions and
/// the records that the person sees do.
pub async fn data(
    tx: &mut TenantTx,
    ctx: &Context,
    components: &[Component],
    screen: &ScreenType,
    key: &str,
    record: Option<Uuid>,
) -> Result<data::Data> {
    let catalogue = Catalogue::load(tx).await?;
    ctx.require(to_open(&catalogue, screen))?;
    let sections = layout::get(tx, screen).await?.sections;
    let placed = layout::placed(&sections).into_iter();
    let placed = placed.into_iter().find(|placed| placed.key == key);
    let placed = placed.ok_or(Error::NotFound)?;
    let widgets = store::by_key(tx, std::slice::from_ref(&placed.widget)).await?;
    let widget = widgets.get(&placed.widget).ok_or(Error::NotFound)?;
    let asker = Asker {
        ctx,
        components,
        catalogue: &catalogue,
        central: screen.screen.object,
        record,
    };
    read(tx, asker, placed, widget).await
}

/// What a widget would show, before it is saved or placed: exactly what this
/// person would see of it from the record. `central`: type of this record, `None` for a
/// screen without any.
pub async fn preview(
    tx: &mut TenantTx,
    ctx: &Context,
    components: &[Component],
    central: Option<&str>,
    draft: WidgetDraft,
    record: Option<Uuid>,
) -> Result<data::Data> {
    let WidgetDraft {
        component,
        object,
        definition,
        from,
        path,
    } = draft;
    let catalogue = Catalogue::load(tx).await?;
    ctx.require(permission(&catalogue, central))?;
    let definition =
        store::check_definition(tx, components, &component, &object, definition).await?;
    let widget = Widget {
        id: Uuid::nil(),
        key: String::new(),
        labels: Labels::default(),
        component,
        object,
        definition: Json(definition),
        version: String::new(),
    };
    let placed = Placed {
        key: String::new(),
        widget: String::new(),
        from,
        path,
        size: Size::default(),
        guard: None,
        hide_when_empty: false,
        tabs: BTreeMap::new(),
    };
    let asker = Asker {
        ctx,
        components,
        catalogue: &catalogue,
        central,
        record,
    };
    read(tx, asker, &placed, &widget).await
}

/// Who asks for what a widget shows, and where.
struct Asker<'a> {
    ctx: &'a Context,
    components: &'a [Component],
    catalogue: &'a Catalogue,
    /// Type of the record that the widget starts from.
    central: Option<&'a str>,
    record: Option<Uuid>,
}

/// What a widget shows from the end of a path, to whoever may follow it.
async fn read(
    tx: &mut TenantTx,
    asker: Asker<'_>,
    placed: &Placed,
    widget: &Widget,
) -> Result<data::Data> {
    let Asker {
        ctx,
        components,
        catalogue,
        central,
        record,
    } = asker;
    let path = check::path(catalogue, components, central, placed, widget)?;
    for read in path.permissions() {
        ctx.require(read)?;
    }
    // Even when everything behind it is seen, an unknown record shows nothing.
    if central.is_some() {
        met(tx, ctx, catalogue, central, record, &[]).await?;
    }
    let asked = data::Asked {
        catalogue,
        ctx,
        component: check::find(components, &widget.component)?,
        widget,
        path: &path,
        from: record.filter(|_| central.is_some()),
    };
    data::read(tx, &asked).await
}

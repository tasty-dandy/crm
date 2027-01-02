//! A screen as it is for one person and one record: without what they may not see,
//! nor what is hidden for this record. What the widgets show is read apart, once
//! they are on the screen: a slow one holds nothing back, and nothing is read for a
//! tab before it is opened.

use std::collections::{BTreeMap, HashMap, HashSet};

use crm_guards::{Catalogue, Conditions};
use crm_kernel::culture::Labels;
use crm_kernel::deeds;
use crm_kernel::screens::ScreenType;
use crm_kernel::{Context, Error, Permission, Result, TenantTx, events};
use serde::Serialize;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::button::{Button, Press};
use crate::component::Component;
use crate::data::Wanted;
use crate::model::{
    Arrangement, Block, Item, PageLink, Placed, RecordList, Section, Size, Tab, Widget,
    WidgetDraft, Width,
};
use crate::path::Path;
use crate::{button, check, data, does, layout, offer, pages, store};

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ScreenPage")]
pub struct Page {
    pub sections: Vec<SectionView>,
    /// Something is placed there, even if this person sees none of it.
    placed: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SectionView {
    key: String,
    /// Shown above, if it has one.
    pub labels: Option<Labels>,
    width: Width,
    arrangement: Arrangement,
    pub content: Vec<ItemView>,
    pub tabs: Vec<TabView>,
}

#[derive(Debug, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum ItemView {
    Section(SectionView),
    Widget(WidgetView),
    Supplied(Block),
    Link(LinkView),
    /// Its records are read apart, with the rights of the person.
    List(RecordList),
}

/// It leads to a page that this person can open.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct LinkView {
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
pub struct TabView {
    key: String,
    pub labels: Labels,
    pub sections: Vec<SectionView>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct WidgetView {
    /// To read what it shows.
    pub key: String,
    pub labels: Labels,
    pub component: String,
    /// The form that the component is, when a tenant wrote it: its code is read apart.
    form: Option<Uuid>,
    /// Type of its records.
    pub object: String,
    /// Key of the guard that they all meet, if there is one.
    guard: Option<String>,
    /// A click opens a record.
    opens: bool,
    /// A button makes one more, for whoever may do so.
    pub adds: Option<AddsView>,
    size: Size,
    /// The tab that each step opens, among those shown.
    tabs: BTreeMap<String, String>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "WidgetAddsView")]
pub struct AddsView {
    pub labels: Labels,
    /// Key of its property that links it to the record of the screen. None if the
    /// screen has no record.
    pub field: Option<String>,
    /// Whether it does something now: the record of the screen may not be ready for it.
    pub met: bool,
    /// Why it does not.
    pub otherwise: Option<Labels>,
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
            labels: None,
            width: Width::Full,
            arrangement: Arrangement::Top,
            content: left_out,
            tabs: Vec::new(),
        });
    }
    let widgets = layout::widgets_of(tx, &sections).await?;
    let met = met(
        tx,
        ctx,
        &catalogue,
        screen.screen.object,
        record,
        &layout::guards(&sections)
            .iter()
            .map(|(_, key)| *key)
            .collect::<Vec<_>>(),
    )
    .await?;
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
    let rights = rights(tx, widgets.values()).await?;
    let mut asked = Vec::new();
    let mut buttons = Vec::new();
    for one in meant {
        // One that means nothing any more says so by itself.
        let widget = &widgets[&one.widget];
        let Ok(path) = check::path(&catalogue, components, screen.screen.object, one, widget)
        else {
            continue;
        };
        if !path.is_seen(ctx) || !is_for(ctx, &catalogue, &rights, widget) {
            shown.hidden.insert(one.key.clone());
        } else if widget.definition.button.is_some() {
            if one.awaited {
                buttons.push((one, widget, path));
            }
        } else if one.hide_when_empty {
            asked.push((one, widget, path));
        }
    }
    let unawaited = unawaited(tx, &buttons, record).await?;
    shown.hidden.extend(unawaited);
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

/// Whether someone has the right to see what is placed there.
fn sees(ctx: &Context, placed: &Placed) -> bool {
    placed.roles.is_empty() || ctx.has_role(&placed.roles)
}

/// The roles that can send each event of the tenant, by its full name.
type Rights = HashMap<String, Vec<Uuid>>;

/// Those of the events that these widgets send.
async fn rights<'a>(
    tx: &mut TenantTx,
    widgets: impl IntoIterator<Item = &'a Widget>,
) -> Result<Rights> {
    let mut widgets = widgets.into_iter();
    if !widgets.any(|one| one.definition.button.is_some()) {
        return Ok(Rights::new());
    }
    let events = crm_schemas::business_events(tx).await?.into_iter();
    Ok(events.map(|one| (one.target(), one.roles)).collect())
}

/// Whether the person has the right to use a widget, once they see its record: a button is for
/// those who can send its event.
fn is_for(ctx: &Context, catalogue: &Catalogue, rights: &Rights, widget: &Widget) -> bool {
    let Some(button) = &widget.definition.button else {
        return true;
    };
    let record = catalogue.record(&widget.object);
    let roles = rights.get(&button.event).map_or(&[][..], Vec::as_slice);
    record.is_ok_and(|record| crm_filling::may_press(ctx, record, roles))
}

/// Keys of the buttons among these whose event nothing waits for from their record, though
/// something listens to it. Each with its event, and where its record is.
async fn unawaited(
    tx: &mut TenantTx,
    buttons: &[(&Placed, &Widget, Path<'_>)],
    record: Option<Uuid>,
) -> Result<HashSet<String>> {
    let mut by_record: HashMap<(&str, Uuid), Vec<(&str, String)>> = HashMap::new();
    for (placed, widget, path) in buttons {
        let button = widget.definition.button.as_ref();
        let event = button.and_then(|one| crm_schemas::event_in(&one.event));
        let (Some(event), Some(record)) = (event, record) else {
            continue;
        };
        if let Some(from) = data::single(tx, path, record).await? {
            let there = by_record.entry((&widget.object, from)).or_default();
            there.push((&placed.key, event.to_owned()));
        }
    }
    let mut all = HashSet::new();
    for (from, there) in by_record {
        let mut events: Vec<_> = there.iter().map(|(_, event)| event.clone()).collect();
        events.sort_unstable();
        events.dedup();
        let awaited = events::awaited(tx, from, &events).await?;
        let hidden = there
            .into_iter()
            .filter(|(_, event)| awaited.get(event) == Some(&false));
        all.extend(hidden.map(|(key, _)| key.to_owned()));
    }
    Ok(all)
}

/// Those of these guards that the record of the screen meets. Fails if the
/// person does not see this record.
async fn met(
    tx: &mut TenantTx,
    ctx: &Context,
    catalogue: &Catalogue,
    central: Option<&str>,
    record: Option<Uuid>,
    guards: &[&str],
) -> Result<HashSet<String>> {
    let Some(object) = central else {
        return Ok(HashSet::new());
    };
    let id = record.ok_or(Error::NotFound)?;
    let mut keys: Vec<_> = guards.iter().map(|&key| key.to_owned()).collect();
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
        !self.past
            && self.widgets.contains_key(&placed.widget)
            && sees(self.ctx, placed)
            && self.passes(&placed.guard)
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
            labels: section.labels,
            width: section.width,
            arrangement: section.arrangement,
            content,
            tabs,
        })
    }

    fn item(&mut self, item: Item) -> Option<ItemView> {
        match item {
            Item::Section(section) => self.section(section).map(ItemView::Section),
            Item::Supplied(block) => {
                let mut supplied = self.screen.supplied.iter();
                let supplied = supplied.find(|supplied| supplied.key == block.key)?;
                let allowed = supplied.read.is_none_or(|read| self.ctx.allows(read));
                let shown = allowed && (!self.past || supplied.past);
                (shown && self.passes(&block.guard)).then_some(ItemView::Supplied(block))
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
                let adds = self.adds(&placed, widget);
                Some(ItemView::Widget(WidgetView {
                    key: placed.key,
                    labels: widget.labels.clone(),
                    component: widget.component.clone(),
                    form: check::find(self.components, &widget.component)
                        .ok()
                        .and_then(|component| Some(component.form.as_ref()?.id)),
                    object: widget.object.clone(),
                    guard: widget.definition.guard.clone(),
                    opens: widget.definition.opens,
                    adds,
                    size: placed.size,
                    tabs: placed.tabs,
                }))
            }
        }
    }

    /// Only if what it makes is then among what the widget shows: on the screen of a
    /// record, it must be linked to this one.
    fn adds(&self, placed: &Placed, widget: &Widget) -> Option<AddsView> {
        let adds = widget.definition.adds.as_ref()?;
        let record = self.catalogue.record(&widget.object).ok()?;
        if !self.ctx.allows(record.write?) {
            return None;
        }
        let field = match self.screen.screen.object {
            None => None,
            Some(central) => {
                let [relation] = placed.path.as_slice() else {
                    return None;
                };
                let link = self.catalogue.way(central, relation).ok()?;
                // A property of what it makes, and not of the record of the screen.
                if !link.many || link.archived {
                    return None;
                }
                Some(link.field.as_ref()?.key.clone())
            }
        };
        let met = self.passes(&placed.add_guard);
        Some(AddsView {
            labels: adds.labels.clone(),
            field,
            met,
            otherwise: placed.add_otherwise.clone().filter(|_| !met),
        })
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
                    ItemView::Supplied(_) | ItemView::Link(_) | ItemView::List(_) => {}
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
    data_from(tx, ctx, components, screen, key, record, Wanted::default()).await
}

/// The same, for other lines than the first ones, or in another order.
pub async fn data_from(
    tx: &mut TenantTx,
    ctx: &Context,
    components: &[Component],
    screen: &ScreenType,
    key: &str,
    record: Option<Uuid>,
    wanted: Wanted,
) -> Result<data::Data> {
    let catalogue = Catalogue::load(tx).await?;
    ctx.require(to_open(&catalogue, screen))?;
    let (placed, widget) = placed_at(tx, screen, key).await?;
    if !sees(ctx, &placed) {
        return Err(Error::forbidden(crm_filling::Reason::RoleNotAllowed));
    }
    let asker = Asker {
        ctx,
        components,
        catalogue: &catalogue,
        central: screen.screen.object,
        record,
        tries: false,
        wanted,
    };
    read(tx, asker, &placed, &widget).await
}

/// What is placed there on a screen, under this key.
async fn placed_at(tx: &mut TenantTx, screen: &ScreenType, key: &str) -> Result<(Placed, Widget)> {
    let sections = layout::get(tx, screen).await?.sections;
    let mut placed = layout::placed(&sections).into_iter();
    let placed = placed.find(|placed| placed.key == key).cloned();
    let placed = placed.ok_or(Error::NotFound)?;
    let mut widgets = store::by_key(tx, std::slice::from_ref(&placed.widget)).await?;
    let widget = widgets.remove(&placed.widget).ok_or(Error::NotFound)?;
    Ok((placed, widget))
}

pub async fn widget_at(tx: &mut TenantTx, screen: &ScreenType, key: &str) -> Result<Widget> {
    Ok(placed_at(tx, screen, key).await?.1)
}

/// The button that is placed there.
pub async fn button_at(tx: &mut TenantTx, screen: &ScreenType, key: &str) -> Result<Button> {
    let (_, widget) = placed_at(tx, screen, key).await?;
    let button = widget.definition.0.button;
    button.ok_or(Error::NotFound)
}

/// Someone presses a button of a screen, on the page of this record. Refused wherever the
/// page does not show it to them.
pub async fn press(
    tx: &mut TenantTx,
    ctx: &Context,
    components: &[Component],
    screen: &ScreenType,
    key: &str,
    record: Uuid,
    press: Press,
) -> Result<()> {
    let catalogue = Catalogue::load(tx).await?;
    ctx.require(to_open(&catalogue, screen))?;
    let (placed, widget) = placed_at(tx, screen, key).await?;
    let button = widget.definition.button.as_ref().ok_or(Error::NotFound)?;
    let central = screen.screen.object;
    let path = check::path(&catalogue, components, central, &placed, &widget)?;
    for read in path.permissions() {
        ctx.require(read)?;
    }
    let guards = placed.guard.as_deref().into_iter().collect::<Vec<_>>();
    let met = met(tx, ctx, &catalogue, central, Some(record), &guards).await?;
    if guards.iter().any(|guard| !met.contains(*guard)) {
        return Err(Error::NotFound);
    }
    let from = data::single(tx, &path, record).await?;
    let from = from.ok_or(Error::NotFound)?;
    let act = does::act_of(&widget.key);
    let how = (act.as_str(), placed.awaited);
    button::press(tx, &catalogue, (&widget.object, from), how, button, press).await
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
        awaited: false,
        roles: Vec::new(),
        add_guard: None,
        add_otherwise: None,
        tabs: BTreeMap::new(),
    };
    let asker = Asker {
        ctx,
        components,
        catalogue: &catalogue,
        central,
        record,
        tries: true,
        wanted: Wanted::default(),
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
    /// They are setting it: it is shown even if it is for others.
    tries: bool,
    wanted: Wanted,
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
        tries,
        wanted,
    } = asker;
    let path = check::path(catalogue, components, central, placed, widget)?;
    for read in path.permissions() {
        ctx.require(read)?;
    }
    // Even when everything behind it is seen, an unknown record shows nothing.
    if central.is_some() {
        met(tx, ctx, catalogue, central, record, &[]).await?;
    }
    if let Some(button) = &widget.definition.button {
        let rights = rights(tx, [widget]).await?;
        let from = match record {
            Some(record) if tries || is_for(ctx, catalogue, &rights, widget) => {
                data::single(tx, &path, record).await?
            }
            _ => None,
        };
        let button = match from {
            Some(id) => {
                let pause = deeds::pause(tx).await?;
                let action = does::press(&placed.key, &widget.labels, pause.as_ref());
                let button = (button, action);
                Some(button::view(tx, catalogue, (&widget.object, id), button).await?)
            }
            None => None,
        };
        return Ok(data::Data::Button { button });
    }
    let asked = data::Asked {
        catalogue,
        ctx,
        component: check::find(components, &widget.component)?,
        widget,
        path: &path,
        from: record.filter(|_| central.is_some()),
        wanted,
    };
    data::read(tx, &asked).await
}

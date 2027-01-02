//! What is on each screen, as the tenant arranged it.

use std::collections::{HashMap, HashSet};

use crm_guards::{Catalogue, GUARD, Via};
use crm_kernel::auth::{self, ROLE};
use crm_kernel::culture::{self, Culture};
use crm_kernel::measures::{self, OF_STEP, OF_WORKFLOW};
use crm_kernel::records::RELATION;
use crm_kernel::screens::ScreenType;
use crm_kernel::structure::MODULE;
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Error, Result, SettingsState, TenantTx, events};
use serde_json::{Value, json};
use sqlx::types::Json;
use uuid::Uuid;

use crate::check::{self, Element};
use crate::component::Component;
use crate::model::{
    Arrangement, Block, Item, Kept, Layout, LayoutInput, LayoutView, Placed, Section, Whole,
    WidgetChange, Width,
};
use crate::objects::{LAYOUT_CHANGED, LAYOUT_RESET, PAGE, SCREEN_LAYOUT};
use crate::store::PROPERTY;
use crate::{Reason, WIDGET, does, pages, store};

#[derive(sqlx::FromRow)]
pub struct Saved {
    pub id: Uuid,
    pub screen: String,
    definition: Json<Value>,
    /// Changes with it, and only then.
    version: String,
}

const COLUMNS: &str = "id, screen, definition, md5(definition::text) AS version";

impl Saved {
    pub fn sections(&self) -> Option<Vec<Section>> {
        self.whole()?.sections
    }

    pub fn whole(&self) -> Option<Whole> {
        match serde_json::from_value::<Kept>(self.definition.0.clone()) {
            Ok(kept) => Some(kept.whole()),
            // Settings that came from elsewhere: the screen still opens.
            Err(error) => {
                tracing::error!(screen = self.screen, %error, "unreadable layout");
                None
            }
        }
    }

    /// Not when it only keeps the place of what is archived.
    fn is_arranged(&self) -> bool {
        self.whole().is_none_or(|whole| whole.sections.is_some())
    }
}

pub async fn all(tx: &mut TenantTx) -> Result<Vec<Saved>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM widgets.layouts ORDER BY id"
    )))
    .fetch_all(tx.conn())
    .await?)
}

pub async fn saved(tx: &mut TenantTx, screen: &str) -> Result<Option<Saved>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM widgets.layouts WHERE screen = $1"
    )))
    .bind(screen)
    .fetch_optional(tx.conn())
    .await?)
}

/// The name of a section was a single text, in the language of the tenant: see the
/// migration `0006_section_names.sql`, that does the same.
pub fn upgrade(state: &mut SettingsState) {
    let company = state.get("kernel.settings").and_then(|rows| rows.first());
    let culture = company.and_then(|row| row["culture"].as_str()?.parse().ok());
    let language = culture.unwrap_or(Culture::DEFAULT).language().code();
    for layout in state.get_mut("widgets.layouts").into_iter().flatten() {
        with_labels(&mut layout["definition"], language);
    }
}

fn with_labels(part: &mut Value, language: &str) {
    match part {
        Value::Array(parts) => {
            for part in parts {
                with_labels(part, language);
            }
        }
        Value::Object(part) => {
            for (_, part) in part.iter_mut() {
                with_labels(part, language);
            }
            // Nothing else is arranged and has a width.
            if part.contains_key("width")
                && part.contains_key("arrangement")
                && let Some(name) = part.remove("name")
            {
                part.insert("labels".to_owned(), json!({ language: name }));
            }
        }
        _ => {}
    }
}

/// The layout of a screen, if someone arranged it.
pub fn id_of(layouts: &[Saved], screen: &str) -> Option<Uuid> {
    let mut layouts = layouts.iter();
    layouts
        .find(|saved| saved.screen == screen && saved.is_arranged())
        .map(|saved| saved.id)
}

/// What was arranged on a screen, if anything was.
pub fn sections_of(layouts: &[Saved], screen: &str) -> Option<Vec<Section>> {
    let mut layouts = layouts.iter();
    layouts.find(|saved| saved.screen == screen)?.sections()
}

/// The screen that has this key.
pub fn screen<'a>(screens: &'a [ScreenType], key: &str) -> Result<&'a ScreenType> {
    let mut screens = screens.iter();
    let found = screens.find(|screen| screen.screen.key == key);
    found.ok_or(Error::NotFound)
}

pub async fn get(tx: &mut TenantTx, screen: &ScreenType) -> Result<Layout> {
    let saved = saved(tx, screen.screen.key).await?;
    let saved = saved.filter(Saved::is_arranged);
    let whole = saved.as_ref().and_then(Saved::whole).unwrap_or_default();
    let Whole {
        sections,
        mut removed,
        ..
    } = whole;
    let mut sections = sections.unwrap_or_else(|| original(screen));
    let unseen = unseen(tx, screen).await?;
    if !unseen.is_empty() {
        take_out(&mut sections, &unseen);
        removed.retain(|key| !unseen.contains(key));
    }
    Ok(Layout {
        id: saved.as_ref().map(|saved| saved.id),
        sections,
        removed,
        version: saved.map(|saved| saved.version),
    })
}

/// The same, with when it was arranged last, and what can be done with it.
pub async fn view(tx: &mut TenantTx, screen: &ScreenType, layout: Layout) -> Result<LayoutView> {
    let changed = match layout.id {
        Some(id) => store::last_change(tx, id).await?,
        None => None,
    };
    let (customize, reset) = match screen.page {
        // It is saved whole, with who sees it.
        Some(_) => (None, None),
        None => does::of_layout(tx, &layout).await?,
    };
    // Nobody makes the reports again from nothing.
    let reset = match screen.screen.object {
        Some(_) => reset,
        None => None,
    };
    Ok(LayoutView {
        layout,
        changed,
        customize,
        reset,
    })
}

/// The screen as it comes: what the modules supply, in a wide column and a narrow
/// one. A page that a tenant made is empty, and that of the reports has room for them.
pub fn original(screen: &ScreenType) -> Vec<Section> {
    if screen.page.is_some() {
        return Vec::new();
    }
    let column = |key: &str, width, aside| Section {
        key: key.to_owned(),
        labels: None,
        width,
        arrangement: Arrangement::Top,
        content: (screen.supplied.iter())
            .filter(|supplied| supplied.aside == aside)
            .map(|supplied| self::supplied(supplied.key))
            .collect(),
        tabs: Vec::new(),
    };
    if screen.screen.object.is_none() {
        return vec![column("main", Width::Full, false)];
    }
    vec![
        column("main", Width::TwoThirds, false),
        column("aside", Width::Third, true),
    ]
}

fn supplied(key: &str) -> Item {
    Item::Supplied(Block {
        key: key.to_owned(),
        ..Block::default()
    })
}

/// Keys of what the modules supply on this screen and whoever asks may not know of.
async fn unseen(tx: &mut TenantTx, screen: &ScreenType) -> Result<HashSet<String>> {
    let looking = events::look_as_them(tx);
    let all = tx.screens().await;
    looking.over(tx);
    let all = all?;
    let Ok(whole) = self::screen(&all, screen.screen.key) else {
        return Ok(HashSet::new());
    };
    let known: HashSet<&str> = screen.supplied.iter().map(|one| one.key).collect();
    let keys = whole.supplied.iter().map(|one| one.key);
    let unseen = keys.filter(|key| !known.contains(key));
    Ok(unseen.map(str::to_owned).collect())
}

/// Something taken out of a screen: the section where it was, what was before it there, the
/// nearest one first, and itself.
type TakenOut = (String, Vec<String>, Item);

/// Takes what has these keys out of the sections.
fn take_out(sections: &mut [Section], keys: &HashSet<String>) -> Vec<TakenOut> {
    let mut taken = Vec::new();
    for section in sections {
        let mut before: Vec<String> = Vec::new();
        for mut item in std::mem::take(&mut section.content) {
            let key = item.key().to_owned();
            if matches!(item, Item::Supplied(_)) && keys.contains(&key) {
                let near = before.iter().rev().cloned().collect();
                taken.push((section.key.clone(), near, item));
            } else {
                if let Item::Section(inner) = &mut item {
                    taken.extend(take_out(std::slice::from_mut(inner), keys));
                }
                section.content.push(item);
            }
            before.push(key);
        }
        for tab in &mut section.tabs {
            taken.extend(take_out(&mut tab.sections, keys));
        }
    }
    taken
}

/// Puts it back where it was, next to what was before it. Without its section, it goes to the
/// end of the screen: see [`left_out`].
fn put_back(sections: &mut [Section], taken: &[TakenOut]) {
    for section in sections {
        for (_, before, item) in taken.iter().filter(|(of, ..)| *of == section.key) {
            let place = before.iter().find_map(|key| {
                let mut there = section.content.iter();
                there.position(|one| one.key() == key)
            });
            let place = place.map_or(0, |place| place + 1);
            section.content.insert(place, item.clone());
        }
        for item in &mut section.content {
            if let Item::Section(inner) = item {
                put_back(std::slice::from_mut(inner), taken);
            }
        }
        for tab in &mut section.tabs {
            put_back(&mut tab.sections, taken);
        }
    }
}

/// What the modules supply and nobody placed, to put at the end of the screen.
pub fn left_out(screen: &ScreenType, layout: &Layout) -> Vec<Item> {
    let placed = supplied_in(&layout.sections);
    let left = screen.supplied.iter().filter(|one| {
        !placed.contains(&one.key) && !layout.removed.iter().any(|key| key == one.key)
    });
    left.map(|one| supplied(one.key)).collect()
}

fn supplied_in(sections: &[Section]) -> Vec<&str> {
    let mut placed = Vec::new();
    check::each(sections, &mut |element, _| {
        if let Element::Supplied(block) = element {
            placed.push(block.key.as_str());
        }
    });
    placed
}

/// The screens that cannot be saved again as they are.
pub async fn unsound(tx: &mut TenantTx, components: &[Component]) -> Result<Vec<Usage>> {
    let screens = tx.screens().await?;
    let mut unsound = Vec::new();
    for saved in all(tx).await? {
        // Of what is archived: nobody sees it.
        let Ok(screen) = screen(&screens, &saved.screen) else {
            continue;
        };
        let Some(mut sections) = saved.sections() else {
            continue;
        };
        match check_all(tx, components, screen, &mut sections).await {
            Ok(()) => {}
            Err(Error::Database(error)) => return Err(Error::Database(error)),
            Err(_) => unsound.push(Usage {
                object: SCREEN_LAYOUT,
                id: saved.id,
                labels: screen.screen.names.into(),
            }),
        }
    }
    Ok(unsound)
}

/// All the widgets placed there.
pub fn placed(sections: &[Section]) -> Vec<&Placed> {
    let mut placed = Vec::new();
    check::each(sections, &mut |element, _| {
        if let Element::Widget(widget) = element {
            placed.push(widget);
        }
    });
    placed
}

/// The screens of the pages that something there leads to.
pub fn linked(sections: &[Section]) -> Vec<&str> {
    let mut linked = Vec::new();
    check::each(sections, &mut |element, _| {
        if let Element::Link(link) = element {
            linked.push(link.page.as_str());
        }
    });
    linked
}

/// The types of the records that something there lists.
pub fn listed(sections: &[Section]) -> Vec<&str> {
    let mut listed = Vec::new();
    check::each(sections, &mut |element, _| {
        if let Element::List(list) = element {
            listed.push(list.object.as_str());
        }
    });
    listed
}

pub async fn widgets_of(
    tx: &mut TenantTx,
    sections: &[Section],
) -> Result<HashMap<String, crate::model::Widget>> {
    let mut keys: Vec<_> = placed(sections)
        .iter()
        .map(|placed| placed.widget.clone())
        .collect();
    keys.sort();
    keys.dedup();
    store::by_key(tx, &keys).await
}

/// Refuses if someone saved it since it was read. Does nothing if it is already so.
pub async fn save(
    tx: &mut TenantTx,
    components: &[Component],
    screen: &ScreenType,
    LayoutInput {
        version,
        mut sections,
        mut removed,
        widgets,
    }: LayoutInput,
) -> Result<Layout> {
    // What it relies on stays, and nobody else saves it meanwhile.
    uses::lock(tx).await?;
    check_version(tx, screen, version).await?;
    let mut changed = Vec::new();
    for (i, change) in widgets.into_iter().enumerate() {
        let named = match &change {
            WidgetChange::New { widget } => widget.key.clone(),
            WidgetChange::Changed { .. } => None,
        };
        let is_new = matches!(change, WidgetChange::New { .. });
        let saved = store::save_with(tx, components, change).await;
        let saved = saved.map_err(|error| error.within(&format!("widgets[{i}].widget")))?;
        match named {
            Some(named) if named != saved.key => rename(&mut sections, &named, &saved.key),
            _ => {}
        }
        if !is_new {
            changed.push(saved.key);
        }
    }
    removed.retain(|key| {
        let known = screen.supplied.iter().any(|one| one.key == key);
        known && !supplied_in(&sections).contains(&key.as_str())
    });
    check_all(tx, components, screen, &mut sections).await?;
    check_roles(tx, &sections).await?;
    let aside = saved(tx, screen.screen.key).await?;
    let mut aside = aside.and_then(|saved| saved.whole()).unwrap_or_default();
    // Whoever saves does not know of it: others still find it where it was.
    let unseen = unseen(tx, screen).await?;
    if !unseen.is_empty() {
        let was = aside.sections.get_or_insert_with(|| original(screen));
        put_back(&mut sections, &take_out(was, &unseen));
        let was = aside.removed.iter();
        removed.extend(was.filter(|key| unseen.contains(*key)).cloned());
    }
    removed.sort();
    removed.dedup();
    let kept = Whole {
        sections: Some(sections),
        removed,
        aside: aside.aside,
    };
    keep(tx, screen.screen.key, kept).await?;
    // The other screens that have them.
    for key in changed {
        let checked = check_with_widget(tx, components, &key).await;
        checked.map_err(|error| error.within("elsewhere"))?;
    }
    get(tx, screen).await
}

/// Writes it, if it is not already so.
pub async fn keep(tx: &mut TenantTx, screen: &str, whole: Whole) -> Result<()> {
    let id: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO widgets.layouts AS l (id, screen, definition) VALUES ($1, $2, $3)
         ON CONFLICT (screen) DO UPDATE SET definition = excluded.definition
         WHERE l.definition <> excluded.definition
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(screen)
    .bind(Json(Kept::from(whole)))
    .fetch_optional(tx.conn())
    .await?;
    match id {
        Some(id) => events::record(tx, LAYOUT_CHANGED, id).await,
        None => Ok(()),
    }
}

/// A widget has another key than the one that the sections name.
fn rename(sections: &mut [Section], from: &str, to: &str) {
    for section in sections {
        for item in &mut section.content {
            match item {
                Item::Section(section) => rename(std::slice::from_mut(section), from, to),
                Item::Widget(placed) if placed.widget == from => placed.widget = to.to_owned(),
                Item::Widget(_) | Item::Supplied(_) | Item::Link(_) | Item::List(_) => {}
            }
        }
        for tab in &mut section.tabs {
            rename(&mut tab.sections, from, to);
        }
    }
}

/// The screen is as it comes again. What is archived still knows its place there.
pub async fn reset(tx: &mut TenantTx, screen: &ScreenType, version: String) -> Result<()> {
    uses::lock(tx).await?;
    check_version(tx, screen, Some(version)).await?;
    let saved = saved(tx, screen.screen.key).await?.ok_or(Error::NotFound)?;
    let aside = saved.whole().unwrap_or_default().aside;
    if aside.is_empty() {
        return forget(tx, saved.id).await;
    }
    let left = Whole {
        aside,
        ..Whole::default()
    };
    sqlx::query("UPDATE widgets.layouts SET definition = $2 WHERE id = $1")
        .bind(saved.id)
        .bind(Json(Kept::from(left)))
        .execute(tx.conn())
        .await?;
    events::record(tx, LAYOUT_RESET, saved.id).await
}

pub async fn forget(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    sqlx::query("DELETE FROM widgets.layouts WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(tx, LAYOUT_RESET, id).await
}

/// The page goes away, with what was arranged on it.
pub async fn clear(tx: &mut TenantTx, screen: &ScreenType) -> Result<()> {
    uses::lock(tx).await?;
    match saved(tx, screen.screen.key).await? {
        Some(saved) => forget(tx, saved.id).await,
        None => Ok(()),
    }
}

async fn check_version(
    tx: &mut TenantTx,
    screen: &ScreenType,
    version: Option<String>,
) -> Result<()> {
    let now = saved(tx, screen.screen.key).await?;
    let now = now.filter(Saved::is_arranged);
    if now.as_ref().map(|saved| &saved.version) == version.as_ref() {
        return Ok(());
    }
    let by = match now {
        Some(saved) => store::author(tx, saved.id).await?,
        // Back to how it comes: nothing tells whose it was.
        None => None,
    };
    Err(Error::conflict(Reason::LayoutChanged { by }))
}

/// The same as [`check_sections`], with the guards on the record of the screen.
pub async fn check_all(
    tx: &mut TenantTx,
    components: &[Component],
    screen: &ScreenType,
    sections: &mut [Section],
) -> Result<()> {
    check_sections(tx, components, screen, sections).await?;
    match screen.screen.object {
        Some(object) => crm_guards::check_all(tx, object, &guards(sections)).await,
        None => Ok(()),
    }
}

/// Key of the module of the tenant that a screen comes with: it only shows what
/// this one needs.
pub fn module_of(screen: &ScreenType) -> Option<&'static str> {
    let page = screen.page.map(|page| page.module);
    page.or_else(|| crm_schemas::module_of(screen.screen.object?))
}

async fn check_sections(
    tx: &mut TenantTx,
    components: &[Component],
    screen: &ScreenType,
    sections: &mut [Section],
) -> Result<()> {
    let language = culture::reference(tx).await?.language();
    let widgets = widgets_of(tx, sections).await?;
    if let Some(module) = module_of(screen) {
        let needs = crm_schemas::needs_of(tx, module).await?;
        pages::check_reach(module, &needs, sections, |key| {
            widgets.get(key).map(pages::uses)
        })?;
    }
    let catalogue = Catalogue::load(tx).await?;
    let screens = tx.screens().await?;
    let pages = screens.iter().filter(|screen| screen.page.is_some());
    let pages = pages.map(|page| page.screen.key).collect();
    let properties = crm_schemas::fields_by_target(tx).await?;
    let layout = check::Layout {
        catalogue: &catalogue,
        properties: &properties,
        components,
        screen,
        widgets: &widgets,
        pages: &pages,
        language,
    };
    layout.check(sections)
}

/// A widget changed: the screens that have it must still mean something.
pub async fn check_with_widget(
    tx: &mut TenantTx,
    components: &[Component],
    key: &str,
) -> Result<()> {
    let screens = tx.screens().await?;
    for saved in all(tx).await? {
        let Some(mut sections) = saved.sections() else {
            continue;
        };
        let has_it = placed(&sections).iter().any(|placed| placed.widget == key);
        let screen = screen(&screens, &saved.screen);
        if let (true, Ok(screen)) = (has_it, screen) {
            // A step that is gone opens nothing any more: the screen still holds.
            unlink(&mut sections, key);
            check_sections(tx, components, screen, &mut sections).await?;
        }
    }
    Ok(())
}

/// Without the tabs that the steps of a widget open.
fn unlink(sections: &mut [Section], widget: &str) {
    for section in sections {
        for item in &mut section.content {
            match item {
                Item::Section(section) => unlink(std::slice::from_mut(section), widget),
                Item::Widget(placed) if placed.widget == widget => placed.tabs.clear(),
                Item::Widget(_) | Item::Supplied(_) | Item::Link(_) | Item::List(_) => {}
            }
        }
        for tab in &mut section.tabs {
            unlink(&mut tab.sections, widget);
        }
    }
}

/// The guards on the record of the screen, with where they are.
pub fn guards(sections: &[Section]) -> Vec<(String, &str)> {
    let mut guards = Vec::new();
    check::each(sections, &mut |element, path| {
        let guard = match element {
            Element::Widget(placed) => placed.guard.as_deref(),
            Element::Tab(tab) => tab.guard.as_deref(),
            Element::Supplied(block) => block.guard.as_deref(),
            Element::Link(_) | Element::List(_) => None,
        };
        if let Some(key) = guard {
            guards.push((format!("{path}.guard"), key));
        }
        if let Element::Widget(Placed {
            add_guard: Some(key),
            ..
        }) = element
        {
            guards.push((format!("{path}.add_guard"), key));
        }
    });
    guards
}

/// Only to save: settings that come from elsewhere can name a role that is not here, and
/// nobody but an administrator sees the widget then.
async fn check_roles(tx: &mut TenantTx, sections: &[Section]) -> Result<()> {
    let mut all = Vec::new();
    check::each(sections, &mut |element, path| {
        if let Element::Widget(placed) = element
            && !placed.roles.is_empty()
        {
            all.push((path.to_owned(), placed.roles.clone()));
        }
    });
    for (path, roles) in all {
        let checked = auth::check_roles(tx, &roles).await;
        checked.map_err(|error| error.within(&path))?;
    }
    Ok(())
}

/// The screens that have a widget.
pub fn with_widget(layouts: &[Saved], screens: &[ScreenType], key: &str) -> Vec<Usage> {
    using(layouts, screens, |_, sections| {
        placed(sections).iter().any(|placed| placed.widget == key)
    })
}

fn using(
    layouts: &[Saved],
    screens: &[ScreenType],
    uses: impl Fn(&ScreenType, &[Section]) -> bool,
) -> Vec<Usage> {
    let usage = |saved: &Saved| {
        // Of a module that is not there any more: nobody sees it.
        let screen = screen(screens, &saved.screen).ok()?;
        let used = uses(screen, &saved.sections()?);
        used.then(|| Usage {
            object: SCREEN_LAYOUT,
            id: saved.id,
            labels: screen.screen.names.into(),
        })
    };
    layouts.iter().filter_map(usage).collect()
}

/// The screens that rely on a widget, a guard, a relation of a type of record, a link
/// between two or a property that a list shows, those that lead to a page, and those of the objects of a module
/// that use one it needs.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    if !matches!(
        setting.kind,
        WIDGET | GUARD | RELATION | PROPERTY | MODULE | PAGE | ROLE | OF_WORKFLOW | OF_STEP
    ) {
        return Ok(Vec::new());
    }
    let layouts = all(tx).await?;
    if layouts.is_empty() {
        return Ok(Vec::new());
    }
    let screens = tx.screens().await?;
    Ok(match setting.kind {
        WIDGET => with_widget(&layouts, &screens, setting.key),
        GUARD => using(&layouts, &screens, |_, sections| {
            guards(sections).iter().any(|(_, key)| *key == setting.key)
        }),
        OF_WORKFLOW | OF_STEP => using(&layouts, &screens, |_, sections| {
            let mut told = false;
            check::each(sections, &mut |element, _| {
                if let Element::List(list) = element {
                    let mut chosen = list.columns.iter().flatten();
                    told |= chosen.any(|key| measures::relies_on(key, None, setting));
                }
            });
            told
        }),
        ROLE => {
            let id: Option<Uuid> = setting.key.parse().ok();
            using(&layouts, &screens, |_, sections| {
                let mut placed = placed(sections).into_iter();
                id.is_some_and(|id| placed.any(|one| one.roles.contains(&id)))
            })
        }
        PAGE => using(&layouts, &screens, |_, sections| {
            linked(sections).contains(&setting.key)
        }),
        MODULE => {
            let widgets = store::all(tx).await?;
            let uses = |key: &str| widgets.iter().find(|one| one.key == key).map(pages::uses);
            using(&layouts, &screens, |screen, sections| {
                // Pages answer for themselves.
                screen.page.is_none()
                    && module_of(screen) == Some(setting.within)
                    && pages::modules_on(sections, uses).contains(setting.key)
            })
        }
        _ => {
            let catalogue = Catalogue::load(tx).await?;
            using(&layouts, &screens, |screen, sections| {
                let follows = placed(sections).into_iter().any(|placed| {
                    let start = check::start(screen.screen.object, placed);
                    start.is_ok_and(|start| follows(&catalogue, start, &placed.path, setting))
                });
                follows || tells(&catalogue, screen, sections, setting)
            })
        }
    })
}

/// Whether the columns chosen for a list, or the fields for what a module supplies,
/// have a property.
fn tells(
    catalogue: &Catalogue,
    screen: &ScreenType,
    sections: &[Section],
    property: &Setting<'_>,
) -> bool {
    if property.kind != PROPERTY {
        return false;
    }
    let mut told = false;
    check::each(sections, &mut |element, _| {
        let (target, chosen) = match element {
            Element::List(list) => {
                let record = catalogue.record(&list.object).ok();
                let properties = record.and_then(|record| record.object.properties.as_ref());
                (properties.map(|all| all.target), &list.columns)
            }
            Element::Supplied(block) => (check::fields_of(screen, &block.key), &block.fields),
            _ => return,
        };
        let mut chosen = chosen.iter().flatten();
        told |= target == Some(property.within) && chosen.any(|key| key == property.key);
    });
    told
}

/// Whether a path goes through a relation, or a link in the records of the tenant.
fn follows(catalogue: &Catalogue, start: &str, path: &[String], relation: &Setting<'_>) -> bool {
    let mut object = start;
    for key in path {
        let Ok(link) = catalogue.way(object, key) else {
            return false;
        };
        let is_it = match &link.field {
            Some(field) if relation.kind == PROPERTY => {
                field.target == relation.within && field.key == relation.key
            }
            None if relation.kind == RELATION => object == relation.within && key == relation.key,
            _ => false,
        };
        if is_it {
            return true;
        }
        let Via::Records { object: to, .. } = link.via else {
            return false;
        };
        object = to;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_someone_does_not_see_goes_back_to_its_place() {
        let sections = |keys: &[&str], inner: &[&str]| -> Vec<Section> {
            let one = |key: &&str| json!({ "type": "supplied", "key": key });
            let section = |key: &str, content: Vec<Value>| json!({ "key": key, "width": "full", "arrangement": "top", "content": content });
            let mut inner = section("inner", inner.iter().map(one).collect());
            inner["type"] = json!("section");
            let mut content: Vec<_> = keys.iter().map(one).collect();
            content.push(inner);
            serde_json::from_value(json!([section("main", content)])).unwrap()
        };
        let told = |sections: &[Section]| serde_json::to_value(sections).unwrap();
        let hidden = HashSet::from(["terms".to_owned(), "secret".to_owned()]);
        let all = sections(&["a", "terms", "b"], &["secret", "c"]);

        let mut seen = all.clone();
        let taken = take_out(&mut seen, &hidden);
        assert_eq!(told(&seen), told(&sections(&["a", "b"], &["c"])));
        put_back(&mut seen, &taken);
        assert_eq!(told(&seen), told(&all));

        // It follows what was before it, wherever that goes.
        let mut moved = sections(&["b", "a"], &["c"]);
        put_back(&mut moved, &taken);
        let expected = sections(&["b", "a", "terms"], &["secret", "c"]);
        assert_eq!(told(&moved), told(&expected));
    }

    #[test]
    fn the_name_of_a_section_gets_a_language() {
        let section = |more: Value| {
            let mut section = json!({ "key": "a", "width": "full", "arrangement": "top" });
            let more = more.as_object().unwrap().clone();
            section.as_object_mut().unwrap().extend(more);
            section
        };
        let layout = |name: Value| {
            let inner = section(name.clone());
            let tabs = json!([{ "key": "t", "labels": { "de": "T" }, "sections": [inner] }]);
            let mut outer = section(name);
            outer["tabs"] = tabs;
            let item = json!({ "type": "supplied", "key": "name" });
            json!([outer, section(json!({ "content": [item] }))])
        };
        let of = |definition: Value| {
            SettingsState::from([
                (
                    "kernel.settings".to_owned(),
                    vec![json!({ "culture": "de-DE" })],
                ),
                (
                    "widgets.layouts".to_owned(),
                    vec![json!({ "definition": definition })],
                ),
            ])
        };
        let now = of(layout(json!({ "labels": { "de": "Zahlen" } })));
        let mut state = of(layout(json!({ "name": "Zahlen" })));
        upgrade(&mut state);
        assert_eq!(state, now);
        upgrade(&mut state);
        assert_eq!(state, now, "nothing is left to do");
        let sections = now["widgets.layouts"][0]["definition"].clone();
        assert!(serde_json::from_value::<Vec<Section>>(sections).is_ok());
    }
}

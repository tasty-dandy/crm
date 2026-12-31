//! The pages that a tenant makes in its modules, from no record. What is on them
//! is a layout like that of the other screens, and their only right is to be
//! opened: each widget still needs its own.

use std::collections::{BTreeSet, HashMap};
use std::sync::{LazyLock, Mutex, PoisonError};

use crm_guards::Catalogue;
use crm_kernel::culture::{self, Labels, Language};
use crm_kernel::screens::Screen;
use crm_kernel::structure::MODULE;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{
    Context, Error, OWN_PREFIX, OwnPage, Permission, Reason as Common, Result, SettingsState,
    TenantTx, Whole, auth, events,
};
use crm_schemas::{MAX_OBJECT_KEY as MAX_LENGTH, is_key};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::component::Component;
use crate::model::{Item, Kept, LayoutInput, Section, Widget};
use crate::objects::{PAGE, PAGE_CREATED, PAGE_DELETED, PAGE_UPDATED};
use crate::{LAYOUTS, PAGES, Reason, WIDGETS, layout, reach, store};

/// Between the module and the key of a page. No object has such a name.
const MARK: &str = ":page:";

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Page {
    id: Uuid,
    module: String,
    key: String,
    #[sqlx(json)]
    labels: Labels,
    in_menu: bool,
    follows: Option<String>,
    /// Changes with it, and only then.
    version: String,
}

const COLUMNS: &str = "id, module, key, labels, in_menu, follows,
     md5(concat_ws(' ', labels, in_menu, follows)) AS version";

/// A page of a module, for those who open it and those who set it.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "OwnPage")]
pub struct PageView {
    id: Uuid,
    module: String,
    key: String,
    labels: Labels,
    in_menu: bool,
    /// What it comes after in the menu: a type of record, or the screen of another
    /// page. After all of them otherwise.
    follows: Option<String>,
    /// Those that see it, besides the administrator.
    roles: Vec<Uuid>,
    /// Key of its screen.
    screen: &'static str,
    /// Permission to open it.
    read: &'static str,
    /// What it is now, to give back when it is saved.
    version: String,
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "OwnPageInput")]
pub struct PageInput {
    /// Made from its name in English. It never changes.
    key: String,
    labels: Labels,
}

/// What may change once it exists, all at once or not at all.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "OwnPageUpdate")]
pub struct PageUpdate {
    /// The one that was read.
    version: String,
    labels: Labels,
    in_menu: bool,
    follows: Option<String>,
    /// Those that see it, besides the administrator.
    roles: Vec<Uuid>,
    layout: LayoutInput,
}

/// Those told so far, by screen and names: see `own` in the schemas.
static TOLD: LazyLock<Mutex<HashMap<Known, &'static OwnPage>>> = LazyLock::new(Mutex::default);

type Known = (String, [String; 5]);

impl Page {
    fn screen(&self) -> String {
        let Self { module, key, .. } = self;
        format!("{OWN_PREFIX}{module}{MARK}{key}")
    }

    fn told(&self, reference: Language) -> &'static OwnPage {
        let names = crm_schemas::in_all_languages(&self.labels, reference);
        let known = (self.screen(), names);
        // Nothing can be left half-written there.
        let mut told = TOLD.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(page) = told.get(&known) {
            return page;
        }
        let key: &'static str = Box::leak(known.0.clone().into_boxed_str());
        let read = Box::leak(format!("{key}.read").into_boxed_str());
        let page: &'static OwnPage = Box::leak(Box::new(OwnPage {
            module: Box::leak(self.module.clone().into_boxed_str()),
            screen: Screen {
                key,
                names: crm_schemas::lasting(&known.1),
                object: None,
            },
            read: Permission::new(read),
        }));
        told.insert(known, page);
        page
    }
}

pub async fn find_all(tx: &mut TenantTx) -> Result<Vec<Page>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM widgets.pages
         WHERE NOT schemas.is_archived('m_' || module || '.') ORDER BY id"
    )))
    .fetch_all(tx.conn())
    .await?)
}

/// The same, told to the program.
pub async fn all(tx: &mut TenantTx) -> Result<Vec<&'static OwnPage>> {
    let pages = find_all(tx).await?;
    if pages.is_empty() {
        return Ok(Vec::new());
    }
    let reference = culture::reference(tx).await?.language();
    Ok(pages.iter().map(|page| page.told(reference)).collect())
}

async fn view(tx: &mut TenantTx, page: Page, reference: Language) -> Result<PageView> {
    let told = page.told(reference);
    let roles = auth::roles_with(tx, told.read.name()).await?;
    let version = version(&page.version, &roles);
    Ok(PageView {
        id: page.id,
        module: page.module,
        key: page.key,
        labels: page.labels,
        in_menu: page.in_menu,
        follows: page.follows,
        roles,
        screen: told.screen.key,
        read: told.read.name(),
        version,
    })
}

/// Who sees it is a part of what is read, though the roles keep it.
fn version(page: &str, roles: &[Uuid]) -> String {
    let roles: Vec<_> = roles.iter().map(|id| id.simple().to_string()).collect();
    format!("{page}.{}", roles.join("."))
}

/// Those that this person can open, or all of them for whoever arranges screens.
pub async fn views(tx: &mut TenantTx, ctx: &Context) -> Result<Vec<PageView>> {
    let reference = culture::reference(tx).await?.language();
    let mut views = Vec::new();
    for page in find_all(tx).await? {
        if is_known(ctx, page.told(reference)) {
            views.push(view(tx, page, reference).await?);
        }
    }
    Ok(views)
}

/// Whether this person may know that there is such a page.
pub fn is_known(ctx: &Context, page: &OwnPage) -> bool {
    ctx.allows(crm_schemas::WRITE) || ctx.allows(page.read)
}

pub async fn create(tx: &mut TenantTx, module: String, input: PageInput) -> Result<PageView> {
    crm_schemas::check_module(tx, &module).await?;
    let reference = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", reference)?;
    let all = find_all(tx).await?;
    check_key(&module, &input.key, &all)?;
    check_names(tx, &module, &labels, None).await?;
    let page: Page = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "INSERT INTO widgets.pages (id, module, key, labels, in_menu)
         VALUES ($1, $2, $3, $4, true) RETURNING {COLUMNS}"
    )))
    .bind(Uuid::now_v7())
    .bind(module)
    .bind(input.key)
    .bind(Json(labels))
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, PAGE_CREATED, page.id).await?;
    view(tx, page, reference).await
}

async fn find(tx: &mut TenantTx, module: &str, key: &str) -> Result<Page> {
    let mut all = find_all(tx).await?.into_iter();
    let found = all.find(|page| page.module == module && page.key == key);
    found.ok_or(Error::NotFound)
}

/// Refuses if someone changed any part of it since it was read.
pub async fn update(
    tx: &mut TenantTx,
    components: &[Component],
    (module, key): (&str, &str),
    input: PageUpdate,
) -> Result<PageView> {
    let reference = culture::reference(tx).await?.language();
    let before = find(tx, module, key).await?;
    let told = before.told(reference);
    let roles = auth::roles_with(tx, told.read.name()).await?;
    if version(&before.version, &roles) != input.version {
        // Whoever changed a role is not told by the page.
        let by = match input.version.starts_with(&before.version) {
            true => None,
            false => store::author(tx, before.id).await?,
        };
        return Err(Error::conflict(Reason::LayoutChanged { by }));
    }
    let labels = input.labels.validated("labels", reference)?;
    check_names(tx, module, &labels, Some(before.id)).await?;
    if let Some(follows) = input
        .follows
        .as_deref()
        .filter(|key| before.follows.as_deref() != Some(key))
    {
        check_follows(tx, &before, follows).await?;
    }
    let changed: Option<Page> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE widgets.pages SET labels = $2, in_menu = $3, follows = $4
         WHERE id = $1 AND (labels, in_menu, follows) IS DISTINCT FROM ($2, $3, $4)
         RETURNING {COLUMNS}"
    )))
    .bind(before.id)
    .bind(Json(labels))
    .bind(input.in_menu)
    .bind(input.follows)
    .fetch_optional(tx.conn())
    .await?;
    if changed.is_some() {
        events::record(tx, PAGE_UPDATED, before.id).await?;
    }
    let roles: Vec<_> = BTreeSet::from_iter(input.roles).into_iter().collect();
    auth::give(tx, told.read, &roles).await?;
    let screens = tx.screens().await?;
    let screen = layout::screen(&screens, told.screen.key)?;
    let layout = layout::save(tx, components, screen, input.layout).await;
    layout.map_err(|error| error.within("layout"))?;
    view(tx, changed.unwrap_or(before), reference).await
}

/// Its widgets stay, and nobody has the right to open it any more.
pub async fn delete(tx: &mut TenantTx, module: &str, key: &str) -> Result<()> {
    let reference = culture::reference(tx).await?.language();
    let page = find(tx, module, key).await?;
    let told = page.told(reference);
    auth::give(tx, told.read, &[]).await?;
    let screens = tx.screens().await?;
    layout::clear(tx, layout::screen(&screens, told.screen.key)?).await?;
    // Those that came after it stay where they are.
    let next: Vec<Uuid> =
        sqlx::query_scalar("UPDATE widgets.pages SET follows = $2 WHERE follows = $1 RETURNING id")
            .bind(told.screen.key)
            .bind(&page.follows)
            .fetch_all(tx.conn())
            .await?;
    events::record_all(tx, PAGE_UPDATED, &next).await?;
    sqlx::query("DELETE FROM widgets.pages WHERE id = $1")
        .bind(page.id)
        .execute(tx.conn())
        .await?;
    events::record(tx, PAGE_DELETED, page.id).await
}

fn check_key(module: &str, key: &str, all: &[Page]) -> Result<()> {
    let mut others = all.iter().filter(|page| page.module == module);
    let refused = if key.is_empty() {
        Error::invalid(Common::Required)
    } else if key.len() > MAX_LENGTH {
        Error::invalid(Common::TooLong { max: MAX_LENGTH })
    } else if !is_key(key) || !key.starts_with(|c: char| c.is_ascii_lowercase()) {
        Error::invalid(crm_schemas::Reason::KeyFormat)
    } else if let Some(other) = others.find(|page| page.key == key) {
        let (key, name) = (key.to_owned(), other.labels.clone());
        Error::conflict(Reason::PageKeyTaken { key, name })
    } else {
        return Ok(());
    };
    Err(refused.on("key"))
}

/// Two pages of a module never have the same name, in the same language.
async fn check_names(
    tx: &mut TenantTx,
    module: &str,
    labels: &Labels,
    except: Option<Uuid>,
) -> Result<()> {
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT language, theirs.value
         FROM widgets.pages p, jsonb_each_text(p.labels) theirs (language, value)
         JOIN jsonb_each_text($1) ours (language, value) USING (language)
         WHERE p.module = $2 AND p.id IS DISTINCT FROM $3
             AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
         LIMIT 1",
    )
    .bind(Json(labels))
    .bind(module)
    .bind(except)
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name)) => {
            let error = Error::conflict(Reason::PageExists { name });
            Err(error.on(format!("labels.{language}")))
        }
    }
}

/// A type of record, or another page.
async fn check_follows(tx: &mut TenantTx, page: &Page, follows: &str) -> Result<()> {
    let mut all = find_all(tx).await?.into_iter();
    let other = all.any(|one| one.id != page.id && one.screen() == follows);
    if other || Catalogue::load(tx).await?.record(follows).is_ok() {
        return Ok(());
    }
    Err(Error::invalid(Reason::UnknownMenuEntry).on("follows"))
}

/// Refuses a widget on objects that the module of the page does not say it needs.
pub fn check_reach(
    module: &str,
    needs: &[String],
    sections: &[Section],
    uses: impl Fn(&str) -> Option<Uses>,
) -> Result<()> {
    for used in modules_on(sections, uses) {
        if used != module && !needs.contains(&used) {
            return Err(Error::invalid(Reason::WidgetOutOfReach { module: used }).on("sections"));
        }
    }
    Ok(())
}

/// Keys of the modules that a widget uses.
type Uses = BTreeSet<String>;

/// Those of a widget, for the page that has it.
pub fn uses(widget: &Widget) -> Uses {
    owned(&widget.object, &widget.component)
}

fn owned(object: &str, component: &str) -> Uses {
    let modules = reach::modules(object, component).into_iter();
    modules.map(str::to_owned).collect()
}

/// Keys of the modules that a page uses.
fn modules_on(sections: &[Section], uses: impl Fn(&str) -> Option<Uses>) -> Uses {
    let mut modules = BTreeSet::new();
    for placed in layout::placed(sections) {
        modules.extend(uses(&placed.widget).unwrap_or_default());
        let start = placed.from.as_deref().map(crm_schemas::block_of);
        modules.extend(start.map(str::to_owned));
    }
    modules
}

/// The pages of a module that use another one, that it needs.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    if setting.kind != MODULE {
        return Ok(Vec::new());
    }
    let mut pages = find_all(tx).await?;
    pages.retain(|page| page.module == setting.within);
    if pages.is_empty() {
        return Ok(Vec::new());
    }
    let widgets = store::all(tx).await?;
    let uses_of = |key: &str| widgets.iter().find(|one| one.key == key).map(uses);
    let layouts = layout::all(tx).await?;
    let relies = |page: &Page| {
        let sections = layout::sections_of(&layouts, &page.screen()).unwrap_or_default();
        modules_on(&sections, uses_of).contains(setting.key)
    };
    pages.retain(relies);
    let usage = |page: Page| Usage {
        object: PAGE,
        id: page.id,
        labels: page.labels,
    };
    Ok(pages.into_iter().map(usage).collect())
}

/// Takes the pages of a module out of some settings, with what is arranged on the
/// screens of what goes away.
fn take_pages(state: &mut SettingsState, whole: &Whole) {
    let text = |row: &Value, key: &str| row[key].as_str().unwrap_or_default().to_owned();
    let screen = |row: &Value| {
        let (module, key) = (text(row, "module"), text(row, "key"));
        format!("{OWN_PREFIX}{module}{MARK}{key}")
    };
    // Where to come in the menu, for what came after one that goes.
    let mut before: HashMap<String, Option<String>> = HashMap::new();
    if let Some(pages) = state.get_mut(PAGES) {
        pages.retain(|page| {
            let gone = whole.is_module(&text(page, "module"));
            if gone {
                let follows = page["follows"].as_str().map(str::to_owned);
                before.insert(screen(page), follows);
            }
            !gone
        });
        for page in pages {
            let mut follows = page["follows"].as_str().map(str::to_owned);
            for _ in 0..=before.len() {
                follows = match follows {
                    Some(key) if before.contains_key(&key) => before[&key].clone(),
                    Some(key) if whole.has(&key) => None,
                    other => other,
                };
            }
            page["follows"] = follows.into();
        }
    }
    if let Some(layouts) = state.get_mut(LAYOUTS) {
        layouts.retain(|layout| !whole.has(&text(layout, "screen")));
    }
}

/// Takes out of some settings what goes away with a module, an object or a table:
/// its forms, its pages, its widgets, and these wherever they were placed.
pub fn take_away(state: &mut SettingsState, whole: &Whole) {
    if let Some(forms) = state.get_mut(crate::FORMS) {
        forms.retain(|form| {
            !form["module"]
                .as_str()
                .is_some_and(|key| whole.is_module(key))
        });
    }
    take_pages(state, whole);
    let mut gone = BTreeSet::new();
    if let Some(widgets) = state.get_mut(WIDGETS) {
        widgets.retain(|widget| {
            let mut names = ["object", "component"].into_iter();
            let leaves = names.any(|name| widget[name].as_str().is_some_and(|n| whole.has(n)));
            if leaves {
                gone.extend(widget["key"].as_str().map(str::to_owned));
            }
            !leaves
        });
    }
    let stays = |item: &Item| match item {
        Item::Widget(placed) => {
            let from = placed.from.as_deref();
            !gone.contains(&placed.widget) && !from.is_some_and(|from| whole.has(from))
        }
        Item::Supplied { key, .. } => {
            let table = key.strip_prefix(LINKED);
            !table.is_some_and(|table| whole.has(table))
        }
        Item::Section(_) => true,
    };
    for layout in state.get_mut(LAYOUTS).into_iter().flatten() {
        // One that cannot be read is told when the screen opens.
        let Ok(kept) = Kept::deserialize(&layout["definition"]) else {
            continue;
        };
        let (mut sections, mut removed) = kept.parts();
        let is_gone = |key: &String| {
            let table = key.strip_prefix(LINKED);
            table.is_some_and(|table| whole.has(table))
        };
        if layout::retain(&mut sections, &stays) || removed.iter().any(is_gone) {
            removed.retain(|key| !is_gone(key));
            layout["definition"] = serde_json::json!(Kept::new(sections, removed));
        }
    }
}

/// Starts the key of the widget that the program supplies for a linked table.
const LINKED: &str = "linked.";

/// Refuses settings where a page lacks its module, or one that this module needs.
pub fn check(settings: &SettingsState) -> Result<()> {
    #[derive(Deserialize)]
    struct Row {
        module: String,
        key: String,
        labels: Labels,
    }
    let rows = |table: &str| settings.get(table).map_or(&[][..], Vec::as_slice);
    if rows(PAGES).is_empty() {
        return Ok(());
    }
    let needs = crm_schemas::needs_in(settings)?;
    let uses_of = |key: &str| {
        let widget = rows(WIDGETS).iter().find(|widget| widget["key"] == key)?;
        let component = widget["component"].as_str()?;
        Some(owned(widget["object"].as_str()?, component))
    };
    for page in rows(PAGES) {
        let page = Row::deserialize(page)?;
        let Some(needs) = needs.get(&page.module) else {
            return Err(Error::conflict(crm_schemas::Reason::NeededModuleMissing {
                name: page.labels,
                needed: page.module,
            }));
        };
        let screen = format!("{OWN_PREFIX}{}{MARK}{}", page.module, page.key);
        let mut layouts = rows(LAYOUTS).iter();
        let layout = layouts.find(|layout: &&Value| layout["screen"] == screen);
        // One that cannot be read is told when the page opens.
        let kept = layout.and_then(|layout| Kept::deserialize(&layout["definition"]).ok());
        let sections = kept.map(|kept| kept.parts().0).unwrap_or_default();
        check_reach(&page.module, needs, &sections, uses_of)?;
    }
    Ok(())
}

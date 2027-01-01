//! The pages that a tenant makes in its modules, from no record. What is on them
//! is a layout like that of the other screens, and their only right is to be
//! opened: each widget still needs its own.

use std::collections::{BTreeSet, HashMap};
use std::sync::{LazyLock, Mutex, PoisonError};

use crm_guards::{Catalogue, way_back_from};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::screens::Screen;
use crm_kernel::structure::MODULE;
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{
    Context, Error, OWN_PREFIX, OwnPage, Permission, Reason as Common, Result, SettingsState,
    TenantTx, Whole, auth, events, revoke_permissions,
};
use crm_schemas::{MAX_OBJECT_KEY as MAX_LENGTH, ModuleAction, ToldAction, is_key};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::aside::{self, Gone};
use crate::component::Component;
use crate::model::{Kept, LayoutInput, Section, Widget};
use crate::objects::{PAGE, PAGE_CREATED, PAGE_DELETED, PAGE_UPDATED};
use crate::{LAYOUTS, PAGES, Reason, WIDGETS, layout, reach, store};

/// Between the module and the key of a page. No object has such a name.
const MARK: &str = ":page:";

/// What a page is made of. It never changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[ts(export, rename = "OwnPageKind")]
pub enum Kind {
    /// What people arrange on it.
    #[default]
    Widgets,
    /// Nothing: it only groups others in the menu.
    Title,
}

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Page {
    pub id: Uuid,
    pub module: String,
    pub key: String,
    #[sqlx(json)]
    pub labels: Labels,
    pub kind: Kind,
    pub in_menu: bool,
    pub under: Option<String>,
    pub follows: Option<String>,
    /// Changes with it, and only then.
    version: String,
}

const COLUMNS: &str = "id, module, key, labels, kind, in_menu, under, follows,
     md5(ROW(labels, in_menu, under, follows)::text) AS version";

/// A page of a module, for those who open it and those who set it.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "OwnPage")]
pub struct PageView {
    pub id: Uuid,
    module: String,
    key: String,
    labels: Labels,
    kind: Kind,
    in_menu: bool,
    /// What it is under in the menu: a type of record, or the screen of another page.
    /// On the first level otherwise.
    under: Option<String>,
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
    /// What can be done with it, but what is arranged on it.
    actions: Vec<ToldAction>,
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "OwnPageInput")]
pub struct PageInput {
    /// Made from its name in English. It never changes.
    pub key: String,
    pub labels: Labels,
    #[serde(default)]
    pub kind: Kind,
    /// Not unless someone asks for it. A title always is.
    #[serde(default)]
    pub in_menu: bool,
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
    #[serde(default)]
    under: Option<String>,
    follows: Option<String>,
    /// Those that see it, besides the administrator.
    roles: Vec<Uuid>,
    /// Only one with widgets has it.
    #[serde(default)]
    layout: Option<LayoutInput>,
}

/// What someone sets of a page, but what is on it.
pub struct Settings {
    pub labels: Labels,
    pub in_menu: bool,
    pub under: Option<String>,
    pub follows: Option<String>,
    /// Those that see it, besides the administrator.
    pub roles: Vec<Uuid>,
}

/// To set it, then to delete it. `lock`: what would refuse both.
pub fn actions(kind: Kind, lock: Option<&Error>) -> [ToldAction; 2] {
    let names = match kind {
        Kind::Widgets => DELETES,
        Kind::Title => DELETES_TITLE,
    };
    [
        ModuleAction::Update.told(lock),
        ToldAction::new(ModuleAction::Delete, names, lock),
    ]
}

const DELETES: Names = Names::new(
    "Supprimer la page",
    "Delete the page",
    "Eliminar la página",
    "Seite löschen",
    "Eliminare la pagina",
);
const DELETES_TITLE: Names = Names::new(
    "Supprimer le titre",
    "Delete the title",
    "Eliminar el título",
    "Titel löschen",
    "Eliminare il titolo",
);

/// Those told so far, by screen and names: see `own` in the schemas.
static TOLD: LazyLock<Mutex<HashMap<Known, &'static OwnPage>>> = LazyLock::new(Mutex::default);

type Known = (String, [String; 5]);

impl Page {
    pub fn screen(&self) -> String {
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

/// The same, told to the program. Nobody opens a title.
pub async fn all(tx: &mut TenantTx) -> Result<Vec<&'static OwnPage>> {
    let mut pages = find_all(tx).await?;
    pages.retain(|page| page.kind != Kind::Title);
    if pages.is_empty() {
        return Ok(Vec::new());
    }
    let reference = culture::reference(tx).await?.language();
    Ok(pages.iter().map(|page| page.told(reference)).collect())
}

/// The roles that see it, besides the administrator, and what it is now.
pub async fn seen_by(tx: &mut TenantTx, page: &Page) -> Result<(Vec<Uuid>, String)> {
    let reference = culture::reference(tx).await?.language();
    let roles = auth::roles_with(tx, page.told(reference).read.name()).await?;
    let version = version(&page.version, &roles);
    Ok((roles, version))
}

/// `lock`: what would refuse to change it.
async fn view(
    tx: &mut TenantTx,
    page: Page,
    reference: Language,
    lock: Option<&Error>,
) -> Result<PageView> {
    let told = page.told(reference);
    let (roles, version) = seen_by(tx, &page).await?;
    Ok(PageView {
        id: page.id,
        module: page.module,
        key: page.key,
        labels: page.labels,
        kind: page.kind,
        in_menu: page.in_menu,
        under: page.under,
        follows: page.follows,
        roles,
        screen: told.screen.key,
        read: told.read.name(),
        version,
        actions: actions(page.kind, lock).into(),
    })
}

/// Who sees it is a part of what is read, though the roles keep it.
fn version(page: &str, roles: &[Uuid]) -> String {
    let roles: Vec<_> = roles.iter().map(|id| id.simple().to_string()).collect();
    format!("{page}.{}", roles.join("."))
}

/// Those that this person can open, with the titles that they are under, or all of
/// them for whoever arranges screens.
pub async fn views(tx: &mut TenantTx, ctx: &Context) -> Result<Vec<PageView>> {
    let reference = culture::reference(tx).await?.language();
    let lock = crm_schemas::module_lock(tx).await?;
    let all = find_all(tx).await?;
    let opened = |page: &&Page| page.kind != Kind::Title && is_known(ctx, page.told(reference));
    let under: BTreeSet<_> = (all.iter().filter(opened))
        .filter_map(|page| page.under.clone())
        .collect();
    let mut views = Vec::new();
    for page in all {
        let known = match page.kind {
            Kind::Title => ctx.allows(crm_schemas::WRITE) || under.contains(&page.screen()),
            Kind::Widgets => is_known(ctx, page.told(reference)),
        };
        if known {
            views.push(view(tx, page, reference, lock.as_ref()).await?);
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
    check_key(tx, &module, &input.key).await?;
    check_names(tx, &module, &labels, None).await?;
    let page: Page = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "INSERT INTO widgets.pages (id, module, key, labels, kind, in_menu)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING {COLUMNS}"
    )))
    .bind(Uuid::now_v7())
    .bind(module)
    .bind(input.key)
    .bind(Json(labels))
    .bind(input.kind)
    .bind(input.in_menu || input.kind == Kind::Title)
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, PAGE_CREATED, page.id).await?;
    view(tx, page, reference, None).await
}

pub async fn find(tx: &mut TenantTx, module: &str, key: &str) -> Result<Page> {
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
    // Nobody puts something under it, nor deletes what it is under, meanwhile.
    uses::lock(tx).await?;
    let before = find(tx, module, key).await?;
    let (_, now) = seen_by(tx, &before).await?;
    if now != input.version {
        // Whoever changed a role is not told by the page.
        let by = match input.version.starts_with(&before.version) {
            true => None,
            false => store::author(tx, before.id).await?,
        };
        return Err(Error::conflict(Reason::LayoutChanged { by }));
    }
    let settings = Settings {
        labels: input.labels,
        in_menu: input.in_menu,
        under: input.under,
        follows: input.follows,
        roles: input.roles,
    };
    let page = set(tx, &before, settings).await?;
    match (before.kind, input.layout) {
        (Kind::Widgets, Some(layout)) => {
            let screens = tx.screens().await?;
            let screen = layout::screen(&screens, before.told(reference).screen.key)?;
            let layout = layout::save(tx, components, screen, layout).await;
            layout.map_err(|error| error.within("layout"))?;
        }
        (Kind::Widgets, None) => return Err(Error::invalid(Common::Required).on("layout")),
        (_, Some(_)) => return Err(Error::invalid(Reason::UnsuitedSetting).on("layout")),
        (_, None) => {}
    }
    view(tx, page, reference, None).await
}

/// To call once [`uses::lock`] is held, with the page as it is.
pub async fn set(tx: &mut TenantTx, before: &Page, settings: Settings) -> Result<Page> {
    let reference = culture::reference(tx).await?.language();
    let labels = settings.labels.validated("labels", reference)?;
    check_names(tx, &before.module, &labels, Some(before.id)).await?;
    let follows = settings.follows.as_deref();
    if let Some(follows) = follows.filter(|key| before.follows.as_deref() != Some(key)) {
        check_follows(tx, before, follows).await?;
    }
    let under = settings.under.as_deref();
    if let Some(under) = under.filter(|key| before.under.as_deref() != Some(key)) {
        check_under(tx, before, under).await?;
    }
    let is_title = before.kind == Kind::Title;
    if is_title && !settings.roles.is_empty() {
        return Err(Error::invalid(Reason::UnsuitedSetting).on("roles"));
    }
    let changed: Option<Page> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE widgets.pages SET labels = $2, in_menu = $3, follows = $4, under = $5
         WHERE id = $1
             AND (labels, in_menu, follows, under) IS DISTINCT FROM ($2, $3, $4, $5)
         RETURNING {COLUMNS}"
    )))
    .bind(before.id)
    .bind(Json(labels))
    .bind(settings.in_menu || is_title)
    .bind(settings.follows)
    .bind(settings.under)
    .fetch_optional(tx.conn())
    .await?;
    if changed.is_some() {
        events::record(tx, PAGE_UPDATED, before.id).await?;
    }
    if !is_title {
        let roles: Vec<_> = BTreeSet::from_iter(settings.roles).into_iter().collect();
        auth::give(tx, before.told(reference).read, &roles).await?;
    }
    Ok(changed.unwrap_or_else(|| before.clone()))
}

/// Its widgets stay, and nobody has the right to open it any more. Refuses if
/// another screen leads to it.
pub async fn delete(tx: &mut TenantTx, module: &str, key: &str) -> Result<()> {
    let reference = culture::reference(tx).await?.language();
    let page = find(tx, module, key).await?;
    let told = page.told(reference);
    if page.kind != Kind::Title {
        auth::give(tx, told.read, &[]).await?;
        let screens = tx.screens().await?;
        layout::clear(tx, layout::screen(&screens, told.screen.key)?).await?;
    }
    let setting = Setting {
        kind: PAGE,
        within: module,
        key: told.screen.key,
    };
    uses::check_none(tx, setting).await?;
    // Those that came after it stay where they are. Those under it take its place.
    let next: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE widgets.pages SET under = nullif(under, $1),
             follows = CASE WHEN follows = $1 THEN $2
                 WHEN under = $1 THEN coalesce(follows, $2) ELSE follows END
         WHERE follows = $1 OR under = $1 RETURNING id",
    )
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

async fn check_key(tx: &mut TenantTx, module: &str, key: &str) -> Result<()> {
    let taken: Option<Json<Labels>> =
        sqlx::query_scalar("SELECT labels FROM widgets.pages WHERE module = $1 AND key = $2")
            .bind(module)
            .bind(key)
            .fetch_optional(tx.conn())
            .await?;
    let refused = if key.is_empty() {
        Error::invalid(Common::Required)
    } else if key.len() > MAX_LENGTH {
        Error::invalid(Common::TooLong { max: MAX_LENGTH })
    } else if !is_key(key) || !key.starts_with(|c: char| c.is_ascii_lowercase()) {
        Error::invalid(crm_schemas::Reason::KeyFormat)
    } else if let Some(Json(name)) = taken {
        let key = key.to_owned();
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

/// A type of record, or another page on the first level: there is only one more below.
async fn check_under(tx: &mut TenantTx, page: &Page, under: &str) -> Result<()> {
    let all = find_all(tx).await?;
    let screen = page.screen();
    let holds = |one: &Page| one.under.as_deref() == Some(&screen);
    let reason = match all.iter().find(|one| one.screen() == under) {
        _ if page.kind == Kind::Title || all.iter().any(holds) => Reason::MenuOneLevel,
        Some(other) if other.id == page.id => Reason::UnknownMenuEntry,
        Some(other) if other.under.is_some() => Reason::MenuOneLevel,
        Some(_) => return Ok(()),
        None if Catalogue::load(tx).await?.record(under).is_ok() => return Ok(()),
        None => Reason::UnknownMenuEntry,
    };
    Err(Error::invalid(reason).on("under"))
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
    owned(&widget.object, &widget.component, widget.definition.event())
}

fn owned(object: &str, component: &str, event: Option<&str>) -> Uses {
    let modules = reach::modules(object, component, event).into_iter();
    modules.map(str::to_owned).collect()
}

/// Keys of the modules that a screen uses.
pub fn modules_on(sections: &[Section], uses: impl Fn(&str) -> Option<Uses>) -> Uses {
    let mut modules = BTreeSet::new();
    for placed in layout::placed(sections) {
        modules.extend(uses(&placed.widget).unwrap_or_default());
        let start = placed.from.as_deref().map(crm_schemas::block_of);
        modules.extend(start.map(str::to_owned));
        let through = placed.path.iter().filter_map(|key| way_back_from(key));
        modules.extend(through.map(|object| crm_schemas::block_of(object).to_owned()));
    }
    let listed = layout::listed(sections).into_iter();
    modules.extend(listed.map(|object| crm_schemas::block_of(object).to_owned()));
    // One that is not a page is refused elsewhere.
    let linked = layout::linked(sections).into_iter();
    modules.extend(linked.filter_map(|page| Some(crm_schemas::module_of(page)?.to_owned())));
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

/// Whether some settings have the page with this screen.
pub fn is_in(settings: &SettingsState, screen: &str) -> bool {
    let mut pages = settings.get(PAGES).into_iter().flatten();
    pages.any(|page| screen_of(page) == screen)
}

/// Key of its screen, from its row.
pub fn screen_of(page: &Value) -> String {
    let text = |key: &str| page[key].as_str().unwrap_or_default();
    format!("{OWN_PREFIX}{}{MARK}{}", text("module"), text("key"))
}

pub fn is_page(screen: &str) -> bool {
    screen.contains(MARK)
}

/// Its key in its module.
pub fn key_of(page: &OwnPage) -> &'static str {
    let (_, key) = page.screen.key.split_once(MARK).unwrap_or_default();
    key
}

/// Whether the page with this row goes away with its module.
pub fn is_gone(page: &Value, whole: &Whole) -> bool {
    page["module"]
        .as_str()
        .is_some_and(|key| whole.is_module(key))
}

/// Takes the pages of a module out of some settings, with what is arranged on the
/// screens of what goes away.
fn take_pages(state: &mut SettingsState, whole: &Whole) {
    let text = |row: &Value, key: &str| row[key].as_str().unwrap_or_default().to_owned();
    // Where to come in the menu, for what came after one that goes.
    let mut before: HashMap<String, Option<String>> = HashMap::new();
    if let Some(pages) = state.get_mut(PAGES) {
        pages.retain(|page| {
            let gone = is_gone(page, whole);
            if gone {
                let follows = page["follows"].as_str().map(str::to_owned);
                before.insert(screen_of(page), follows);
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
            let under = page["under"].as_str().map(str::to_owned);
            if let Some(under) = under.filter(|key| before.contains_key(key) || whole.has(key)) {
                page["under"] = Value::Null;
                let place = before.get(&under).cloned().flatten();
                follows = follows.or(place.filter(|key| !before.contains_key(key)));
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
    let gone = Gone::of(state, whole);
    revoke_permissions(state, |permission| gone.opens(permission));
    take_pages(state, whole);
    if let Some(widgets) = state.get_mut(WIDGETS) {
        widgets.retain(|widget| !gone.is_widget(widget));
    }
    aside::take_away(state, &gone);
}

/// A page could be the list of a type of record, and nothing else: see the migration
/// `0005_lists_on_pages.sql`, that does the same.
pub fn upgrade(state: &mut SettingsState) {
    let archived = crm_schemas::archived(state);
    let mut layouts = Vec::new();
    for page in state.get_mut(PAGES).into_iter().flatten() {
        let screen = screen_of(page);
        let Some(row) = page.as_object_mut() else {
            continue;
        };
        let object = row.remove("object").unwrap_or_default();
        if row.get("kind").is_none_or(|kind| kind != "list") {
            continue;
        }
        row.insert("kind".to_owned(), json!("widgets"));
        let list = json!({ "type": "list", "key": "list", "object": object });
        let section = |content: Value| json!([{ "key": "main", "width": "full", "arrangement": "top", "content": content }]);
        // Its place waits for an object that is put aside alone.
        let waits = (archived.iter())
            .any(|whole| !whole.has(&screen) && object.as_str().is_some_and(|key| whole.has(key)));
        let definition = match waits {
            false => section(json!([list])),
            true => json!({ "sections": section(json!([])),
                "aside": [{ "item": list, "spot": { "section": "main" } }] }),
        };
        layouts.push(json!({ "id": row["id"], "screen": screen, "definition": definition }));
    }
    if !layouts.is_empty() {
        let all = state.entry(LAYOUTS.to_owned()).or_default();
        all.extend(layouts);
        all.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    }
}

/// Refuses settings where a page lacks its module, or where a screen that comes with
/// a module lacks one that this module needs.
pub fn check(settings: &SettingsState) -> Result<()> {
    #[derive(Deserialize)]
    struct Row {
        module: String,
        key: String,
        labels: Labels,
    }
    let rows = |table: &str| settings.get(table).map_or(&[][..], Vec::as_slice);
    if rows(PAGES).is_empty() && rows(LAYOUTS).is_empty() {
        return Ok(());
    }
    let needs = crm_schemas::needs_in(settings)?;
    let uses_of = |key: &str| {
        let widget = rows(WIDGETS).iter().find(|widget| widget["key"] == key)?;
        let component = widget["component"].as_str()?;
        let event = reach::event_of(widget);
        Some(owned(widget["object"].as_str()?, component, event))
    };
    let sections_of = |layout: &Value| {
        // One that cannot be read is told when the screen opens.
        let kept = Kept::deserialize(&layout["definition"]).ok();
        let sections = kept.and_then(|kept| kept.whole().sections);
        sections.unwrap_or_default()
    };
    for layout in rows(LAYOUTS) {
        let screen = layout["screen"].as_str().unwrap_or_default();
        let module = crm_schemas::module_of(screen).filter(|_| !is_page(screen));
        if let Some((module, needs)) = module.and_then(|key| needs.get_key_value(key)) {
            check_reach(module, needs, &sections_of(layout), uses_of)?;
        }
    }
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
        let sections = layout.map(sections_of).unwrap_or_default();
        let mut listed = layout::listed(&sections).into_iter();
        if listed.any(|object| crm_schemas::object_in(settings, object).is_none()) {
            let name = page.labels;
            return Err(Error::conflict(Reason::PageLacksObject { name }));
        }
        check_reach(&page.module, needs, &sections, uses_of)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_that_was_a_list_has_it_as_a_widget() {
        let page = |id: &str, module: &str, kind: &str, object: Value| json!({ "id": id, "module": module, "key": "a", "kind": kind, "object": object });
        let mut state = SettingsState::from([(
            PAGES.to_owned(),
            vec![
                page("1", "sales", "list", json!("m_sales:deal")),
                page("2", "claims", "title", Value::Null),
            ],
        )]);
        upgrade(&mut state);
        let content = json!([{ "type": "list", "key": "list", "object": "m_sales:deal" }]);
        assert_eq!(
            state[LAYOUTS],
            [
                json!({ "id": "1", "screen": "m_sales:page:a", "definition": [
                { "key": "main", "width": "full", "arrangement": "top", "content": content }] })
            ]
        );
        assert_eq!(
            state[PAGES][0],
            json!({ "id": "1", "module": "sales", "key": "a", "kind": "widgets" })
        );
        assert_eq!(state[PAGES][1]["kind"], "title");
        // Once is enough.
        let once = state.clone();
        upgrade(&mut state);
        assert_eq!(state, once);
    }
}

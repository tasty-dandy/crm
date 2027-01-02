//! Taking away a module of the tenant, or one of its objects or linked tables,
//! and having back what is archived. Only while someone changes the settings of a
//! copy: what becomes of the records is asked when it goes in production.

use std::collections::HashSet;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use chrono::{DateTime, Utc};
use crm_kernel::culture::Labels;
use crm_kernel::http::{Json, Path};
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{
    Context, Db, Error, HeldRows, Result, SettingAction, SettingChange, SettingsState, TenantTx,
    Whole, actor_name, change_settings, check_held, check_settings, come_back, describe_settings,
    events, module_with, settings_now, settings_without,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

use crate::duplicates;
use crate::linked::{self, LINKED, Linked};
use crate::links;
use crate::menus::{self, Told};
use crate::modules::{self, MODULES};
use crate::own::{self, OBJECTS, Object};
use crate::reason::ModuleUse;
use crate::structure::{FIELDS, SCHEMAS};
use crate::wholes::{self, Root, rows};
use crate::{Reason, WRITE, objects, store};

/// Next to those of the modules.
pub fn routes() -> Router<Db> {
    const MODULE: &str = "/modules/{key}";
    const OBJECT: &str = "/modules/{module}/objects/{key}";
    const LINKED: &str = "/modules/{module}/linked_tables/{object}/{key}";
    let mut routes = Router::new().route("/archives", get(archives));
    // The same for all three.
    for path in [MODULE, OBJECT, LINKED] {
        routes = routes
            .route(path, axum::routing::delete(remove))
            .route(&format!("{path}/removal"), get(removal))
            .route(&format!("{path}/restoration"), get(restoration))
            .route(&format!("{path}/restore"), post(restore));
    }
    routes
}

/// What a path names: a module, one of its objects, or a table linked to one.
#[derive(Deserialize)]
struct Asked {
    /// Not for a module, which is the key.
    module: Option<String>,
    object: Option<String>,
    key: String,
}

impl Asked {
    /// Where it is among the settings, archived or not.
    fn find(&self, state: &SettingsState) -> Result<Root> {
        let is = |row: &Value, column: &str, value: &str| row[column] == value;
        let table = match (&self.module, &self.object) {
            (None, _) => MODULES,
            (_, None) => OBJECTS,
            _ => LINKED,
        };
        let module = self.module.as_deref();
        let object = self.object.as_deref();
        let mut found = rows(state, table).iter().filter(|row| {
            is(row, "key", &self.key)
                && module.is_none_or(|module| is(row, "module", module))
                && object.is_none_or(|object| is(row, "object", object))
        });
        let id = found.next().and_then(|row| row["id"].as_str());
        let id = id.ok_or(Error::NotFound)?.to_owned();
        Ok(Root { table, id })
    }
}

fn labels(row: &Value) -> Labels {
    Labels::deserialize(&row["labels"]).unwrap_or_default()
}

fn id_of(root: &Root) -> Result<Uuid> {
    let id = root.id.parse();
    id.map_err(|_| Error::Internal(format!("{} has no id", root.table)))
}

/// Someone is using the tables that go away.
fn busy(error: Error) -> Error {
    match error {
        Error::Database(error) => store::busy(error),
        error => error,
    }
}

/// What goes away with it, before doing it.
#[derive(Serialize, TS)]
#[ts(export, rename = "ModuleRemoval")]
struct Removal {
    /// Itself, all that goes with it, and what changes elsewhere.
    changes: Vec<SettingChange>,
    /// It is archived: the production has these for good until then.
    archived: bool,
    held: Vec<HeldRows>,
}

/// Takes it away, unless something else relies on it. Nothing is certain until the
/// end of the transaction.
async fn take_away(
    tx: &mut TenantTx,
    find: impl FnOnce(&SettingsState) -> Result<Root>,
) -> Result<(Root, Removal)> {
    uses::lock(tx).await?;
    let before = settings_now(tx).await?;
    let root = find(&before)?;
    let row = wholes::row(&before, &root).ok_or(Error::NotFound)?;
    let whole = wholes::whole(&before, root.table, row).ok_or(Error::NotFound)?;
    let after = settings_without(tx, &before, &whole);
    let changes = describe_settings(tx, &before, &after)?;
    check_guards(tx, &before, &changes).await?;
    if root.table == MODULES {
        modules::check_unneeded(tx, row["key"].as_str().unwrap_or_default()).await?;
    }
    check_links(&before, &after, &whole)?;
    check_held(tx, &before, &after).await?;
    // Whatever stays must mean what it did: a guard, a widget, a screen.
    let known: HashSet<Uuid> = ids(uses::unsound(tx).await?);
    change_settings(tx, &before, &after).await.map_err(busy)?;
    let unsound = uses::unsound(tx).await?.into_iter();
    if let Some(usage) = unsound.into_iter().find(|usage| !known.contains(&usage.id)) {
        let by = module_of(tx, &before, usage.id);
        let used = used(usage);
        return Err(Error::conflict(Reason::ObjectNeeded { by, used }));
    }
    check_settings(tx, &after)?;
    let removal = Removal {
        changes,
        archived: wholes::is_archived(row),
        held: wholes::held(row),
    };
    Ok((root, removal))
}

fn ids(usages: Vec<Usage>) -> HashSet<Uuid> {
    usages.into_iter().map(|usage| usage.id).collect()
}

fn used(usage: Usage) -> ModuleUse {
    match usage.object {
        links::FIELD => ModuleUse::Field(usage.labels),
        links::TABLE => ModuleUse::Table(usage.labels),
        "guard" => ModuleUse::Guard(usage.labels),
        "widget" => ModuleUse::Widget(usage.labels),
        "page" => ModuleUse::Page(usage.labels),
        "form" => ModuleUse::Form(usage.labels),
        "workflow" => ModuleUse::Workflow(usage.labels),
        "automation" => ModuleUse::Automation(usage.labels),
        "date_rule" => ModuleUse::DateRule(usage.labels),
        "public_form" => ModuleUse::PublicForm(usage.labels),
        "transaction" => ModuleUse::Transaction(usage.labels),
        "service_fill" => ModuleUse::Fill(usage.labels),
        "service" | "rust_service" => ModuleUse::Service(usage.labels),
        duplicates::RULE => ModuleUse::DuplicateRule(usage.labels),
        _ => ModuleUse::Screen(usage.labels),
    }
}

/// Names of the module that has a setting. None for those of the program.
fn module_of(tx: &TenantTx, state: &SettingsState, id: Uuid) -> Option<Labels> {
    let key = module_with(tx, state, &id.to_string())?;
    module_named(state, &key)
}

fn module_named(state: &SettingsState, key: &str) -> Option<Labels> {
    let mut modules = rows(state, MODULES).iter();
    modules.find(|row| row["key"] == key).map(labels)
}

/// Refuses to take away a guard that something else uses.
async fn check_guards(
    tx: &mut TenantTx,
    before: &SettingsState,
    changes: &[SettingChange],
) -> Result<()> {
    let gone = changes
        .iter()
        .filter(|change| change.action == SettingAction::Removed);
    let gone: HashSet<&str> = gone.filter_map(|change| change.row.as_str()).collect();
    for change in changes {
        if change.object != "guard" || change.action != SettingAction::Removed {
            continue;
        }
        let guards = before.values().flatten();
        let Some(guard) = guards.into_iter().find(|row| row["id"] == change.row) else {
            continue;
        };
        let guard = guard.clone();
        let setting = Setting {
            kind: "guard",
            within: "",
            key: guard["key"].as_str().unwrap_or_default(),
        };
        let users = uses::of(tx, setting).await?.into_iter();
        let mut users = users.filter(|usage| !gone.contains(usage.id.to_string().as_str()));
        if let Some(usage) = users.next() {
            return Err(Error::conflict(Reason::GuardNeeded {
                guard: labels(&guard),
                by: module_of(tx, before, usage.id),
                used: used(usage),
            }));
        }
    }
    Ok(())
}

/// Refuses to take away an object that fields still lead to, archived or not: no
/// key of the database tells it.
fn check_links(before: &SettingsState, after: &SettingsState, whole: &Whole) -> Result<()> {
    let mut fields = rows(after, FIELDS).iter();
    let field = fields.find(|field| field["target"].as_str().is_some_and(|to| whole.has(to)));
    let Some(field) = field else {
        return Ok(());
    };
    let mut schemas = rows(before, SCHEMAS).iter();
    let schema = schemas.find(|schema| schema["id"] == field["schema_id"]);
    let target = schema.and_then(|schema| schema["target"].as_str());
    let module = target.and_then(own::module_of);
    Err(Error::conflict(Reason::ObjectNeeded {
        by: module.and_then(|key| module_named(before, key)),
        used: ModuleUse::Field(labels(field)),
    }))
}

/// Tries it, and keeps nothing.
async fn removal(
    State(db): State<Db>,
    ctx: Context,
    Path(asked): Path<Asked>,
) -> Result<Json<Removal>> {
    let mut tx = modules::begin(&db, &ctx).await?;
    let (_, removal) = take_away(&mut tx, |state| asked.find(state)).await?;
    Ok(Json(removal))
}

async fn remove(
    State(db): State<Db>,
    ctx: Context,
    Path(asked): Path<Asked>,
) -> Result<StatusCode> {
    let mut tx = modules::begin(&db, &ctx).await?;
    delete(&mut tx, |state| asked.find(state)).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// After [`modules::enter`]. Returns what went with it.
pub async fn delete(
    tx: &mut TenantTx,
    find: impl FnOnce(&SettingsState) -> Result<Root>,
) -> Result<Vec<SettingChange>> {
    let (root, removal) = take_away(tx, find).await?;
    let event = match root.table {
        MODULES => objects::MODULE_DELETED,
        OBJECTS => objects::OBJECT_DELETED,
        _ => objects::LINKED_DELETED,
    };
    events::record(tx, event, id_of(&root)?).await?;
    Ok(removal.changes)
}

/// What comes back.
#[derive(Serialize, TS)]
#[ts(export, rename = "ModuleRestoration")]
pub struct Restoration {
    /// What it needs and that is archived too: all of it comes back at once.
    pub with: Vec<Labels>,
    /// Names of the tables of all that, or of what has none.
    pub names: Vec<Labels>,
    /// What the production has of all that.
    pub held: Vec<HeldRows>,
}

/// Whether it is in a module that is put aside too: it only comes back once that one has.
pub fn is_within_archived(state: &SettingsState, row: &Value) -> bool {
    let mut modules = rows(state, MODULES).iter();
    let module = modules.find(|module| module["key"] == row["module"]);
    module.is_some_and(wholes::is_archived)
}

fn coming_back(state: &SettingsState, root: Root) -> Result<Vec<Root>> {
    let row = wholes::row(state, &root).ok_or(Error::NotFound)?;
    if !wholes::is_archived(row) {
        return Err(Error::NotFound);
    }
    if root.table != MODULES && is_within_archived(state, row) {
        return Err(Error::conflict(Reason::ModuleArchived));
    }
    Ok(wholes::with_needed(state, root))
}

async fn restoration(
    State(db): State<Db>,
    ctx: Context,
    Path(asked): Path<Asked>,
) -> Result<Json<Restoration>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let state = settings_now(&mut tx).await?;
    let root = asked.find(&state)?;
    Ok(Json(restoration_of(&state, root)?))
}

/// What comes back with something that is archived.
pub fn restoration_of(state: &SettingsState, root: Root) -> Result<Restoration> {
    let roots = coming_back(state, root)?;
    Ok(all_of(state, &roots))
}

fn all_of(state: &SettingsState, roots: &[Root]) -> Restoration {
    let rows = roots.iter().filter_map(|root| wholes::row(state, root));
    let rows: Vec<_> = rows.collect();
    let names = roots.iter().zip(&rows).flat_map(|(root, row)| {
        let whole = wholes::whole(state, root.table, row);
        let tables = whole.map(|whole| tables(state, &whole)).unwrap_or_default();
        match tables.is_empty() {
            true => vec![labels(row)],
            false => tables.into_iter().map(|table| table.labels).collect(),
        }
    });
    Restoration {
        with: rows.iter().skip(1).map(|row| labels(row)).collect(),
        names: names.collect(),
        held: rows.iter().flat_map(|row| wholes::held(row)).collect(),
    }
}

async fn restore(
    State(db): State<Db>,
    ctx: Context,
    Path(asked): Path<Asked>,
) -> Result<StatusCode> {
    let mut tx = modules::begin(&db, &ctx).await?;
    bring_back(&mut tx, |state| asked.find(state)).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// After [`modules::enter`]. Returns what came back.
pub async fn bring_back(
    tx: &mut TenantTx,
    find: impl FnOnce(&SettingsState) -> Result<Root>,
) -> Result<Restoration> {
    uses::lock(tx).await?;
    let before = settings_now(tx).await?;
    let root = find(&before)?;
    let roots = coming_back(&before, root)?;
    let blocks = tx.blocks();
    for root in roots.iter().filter(|root| root.table == MODULES) {
        if let Some(row) = wholes::row(&before, root) {
            // Another one may have taken its name meanwhile.
            let key = row["key"].as_str();
            modules::check_labels(tx, &labels(row), &blocks, key).await?;
        }
    }
    let mut after = before.clone();
    wholes::bring_back(&mut after, &roots);
    check_settings(tx, &after)?;
    change_settings(tx, &before, &after).await.map_err(busy)?;
    for root in &roots {
        let event = match root.table {
            MODULES => objects::MODULE_RESTORED,
            OBJECTS => objects::OBJECT_RESTORED,
            _ => objects::LINKED_RESTORED,
        };
        events::record(tx, event, id_of(root)?).await?;
    }
    come_back(tx).await?;
    Ok(all_of(&before, &roots))
}

/// Something that is archived, with what is in it.
#[derive(Serialize, TS)]
#[ts(export, rename = "ModuleArchive")]
struct Archive {
    kind: ArchiveKind,
    /// A table that only has one row for some records.
    specialization: bool,
    /// Key of its module, or its own.
    module: String,
    /// Name in the schemas of the object that a table is linked to.
    object: Option<String>,
    /// Name in the schemas of the linked table whose rows have it, for a specialization that
    /// is not about the records.
    host: Option<String>,
    key: String,
    labels: Labels,
    archived_at: DateTime<Utc>,
    /// Name of who did it, if a person did.
    by: Option<String>,
    /// What there was on that day.
    held: Vec<HeldRows>,
    tables: Vec<ArchivedTable>,
    /// Keys of the modules that it needs, if it is one.
    needs: Vec<String>,
    /// What can be done with it: to have it back, then to erase it.
    actions: Vec<Told>,
}

#[derive(Clone, Copy, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
enum ArchiveKind {
    Module,
    Object,
    Table,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct ArchivedTable {
    /// Its full name.
    table: String,
    /// Several of its records or rows.
    labels: Labels,
    /// Name in the schemas of the object that it is linked to, or of the linked table whose
    /// rows have it, if there is one.
    to: Option<String>,
    /// Names of its fields, those of the standard left out.
    fields: Vec<Labels>,
}

/// For those who make the modules, in a copy as in production.
async fn archives(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Archive>>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let lock = modules::lock(&mut tx).await?;
    let state = settings_now(&mut tx).await?;
    let mut archives = Vec::new();
    for (table, kind) in [
        (MODULES, ArchiveKind::Module),
        (OBJECTS, ArchiveKind::Object),
        (LINKED, ArchiveKind::Table),
    ] {
        for row in rows(&state, table)
            .iter()
            .filter(|r| wholes::is_archived(r))
        {
            let Some(whole) = wholes::whole(&state, table, row) else {
                continue;
            };
            let text = |column: &str| row[column].as_str().map(str::to_owned);
            let key = text("key").unwrap_or_default();
            let by = text("archived_by").unwrap_or_default();
            archives.push(Archive {
                kind,
                specialization: row["kind"] == "specialization",
                module: text("module").unwrap_or_else(|| key.clone()),
                object: text("object"),
                host: text("host"),
                key,
                labels: labels(row),
                archived_at: DateTime::deserialize(&row["archived_at"])?,
                by: actor_name(&mut tx, &by).await?,
                held: wholes::held(row),
                tables: tables(&state, &whole),
                needs: Vec::deserialize(&row["needs"]).unwrap_or_default(),
                actions: menus::of_archive(
                    table != MODULES && is_within_archived(&state, row),
                    lock.as_ref(),
                ),
            });
        }
    }
    Ok(Json(archives))
}

fn tables(state: &SettingsState, whole: &Whole) -> Vec<ArchivedTable> {
    let fields = |table: &str| -> Vec<Labels> {
        let mut schemas = rows(state, SCHEMAS).iter();
        let Some(schema) = schemas.find(|schema| schema["target"] == table) else {
            return Vec::new();
        };
        let fields = rows(state, FIELDS).iter();
        let of = |field: &&Value| field["schema_id"] == schema["id"] && !wholes::is_archived(field);
        let mut fields: Vec<_> = fields.filter(of).collect();
        fields.sort_by_key(|field| field["position"].as_i64());
        fields.into_iter().map(labels).collect()
    };
    let objects = rows(state, OBJECTS).iter();
    let objects = objects.filter_map(|row| {
        let object = Object::deserialize(row).ok()?;
        Some((object.table()?, object.plurals, None))
    });
    let linked = rows(state, LINKED).iter();
    let linked = linked.filter_map(|row| {
        let linked = Linked::deserialize(row).ok()?;
        Some((
            linked.table()?,
            linked.labels,
            Some(linked.host.unwrap_or(linked.object)),
        ))
    });
    let all = objects.chain(linked).filter(|(table, ..)| whole.has(table));
    all.map(|(table, labels, to)| ArchivedTable {
        fields: fields(&table),
        table,
        labels,
        to,
    })
    .collect()
}

/// Names of the tables of what is archived, for the settings about them.
pub async fn hidden_tables(tx: &mut TenantTx) -> Result<HashSet<String>> {
    let (every, shown) = (own::find_every(tx).await?, own::find_all(tx).await?);
    let hidden = every
        .iter()
        .filter(|one| !shown.iter().any(|o| o.id == one.id));
    let mut names: HashSet<_> = hidden.filter_map(Object::table).collect();
    let (every, shown) = (linked::find_every(tx).await?, linked::find_all(tx).await?);
    let hidden = every
        .iter()
        .filter(|one| !shown.iter().any(|o| o.id == one.id));
    names.extend(hidden.filter_map(Linked::table));
    Ok(names)
}

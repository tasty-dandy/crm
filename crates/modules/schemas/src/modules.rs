//! The modules that each tenant makes: a name, and the other modules that they
//! need. They are only made and changed in a copy, then put in production like
//! the other settings.
//!
//! The objects of a module can only lead to those of the modules it needs.

use std::collections::{BTreeSet, HashMap, HashSet};

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use chrono::{DateTime, Utc};
use crm_kernel::culture::{self, Labels, Language};
use crm_kernel::http::{Json, Path};
use crm_kernel::structure::{Block, MODULE};
use crm_kernel::text::optional;
use crm_kernel::uses::{self, Setting};
use crm_kernel::{
    Context, Db, Error, Permission, Reason as Common, Result, SettingsState, TenantTx, check_batch,
    events, settings_lock,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::model::is_key;
use crate::own::{self, OBJECTS, Object};
use crate::reach::block_of;
use crate::reason::ModuleUse;
use crate::structure::Properties;
use crate::{CREATE_MODULES, Reason, Table, WRITE, linked, links, objects, reach, store, wholes};

/// Full name of the table.
pub const MODULES: &str = "schemas.modules";

/// Of a key: what is made for the module bears it.
const MAX_LENGTH: usize = 50;

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(all).post(add))
        .route("/{key}", put(update))
}

/// A module that the tenant made.
#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export, rename = "OwnModule")]
pub struct Module {
    #[serde(skip_serializing)]
    #[ts(skip)]
    pub id: Uuid,
    pub key: String,
    #[sqlx(json)]
    pub labels: Labels,
    #[sqlx(json)]
    pub descriptions: Labels,
    /// Keys of the modules whose objects it can use, sorted: others of the
    /// tenant, or a block of the program.
    pub needs: Vec<String>,
    /// It is put aside: see `wholes`. Nothing changes in it, and it is told apart
    /// from the others.
    #[serde(skip)]
    pub archived_at: Option<DateTime<Utc>>,
}

/// Everyone sees them: their objects are for everyone.
async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Module>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(present(&find_all(&mut tx).await?)))
}

/// Those that others can need.
fn present(all: &[Module]) -> Vec<Module> {
    let all = all.iter().filter(|module| module.archived_at.is_none());
    all.cloned().collect()
}

/// With those that are archived.
pub async fn every(tx: &mut TenantTx) -> Result<Vec<Module>> {
    find_all(tx).await
}

pub async fn find_all(tx: &mut TenantTx) -> Result<Vec<Module>> {
    Ok(sqlx::query_as("SELECT * FROM schemas.modules ORDER BY key")
        .fetch_all(tx.conn())
        .await?)
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ModuleInput {
    /// Made from its name in English. It never changes.
    pub key: String,
    pub labels: Labels,
    pub descriptions: Labels,
    pub needs: Vec<String>,
}

/// What may change once it exists: its key may not.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ModuleUpdate {
    pub labels: Labels,
    /// None is required.
    pub descriptions: Labels,
    pub needs: Vec<String>,
}

impl ModuleUpdate {
    fn validated(self, reference: Language) -> Result<Self> {
        let mut descriptions = Vec::new();
        for (language, text) in self.descriptions.iter() {
            let field = format!("descriptions.{}", language.code());
            if let Some(text) = optional(&field, Some(text.to_owned()))? {
                descriptions.push((language, text));
            }
        }
        Ok(Self {
            labels: self.labels.validated("labels", reference)?,
            descriptions: descriptions.into_iter().collect(),
            needs: BTreeSet::from_iter(self.needs).into_iter().collect(),
        })
    }
}

/// What is needed to make or change a module, whoever asks.
pub async fn begin(db: &Db, ctx: &Context) -> Result<TenantTx> {
    let mut tx = db.begin(ctx, CREATE_MODULES).await?;
    enter(&mut tx).await?;
    Ok(tx)
}

/// The same once a transaction began.
pub async fn enter(tx: &mut TenantTx) -> Result<()> {
    // Roles have both.
    tx.context().require(WRITE)?;
    tx.context().require(CREATE_MODULES)?;
    check_batch(tx).await?;
    // Their names, their keys and what they need are looked at one after the
    // other.
    store::lock_structure(tx).await
}

/// What [`begin`] would refuse now, to tell it before anyone tries.
pub async fn lock(tx: &mut TenantTx) -> Result<Option<Error>> {
    let without = |permission| tx.context().require(permission).err();
    Ok(match without(WRITE).or_else(|| without(CREATE_MODULES)) {
        None => settings_lock(tx).await?.in_batch,
        refused => refused,
    })
}

async fn add(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<ModuleInput>,
) -> Result<(StatusCode, Json<Module>)> {
    let mut tx = begin(&db, &ctx).await?;
    let module = make(&mut tx, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(module)))
}

/// After [`enter`].
pub async fn make(tx: &mut TenantTx, input: ModuleInput) -> Result<Module> {
    let language = culture::reference(tx).await?.language();
    let key = input.key;
    let input = ModuleUpdate {
        labels: input.labels,
        descriptions: input.descriptions,
        needs: input.needs,
    };
    let input = input.validated(language)?;
    let others = find_all(tx).await?;
    check_key(tx, &key, &others)?;
    let blocks = tx.blocks();
    check_labels(tx, &input.labels, &blocks, None).await?;
    let present = present(&others);
    let modules = Modules::new(&present, &blocks);
    // Nothing needs it yet, unless it is asked to need itself.
    modules.check_needs(&key, &input.labels, &input.needs)?;
    let module: Module = sqlx::query_as(
        "INSERT INTO schemas.modules (id, key, labels, descriptions, needs)
         VALUES ($1, $2, $3, $4, $5) RETURNING *",
    )
    .bind(Uuid::now_v7())
    .bind(key)
    .bind(Jsonb(input.labels))
    .bind(Jsonb(input.descriptions))
    .bind(input.needs)
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, objects::MODULE_CREATED, module.id).await?;
    Ok(module)
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path(key): Path<String>,
    Json(input): Json<ModuleUpdate>,
) -> Result<Json<Module>> {
    let mut tx = begin(&db, &ctx).await?;
    let module = change(&mut tx, &key, input).await?;
    tx.commit().await?;
    Ok(Json(module))
}

/// After [`enter`]. `key`: that of the module.
pub async fn change(tx: &mut TenantTx, key: &str, input: ModuleUpdate) -> Result<Module> {
    let language = culture::reference(tx).await?.language();
    let input = input.validated(language)?;
    let all = find_all(tx).await?;
    let before = all.iter().find(|module| module.key == key);
    let before = before.ok_or(Error::NotFound)?;
    if before.archived_at.is_some() {
        return Err(Error::conflict(Reason::ModuleArchived));
    }
    let blocks = tx.blocks();
    // One named before the program had the same name can still be changed.
    let changed = input.labels.changed_from(&before.labels);
    check_labels(tx, &changed, &blocks, Some(key)).await?;
    Modules::new(&present(&all), &blocks).check_needs(key, &before.labels, &input.needs)?;
    for needed in before.needs.iter().filter(|key| !input.needs.contains(key)) {
        let uses = uses_of(tx, before, needed).await?;
        if !uses.is_empty() {
            let by = before.labels.clone();
            return Err(on_need(
                Error::conflict(Reason::ModuleInUse { by, uses }),
                needed,
            ));
        }
    }
    let module = sqlx::query_as(
        "UPDATE schemas.modules SET labels = $2, descriptions = $3, needs = $4
         WHERE id = $1 RETURNING *",
    )
    .bind(before.id)
    .bind(Jsonb(input.labels))
    .bind(Jsonb(input.descriptions))
    .bind(input.needs)
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, objects::MODULE_UPDATED, before.id).await?;
    Ok(module)
}

/// Refuses a module that is not one of the tenant, or that is archived.
pub async fn check_exists(tx: &mut TenantTx, key: &str) -> Result<()> {
    let archived: Option<bool> =
        sqlx::query_scalar("SELECT archived_at IS NOT NULL FROM schemas.modules WHERE key = $1")
            .bind(key)
            .fetch_optional(tx.conn())
            .await?;
    match archived {
        None => Err(Error::NotFound),
        Some(true) => Err(Error::conflict(Reason::ModuleArchived)),
        Some(false) => Ok(()),
    }
}

/// What a module can need, in the order shown: the blocks of the program that have
/// objects, then the other modules by name.
pub struct Needable {
    pub key: String,
    pub names: Labels,
    /// Why it cannot be needed, if it cannot.
    pub off: Option<Error>,
}

/// `module`: none for a new one.
pub async fn needable(
    tx: &mut TenantTx,
    blocks: &[Block],
    module: Option<&str>,
) -> Result<Vec<Needable>> {
    let all = present(&find_all(tx).await?);
    let module = match module {
        None => None,
        Some(key) => {
            check_exists(tx, key).await?;
            all.iter().find(|one| one.key == key)
        }
    };
    let modules = Modules::new(&all, blocks);
    let order: Vec<String> = sqlx::query_scalar(
        "SELECT key FROM schemas.modules WHERE archived_at IS NULL
         ORDER BY schemas.plain_label(labels ->> (SELECT split_part(culture::text, '-', 1)
                                                  FROM kernel.settings)), key",
    )
    .fetch_all(tx.conn())
    .await?;
    let blocks = blocks.iter().map(|block| Needable {
        key: block.key.to_owned(),
        names: block.names.into(),
        off: None,
    });
    let others = order.into_iter().filter_map(|key| {
        let one = modules.own.get(key.as_str())?;
        if module.is_some_and(|module| module.key == key) {
            return None;
        }
        // One that is needed can always be given up.
        let asked = module.filter(|module| !module.needs.contains(&key));
        let needs = [key.clone()];
        let off = asked.and_then(|module| {
            let refused = modules.check_needs(&module.key, &module.labels, &needs);
            refused.err()
        });
        Some(Needable {
            names: one.labels.clone(),
            off,
            key,
        })
    });
    Ok(blocks.chain(others).collect())
}

/// The modules that need this one, by name.
pub async fn needing(tx: &mut TenantTx, needed: &str) -> Result<Vec<(String, Labels)>> {
    let all: Vec<Module> = sqlx::query_as(
        "SELECT * FROM schemas.modules WHERE archived_at IS NULL AND $1 = ANY (needs)
         ORDER BY schemas.plain_label(labels ->> (SELECT split_part(culture::text, '-', 1)
                                                  FROM kernel.settings)), key",
    )
    .bind(needed)
    .fetch_all(tx.conn())
    .await?;
    Ok(all.into_iter().map(|one| (one.key, one.labels)).collect())
}

/// What the modules of the tenant are called, by key.
pub async fn names(tx: &mut TenantTx) -> Result<HashMap<String, Labels>> {
    let all = find_all(tx).await?.into_iter();
    Ok(all.map(|one| (one.key, one.labels)).collect())
}

/// What a module of the tenant needs. Nothing if there is no such module.
pub async fn needs_of(tx: &mut TenantTx, key: &str) -> Result<Vec<String>> {
    let needs = sqlx::query_scalar("SELECT needs FROM schemas.modules WHERE key = $1");
    let needs = needs.bind(key).fetch_optional(tx.conn()).await?;
    Ok(needs.unwrap_or_default())
}

/// The modules of some settings, by key, with what each one needs.
pub fn needs_in(settings: &SettingsState) -> Result<HashMap<String, Vec<String>>> {
    let own = modules_in(settings)?.into_iter();
    Ok(own.map(|one| (one.key, one.needs)).collect())
}

fn modules_in(settings: &SettingsState) -> Result<Vec<Module>> {
    let rows = settings.get(MODULES).cloned().unwrap_or_default();
    Ok(serde_json::from_value(Value::Array(rows))?)
}

/// Refuses a field whose module does not need that of its list, or of the object
/// that it leads to. To call after any change of the fields.
pub async fn check_reach(tx: &mut TenantTx) -> Result<()> {
    let modules = find_all(tx).await?;
    if modules.is_empty() {
        return Ok(());
    }
    let (properties, lists) = (store::properties(tx).await?, reach::lists(tx).await?);
    reach::check(&properties, &lists, &needs(&modules))
}

fn needs(modules: &[Module]) -> HashMap<&str, &[String]> {
    let modules = modules.iter();
    modules
        .map(|module| (module.key.as_str(), module.needs.as_slice()))
        .collect()
}

/// What a module has that leads to another one: it needs that one for as long as
/// there is any. The only place that tells it: the fields with one of its lists or
/// that lead to one of its objects, even archived, the tables linked to one of its
/// objects, then the widgets with one of its forms, the pages with one of its
/// widgets and the workflows on one of its objects.
async fn uses_of(tx: &mut TenantTx, module: &Module, needed: &str) -> Result<Vec<ModuleUse>> {
    let (properties, lists) = (store::properties(tx).await?, reach::lists(tx).await?);
    let choices = reach::choices(&properties, &lists).into_iter();
    let mut choices: Vec<_> = choices
        .filter(|choice| choice.of == module.key && choice.from == needed)
        .map(|choice| choice.field)
        .collect();
    choices.sort_by_key(|field| (field.schema_id, field.position, field.id));
    let labels = choices.into_iter().map(|field| field.labels.clone());
    let mut found: Vec<_> = labels.map(ModuleUse::Field).collect();
    let linked = linked::find_every(tx).await?.into_iter();
    let linked = linked.filter(|one| one.module == module.key && block_of(&one.object) == needed);
    found.extend(linked.map(|one| ModuleUse::Table(one.labels)));
    let need = Setting {
        kind: MODULE,
        within: &module.key,
        key: needed,
    };
    // They are of a block that this one does not know.
    let others = uses::of(tx, need).await?.into_iter();
    found.extend(others.map(|other| match other.object {
        "widget" => ModuleUse::Widget(other.labels),
        "form" => ModuleUse::Form(other.labels),
        "workflow" => ModuleUse::Workflow(other.labels),
        "automation" => ModuleUse::Automation(other.labels),
        "date_rule" => ModuleUse::DateRule(other.labels),
        "public_form" => ModuleUse::PublicForm(other.labels),
        "service" | "rust_service" => ModuleUse::Service(other.labels),
        "service_fill" => ModuleUse::Fill(other.labels),
        "transaction" => ModuleUse::Transaction(other.labels),
        _ => ModuleUse::Page(other.labels),
    }));
    Ok(found)
}

/// Refuses to do without a module that another one needs, even archived. Tells
/// what for.
pub async fn check_unneeded(tx: &mut TenantTx, key: &str) -> Result<()> {
    let all = find_all(tx).await?;
    // Something can be done about those that are not archived.
    let (archived, present): (Vec<_>, Vec<_>) = all
        .iter()
        .filter(|module| module.needs.iter().any(|needed| needed == key))
        .partition(|module| module.archived_at.is_some());
    let Some(module) = present.into_iter().chain(archived).next() else {
        return Ok(());
    };
    Err(Error::conflict(Reason::ModuleNeeded {
        by: module.labels.clone(),
        archived: module.archived_at.is_some(),
        uses: uses_of(tx, module, key).await?,
    }))
}

/// The refusal is told next to the module that is asked for.
fn on_need(error: Error, needed: &str) -> Error {
    error.on(format!("needs.{needed}"))
}

fn check_key(tx: &TenantTx, key: &str, others: &[Module]) -> Result<()> {
    let refused = if key.is_empty() {
        Error::invalid(Common::Required)
    } else if key.len() > MAX_LENGTH {
        Error::invalid(Common::TooLong { max: MAX_LENGTH })
    } else if !is_key(key) || !key.starts_with(|c: char| c.is_ascii_lowercase()) {
        Error::invalid(Reason::KeyFormat)
    } else if let Some(other) = others.iter().find(|module| module.key == key) {
        Error::conflict(Reason::ModuleKeyTaken {
            key: key.to_owned(),
            name: other.labels.clone(),
            archived: other.archived_at.is_some(),
        })
    } else if tx.is_reserved(key) {
        let key = key.to_owned();
        Error::conflict(Reason::ModuleKeyReserved { key })
    } else {
        return Ok(());
    };
    Err(refused.on("key"))
}

/// Two modules never have the same name, in the same language. One that comes back
/// is checked then.
pub async fn check_labels(
    tx: &mut TenantTx,
    labels: &Labels,
    blocks: &[Block],
    except: Option<&str>,
) -> Result<()> {
    let blocks: Vec<_> = blocks.iter().map(|block| block.names).collect();
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT language, theirs.value
         FROM (SELECT labels FROM schemas.modules
               WHERE key IS DISTINCT FROM $2 AND archived_at IS NULL
               UNION ALL SELECT jsonb_array_elements($3)) others,
             jsonb_each_text(others.labels) theirs (language, value)
         JOIN jsonb_each_text($1) ours (language, value) USING (language)
         WHERE schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
         LIMIT 1",
    )
    .bind(Jsonb(labels))
    .bind(except)
    .bind(json!(blocks))
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name)) => {
            let error = Error::conflict(Reason::ModuleExists { name });
            Err(error.on(format!("labels.{language}")))
        }
    }
}

/// The modules that there are, and what they need.
struct Modules<'a> {
    own: HashMap<&'a str, &'a Module>,
    blocks: &'a [Block],
}

impl<'a> Modules<'a> {
    fn new(own: &'a [Module], blocks: &'a [Block]) -> Self {
        Self {
            own: own
                .iter()
                .map(|module| (module.key.as_str(), module))
                .collect(),
            blocks,
        }
    }

    fn has(&self, key: &str) -> bool {
        self.own.contains_key(key) || self.blocks.iter().any(|block| block.key == key)
    }

    /// Checks what the module with this key is to need. It may not be there yet.
    fn check_needs(&self, key: &str, labels: &Labels, needs: &[String]) -> Result<()> {
        for needed in needs {
            if needed != key && !self.has(needed) {
                let error = Error::invalid(Reason::UnknownModule {
                    key: needed.clone(),
                });
                return Err(on_need(error, needed));
            }
            if let Some(mut path) = self.path(needed, key) {
                // As it is named now, or as it will be.
                path.push(labels.clone());
                let error = Error::conflict(Reason::ModuleCircle { path });
                return Err(on_need(error, needed));
            }
        }
        Ok(())
    }

    /// Names of the modules that lead from one to another by what they need, if
    /// any do. Without that of the last one.
    fn path(&self, from: &str, to: &str) -> Option<Vec<Labels>> {
        let mut seen = BTreeSet::new();
        let mut ways = vec![vec![from]];
        // The shortest one: it is the easiest to understand.
        while !ways.is_empty() {
            let mut next = Vec::new();
            for way in ways {
                let last = way[way.len() - 1];
                if last == to {
                    let modules = way[..way.len() - 1].iter();
                    return Some(modules.map(|key| self.own[key].labels.clone()).collect());
                }
                if !seen.insert(last) {
                    continue;
                }
                let needs = self.own.get(last).into_iter().flat_map(|m| &m.needs);
                next.extend(needs.map(|needed| {
                    let mut way = way.clone();
                    way.push(needed.as_str());
                    way
                }));
            }
            ways = next;
        }
        None
    }
}

/// Refuses settings where a module lacks another one that it needs. What people
/// see cannot need what is archived either.
pub fn check(tables: &'static [Table], settings: &SettingsState, blocks: &[Block]) -> Result<()> {
    check_all(tables, settings, blocks)?;
    let present = wholes::present(settings);
    match present == *settings {
        true => Ok(()),
        false => check_all(tables, &present, blocks),
    }
}

fn check_all(tables: &'static [Table], settings: &SettingsState, blocks: &[Block]) -> Result<()> {
    let own = modules_in(settings)?;
    let modules = Modules::new(&own, blocks);
    for module in &own {
        if let Some(needed) = module.needs.iter().find(|key| !modules.has(key)) {
            return Err(Error::conflict(Reason::NeededModuleMissing {
                name: module.labels.clone(),
                needed: needed.clone(),
            }));
        }
        modules.check_needs(&module.key, &module.labels, &module.needs)?;
    }
    let mut names = HashSet::new();
    let objects = settings.get(OBJECTS).into_iter().flatten();
    for object in objects {
        let object: Object = serde_json::from_value(object.clone())?;
        if !object.table().is_some_and(|table| names.insert(table)) {
            return Err(Error::conflict(Reason::ObjectKeyReserved {
                key: object.key,
            }));
        }
        if !modules.own.contains_key(object.module.as_str()) {
            return Err(Error::conflict(Reason::NeededModuleMissing {
                name: object.labels,
                needed: object.module,
            }));
        }
    }
    let known = own::objects(tables, settings);
    for linked in linked::rows(settings) {
        if !linked.table().is_some_and(|table| names.insert(table)) {
            return Err(Error::conflict(Reason::ObjectKeyReserved {
                key: linked.key,
            }));
        }
        let missing = |needed: &str| {
            Err(Error::conflict(Reason::NeededModuleMissing {
                name: linked.labels.clone(),
                needed: needed.to_owned(),
            }))
        };
        let Some(module) = modules.own.get(linked.module.as_str()) else {
            return missing(&linked.module);
        };
        let block = block_of(&linked.object);
        let needed = block == linked.module || module.needs.iter().any(|key| key == block);
        if !needed || !known.iter().any(|object| object.target == linked.object) {
            return missing(block);
        }
    }
    for linked in linked::rows(settings) {
        let Some(host) = &linked.host else { continue };
        let mut supplied = tables.iter().filter(|table| table.owner.is_some());
        if !names.contains(host) && !supplied.any(|table| table.target == host) {
            return Err(Error::conflict(Reason::NeededModuleMissing {
                name: linked.labels,
                needed: block_of(host).to_owned(),
            }));
        }
    }
    let (properties, lists) = (Properties::of(settings), reach::lists_in(settings));
    links::check(&properties, &known)?;
    reach::check(&properties, &lists, &needs(&own))
}

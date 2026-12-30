//! The modules that each tenant makes: a name, and the other modules that they
//! need. They are only made and changed in a copy, then put in production like
//! the other settings.
//!
//! The objects of a module can only lead to those of the modules it needs.

use std::collections::{BTreeSet, HashMap};

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use crm_kernel::culture::{self, Labels, Language};
use crm_kernel::http::{Json, Path};
use crm_kernel::structure::Block;
use crm_kernel::text::optional;
use crm_kernel::{
    Context, Db, Error, Permission, Reason as Common, Result, SettingsState, TenantTx, check_batch,
    events,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::model::is_key;
use crate::reason::ModuleUse;
use crate::{CREATE_MODULES, Reason, WRITE, objects, store};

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
struct Module {
    #[serde(skip_serializing)]
    #[ts(skip)]
    id: Uuid,
    key: String,
    #[sqlx(json)]
    labels: Labels,
    #[sqlx(json)]
    descriptions: Labels,
    /// Keys of the modules whose objects it can use, sorted: others of the
    /// tenant, or a block of the program.
    needs: Vec<String>,
}

/// Everyone sees them: their objects are for everyone.
async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Module>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(find_all(&mut tx).await?))
}

async fn find_all(tx: &mut TenantTx) -> Result<Vec<Module>> {
    Ok(sqlx::query_as("SELECT * FROM schemas.modules ORDER BY key")
        .fetch_all(tx.conn())
        .await?)
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct ModuleInput {
    /// Made from its name in English. It never changes.
    key: String,
    labels: Labels,
    descriptions: Labels,
    needs: Vec<String>,
}

/// What may change once it exists: its key may not.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct ModuleUpdate {
    labels: Labels,
    /// None is required.
    descriptions: Labels,
    needs: Vec<String>,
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
async fn begin(db: &Db, ctx: &Context) -> Result<TenantTx> {
    // Roles have both.
    ctx.require(WRITE)?;
    let mut tx = db.begin(ctx, CREATE_MODULES).await?;
    check_batch(&mut tx).await?;
    // Their names, their keys and what they need are looked at one after the
    // other.
    store::lock_structure(&mut tx).await?;
    Ok(tx)
}

async fn add(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<ModuleInput>,
) -> Result<(StatusCode, Json<Module>)> {
    let mut tx = begin(&db, &ctx).await?;
    let language = culture::reference(&mut tx).await?.language();
    let key = input.key;
    let input = ModuleUpdate {
        labels: input.labels,
        descriptions: input.descriptions,
        needs: input.needs,
    };
    let input = input.validated(language)?;
    let others = find_all(&mut tx).await?;
    check_key(&db, &key, &others)?;
    let blocks = db.blocks();
    check_labels(&mut tx, &input.labels, &blocks, None).await?;
    let modules = Modules::new(&others, &blocks);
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
    events::record(&mut tx, objects::MODULE_CREATED, module.id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(module)))
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path(key): Path<String>,
    Json(input): Json<ModuleUpdate>,
) -> Result<Json<Module>> {
    let mut tx = begin(&db, &ctx).await?;
    let language = culture::reference(&mut tx).await?.language();
    let input = input.validated(language)?;
    let all = find_all(&mut tx).await?;
    let before = all.iter().find(|module| module.key == key);
    let before = before.ok_or(Error::NotFound)?;
    let blocks = db.blocks();
    // One named before the program had the same name can still be changed.
    let changed = input.labels.changed_from(&before.labels);
    check_labels(&mut tx, &changed, &blocks, Some(&key)).await?;
    Modules::new(&all, &blocks).check_needs(&key, &before.labels, &input.needs)?;
    for needed in before.needs.iter().filter(|key| !input.needs.contains(key)) {
        let uses = uses_of(&mut tx, before, needed).await?;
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
    events::record(&mut tx, objects::MODULE_UPDATED, before.id).await?;
    tx.commit().await?;
    Ok(Json(module))
}

/// What a module has that leads to the objects of another one: it needs that
/// one for as long as there is any. The only place that tells it. Modules have
/// no field nor table of their own yet.
async fn uses_of(_: &mut TenantTx, _: &Module, _: &str) -> Result<Vec<ModuleUse>> {
    Ok(Vec::new())
}

/// The refusal is told next to the module that is asked for.
fn on_need(error: Error, needed: &str) -> Error {
    error.on(format!("needs.{needed}"))
}

fn check_key(db: &Db, key: &str, others: &[Module]) -> Result<()> {
    let refused = if key.is_empty() {
        Error::invalid(Common::Required)
    } else if key.len() > MAX_LENGTH {
        Error::invalid(Common::TooLong { max: MAX_LENGTH })
    } else if !is_key(key) || !key.starts_with(|c: char| c.is_ascii_lowercase()) {
        Error::invalid(Reason::KeyFormat)
    } else if let Some(other) = others.iter().find(|module| module.key == key) {
        let (key, name) = (key.to_owned(), other.labels.clone());
        Error::conflict(Reason::ModuleKeyTaken { key, name })
    } else if db.is_reserved(key) {
        let key = key.to_owned();
        Error::conflict(Reason::ModuleKeyReserved { key })
    } else {
        return Ok(());
    };
    Err(refused.on("key"))
}

/// Two modules never have the same name, in the same language.
async fn check_labels(
    tx: &mut TenantTx,
    labels: &Labels,
    blocks: &[Block],
    except: Option<&str>,
) -> Result<()> {
    let blocks: Vec<_> = blocks.iter().map(|block| block.names).collect();
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT language, theirs.value
         FROM (SELECT labels FROM schemas.modules WHERE key IS DISTINCT FROM $2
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

/// Refuses settings where a module lacks another one that it needs.
pub fn check(settings: &SettingsState, blocks: &[Block]) -> Result<()> {
    let rows = settings.get(MODULES).cloned().unwrap_or_default();
    let own: Vec<Module> = serde_json::from_value(Value::Array(rows))?;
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
    Ok(())
}

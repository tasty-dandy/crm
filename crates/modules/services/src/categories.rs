//! « Catégories de services »: what the contracts are for, « Service de SMS » for instance.
//!
//! One list for the whole company, like the norms: two modules speak of the same thing. A
//! category is known by its key, in English, that never changes. Its names can.

use std::collections::{HashMap, HashSet};

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use crm_kernel::actions::Action;
use crm_kernel::culture::{Labels, Language, Names};
use crm_kernel::http::{Json, Path};
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{
    Context, Db, Error, Reason as Common, Result, SettingsState, TenantTx, events, settings_lock,
    text,
};
use crm_schemas::WRITE;
use serde::{Deserialize, Serialize};
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::{CATEGORIES, CATEGORY, CONTRACT, Reason, objects, store};

const MAX_KEY: usize = 50;

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(all).post(create))
        .route("/{id}", put(update).delete(delete))
}

/// What can be done with the categories: the buttons of the screens, and what a program
/// is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ServiceCategoryAction")]
enum CategoryAction {
    Add,
    Rename,
    Delete,
}

impl CategoryAction {
    /// `off`: what would refuse it now.
    fn told(self, off: Option<&Error>) -> Action<Self> {
        let names = match self {
            Self::Add => Names::new(
                "Ajouter une catégorie",
                "Add a category",
                "Añadir una categoría",
                "Kategorie hinzufügen",
                "Aggiungere una categoria",
            ),
            Self::Rename => Names::new(
                "Renommer",
                "Rename",
                "Cambiar el nombre",
                "Umbenennen",
                "Rinominare",
            ),
            Self::Delete => Names::new("Supprimer", "Delete", "Eliminar", "Löschen", "Eliminare"),
        };
        Action::new(self, names, off)
    }
}

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Row {
    id: Uuid,
    pub key: String,
    #[sqlx(json)]
    pub labels: Labels,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ServiceCategory")]
struct Category {
    id: Uuid,
    /// Programs know it by this, in every company.
    key: String,
    labels: Labels,
    /// The contracts that are in it, in all the modules.
    used_by: Vec<Usage>,
    rename: Action<CategoryAction>,
    delete: Action<CategoryAction>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ServiceCategories")]
struct All {
    categories: Vec<Category>,
    add: Action<CategoryAction>,
}

fn setting(key: &str) -> Setting<'_> {
    Setting {
        kind: CATEGORY,
        within: "",
        key,
    }
}

/// What would refuse any change now.
async fn lock(tx: &mut TenantTx) -> Result<Option<Error>> {
    Ok(match tx.context().require(WRITE) {
        Ok(()) => settings_lock(tx).await?.any,
        Err(refused) => Some(refused),
    })
}

async fn category(tx: &mut TenantTx, row: Row, lock: Option<&Error>) -> Result<Category> {
    let used_by = uses::of(tx, setting(&row.key)).await?;
    let used = (!used_by.is_empty()).then(|| {
        let used_by = used_by.clone();
        Error::conflict(Common::SettingUsed { used_by })
    });
    Ok(Category {
        id: row.id,
        key: row.key,
        labels: row.labels,
        used_by,
        rename: CategoryAction::Rename.told(lock),
        delete: CategoryAction::Delete.told(lock.or(used.as_ref())),
    })
}

pub async fn rows(tx: &mut TenantTx) -> Result<Vec<Row>> {
    Ok(
        sqlx::query_as("SELECT id, key, labels FROM services.categories ORDER BY key")
            .fetch_all(tx.conn())
            .await?,
    )
}

/// The names of the category of each contract that has one, by full name of the contract.
pub async fn of_contracts(tx: &mut TenantTx) -> Result<HashMap<String, Labels>> {
    let all: Vec<(String, Jsonb<Labels>)> = sqlx::query_as(
        "SELECT 'm_' || c.module || ':' || c.key, category.labels
         FROM services.contracts c JOIN services.categories category ON category.key = c.category",
    )
    .fetch_all(tx.conn())
    .await?;
    Ok(all
        .into_iter()
        .map(|(name, labels)| (name, labels.0))
        .collect())
}

async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<All>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let lock = lock(&mut tx).await?;
    let mut categories = Vec::new();
    for row in rows(&mut tx).await? {
        categories.push(category(&mut tx, row, lock.as_ref()).await?);
    }
    let add = CategoryAction::Add.told(lock.as_ref());
    Ok(Json(All { categories, add }))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ServiceCategoryInput")]
struct Input {
    /// Made from its name in English by default.
    #[ts(optional)]
    key: Option<String>,
    labels: Labels,
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<Input>,
) -> Result<(StatusCode, Json<Category>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let language = store::language(&mut tx).await?;
    let labels = input.labels.validated("labels", language)?;
    uses::lock(&mut tx).await?;
    check_names(&mut tx, &labels, None).await?;
    let name = labels.get(Language::En).or(labels.get(language));
    let key = input.key.unwrap_or_else(|| key_of(name.unwrap_or("")));
    let starts = key.starts_with(|first: char| first.is_ascii_lowercase());
    if !starts || key.len() > MAX_KEY || !crm_schemas::is_key(&key) {
        return Err(Error::invalid(crm_schemas::Reason::KeyFormat).on("key"));
    }
    if rows(&mut tx).await?.iter().any(|other| other.key == key) {
        return Err(Error::conflict(crm_schemas::Reason::KeyTaken { key }).on("key"));
    }
    let row: Row = sqlx::query_as(
        "INSERT INTO services.categories (id, key, labels) VALUES ($1, $2, $3)
         RETURNING id, key, labels",
    )
    .bind(Uuid::now_v7())
    .bind(key)
    .bind(Jsonb(labels))
    .fetch_one(tx.conn())
    .await?;
    events::record(&mut tx, objects::CATEGORY_CREATED, row.id).await?;
    let made = category(&mut tx, row, None).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// Never another one when it is taken: a category is known by it in every company.
fn key_of(name: &str) -> String {
    match text::key_of(name, '_', MAX_KEY - "category_".len()) {
        Some(key) if key.starts_with(|first: char| first.is_ascii_lowercase()) => key,
        Some(key) => format!("category_{key}"),
        None => String::new(),
    }
}

/// Two categories never have the same name in the same language.
async fn check_names(tx: &mut TenantTx, labels: &Labels, except: Option<Uuid>) -> Result<()> {
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT language, theirs.value
         FROM services.categories, jsonb_each_text(labels) theirs (language, value)
         JOIN jsonb_each_text($1) ours (language, value) USING (language)
         WHERE id IS DISTINCT FROM $2
             AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
         LIMIT 1",
    )
    .bind(Jsonb(labels))
    .bind(except)
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name)) => {
            let error = Error::conflict(Reason::CategoryExists { name });
            Err(error.on(format!("labels.{language}")))
        }
    }
}

async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Row> {
    let all = rows(tx).await?;
    let row = all.into_iter().find(|row| row.id == id);
    row.ok_or(Error::NotFound)
}

/// Its key may not change.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ServiceCategoryUpdate")]
struct Update {
    labels: Labels,
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<Update>,
) -> Result<Json<Category>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let language = store::language(&mut tx).await?;
    let labels = input.labels.validated("labels", language)?;
    uses::lock(&mut tx).await?;
    find(&mut tx, id).await?;
    check_names(&mut tx, &labels, Some(id)).await?;
    let row: Row = sqlx::query_as(
        "UPDATE services.categories SET labels = $2 WHERE id = $1 RETURNING id, key, labels",
    )
    .bind(id)
    .bind(Jsonb(labels))
    .fetch_one(tx.conn())
    .await?;
    events::record(&mut tx, objects::CATEGORY_UPDATED, id).await?;
    let changed = category(&mut tx, row, None).await?;
    tx.commit().await?;
    Ok(Json(changed))
}

/// Refused while a contract is in it, even one of an archived module.
async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let row = find(&mut tx, id).await?;
    uses::check_none(&mut tx, setting(&row.key)).await?;
    sqlx::query("DELETE FROM services.categories WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, objects::CATEGORY_DELETED, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Refuses a category that is not there. Nobody deletes it until the end of the
/// transaction: the uses are locked.
pub async fn check(tx: &mut TenantTx, key: Option<&str>) -> Result<()> {
    let Some(key) = key else { return Ok(()) };
    if rows(tx).await?.iter().any(|row| row.key == key) {
        return Ok(());
    }
    Err(Error::invalid(Reason::UnknownCategory).on("category"))
}

/// The contracts that are in one, archived modules included.
pub async fn relying_on(tx: &mut TenantTx, key: &str) -> Result<Vec<Usage>> {
    let contracts: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, name FROM services.contracts WHERE category = $1
         ORDER BY module, lower(name)",
    )
    .bind(key)
    .fetch_all(tx.conn())
    .await?;
    let usage = |(id, name): (Uuid, String)| Usage {
        object: CONTRACT,
        id,
        labels: Labels::in_every_language(&name),
    };
    Ok(contracts.into_iter().map(usage).collect())
}

/// Keys of those that the settings have.
pub fn kept(settings: &SettingsState) -> HashSet<&str> {
    let rows = settings.get(CATEGORIES).into_iter().flatten();
    rows.filter_map(|row| row["key"].as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_comes_from_the_name_in_english() {
        assert_eq!(key_of("SMS"), "sms");
        assert_eq!(key_of("Address search"), "address_search");
        assert_eq!(key_of("2FA"), "category_2fa");
        assert_eq!(key_of("日本"), "");
    }
}

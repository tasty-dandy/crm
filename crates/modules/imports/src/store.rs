//! The imports themselves, in the database.

use std::collections::BTreeMap;

use crm_kernel::text::{key_of, required};
use crm_kernel::{Error, Reason as Common, Result, TenantTx, events};
use crm_schemas::Table;
use serde::Deserialize;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::IMPORT;
use crate::convert::plain;
use crate::file::same;
use crate::model::{Column, Object, OnExisting, Settings};
use crate::objects::{IMPORT_ARCHIVED, IMPORT_CREATED, IMPORT_UPDATED};
use crate::reason::Reason;

const MAX_NAME: usize = 100;
const MAX_KEY: usize = 60;

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Import {
    pub id: Uuid,
    pub key: String,
    pub name: String,
    pub object: String,
    sheet: Option<String>,
    on_existing: OnExisting,
    columns: Json<Vec<Column>>,
    fixed: Json<BTreeMap<String, String>>,
    pub preset: Option<Uuid>,
    pub version: i32,
    pub last_run: Option<Uuid>,
    pub archived: bool,
}

const COLUMNS: &str = "id, key, name, object, sheet, on_existing, columns, fixed, preset,
    version, last_run, archived_at IS NOT NULL AS archived";

impl Import {
    pub fn settings(&self) -> Settings {
        Settings {
            sheet: self.sheet.clone(),
            on_existing: self.on_existing,
            columns: self.columns.0.clone(),
            fixed: self.fixed.0.clone(),
            preset: self.preset,
        }
    }
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct ImportInput {
    pub name: String,
    /// Name of the type of record. Never changes once it is saved.
    pub object: String,
    #[serde(flatten)]
    pub settings: Settings,
    /// Of the import that was read, to change it.
    pub version: Option<i32>,
}

/// Those that are not archived, by name.
pub async fn all(tx: &mut TenantTx) -> Result<Vec<Import>> {
    let query = format!(
        "SELECT {COLUMNS} FROM imports.imports WHERE archived_at IS NULL ORDER BY lower(name), id"
    );
    let found = sqlx::query_as(sqlx::AssertSqlSafe(query));
    Ok(found.fetch_all(tx.conn()).await?)
}

/// Archived or not.
pub async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Import> {
    let query = format!("SELECT {COLUMNS} FROM imports.imports WHERE id = $1");
    let found = sqlx::query_as(sqlx::AssertSqlSafe(query)).bind(id);
    found
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)
}

/// Those that are not archived and complete their records with this preset.
pub async fn with_preset(tx: &mut TenantTx, preset: Uuid) -> Result<Vec<Import>> {
    let query = format!(
        "SELECT {COLUMNS} FROM imports.imports
         WHERE preset = $1 AND archived_at IS NULL ORDER BY lower(name), id"
    );
    let found = sqlx::query_as(sqlx::AssertSqlSafe(query)).bind(preset);
    Ok(found.fetch_all(tx.conn()).await?)
}

pub async fn with_key(tx: &mut TenantTx, key: &str) -> Result<Import> {
    let query = format!("SELECT {COLUMNS} FROM imports.imports WHERE key = $1");
    let found = sqlx::query_as(sqlx::AssertSqlSafe(query)).bind(key);
    found
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)
}

/// The same one, that nobody else changes until the end of the transaction.
pub async fn lock(tx: &mut TenantTx, id: Uuid) -> Result<Import> {
    let query = format!("SELECT {COLUMNS} FROM imports.imports WHERE id = $1 FOR UPDATE");
    let found = sqlx::query_as(sqlx::AssertSqlSafe(query)).bind(id);
    let found: Option<Import> = found.fetch_optional(tx.conn()).await?;
    let found = found.ok_or(Error::NotFound)?;
    match found.archived {
        true => Err(Error::conflict(Reason::ImportArchived)),
        false => Ok(found),
    }
}

async fn check_name(tx: &mut TenantTx, id: Option<Uuid>, name: String) -> Result<String> {
    let name = required("name", name)?;
    if name.chars().count() > MAX_NAME {
        return Err(Error::invalid(Common::TooLong { max: MAX_NAME }).on("name"));
    }
    let taken: Option<String> = sqlx::query_scalar(
        "SELECT name FROM imports.imports
         WHERE id IS DISTINCT FROM $1 AND archived_at IS NULL AND lower(name) = lower($2)",
    )
    .bind(id)
    .bind(&name)
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        Some(name) => Err(Error::conflict(Reason::ImportExists { name }).on("name")),
        None => Ok(name),
    }
}

/// Made from the name: an address that someone can read. Those that are archived keep theirs.
async fn new_key(tx: &mut TenantTx, name: &str) -> Result<String> {
    // So that two people do not get the same one.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('imports.keys'))")
        .execute(tx.conn())
        .await?;
    let base = key_of(name, '-', MAX_KEY).unwrap_or_else(|| IMPORT.to_owned());
    let taken: Vec<String> =
        sqlx::query_scalar("SELECT key FROM imports.imports WHERE starts_with(key, $1)")
            .bind(&base)
            .fetch_all(tx.conn())
            .await?;
    let mut others = (2..).map(|rank| format!("{base}-{rank}"));
    let free = |key: &String| !taken.contains(key);
    match free(&base) {
        true => Ok(base),
        false => Ok(others.find(free).expect("there is always one more")),
    }
}

/// The object that it can fill, for whoever asks.
pub async fn object(tx: &mut TenantTx, tables: &'static [Table], name: &str) -> Result<Object> {
    let object = Object::find(tx, tables, name).await?;
    let object = object.ok_or_else(|| Error::invalid(Reason::ObjectNotFilled).on("object"))?;
    tx.context().require(object.write())?;
    Ok(object)
}

pub async fn create(
    tx: &mut TenantTx,
    tables: &'static [Table],
    input: ImportInput,
) -> Result<Uuid> {
    let object = object(tx, tables, &input.object).await?;
    let name = check_name(tx, None, input.name).await?;
    let key = new_key(tx, &name).await?;
    let id = Uuid::now_v7();
    let settings = input.settings.validated(tx, &object, None).await?;
    sqlx::query(
        "INSERT INTO imports.imports (id, key, name, object, sheet, on_existing, columns, fixed,
                                      preset, version)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 1)",
    )
    .bind(id)
    .bind(key)
    .bind(name)
    .bind(object.name())
    .bind(settings.sheet)
    .bind(settings.on_existing)
    .bind(Json(settings.columns))
    .bind(Json(settings.fixed))
    .bind(settings.preset)
    .execute(tx.conn())
    .await?;
    events::record(tx, IMPORT_CREATED, id).await?;
    Ok(id)
}

pub async fn update(
    tx: &mut TenantTx,
    tables: &'static [Table],
    id: Uuid,
    input: ImportInput,
) -> Result<()> {
    let before = lock(tx, id).await?;
    let object = object(tx, tables, &before.object).await?;
    if input.version != Some(before.version) {
        return Err(Error::conflict(Reason::ImportChanged));
    }
    let name = check_name(tx, Some(id), input.name).await?;
    let settings = input.settings;
    let settings = settings.validated(tx, &object, before.preset).await?;
    if name == before.name && settings == before.settings() {
        return Ok(());
    }
    sqlx::query(
        "UPDATE imports.imports SET name = $2, sheet = $3, on_existing = $4, columns = $5,
             fixed = $6, preset = $7, version = version + 1
         WHERE id = $1",
    )
    .bind(id)
    .bind(name)
    .bind(settings.sheet)
    .bind(settings.on_existing)
    .bind(Json(settings.columns))
    .bind(Json(settings.fixed))
    .bind(settings.preset)
    .execute(tx.conn())
    .await?;
    events::record(tx, IMPORT_UPDATED, id).await
}

/// The word of a column means this value from now on, for the next files too. Gives the import
/// as it is then.
pub async fn learn(
    tx: &mut TenantTx,
    object: &Object,
    import: Import,
    column: &str,
    (word, value): (&str, &str),
) -> Result<Import> {
    let mut settings = import.settings();
    let mut columns = settings.columns.iter_mut();
    let found = columns.find(|one| one.field.is_some() && same(&one.name) == same(column));
    let found = found.ok_or_else(|| {
        let name = column.to_owned();
        Error::conflict(Reason::ColumnNotUsed { name })
    })?;
    found.words.retain(|known, _| plain(known) != plain(word));
    found.words.insert(word.to_owned(), value.to_owned());
    let settings = settings.validated(tx, object, import.preset).await?;
    sqlx::query("UPDATE imports.imports SET columns = $2, version = version + 1 WHERE id = $1")
        .bind(import.id)
        .bind(Json(settings.columns))
        .execute(tx.conn())
        .await?;
    events::record(tx, IMPORT_UPDATED, import.id).await?;
    find(tx, import.id).await
}

/// It is not there any more, but the histories of its records still name it.
pub async fn archive(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    lock(tx, id).await?;
    sqlx::query("UPDATE imports.imports SET archived_at = now() WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(tx, IMPORT_ARCHIVED, id).await
}

//! Fields that lead to a record of another object, or of their own: only to an
//! object within the reach of the module that has them. Those of the program only
//! reach each other.
//!
//! Nobody learns the name of a record that they do not see: whatever shows a link
//! asks for the names here.

use std::collections::HashMap;

use axum::extract::State;
use axum::routing::get;
use axum::{Extension, Router};
use crm_kernel::conditions::{self, Asked as Named, Condition};
use crm_kernel::culture::Labels;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::records::RecordType;
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Context, Db, Error, Permission, Reason as Common, Result, TenantTx};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::routes::Tables;
use crate::structure::Properties;
use crate::{Definition, Field, FieldType, Reason, Table, held, linked, named, own, reach};

/// Of the records whose names are asked for at once.
const MAX_IDS: usize = 100;

/// Refuses a link to this object for a field of a table, or of a group without
/// one.
pub fn check_field(tables: &[&Table], table: Option<&Table>, target: &str) -> Result<()> {
    if table.is_none() {
        return Err(Error::invalid(Reason::LinkNotHere).on("type"));
    }
    if named::named(target).is_some() {
        return Ok(());
    }
    let mut objects = tables.iter().filter(|table| table.owner.is_none());
    if !objects.any(|object| object.target == target) {
        return Err(Error::invalid(Reason::UnknownObject).on("target"));
    }
    Ok(())
}

/// The same for the fields of some settings, that have these objects.
pub fn check(properties: &Properties, objects: &[&Table]) -> Result<()> {
    held::check(properties)?;
    for field in &properties.fields {
        let Some(target) = &field.target else {
            continue;
        };
        let mut schemas = properties.schemas.iter();
        let schema = schemas.find(|schema| schema.id == field.schema_id);
        if schema.is_none_or(|schema| schema.target.is_none()) {
            return Err(Error::conflict(Reason::LinkNotHere));
        }
        let known = objects.iter().any(|object| object.target == target);
        if !known && field.names().is_none() {
            return Err(Error::conflict(Reason::NeededModuleMissing {
                name: field.labels.clone(),
                needed: reach::block_of(target).to_owned(),
            }));
        }
    }
    Ok(())
}

/// The type of the records that a link leads to.
async fn find(tx: &mut TenantTx, target: &str) -> Result<Option<RecordType>> {
    let records = tx.records().await?;
    let is = |record: &&RecordType| {
        let properties = record.object.properties.as_ref();
        properties.is_some_and(|properties| properties.target == target)
    };
    Ok(records.iter().find(is).cloned())
}

/// Where the records are told that links lead to this object from: a table, whose history
/// has them, and the column, which has a list of them when there can be several. Archived
/// fields too.
pub async fn leading_to(tx: &mut TenantTx, target: &str) -> Result<Vec<(&'static str, String)>> {
    let fields: Vec<(String, String)> = sqlx::query_as(
        "SELECT s.target, f.column_name FROM schemas.fields f
         JOIN schemas.schemas s ON s.id = f.schema_id
         WHERE f.target = $1 AND f.column_name IS NOT NULL AND s.target IS NOT NULL
         ORDER BY f.id",
    )
    .bind(target)
    .fetch_all(tx.conn())
    .await?;
    let tables = tables_by_target(&tx.records().await?);
    let found = fields.into_iter();
    Ok(found
        .filter_map(|(of, column)| Some((*tables.get(of.as_str())?, column)))
        .collect())
}

/// The tables of the records, and of their parts, by the names of their properties.
pub fn tables_by_target(records: &[RecordType]) -> HashMap<&'static str, &'static str> {
    let mut tables = HashMap::new();
    for record in records {
        let object = record.object;
        let own = object.properties.as_ref();
        let own = own.map(|own| (own.target, object.table));
        let parts = object.parts.iter();
        let parts = parts.filter_map(|part| Some((part.properties.as_ref()?.target, part.table)));
        tables.extend(own.into_iter().chain(parts));
    }
    tables
}

/// Full name of the table of the records, or of the linked rows, that have these properties.
pub fn table_of(records: &[RecordType], target: &str) -> Option<&'static str> {
    let own = records.iter().map(|record| {
        let object = record.object;
        (object.properties.as_ref(), object.table)
    });
    let parts = records.iter().flat_map(|record| record.object.parts);
    let parts = parts.map(|part| (part.properties.as_ref(), part.table));
    let mut all = own.chain(parts);
    let found = all.find(|(own, _)| own.is_some_and(|own| own.target == target));
    found.map(|(_, table)| table)
}

/// Kind of a field among the settings that rely on others.
pub const FIELD: &str = "schema.field";

/// The same for a table linked to an object.
pub const TABLE: &str = "linked_table";

/// The guard with this key, for the rows called `t` of the records of an object.
async fn guard(
    tx: &mut TenantTx,
    key: &str,
    record: &RecordType,
    parameter: usize,
) -> Result<Condition> {
    let named = Named {
        key,
        object: record.object.name,
        row: "t",
        parameter,
        draft: None,
    };
    conditions::find(tx, named).await
}

/// Refuses guards that are not about the object that a field leads to. They are
/// not deleted until the end of the transaction.
pub async fn check_guards(
    tx: &mut TenantTx,
    target: &str,
    of_record: &Option<String>,
    of_search: &Option<String>,
) -> Result<()> {
    for (key, name) in [(of_record, "guard"), (of_search, "search_guard")] {
        let Some(key) = key else { continue };
        if named::named(target).is_some() {
            return Err(Error::invalid(Reason::RuleMismatch).on(name));
        }
        uses::lock(tx).await?;
        let record = find(tx, target).await?.ok_or(Error::NotFound)?;
        let found = guard(tx, key, &record, 1).await;
        found.map_err(|error| error.on(name))?;
    }
    Ok(())
}

/// The fields with a guard, archived ones included.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    if setting.kind != "guard" {
        return Ok(Vec::new());
    }
    let fields: Vec<(Uuid, Jsonb<Labels>)> = sqlx::query_as(
        "SELECT id, labels FROM schemas.fields WHERE $1 IN (guard, search_guard) ORDER BY id",
    )
    .bind(setting.key)
    .fetch_all(tx.conn())
    .await?;
    let usage = |(id, Jsonb(labels))| Usage {
        object: FIELD,
        id,
        labels,
    };
    let mut all: Vec<_> = fields.into_iter().map(usage).collect();
    let tables = linked::find_every(tx).await?.into_iter();
    let tables = tables.filter(|one| one.guard.as_deref() == Some(setting.key));
    all.extend(tables.map(|one| Usage {
        object: TABLE,
        id: one.id,
        labels: one.labels,
    }));
    Ok(all)
}

/// The fields whose guard is no longer there, or no longer means anything.
pub async fn unsound(tx: &mut TenantTx) -> Result<Vec<Usage>> {
    let fields: Vec<Field> = sqlx::query_as(
        "SELECT f.* FROM schemas.fields f JOIN schemas.schemas s ON s.id = f.schema_id
         WHERE COALESCE(f.guard, f.search_guard) IS NOT NULL AND f.archived_at IS NULL
             AND NOT schemas.is_archived(s.target)
         ORDER BY f.id",
    )
    .fetch_all(tx.conn())
    .await?;
    let mut unsound = Vec::new();
    for field in fields {
        let Some(record) = find(tx, field.target.as_deref().unwrap_or_default()).await? else {
            continue;
        };
        for key in [&field.guard, &field.search_guard].into_iter().flatten() {
            match guard(tx, key, &record, 1).await {
                Ok(_) => {}
                Err(error @ (Error::Database(_) | Error::Internal(_))) => return Err(error),
                Err(_) => {
                    unsound.push(Usage {
                        object: FIELD,
                        id: field.id,
                        labels: field.labels.clone(),
                    });
                    break;
                }
            }
        }
    }
    for one in linked::find_all(tx).await? {
        let Some(key) = &one.guard else {
            continue;
        };
        let about = match &one.host {
            Some(host) => host.clone(),
            None => match find(tx, &one.object).await? {
                Some(record) => record.object.name.to_owned(),
                None => continue,
            },
        };
        let asked = conditions::Asked {
            key,
            object: &about,
            row: "t",
            parameter: 1,
            draft: None,
        };
        match conditions::find(tx, asked).await {
            Ok(_) => {}
            Err(error @ (Error::Database(_) | Error::Internal(_))) => return Err(error),
            Err(_) => unsound.push(Usage {
                object: TABLE,
                id: one.id,
                labels: one.labels,
            }),
        }
    }
    Ok(unsound)
}

/// Refuses a link to a record that does not meet the guard of its field, even one
/// that was there already: the record may have changed since.
async fn check_met(tx: &mut TenantTx, field: &Field, target: &str, id: Uuid) -> Result<()> {
    let Some(key) = &field.guard else {
        return Ok(());
    };
    let refused = |error: Error| error.on(format!("extended.{}", field.key));
    let record = find(tx, target).await?.ok_or(Error::NotFound)?;
    let guard = guard(tx, key, &record, 2).await.map_err(refused)?;
    // Names only come from the code, or were checked: see `Object::table`.
    let met: bool = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT FROM {} t WHERE t.id = $1 AND ({}))",
        record.object.table, guard.sql
    )))
    .bind(id)
    .bind(guard.input)
    .fetch_one(tx.conn())
    .await?;
    if met {
        return Ok(());
    }
    let guard = guard.labels;
    Err(refused(Error::invalid(Reason::LinkedRecordOffGuard {
        guard,
    })))
}

/// Those of a value, one or several.
pub fn items(value: &Value) -> &[Value] {
    match value {
        Value::Array(items) => items,
        value => std::slice::from_ref(value),
    }
}

/// Refuses a new link to a record that is not there, that whoever asks does not
/// see, or that is archived. Those that were there already are kept as they are,
/// as long as they meet the guard of their field.
pub async fn check_values(
    tx: &mut TenantTx,
    definition: &Definition,
    extended: &Map<String, Value>,
    current: &Map<String, Value>,
) -> Result<()> {
    for field in definition.active_fields() {
        let (Some(target), Some(value)) = (&field.target, extended.get(&field.key)) else {
            continue;
        };
        if let Some(names) = field.names() {
            let had = current.get(&field.key).map_or(&[][..], items);
            for value in items(value).iter().filter(|value| !had.contains(value)) {
                let id = value.as_str().and_then(|id| Uuid::parse_str(id).ok());
                let refused = |error: Error| error.on(format!("extended.{}", field.key));
                let id = id.ok_or_else(|| refused(Error::invalid(Reason::UnknownRecord)))?;
                let known = named::check_new(tx, field, names, id).await;
                known.map_err(refused)?;
            }
            continue;
        }
        let had = current.get(&field.key).map_or(&[][..], items);
        for value in items(value) {
            let id = value.as_str().and_then(|id| Uuid::parse_str(id).ok());
            if had.contains(value) {
                if let Some(id) = id {
                    check_met(tx, field, target, id).await?;
                }
                continue;
            }
            let refused = |reason| Error::invalid(reason).on(format!("extended.{}", field.key));
            let found = match id {
                Some(id) => seen(tx, target, Asked::Ids(&[id])).await?.pop(),
                None => None,
            };
            match found {
                None => return Err(refused(Reason::UnknownRecord)),
                Some(record) if record.archived => {
                    return Err(refused(Reason::LinkedRecordArchived));
                }
                Some(record) => check_met(tx, field, target, record.id).await?,
            }
        }
    }
    Ok(())
}

/// The links of these values, each one by itself, with the key of its field and its target.
pub fn of<'a>(
    definition: Option<&'a Definition>,
    extended: &'a Map<String, Value>,
) -> impl Iterator<Item = (&'a str, &'a str, &'a Value)> {
    let fields = definition.into_iter().flat_map(Definition::active_fields);
    fields
        .filter(|field| field.field_type == FieldType::Link)
        .filter_map(|field| {
            let (key, target) = (field.key.as_str(), field.target.as_deref()?);
            let values = items(extended.get(&field.key)?).iter();
            Some(values.map(move |value| (key, target, value)))
        })
        .flatten()
}

/// A record that a link leads to.
#[derive(Clone, Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct LinkedRecord {
    pub id: Uuid,
    pub name: String,
    pub archived: bool,
}

/// Which records are asked for.
pub enum Asked<'a> {
    Ids(&'a [Uuid]),
    /// Ten at most, by name. None that is archived, nor that does not meet this condition:
    /// SQL on the rows called `t`, with what it reads in the parameter [`CONDITION`].
    Search(&'a str, Option<(String, Jsonb<Value>)>),
}

/// Number of the parameter of the condition of a search.
pub const CONDITION: usize = 4;

/// Those of an object that whoever asks sees.
async fn seen(tx: &mut TenantTx, target: &str, asked: Asked<'_>) -> Result<Vec<LinkedRecord>> {
    let record = find(tx, target).await?.ok_or(Error::NotFound)?;
    seen_of(tx, &record, asked).await
}

/// The same for whoever knows the type of the records.
pub async fn seen_of(
    tx: &mut TenantTx,
    record: &RecordType,
    asked: Asked<'_>,
) -> Result<Vec<LinkedRecord>> {
    if !tx.allows(record.table.read) {
        return Ok(Vec::new());
    }
    let name = format!("concat_ws(' ', {})", record.object.title.join(", "));
    let table = record.object.table;
    let (owners, in_charge) = match record.in_charge {
        Some(assignment) => (tx.owners_seen(assignment.read), assignment.column),
        None => (None, "id"),
    };
    let in_sight = crm_kernel::seen(table, in_charge, "t", 1);
    let (search, condition, ids) = match asked {
        Asked::Ids(ids) => ("", None, Some(ids)),
        Asked::Search(text, condition) => (text, condition, None),
    };
    let (met, input) = condition.unwrap_or_else(|| {
        (
            format!("${CONDITION}::jsonb IS NOT NULL"),
            Jsonb(Value::Null),
        )
    });
    // Names only come from the code, or were checked: see `Object::table`.
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT id, {name} AS name, archived_at IS NOT NULL AS archived FROM {table} t
         WHERE ({met}) AND {in_sight} AND CASE
               WHEN $2::uuid[] IS NOT NULL THEN id = ANY ($2)
               ELSE archived_at IS NULL
                    AND strpos(schemas.plain_label({name}), schemas.plain_label($3)) > 0
             END
         ORDER BY lower({name}), id LIMIT CASE WHEN $2 IS NULL THEN 10 END"
    )))
    .bind(owners)
    .bind(ids)
    .bind(search)
    .bind(input)
    .fetch_all(tx.conn())
    .await?)
}

/// Names of the records of a type that whoever asks sees among these, archived or not.
pub async fn names(
    tx: &mut TenantTx,
    record: &RecordType,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, String>> {
    if record.object.properties.is_none() {
        return Ok(HashMap::new());
    }
    let seen = seen_of(tx, record, Asked::Ids(ids)).await?;
    Ok(seen.into_iter().map(|one| (one.id, one.name)).collect())
}

pub fn routes() -> Router<Db> {
    Router::new().route("/links/{target}", get(records))
}

#[derive(Deserialize)]
struct Search {
    #[serde(default)]
    search: String,
    /// Separated by commas: their names are asked for, and nothing is searched.
    ids: Option<String>,
    /// The one that is being filled in: it may have a guard for the search.
    field: Option<Uuid>,
}

/// The records of an object that a link can lead to, or the names of those that
/// some links lead to. Nothing tells that there are others.
async fn records(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(target): Path<String>,
    Query(query): Query<Search>,
) -> Result<Json<Vec<LinkedRecord>>> {
    if query.search.contains('\0') {
        return Err(Error::invalid(Common::ForbiddenCharacter).on("search"));
    }
    let ids = query.ids.map(|ids| {
        let ids = ids.split(',').map(|id| Uuid::parse_str(id.trim()));
        ids.collect::<std::result::Result<Vec<_>, _>>()
    });
    let ids = ids.transpose().map_err(|_| refused_ids())?;
    if ids.as_ref().is_some_and(|ids| ids.len() > MAX_IDS) {
        return Err(refused_ids());
    }
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    if let Some(names) = named::named(&target) {
        let team: Option<Option<Uuid>> =
            sqlx::query_scalar("SELECT among_team FROM schemas.fields WHERE id = $1")
                .bind(query.field)
                .fetch_optional(tx.conn())
                .await?;
        let asked = match &ids {
            Some(ids) => named::Asked::Ids(ids),
            None => named::Asked::Search(&query.search, team.flatten()),
        };
        return Ok(Json(named::find(&mut tx, names, asked).await?));
    }
    let known = own::tables(&mut tx, tables).await?;
    if !known
        .iter()
        .any(|t| t.owner.is_none() && t.target == target)
    {
        return Err(Error::NotFound);
    }
    let guard: Option<String> = match query.field {
        Some(field) => sqlx::query_scalar(
            "SELECT search_guard FROM schemas.fields WHERE id = $1 AND target = $2",
        )
        .bind(field)
        .bind(&target)
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)?,
        None => None,
    };
    let asked = match &ids {
        Some(ids) => Asked::Ids(ids),
        None => {
            let condition = match guard {
                Some(key) => {
                    let record = find(&mut tx, &target).await?.ok_or(Error::NotFound)?;
                    let guard = self::guard(&mut tx, &key, &record, CONDITION).await?;
                    Some((guard.sql, guard.input))
                }
                None => None,
            };
            Asked::Search(&query.search, condition)
        }
    };
    Ok(Json(seen(&mut tx, &target, asked).await?))
}

fn refused_ids() -> Error {
    Error::invalid(Reason::TooManyItems { max: MAX_IDS }).on("ids")
}

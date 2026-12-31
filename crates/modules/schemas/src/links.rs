//! Fields that lead to a record of another object: only from the objects and the
//! tables of the modules of the tenant, to an object within their reach.
//!
//! Nobody learns the name of a record that they do not see: whatever shows a link
//! asks for the names here.

use axum::extract::State;
use axum::routing::get;
use axum::{Extension, Router};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::records::RecordType;
use crm_kernel::{Context, Db, Error, Permission, Reason as Common, Result, TenantTx};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::routes::Tables;
use crate::structure::Properties;
use crate::{Definition, FieldType, Reason, Table, own, reach};

/// Of the records whose names are asked for at once.
const MAX_IDS: usize = 100;

/// Refuses a link to this object for a field of a table, or of a group without
/// one.
pub fn check_field(tables: &[&Table], table: Option<&Table>, target: &str) -> Result<()> {
    if table.is_none_or(|table| own::module_of(table.target).is_none()) {
        return Err(Error::invalid(Reason::LinkNotHere).on("type"));
    }
    let mut objects = tables.iter().filter(|table| table.owner.is_none());
    if !objects.any(|object| object.target == target) {
        return Err(Error::invalid(Reason::UnknownObject).on("target"));
    }
    Ok(())
}

/// The same for the fields of some settings, that have these objects.
pub fn check(properties: &Properties, objects: &[&Table]) -> Result<()> {
    for field in &properties.fields {
        let Some(target) = &field.target else {
            continue;
        };
        let mut schemas = properties.schemas.iter();
        let schema = schemas.find(|schema| schema.id == field.schema_id);
        let of = schema.and_then(|schema| schema.target.as_deref());
        if of.and_then(own::module_of).is_none() {
            return Err(Error::conflict(Reason::LinkNotHere));
        }
        if !objects.iter().any(|object| object.target == target) {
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

/// Refuses a new link to a record that is not there, that whoever asks does not
/// see, or that is archived. Those that were there already are kept as they are.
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
        if current.get(&field.key) == Some(value) {
            continue;
        }
        let refused = |reason| Error::invalid(reason).on(format!("extended.{}", field.key));
        let id = value.as_str().and_then(|id| Uuid::parse_str(id).ok());
        let found = match id {
            Some(id) => seen(tx, target, Asked::Ids(&[id])).await?.pop(),
            None => None,
        };
        match found {
            None => return Err(refused(Reason::UnknownRecord)),
            Some(record) if record.archived => {
                return Err(refused(Reason::LinkedRecordArchived));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// The links of these values, each with the key of its field and its target.
pub fn of<'a>(
    definition: Option<&'a Definition>,
    extended: &'a Map<String, Value>,
) -> impl Iterator<Item = (&'a str, &'a str, &'a Value)> {
    let fields = definition.into_iter().flat_map(Definition::active_fields);
    fields
        .filter(|field| field.field_type == FieldType::Link)
        .filter_map(|field| {
            let value = extended.get(&field.key)?;
            Some((field.key.as_str(), field.target.as_deref()?, value))
        })
}

/// A record that a link leads to.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct LinkedRecord {
    id: Uuid,
    name: String,
    archived: bool,
}

enum Asked<'a> {
    Ids(&'a [Uuid]),
    /// Ten at most, by name. None that is archived.
    Search(&'a str),
}

/// Those that whoever asks sees.
async fn seen(tx: &mut TenantTx, target: &str, asked: Asked<'_>) -> Result<Vec<LinkedRecord>> {
    let record = find(tx, target).await?.ok_or(Error::NotFound)?;
    if !tx.allows(record.table.read) {
        return Ok(Vec::new());
    }
    let name = format!("concat_ws(' ', {})", record.object.title.join(", "));
    let table = record.object.table;
    let (owners, in_charge) = match record.in_charge {
        Some(assignment) => (tx.owners_seen(assignment.read), assignment.column),
        None => (None, "id"),
    };
    let (search, ids) = match asked {
        Asked::Ids(ids) => ("", Some(ids)),
        Asked::Search(text) => (text, None),
    };
    // Names only come from the code, or were checked: see `Object::table`.
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT id, {name} AS name, archived_at IS NOT NULL AS archived FROM {table}
         WHERE ($1::uuid[] IS NULL OR {in_charge} = ANY ($1)) AND CASE
               WHEN $2::uuid[] IS NOT NULL THEN id = ANY ($2)
               ELSE archived_at IS NULL
                    AND strpos(schemas.plain_label({name}), schemas.plain_label($3)) > 0
             END
         ORDER BY lower({name}), id LIMIT CASE WHEN $2 IS NULL THEN 10 END"
    )))
    .bind(owners)
    .bind(ids)
    .bind(search)
    .fetch_all(tx.conn())
    .await?)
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
    let known = own::tables(&mut tx, tables).await?;
    if !known
        .iter()
        .any(|t| t.owner.is_none() && t.target == target)
    {
        return Err(Error::NotFound);
    }
    let asked = match &ids {
        Some(ids) => Asked::Ids(ids),
        None => Asked::Search(&query.search),
    };
    Ok(Json(seen(&mut tx, &target, asked).await?))
}

fn refused_ids() -> Error {
    Error::invalid(Reason::TooManyItems { max: MAX_IDS }).on("ids")
}

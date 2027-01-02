//! Typing the reference data of an object of the tenant. The records that come
//! from them follow at once, in the environment where they are typed.

use std::collections::BTreeMap;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use crm_kernel::http::{Json, Path};
use crm_kernel::text::required;
use crm_kernel::{Context, Db, Error, Result, TenantTx, events};
use serde::Deserialize;
use serde_json::{Map, Value};
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::linked::Linked;
use crate::own::Object;
use crate::reference::{
    Content, REFERENCE_CREATED, REFERENCE_DELETED, REFERENCE_UPDATED, Reference, Row, Rows, deliver,
};
use crate::{
    Definition, Reason, WRITE, held, linked, links, modules, own, reference, store, values,
};

/// More than anyone types for a single record.
const MAX_ROWS: usize = 200;

/// Next to those of the objects.
pub fn routes() -> Router<Db> {
    Router::new()
        .route(
            "/modules/{module}/objects/{key}/reference",
            get(all).post(add),
        )
        .route(
            "/modules/{module}/objects/{key}/reference/{id}",
            put(update).delete(remove),
        )
}

/// Keys of the module and of the object.
type Of = (String, String);

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ReferenceRecordInput")]
pub struct Input {
    pub name: String,
    /// Values of the fields, by key.
    #[serde(default)]
    pub extended: Map<String, Value>,
    /// Rows of the tables linked to its object, by key of the table.
    #[serde(default)]
    pub linked: BTreeMap<String, Vec<RowInput>>,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ReferenceRowInput")]
pub struct RowInput {
    /// None for a new one.
    pub id: Option<Uuid>,
    #[serde(default)]
    pub extended: Map<String, Value>,
    /// Its rank among those that were given, when there are others.
    #[serde(skip)]
    pub at: Option<usize>,
}

/// What a record that comes with a module is made of.
#[derive(Default)]
struct Typed {
    name: String,
    extended: Map<String, Value>,
    linked: Rows,
}

async fn object(tx: &mut TenantTx, (module, key): &Of) -> Result<Object> {
    let mut all = own::find_all(tx).await?.into_iter();
    all.find(|object| object.module == *module && object.key == *key)
        .ok_or(Error::NotFound)
}

pub async fn of(tx: &mut TenantTx, object: Uuid) -> Result<Vec<Reference>> {
    Ok(
        sqlx::query_as("SELECT * FROM schemas.reference WHERE object_id = $1 ORDER BY id")
            .bind(object)
            .fetch_all(tx.conn())
            .await?,
    )
}

/// For those who make modules: people see the records themselves.
async fn all(
    State(db): State<Db>,
    ctx: Context,
    Path(keys): Path<Of>,
) -> Result<Json<Vec<Reference>>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let object = object(&mut tx, &keys).await?;
    Ok(Json(of(&mut tx, object.id).await?))
}

/// Where a module goes, there are only the records that come with one.
fn check_links(
    content: &Content,
    definition: Option<&Definition>,
    extended: &Map<String, Value>,
) -> Result<()> {
    for (key, target, value) in links::of(definition, extended) {
        let mut objects = content.objects.iter();
        let object = objects.find(|object| object.table().as_deref() == Some(target));
        let known = object.is_some_and(|object| {
            let mut references = content.references.iter();
            references.any(|one| {
                one.object_id == object.id && value.as_str() == Some(&one.record_id.to_string())
            })
        });
        if !known {
            let error = Error::invalid(Reason::NotReference);
            return Err(error.on(format!("extended.{key}")));
        }
    }
    Ok(())
}

/// What someone typed, as it is kept. `current` is what it was already.
async fn checked(
    tx: &mut TenantTx,
    object: &Object,
    content: &Content,
    input: Input,
    current: &Typed,
) -> Result<Typed> {
    let name = required("name", input.name)?;
    let definition = match object.table() {
        Some(table) => store::for_target(tx, &table).await?,
        None => return Err(Error::NotFound),
    };
    let definition = definition.map(|all| all.without_required_links().without_masked());
    let mut extended = values::validate(definition.as_ref(), &input.extended, &current.extended)?;
    held::share(tx, definition.as_ref(), &mut extended, &current.extended).await?;
    check_links(content, definition.as_ref(), &extended)?;
    let tables = linked::only_lines(linked::find_all(tx).await?);
    let mut linked = Rows::new();
    for (key, rows) in input.linked {
        let within = format!("linked.{key}");
        let mut tables = tables.iter();
        let table = tables
            .find(|one| Some(&one.object) == object.table().as_ref() && one.key == key)
            .and_then(Linked::table)
            .ok_or_else(|| Error::invalid(Reason::UnknownObject).on(within.clone()))?;
        if rows.len() > MAX_ROWS {
            return Err(Error::invalid(Reason::TooManyItems { max: MAX_ROWS }).on(within));
        }
        let definition = store::for_target(tx, &table).await?;
        let definition = definition.map(|all| all.without_required_links().without_masked());
        let known = current.linked.get(&key);
        let mut kept = Vec::<Row>::new();
        for (i, row) in rows.into_iter().enumerate() {
            let at = row.at.unwrap_or(i);
            let old = known.into_iter().flatten();
            let old = old.clone().find(|old| Some(old.id) == row.id);
            let old = old.filter(|old| kept.iter().all(|other| other.id != old.id));
            let nothing = Map::new();
            let was = old.map_or(&nothing, |old| &old.extended);
            let extended = values::validate(definition.as_ref(), &row.extended, was)
                .and_then(|extended| {
                    check_links(content, definition.as_ref(), &extended)?;
                    Ok(extended)
                })
                .map_err(|error| error.within(&format!("{within}[{at}]")));
            let mut extended = extended?;
            held::share(tx, definition.as_ref(), &mut extended, was)
                .await
                .map_err(|error| error.within(&format!("{within}[{at}]")))?;
            let id = old.map_or_else(Uuid::now_v7, |old| old.id);
            kept.push(Row { id, extended });
        }
        if !kept.is_empty() {
            linked.insert(key, kept);
        }
    }
    Ok(Typed {
        name,
        extended,
        linked,
    })
}

/// Has the records follow.
pub async fn follow(tx: &mut TenantTx, before: &Content) -> Result<()> {
    let after = Content::read(tx).await?;
    let properties = store::properties(tx).await?;
    let statements = deliver(before, &after, &properties);
    if !statements.is_empty() {
        store::run(tx, &statements).await?;
    }
    Ok(())
}

/// The records only follow once [`follow`] is called. `before`: what there was.
pub async fn make(
    tx: &mut TenantTx,
    object: &Object,
    before: &Content,
    input: Input,
) -> Result<Reference> {
    let typed = checked(tx, object, before, input, &Typed::default()).await?;
    let one: Reference = sqlx::query_as(
        "INSERT INTO schemas.reference (id, object_id, record_id, name, extended, linked)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING *",
    )
    .bind(Uuid::now_v7())
    .bind(object.id)
    .bind(Uuid::now_v7())
    .bind(typed.name)
    .bind(Jsonb(typed.extended))
    .bind(Jsonb(typed.linked))
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, REFERENCE_CREATED, one.id).await?;
    Ok(one)
}

async fn add(
    State(db): State<Db>,
    ctx: Context,
    Path(keys): Path<Of>,
    Json(input): Json<Input>,
) -> Result<(StatusCode, Json<Reference>)> {
    let mut tx = modules::begin(&db, &ctx).await?;
    let object = object(&mut tx, &keys).await?;
    let before = Content::read(&mut tx).await?;
    let one = make(&mut tx, &object, &before, input).await?;
    follow(&mut tx, &before).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(one)))
}

async fn find(tx: &mut TenantTx, object: Uuid, id: Uuid) -> Result<Reference> {
    let mut all = of(tx, object).await?.into_iter();
    all.find(|one| one.id == id).ok_or(Error::NotFound)
}

/// Its record follows at once.
pub async fn change(
    tx: &mut TenantTx,
    object: &Object,
    old: Reference,
    input: Input,
) -> Result<Reference> {
    let id = old.id;
    let old = Typed {
        name: old.name,
        extended: old.extended,
        linked: old.linked,
    };
    let before = Content::read(tx).await?;
    let typed = checked(tx, object, &before, input, &old).await?;
    let one: Reference = sqlx::query_as(
        "UPDATE schemas.reference SET name = $2, extended = $3, linked = $4
         WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .bind(typed.name)
    .bind(Jsonb(typed.extended))
    .bind(Jsonb(typed.linked))
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, REFERENCE_UPDATED, id).await?;
    follow(tx, &before).await?;
    Ok(one)
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path((module, key, id)): Path<(String, String, Uuid)>,
    Json(input): Json<Input>,
) -> Result<Json<Reference>> {
    let mut tx = modules::begin(&db, &ctx).await?;
    let object = object(&mut tx, &(module, key)).await?;
    let old = find(&mut tx, object.id, id).await?;
    let one = change(&mut tx, &object, old, input).await?;
    tx.commit().await?;
    Ok(Json(one))
}

/// It no longer comes with the module. The record that came from it stays, here
/// as everywhere else: others may lead to it.
pub async fn withdraw(tx: &mut TenantTx, one: &Reference) -> Result<()> {
    if let Some(name) = reference::linked_to(tx, one).await? {
        return Err(Error::conflict(Reason::ReferenceLinked { name }));
    }
    sqlx::query("DELETE FROM schemas.reference WHERE id = $1")
        .bind(one.id)
        .execute(tx.conn())
        .await?;
    events::record(tx, REFERENCE_DELETED, one.id).await
}

async fn remove(
    State(db): State<Db>,
    ctx: Context,
    Path((module, key, id)): Path<(String, String, Uuid)>,
) -> Result<StatusCode> {
    let mut tx = modules::begin(&db, &ctx).await?;
    let object = object(&mut tx, &(module, key)).await?;
    let one = find(&mut tx, object.id, id).await?;
    withdraw(&mut tx, &one).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

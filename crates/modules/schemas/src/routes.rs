use std::collections::HashMap;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use crm_kernel::culture::Language;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::services::Caller;
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, translation};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::model::{Field, FieldInput, FieldUpdate, Schema, SchemaInput};
use crate::{
    Reason, Table, WRITE, approvals, asked, business, copying, duplicate_routes, held, layouts,
    linked_routes, links, lists, masked, menus, modules, norms, own, own_routes, personal,
    reference_routes, retention, searchable, sources, specializations, store, unseen,
    wholes_routes,
};

pub type Tables = Extension<&'static [Table]>;

pub fn routes(tables: &'static [Table]) -> Router<Db> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/tables/{target}", put(ensure))
        .route("/tables/{target}/counts", get(counts))
        .route("/tables/{target}/off_rule/{field}", get(off_rule))
        .route("/used", get(used_fields))
        .route("/translation", post(translated))
        .nest("/lists", lists::own_routes())
        .nest("/norms", norms::routes())
        .nest("/modules", modules::routes())
        .merge(own_routes::routes())
        .merge(retention::routes())
        .merge(business::routes())
        .merge(linked_routes::routes())
        .merge(specializations::routes())
        .merge(wholes_routes::routes())
        .merge(links::routes())
        .merge(sources::routes())
        .merge(menus::routes())
        .merge(asked::routes())
        .merge(reference_routes::routes())
        .merge(duplicate_routes::routes())
        .merge(copying::routes())
        .merge(masked::routes())
        .merge(approvals::routes())
        .merge(held::routes())
        .nest("/personal", personal::routes())
        .nest("/searchable", searchable::routes())
        .nest("/layouts", layouts::routes())
        .route("/{id}", get(detail).put(rename))
        .route("/{id}/archive", post(archive))
        .route("/{id}/restore", post(restore))
        .route("/{id}/fields", post(add_field))
        .route("/{id}/order", put(reorder_fields))
        .route(
            "/{id}/fields/{field_id}",
            put(update_field).delete(delete_field),
        )
        .route("/{id}/fields/{field_id}/archive", post(archive_field))
        .route("/{id}/fields/{field_id}/restore", post(restore_field))
        .layer(Extension(tables))
}

/// The table with this name, among those of the program and of the tenant.
pub async fn find(
    tx: &mut TenantTx,
    tables: &'static [Table],
    target: &str,
) -> Result<&'static Table> {
    let tables = own::tables(tx, tables).await?;
    let table = tables.into_iter().find(|table| table.target == target);
    table.ok_or(Error::NotFound)
}

/// Refuses to tell of one that whoever asks may know nothing of, as if it were not there.
async fn check_known(tx: &mut TenantTx, target: &str) -> Result<()> {
    let unknown = unseen::unknown(tx).await?;
    match unknown.iter().any(|one| one == target) {
        true => Err(Error::NotFound),
        false => Ok(()),
    }
}

/// A name that someone is giving to a part of a module.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct NameToTranslate {
    name: String,
    from: Language,
    to: Language,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct ProposedName {
    /// In the language asked. `None` if the CRM has no service for that.
    name: Option<String>,
}

/// Proposes the name of something new in a language, from the one in another.
async fn translated(
    State(db): State<Db>,
    Extension(caller): Extension<Caller>,
    ctx: Context,
    Json(NameToTranslate { name, from, to }): Json<NameToTranslate>,
) -> Result<Json<ProposedName>> {
    ctx.require(WRITE)?;
    let name = translation::translate(&db, &ctx, &caller, from, to, name).await?;
    Ok(Json(ProposedName { name }))
}

/// Returns the schema of a table, creating it the first time.
async fn ensure(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(target): Path<String>,
) -> Result<Json<Schema>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let table = find(&mut tx, tables, &target).await?;
    let schema = store::ensure(&mut tx, table).await?;
    tx.commit().await?;
    Ok(Json(schema))
}

/// How many records have a value for each field of a table, by id. Those inside
/// a group are not counted.
async fn counts(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(target): Path<String>,
) -> Result<Json<HashMap<Uuid, i64>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    check_known(&mut tx, &target).await?;
    let table = find(&mut tx, tables, &target).await?;
    ctx.require(table.read)?;
    Ok(Json(store::counts(&mut tx, table).await?))
}

/// The objects that do not respect what a field asks, among those not archived:
/// they had their value before.
#[derive(Serialize, TS)]
#[ts(export)]
struct OffRule {
    count: usize,
    /// There may be more: looking at all of them took too long.
    partial: bool,
}

async fn off_rule(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path((target, field)): Path<(String, Uuid)>,
) -> Result<Json<OffRule>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    check_known(&mut tx, &target).await?;
    let table = find(&mut tx, tables, &target).await?;
    ctx.require(table.read)?;
    let (found, partial) = store::off_rule(&mut tx, &[table], field, false).await?;
    let count = found.len();
    Ok(Json(OffRule { count, partial }))
}

/// Ids of the fields that have a value in at least one record. The others can
/// be deleted.
async fn used_fields(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
) -> Result<Json<Vec<Uuid>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let unknown = unseen::unknown(&mut tx).await?;
    let mut tables = own::tables(&mut tx, tables).await?;
    tables.retain(|table| !unknown.iter().any(|one| one == table.target));
    Ok(Json(store::used_fields(&mut tx, &tables, None).await?))
}

#[derive(Deserialize)]
struct ListQuery {
    #[serde(default)]
    archived: bool,
}

async fn list(
    State(db): State<Db>,
    ctx: Context,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<Detail>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let mut schemas = store::list(&mut tx, query.archived).await?;
    let unknown = unseen::unknown(&mut tx).await?;
    schemas.retain(|schema| {
        schema
            .target
            .as_ref()
            .is_none_or(|of| !unknown.contains(of))
    });
    let mut fields: HashMap<Uuid, Vec<Field>> = HashMap::new();
    for field in store::all_fields(&mut tx).await? {
        fields.entry(field.schema_id).or_default().push(field);
    }
    let details = schemas.into_iter().map(|schema| Detail {
        fields: fields.remove(&schema.id).unwrap_or_default(),
        schema,
    });
    Ok(Json(details.collect()))
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<SchemaInput>,
) -> Result<(StatusCode, Json<Schema>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let schema = store::create(&mut tx, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(schema)))
}

#[derive(Serialize, TS)]
#[ts(export, rename = "SchemaDetail")]
struct Detail {
    #[serde(flatten)]
    schema: Schema,
    fields: Vec<Field>,
}

async fn detail(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<Json<Detail>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let schema = store::get(&mut tx, id).await?;
    if let Some(target) = &schema.target {
        check_known(&mut tx, target).await?;
    }
    let fields = store::fields(&mut tx, id).await?;
    Ok(Json(Detail { schema, fields }))
}

async fn rename(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<SchemaInput>,
) -> Result<Json<Schema>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    if business::is_event(store::get(&mut tx, id).await?.target.as_deref()) {
        // It has the name of the event.
        return Err(Error::NotFound);
    }
    let schema = store::rename(&mut tx, id, input).await?;
    tx.commit().await?;
    Ok(Json(schema))
}

async fn archive(db: State<Db>, ctx: Context, id: Path<Uuid>) -> Result<Json<Schema>> {
    set_archived(db, ctx, id, true).await
}

async fn restore(db: State<Db>, ctx: Context, id: Path<Uuid>) -> Result<Json<Schema>> {
    set_archived(db, ctx, id, false).await
}

async fn set_archived(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    archived: bool,
) -> Result<Json<Schema>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let schema = store::set_archived(&mut tx, id, archived).await?;
    tx.commit().await?;
    Ok(Json(schema))
}

async fn add_field(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<FieldInput>,
) -> Result<(StatusCode, Json<Field>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    business::check_fields(&mut tx, &ctx, id).await?;
    let tables = own::tables(&mut tx, tables).await?;
    let field = store::add_field(&mut tx, &tables, id, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(field)))
}

async fn delete_field(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path((id, field_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    business::check_fields(&mut tx, &ctx, id).await?;
    let tables = own::tables(&mut tx, tables).await?;
    store::delete_field(&mut tx, &tables, id, field_id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn update_field(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path((id, field_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<FieldUpdate>,
) -> Result<Json<Field>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    business::check_fields(&mut tx, &ctx, id).await?;
    let tables = own::tables(&mut tx, tables).await?;
    if input.masked == Some(false) && !input.confirmed {
        let mut fields = store::fields(&mut tx, id).await?.into_iter();
        if fields.any(|field| field.id == field_id && field.masked) {
            return Err(Error::conflict(Reason::Unmasking).on("masked"));
        }
    }
    let field = store::update_field(&mut tx, &tables, id, field_id, input).await?;
    tx.commit().await?;
    Ok(Json(field))
}

/// Ids of all the active fields, in the order wanted.
#[derive(Deserialize, TS)]
#[ts(export)]
struct FieldOrder {
    fields: Vec<Uuid>,
}

async fn reorder_fields(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<FieldOrder>,
) -> Result<Json<Vec<Field>>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    business::check_fields(&mut tx, &ctx, id).await?;
    let fields = store::reorder_fields(&mut tx, id, &input.fields).await?;
    tx.commit().await?;
    Ok(Json(fields))
}

async fn archive_field(
    db: State<Db>,
    tables: Tables,
    ctx: Context,
    ids: Path<(Uuid, Uuid)>,
) -> Result<Json<Field>> {
    set_field_archived(db, tables, ctx, ids, true).await
}

async fn restore_field(
    db: State<Db>,
    tables: Tables,
    ctx: Context,
    ids: Path<(Uuid, Uuid)>,
) -> Result<Json<Field>> {
    set_field_archived(db, tables, ctx, ids, false).await
}

async fn set_field_archived(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path((id, field_id)): Path<(Uuid, Uuid)>,
    archived: bool,
) -> Result<Json<Field>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    if business::is_event(store::get(&mut tx, id).await?.target.as_deref()) {
        // Nothing has its values: it is there or it is not.
        return Err(Error::NotFound);
    }
    let tables = own::tables(&mut tx, tables).await?;
    let field = store::set_field_archived(&mut tx, &tables, id, field_id, archived).await?;
    tx.commit().await?;
    Ok(Json(field))
}

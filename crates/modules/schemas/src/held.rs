//! The files that the records have in their fields. What they hold, and what becomes of them,
//! is in [`crm_kernel::files`]: here, a value is only the id of one.
//!
//! - Someone sends a file for a field first, then saves the record with its id. Without the
//!   second step, it is soon erased.
//! - Whoever reads a file sees its record. One that comes with a module is read with the
//!   rights of the record that came with it.
//! - An id that nobody here knows is that of a file that did not follow: in a copy of the
//!   company, or where a module was brought by its code alone.

use std::collections::{BTreeSet, HashMap, HashSet};

use axum::body::Body;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use crm_kernel::culture::Names;
use crm_kernel::files::{self, File, Spot, Wanted};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{
    Context, Db, Error, OWN_PREFIX, Permission, Reason as Common, Result, TenantTx, auth,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

use crate::routes::Tables;
use crate::structure::Properties;
use crate::{
    CREATE_MODULES, Definition, Field, FieldType, Reason, Table, WRITE, approvals, linked, own,
    store, unseen,
};

pub const ACCEPTED: Names = Names::new(
    "Ce qu'on accepte",
    "What is accepted",
    "Lo que se acepta",
    "Was angenommen wird",
    "Cosa si accetta",
);
pub const LARGEST: Names = Names::new(
    "Taille maximum (Mo)",
    "Maximum size (MB)",
    "Tamaño máximo (MB)",
    "Höchstgröße (MB)",
    "Dimensione massima (MB)",
);

/// Of the files that are asked for at once.
const MAX_IDS: usize = 200;

/// Refuses the settings that have a file where none can be.
pub fn check(properties: &Properties) -> Result<()> {
    let mut fields = properties.fields.iter();
    let wrong = fields.any(|field| {
        let mut schemas = properties.schemas.iter();
        let schema = schemas.find(|schema| schema.id == field.schema_id);
        let target = schema.and_then(|schema| schema.target.as_deref());
        field.field_type == FieldType::File
            && (target.is_none() || crate::business::is_event(target))
    });
    match wrong {
        true => Err(Error::conflict(Reason::FileNotHere)),
        false => Ok(()),
    }
}

/// The ids that a value has.
pub fn ids(value: Option<&Value>) -> Vec<Uuid> {
    let items = match value {
        Some(Value::Array(items)) => items.as_slice(),
        Some(value) => std::slice::from_ref(value),
        None => &[],
    };
    let ids = items.iter().filter_map(Value::as_str);
    ids.filter_map(|id| Uuid::parse_str(id).ok()).collect()
}

/// Those of a field that are in these values, and not in the others.
fn only_in(field: &Field, these: &Map<String, Value>, others: &Map<String, Value>) -> Vec<Uuid> {
    let others = ids(others.get(&field.key));
    let mut these = ids(these.get(&field.key));
    these.retain(|id| !others.contains(id));
    these
}

fn fields(definition: Option<&Definition>) -> impl Iterator<Item = (&Field, Wanted)> {
    let all = definition.into_iter().flat_map(Definition::active_fields);
    all.filter_map(|field| Some((field, field.wanted()?)))
}

fn at(field: &Field) -> impl Fn(Error) -> Error + use<> {
    let path = format!("extended.{}", field.key);
    move |error| error.on(path.clone())
}

/// Puts other ids in the place of these.
fn exchange(value: Option<&mut Value>, changed: &HashMap<Uuid, Uuid>) {
    let Some(value) = value else { return };
    let items = match value {
        Value::Array(items) => items.as_mut_slice(),
        value => std::slice::from_mut(value),
    };
    for item in items {
        let id = item.as_str().and_then(|id| Uuid::parse_str(id).ok());
        if let Some(new) = id.and_then(|id| changed.get(&id)) {
            *item = new.to_string().into();
        }
    }
}

/// Has the new files of these values be those of this row alone: a file of another record is
/// copied. `row`: none for a new one.
pub async fn own(
    tx: &mut TenantTx,
    row: Option<Uuid>,
    definition: Option<&Definition>,
    wanted: &mut Map<String, Value>,
    current: &Map<String, Value>,
) -> Result<()> {
    for (field, rules) in fields(definition) {
        let mut new = only_in(field, wanted, current);
        if new.is_empty() {
            continue;
        }
        if let Some(row) = row {
            // A record takes back what its module has for it.
            let with_it = delivered(tx, &new).await?;
            new.retain(|id| !with_it.iter().any(|one| one.file == *id && one.has(row)));
        }
        let changed = files::own(tx, row, rules, &new).await.map_err(at(field))?;
        exchange(wanted.get_mut(&field.key), &changed);
    }
    Ok(())
}

/// A row just got these values, and had the others: its files follow.
pub async fn save(
    tx: &mut TenantTx,
    table: &Table,
    row: Uuid,
    definition: &Definition,
    values: &Map<String, Value>,
    former: &Map<String, Value>,
) -> Result<()> {
    for (field, rules) in fields(Some(definition)) {
        let new = only_in(field, values, former);
        let gone = only_in(field, former, values);
        if !new.is_empty() {
            let (object, record) = approvals::record_of(tx, table, row).await?;
            let spot = Spot {
                object,
                record,
                row,
            };
            files::give(tx, spot, rules, &new)
                .await
                .map_err(at(field))?;
        }
        files::take_off(tx, row, &gone).await?;
    }
    Ok(())
}

/// The new files of these values come with a module from now on.
pub async fn share(
    tx: &mut TenantTx,
    definition: Option<&Definition>,
    values: &mut Map<String, Value>,
    former: &Map<String, Value>,
) -> Result<()> {
    for (field, rules) in fields(definition) {
        let new = only_in(field, values, former);
        if !new.is_empty() {
            let changed = files::share(tx, rules, &new).await.map_err(at(field))?;
            exchange(values.get_mut(&field.key), &changed);
        }
    }
    Ok(())
}

/// A file that comes with a module, and the record that it comes with.
#[derive(sqlx::FromRow)]
struct Delivered {
    file: Uuid,
    module: String,
    object: String,
    record_id: Uuid,
    /// The rows of the record in the linked tables.
    rows: Vec<String>,
}

impl Delivered {
    fn has(&self, row: Uuid) -> bool {
        self.record_id == row || self.rows.contains(&row.to_string())
    }
}

/// Where these files come from, if a module has them or ever had them: a record stays once its
/// module says nothing of it any more.
async fn delivered(tx: &mut TenantTx, ids: &[Uuid]) -> Result<Vec<Delivered>> {
    Ok(sqlx::query_as(
        "WITH told AS (
             SELECT DISTINCT data ->> 'object_id' AS object_id, data ->> 'record_id' AS record_id,
                 data -> 'extended' AS extended, data -> 'linked' AS linked
             FROM schemas.reference_history
             WHERE EXISTS (SELECT FROM unnest($1::uuid[]) f (id)
                           WHERE strpos(data::text, f.id::text) > 0)
         )
         SELECT DISTINCT f.id AS file, o.module, o.key AS object, t.record_id::uuid AS record_id,
             ARRAY(SELECT jsonb_path_query(t.linked, '$.*[*].id') #>> '{}') AS rows
         FROM told t JOIN schemas.objects o ON o.id::text = t.object_id
             JOIN unnest($1::uuid[]) f (id)
                 ON strpos(t.extended::text || COALESCE(t.linked::text, ''), f.id::text) > 0",
    )
    .bind(ids)
    .fetch_all(tx.conn())
    .await?)
}

/// Those of these files that are in what whoever asks may know nothing of, although they see
/// the record.
async fn hidden(tx: &mut TenantTx, ids: &[Uuid]) -> Result<HashSet<Uuid>> {
    let unseen = unseen::targets(tx).await?;
    if unseen.is_empty() {
        return Ok(HashSet::new());
    }
    let found: Vec<Uuid> = sqlx::query_scalar(
        "SELECT f.id FROM kernel.files f
         WHERE f.id = ANY ($1) AND EXISTS (
             SELECT FROM schemas.fields_history h JOIN schemas.schemas s
                 ON s.id = (h.data ->> 'schema_id')::uuid
             WHERE h.row_id = f.field_id AND s.target = ANY ($2))",
    )
    .bind(ids)
    .bind(&unseen)
    .fetch_all(tx.conn())
    .await?;
    Ok(found.into_iter().collect())
}

/// Those of these files that whoever asks can read, those that come with modules included.
pub async fn readable(tx: &mut TenantTx, ids: &[Uuid]) -> Result<Vec<File>> {
    let hidden = hidden(tx, ids).await?;
    let ids: Vec<Uuid> = (ids.iter().copied())
        .filter(|id| !hidden.contains(id))
        .collect();
    let ids = &ids[..];
    let mut all = files::readable(tx, ids).await?;
    if all.len() == ids.len() {
        return Ok(all);
    }
    let left: Vec<Uuid> = (ids.iter().copied())
        .filter(|id| all.iter().all(|file| file.id != *id))
        .collect();
    let from = delivered(tx, &left).await?;
    if from.is_empty() {
        return Ok(all);
    }
    let mut seen: HashSet<Uuid> = HashSet::new();
    if tx.allows(WRITE) {
        seen.extend(from.iter().map(|one| one.file));
    } else {
        let objects: BTreeSet<(&str, &str)> = from
            .iter()
            .map(|one| (&*one.module, &*one.object))
            .collect();
        for (module, key) in objects {
            let here = || {
                from.iter()
                    .filter(move |one| one.module == module && one.object == key)
            };
            let records: Vec<Uuid> = here().map(|one| one.record_id).collect();
            let object = format!("{OWN_PREFIX}{module}:{key}");
            let visible = files::visible_records(tx, &object, &records).await?;
            let there = here().filter(|one| visible.contains(&one.record_id));
            seen.extend(there.map(|one| one.file));
        }
    }
    let seen: Vec<Uuid> = seen.into_iter().collect();
    let (db, tenant) = (tx.db().clone(), tx.tenant_id());
    all.extend(files::shared(&db, tenant, &seen).await?);
    Ok(all)
}

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/files", get(several))
        .route("/files/removed", get(removed))
        .route(
            "/files/fields/{field}",
            // Each field has its own limit, checked as the file comes.
            post(send).layer(DefaultBodyLimit::disable()),
        )
        .route("/files/{id}", axum::routing::delete(discard))
        .route("/files/{id}/content", get(content))
        .route("/files/{id}/small", get(small))
}

/// What can be done with a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FileState {
    Here,
    /// It is no longer on the record, and can still be put back.
    Removed,
    Erased,
    /// It did not follow: this is a copy of the company, or the module came without it.
    NotCopied,
}

/// What is told of a file, without what it holds.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct StoredFile {
    pub id: Uuid,
    pub state: FileState,
    pub name: String,
    pub media_type: String,
    pub image: bool,
    #[ts(type = "number")]
    pub bytes: i64,
    /// Of an image, in pixels.
    pub width: Option<i32>,
    pub height: Option<i32>,
    /// It has a small image.
    pub small: bool,
    /// Who sent it, as the events tell it, and their name.
    pub actor: Option<String>,
    pub actor_name: Option<String>,
    pub uploaded_at: Option<DateTime<Utc>>,
    pub removed_at: Option<DateTime<Utc>>,
}

impl StoredFile {
    fn lost(id: Uuid) -> Self {
        Self {
            id,
            state: FileState::NotCopied,
            name: String::new(),
            media_type: String::new(),
            image: false,
            bytes: 0,
            width: None,
            height: None,
            small: false,
            actor: None,
            actor_name: None,
            uploaded_at: None,
            removed_at: None,
        }
    }
}

/// The same files, as they are told, in the same order.
async fn told(tx: &mut TenantTx, all: Vec<File>) -> Result<Vec<StoredFile>> {
    let mut names: HashMap<String, Option<String>> = HashMap::new();
    for file in &all {
        if !names.contains_key(&file.uploaded_by) {
            let name = auth::actor_name(tx, &file.uploaded_by).await?;
            names.insert(file.uploaded_by.clone(), name);
        }
    }
    let told = all.into_iter().map(|file| StoredFile {
        id: file.id,
        state: match (file.erased_at, file.removed_at) {
            (Some(_), _) => FileState::Erased,
            (None, Some(_)) => FileState::Removed,
            (None, None) => FileState::Here,
        },
        small: file.small && file.erased_at.is_none(),
        name: file.name,
        media_type: file.media_type,
        image: file.image,
        bytes: file.bytes,
        width: file.width,
        height: file.height,
        actor_name: names.get(&file.uploaded_by).cloned().flatten(),
        actor: Some(file.uploaded_by),
        uploaded_at: Some(file.uploaded_at),
        removed_at: file.removed_at,
    });
    Ok(told.collect())
}

/// What is told of each of these files, in the same order. One that whoever asks cannot read
/// is told like one that is not there.
pub async fn details(tx: &mut TenantTx, ids: &[Uuid]) -> Result<Vec<StoredFile>> {
    let found = readable(tx, ids).await?;
    let found = told(tx, found).await?;
    let mut found: HashMap<Uuid, StoredFile> = found.into_iter().map(|one| (one.id, one)).collect();
    let all = ids
        .iter()
        .map(|id| found.remove(id).unwrap_or_else(|| StoredFile::lost(*id)));
    Ok(all.collect())
}

#[derive(Deserialize)]
struct Asked {
    /// Separated by commas.
    ids: String,
}

async fn several(
    State(db): State<Db>,
    ctx: Context,
    Query(Asked { ids }): Query<Asked>,
) -> Result<Json<Vec<StoredFile>>> {
    let refused = || Error::invalid(Reason::TooManyItems { max: MAX_IDS }).on("ids");
    let ids = ids.split(',').map(|id| Uuid::parse_str(id.trim()));
    let ids: std::result::Result<BTreeSet<Uuid>, _> = ids.collect();
    let ids = Vec::from_iter(ids.map_err(|_| refused())?);
    if ids.len() > MAX_IDS {
        return Err(refused());
    }
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(details(&mut tx, &ids).await?))
}

#[derive(Deserialize)]
struct Of {
    row: Uuid,
    field: Uuid,
}

/// Those that a record had lately: saving it with one of them again puts it back.
async fn removed(
    State(db): State<Db>,
    ctx: Context,
    Query(Of { row, field }): Query<Of>,
) -> Result<Json<Vec<StoredFile>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let mut all = files::removed(&mut tx, row, field).await?;
    let ids: Vec<Uuid> = all.iter().map(|file| file.id).collect();
    let hidden = hidden(&mut tx, &ids).await?;
    all.retain(|file| !hidden.contains(&file.id));
    Ok(Json(told(&mut tx, all).await?))
}

/// The field that someone fills in, if they can.
pub async fn to_fill(
    tx: &mut TenantTx,
    tables: &'static [Table],
    id: Uuid,
) -> Result<(Field, Wanted)> {
    let fields = store::all_fields(tx).await?;
    let field = fields.into_iter().find(|field| field.id == id);
    let field = field.filter(|field| field.archived_at.is_none());
    let field = field.ok_or(Error::NotFound)?;
    let wanted = field.wanted().ok_or(Error::NotFound)?;
    let target = store::target_of(tx, field.schema_id).await?;
    let all = own::tables(tx, tables).await?;
    let table = all
        .into_iter()
        .find(|table| Some(table.target) == target.as_deref());
    let table = table.ok_or(Error::NotFound)?;
    let records = tx.records().await?;
    let record = records
        .iter()
        .find(|one| one.object.table == table.object)
        .ok_or(Error::NotFound)?;
    let write = record.write.ok_or(Error::NotFound)?;
    let linked = linked::find_all(tx).await?;
    let mut linked = linked.iter().filter(|one| one.own_rights);
    let apart = linked.any(|one| one.table().as_deref() == Some(table.name));
    let (seen, writes) = match apart {
        true => {
            let (read, write) = linked::rights_of(table.name);
            (tx.allows_named(&read), tx.allows_named(&write))
        }
        false => (true, tx.allows(write)),
    };
    if !writes && !tx.allows(CREATE_MODULES) {
        if !seen {
            return Err(Error::NotFound);
        }
        let needs = match apart {
            true => Permission::new(linked::lasting_name(linked::rights_of(table.name).1)),
            false => write,
        };
        tx.context().require(needs)?;
    }
    Ok((field, wanted))
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

/// Receives a file for a field. The record has it once it is saved with its id.
async fn send(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(field): Path<Uuid>,
    Query(Named { name }): Query<Named>,
    headers: HeaderMap,
    body: Body,
) -> Result<(StatusCode, Json<StoredFile>)> {
    let wanted = {
        let mut tx = db.begin(&ctx, Permission::Member).await?;
        to_fill(&mut tx, tables, field).await?.1
    };
    let length = headers.get(header::CONTENT_LENGTH);
    let length = length.and_then(|length| length.to_str().ok()?.parse().ok());
    let file = files::receive(&db, &ctx, wanted, name, length, body).await?;
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let file = told(&mut tx, vec![file]).await?.pop();
    Ok((StatusCode::CREATED, Json(file.ok_or(Error::NotFound)?)))
}

/// Whoever sent it gave up before any record had it.
async fn discard(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    files::discard(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn content(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<Response> {
    give(&db, &ctx, id, false).await
}

async fn small(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<Response> {
    give(&db, &ctx, id, true).await
}

/// What a file holds, or its small image, for whoever can read it.
pub async fn give(db: &Db, ctx: &Context, id: Uuid, small: bool) -> Result<Response> {
    let file = {
        let mut tx = db.begin(ctx, Permission::Member).await?;
        readable(&mut tx, &[id]).await?.pop()
    };
    let file = file.ok_or_else(|| Error::missing(Common::FileGone))?;
    let content = files::open(db, ctx.tenant_id(), &file, small).await?;
    // Only what a browser shows by itself, and never runs.
    let shown = small || file.image || file.media_type == "application/pdf";
    let headers = [
        (header::CONTENT_TYPE, content.media_type),
        (header::CONTENT_LENGTH, content.bytes.to_string()),
        (
            header::CONTENT_DISPOSITION,
            disposition(if shown { "inline" } else { "attachment" }, &file.name),
        ),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
        // The rights of whoever asks are checked each time.
        (header::CACHE_CONTROL, "private, no-store".to_owned()),
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; sandbox".to_owned(),
        ),
    ];
    Ok((headers, content.body).into_response())
}

/// A name can have any letter: RFC 6266 and RFC 8187.
fn disposition(how: &str, name: &str) -> String {
    use std::fmt::Write;
    let mut encoded = String::new();
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    format!("{how}; filename*=UTF-8''{encoded}")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_name_never_ends_the_header() {
        assert_eq!(
            disposition("attachment", "Été \"2\"\r\n.pdf"),
            "attachment; filename*=UTF-8''%C3%89t%C3%A9%20%222%22%0D%0A.pdf"
        );
    }

    #[test]
    fn other_ids_take_the_place_of_those_copied() {
        let (one, two, new) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let changed = HashMap::from([(two, new)]);
        let mut value = json!([one, two]);
        exchange(Some(&mut value), &changed);
        assert_eq!(value, json!([one, new]));
        let mut value = json!(two);
        exchange(Some(&mut value), &changed);
        assert_eq!(ids(Some(&value)), [new]);
        assert!(ids(None).is_empty());
    }
}

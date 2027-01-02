//! Making a record from another one: its values and the rows of its linked tables. Neither
//! its history nor what it is linked to.

use std::collections::HashMap;

use axum::extract::State;
use axum::routing::get;
use axum::{Extension, Router};
use crm_kernel::culture::Labels;
use crm_kernel::events::{Column, Part};
use crm_kernel::http::{Json, Path};
use crm_kernel::records::RecordType;
use crm_kernel::structure::PartLook;
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx};
use serde::Serialize;
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::routes::Tables;
use crate::structure::Holder;
use crate::{Definition, Table, links, own, specializations, store};

pub fn routes() -> Router<Db> {
    Router::new().route("/copies/{target}/{id}", get(copy))
}

/// What a new record takes from another one.
#[derive(Serialize, TS)]
#[ts(export)]
struct RecordCopy {
    /// Its own columns that have a value.
    #[ts(type = "Record<string, unknown>")]
    values: Map<String, Value>,
    #[ts(type = "Record<string, unknown>")]
    extended: Map<String, Value>,
    /// By key, those of the specializations that have some.
    #[ts(type = "Record<string, Record<string, unknown>>")]
    specializations: Map<String, Value>,
    /// The linked tables that have rows.
    parts: Vec<CopiedRows>,
    /// What can no longer be chosen, and is not copied.
    left_out: Vec<Labels>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct CopiedRows {
    /// Name of the table in the schemas.
    target: String,
    names: Labels,
    count: usize,
}

/// A linked table of an object, with the rows to copy.
struct Rows {
    table: Table,
    names: Labels,
    definition: Option<Definition>,
    rows: Vec<Row>,
}

struct Row {
    /// Of the one to copy.
    id: Uuid,
    extended: Map<String, Value>,
    /// What only some rows have, by key.
    specializations: HashMap<String, Map<String, Value>>,
}

/// Whether a value of a list can still be chosen: neither it nor one above is withdrawn.
async fn is_offered(tx: &mut TenantTx, list: &str, key: &str) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "WITH RECURSIVE above AS (
             SELECT parent_id, archived_at FROM schemas.list_values WHERE list = $1 AND key = $2
             UNION ALL
             SELECT v.parent_id, v.archived_at
             FROM schemas.list_values v JOIN above a ON v.id = a.parent_id
         )
         SELECT COALESCE(bool_and(archived_at IS NULL), false) FROM above",
    )
    .bind(list)
    .bind(key)
    .fetch_one(tx.conn())
    .await?)
}

/// The properties that a new record can have, among these. The names of the others are added
/// to `left`.
async fn fitting(
    tx: &mut TenantTx,
    definition: Option<&Definition>,
    values: &Map<String, Value>,
    left: &mut Vec<Labels>,
) -> Result<Map<String, Value>> {
    let Some(definition) = definition else {
        return Ok(Map::new());
    };
    // Whoever copies a record does not get its masked values: they are typed again.
    let mut values = values.clone();
    for field in definition.active_fields().filter(|field| field.masked) {
        if values.remove(&field.key).is_some() {
            left.push(field.labels.clone());
        }
    }
    let (mut kept, refused) = definition.fitting(&values);
    left.extend(refused);
    let keys: Vec<_> = kept.keys().cloned().collect();
    for key in keys {
        let mut alone = Map::new();
        alone.extend(kept.get(&key).map(|value| (key.clone(), value.clone())));
        match links::check_values(tx, definition, &alone, &Map::new()).await {
            Ok(()) => {}
            Err(error @ (Error::Database(_) | Error::Internal(_))) => return Err(error),
            Err(_) => {
                kept.remove(&key);
                let mut fields = definition.active_fields();
                left.extend(
                    fields
                        .find(|one| one.key == key)
                        .map(|one| one.labels.clone()),
                );
            }
        }
    }
    Ok(kept)
}

/// The list of each of these columns of a table.
fn lists<'a>(
    record: &'a RecordType,
    table: &'a str,
    columns: &'a [Column],
) -> impl Iterator<Item = (&'a Column, &'static str)> {
    let lists = record.lists.iter().filter(move |(of, ..)| *of == table);
    lists.filter_map(move |(_, column, list)| {
        let mut columns = columns.iter();
        Some((columns.find(|one| one.key == *column)?, *list))
    })
}

/// A table that goes with an object, as its module told it.
fn table_of(record: &RecordType, part: &'static Part) -> Option<Table> {
    Some(Table {
        target: part.properties?.target,
        names: part.names,
        one: part.names,
        columns: part.columns,
        name: part.table,
        object: record.object.table,
        read: record.table.read,
        owner: Some(Column {
            key: part.owner,
            names: record.object.names,
        }),
        people: false,
    })
}

/// The rows of a record in each of its linked tables, but those `given`. A row whose type can
/// no longer be chosen stays where it is.
async fn rows(
    tx: &mut TenantTx,
    record: &RecordType,
    from: Uuid,
    given: &[&str],
    left: &mut Vec<Labels>,
) -> Result<Vec<Rows>> {
    let mut all = Vec::new();
    for shown in record.table.parts.iter() {
        let PartLook::Table(names) = shown.look else {
            continue;
        };
        let mut parts = record.object.parts.iter();
        let Some(part) = parts.find(|part| part.field == shown.field) else {
            continue;
        };
        let Some(table) = table_of(record, part).filter(|one| !given.contains(&one.name)) else {
            continue;
        };
        let data: Vec<(Uuid, Value)> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT id, to_jsonb(t) FROM {} t WHERE {} = $1 ORDER BY id",
            table.name, part.owner
        )))
        .bind(from)
        .fetch_all(tx.conn())
        .await?;
        let definition = table.definition(tx).await?;
        let ids: Vec<Uuid> = data.iter().map(|(id, _)| *id).collect();
        let mut theirs = specializations::read_all(tx, &table, &ids).await?;
        let mut rows = Vec::new();
        'rows: for (id, data) in data {
            for (column, list) in lists(record, table.name, table.columns) {
                if let Some(key) = data[column.key].as_str()
                    && !is_offered(tx, list, key).await?
                {
                    left.push(names.into());
                    continue 'rows;
                }
            }
            let values = table.read(tx, id, definition.as_ref()).await?;
            let extended = fitting(tx, definition.as_ref(), &values, left).await?;
            let mut specializations = HashMap::new();
            for one in theirs.remove(&id).into_iter().flatten() {
                let definition = store::for_target(tx, &one.table).await?;
                let values = fitting(tx, definition.as_ref(), &one.extended, left).await?;
                if one.active && one.can_write && !values.is_empty() {
                    specializations.insert(one.key, values);
                }
            }
            rows.push(Row {
                id,
                extended,
                specializations,
            });
        }
        if !rows.is_empty() {
            all.push(Rows {
                table,
                names: names.into(),
                definition,
                rows,
            });
        }
    }
    Ok(all)
}

async fn check_seen(tx: &mut TenantTx, record: &RecordType, id: Uuid) -> Result<()> {
    match links::names(tx, record, &[id]).await?.is_empty() {
        true => Err(Error::NotFound),
        false => Ok(()),
    }
}

async fn copy(
    State(db): State<Db>,
    Extension(known): Tables,
    ctx: Context,
    Path((target, id)): Path<(String, Uuid)>,
) -> Result<Json<RecordCopy>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let records = tx.records().await?;
    let is = |one: &&RecordType| {
        one.object
            .properties
            .is_some_and(|one| one.target == target)
    };
    let record = records.iter().find(is).ok_or(Error::NotFound)?;
    check_seen(&mut tx, record, id).await?;
    let table = record.object.table;
    let mut left_out = Vec::new();
    let data: Value = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT to_jsonb(t) FROM {table} t WHERE id = $1"
    )))
    .bind(id)
    .fetch_one(tx.conn())
    .await?;
    let mut values = Map::new();
    for column in record.object.fields {
        match &data[column.key] {
            Value::Null => {}
            value => {
                values.insert(column.key.to_owned(), value.clone());
            }
        }
    }
    for (column, list) in lists(record, table, record.object.fields) {
        if let Some(key) = values.get(column.key).and_then(Value::as_str)
            && !is_offered(&mut tx, list, key).await?
        {
            values.remove(column.key);
            left_out.push(column.names.into());
        }
    }
    let definition = store::for_target(&mut tx, &target).await?;
    let extended = crate::values_of(&mut tx, record, id).await?;
    let extended = fitting(&mut tx, definition.as_ref(), &extended, &mut left_out).await?;
    let mut specializations = Map::new();
    let tables = own::tables(&mut tx, known).await?;
    let mut tables = tables.into_iter().filter(|one| one.owner.is_none());
    if let Some(object) = tables.find(|one| one.target == target) {
        for one in specializations::read(&mut tx, object, id).await? {
            // Whoever copies could not save it.
            if !one.can_write {
                continue;
            }
            let definition = store::for_target(&mut tx, &one.table).await?;
            let values =
                fitting(&mut tx, definition.as_ref(), &one.extended, &mut left_out).await?;
            if !values.is_empty() {
                specializations.insert(one.key, Value::Object(values));
            }
        }
    }
    let parts = rows(&mut tx, record, id, &[], &mut left_out)
        .await?
        .into_iter();
    let parts = parts.map(|one| CopiedRows {
        target: one.table.target.to_owned(),
        names: one.names,
        count: one.rows.len(),
    });
    let parts = parts.collect();
    let mut told: Vec<Labels> = Vec::new();
    for name in left_out {
        if !told.contains(&name) {
            told.push(name);
        }
    }
    Ok(Json(RecordCopy {
        values,
        extended,
        specializations,
        parts,
        left_out: told,
    }))
}

/// Copies to a new record the rows of another one, but those of the tables `given`: some came
/// with the record already.
pub async fn copy_rows(
    tx: &mut TenantTx,
    record: &RecordType,
    (from, to): (Uuid, Uuid),
    given: &[&str],
) -> Result<()> {
    check_seen(tx, record, from).await?;
    for one in rows(tx, record, from, given, &mut Vec::new()).await? {
        let Rows {
            table,
            definition,
            rows,
            ..
        } = one;
        let owner = table.owner.as_ref().map_or("id", |owner| owner.key);
        let mut apart = ["id", "version", "created_at", "updated_at", owner]
            .map(str::to_owned)
            .to_vec();
        if let Some(definition) = &definition {
            let holder = Holder::new(&table, definition.schema.id);
            let fields = definition.every_field();
            apart.extend(fields.filter_map(|field| holder.column(field)));
        }
        // What the program has there, whatever it is.
        let columns: Vec<String> = sqlx::query_scalar(
            "SELECT quote_ident(attname) FROM pg_attribute
             WHERE attrelid = $1::regclass AND attnum > 0 AND NOT attisdropped
                 AND attgenerated = '' AND attname <> ALL ($2)
             ORDER BY attnum",
        )
        .bind(table.name)
        .bind(&apart)
        .fetch_all(tx.conn())
        .await?;
        let columns: String = columns.iter().map(|name| format!(", {name}")).collect();
        for row in rows {
            let id = Uuid::now_v7();
            sqlx::query(AssertSqlSafe(format!(
                "INSERT INTO {name} (id, {owner}{columns})
                 SELECT $1, $2{columns} FROM {name} WHERE id = $3",
                name = table.name
            )))
            .bind(id)
            .bind(to)
            .bind(row.id)
            .execute(tx.conn())
            .await?;
            let (definition, none) = (definition.as_ref(), Map::new());
            let given = table.sorted(tx, None, definition, row.extended, &none);
            let given = given.await?;
            table.save(tx, id, definition, &given, &none).await?;
            specializations::copied(tx, &table, id, row.specializations).await?;
        }
    }
    Ok(())
}

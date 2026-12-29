use std::collections::HashMap;

use chrono::{DateTime, Utc};
use crm_kernel::culture::{self, Labels};
use crm_kernel::text::required;
use crm_kernel::{Error, Reason as Common, Result, TenantTx, events, history};
use serde::Deserialize;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use uuid::Uuid;

use crate::model::{
    Field, FieldInput, FieldType, FieldUpdate, Schema, SchemaInput, validated_options,
};
use crate::values::column_type;
use crate::{Definition, Reason, Table, objects};

/// The schema extending a type of record, if the tenant defined one.
pub async fn for_target(tx: &mut TenantTx, target: &str) -> Result<Option<Definition>> {
    match id_for_target(tx, target).await? {
        Some(id) => load(tx, id).await,
        None => Ok(None),
    }
}

async fn id_for_target(tx: &mut TenantTx, target: &str) -> Result<Option<Uuid>> {
    Ok(
        sqlx::query_scalar("SELECT id FROM schemas.schemas WHERE target = $1")
            .bind(target)
            .fetch_optional(tx.conn())
            .await?,
    )
}

/// Returns the schema extending a table, creating it if needed.
pub async fn ensure(tx: &mut TenantTx, table: &Table) -> Result<Schema> {
    let language = culture::reference(tx).await?.language();
    let created: Option<Schema> = sqlx::query_as(
        "INSERT INTO schemas.schemas (id, target, name) VALUES ($1, $2, $3)
         ON CONFLICT (target) DO NOTHING
         RETURNING id, target, name, created_at, archived_at",
    )
    .bind(Uuid::now_v7())
    .bind(table.target)
    .bind(table.names.get(language))
    .fetch_optional(tx.conn())
    .await?;
    if let Some(schema) = created {
        events::record(tx, objects::SCHEMA_CREATED, schema.id).await?;
        return Ok(schema);
    }
    Ok(
        sqlx::query_as("SELECT * FROM schemas.schemas WHERE target = $1")
            .bind(table.target)
            .fetch_one(tx.conn())
            .await?,
    )
}

/// Keys of the properties that were active at the given time, by column.
pub async fn active_columns_at(
    tx: &mut TenantTx,
    target: &str,
    at: DateTime<Utc>,
) -> Result<HashMap<String, String>> {
    #[derive(Deserialize)]
    struct PastField {
        key: String,
        column_name: Option<String>,
        archived_at: Option<DateTime<Utc>>,
    }
    let Some(schema_id) = id_for_target(tx, target).await? else {
        return Ok(HashMap::new());
    };
    let fields: Vec<PastField> =
        history::children_at(tx, "schemas.fields", "schema_id", schema_id, at).await?;
    Ok(fields
        .into_iter()
        .filter(|field| field.archived_at.is_none())
        .filter_map(|field| Some((field.column_name?, field.key)))
        .collect())
}

/// Loads a schema and everything nested in it.
async fn load(tx: &mut TenantTx, id: Uuid) -> Result<Option<Definition>> {
    let Some(schema) = find(tx, id).await? else {
        return Ok(None);
    };
    let fields = sqlx::query_as(
        "WITH RECURSIVE reachable AS (
             SELECT $1::uuid AS id
             UNION
             SELECT f.nested_schema_id FROM schemas.fields f JOIN reachable r ON f.schema_id = r.id
             WHERE f.nested_schema_id IS NOT NULL
         )
         SELECT f.* FROM schemas.fields f JOIN reachable r ON f.schema_id = r.id
         ORDER BY f.position, f.id",
    )
    .bind(id)
    .fetch_all(tx.conn())
    .await?;
    Ok(Some(Definition::new(schema, fields)))
}

async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Option<Schema>> {
    Ok(
        sqlx::query_as("SELECT * FROM schemas.schemas WHERE id = $1")
            .bind(id)
            .fetch_optional(tx.conn())
            .await?,
    )
}

pub async fn get(tx: &mut TenantTx, id: Uuid) -> Result<Schema> {
    find(tx, id).await?.ok_or(Error::NotFound)
}

/// All the fields of a schema, archived ones included.
pub async fn fields(tx: &mut TenantTx, schema_id: Uuid) -> Result<Vec<Field>> {
    Ok(
        sqlx::query_as("SELECT * FROM schemas.fields WHERE schema_id = $1 ORDER BY position, id")
            .bind(schema_id)
            .fetch_all(tx.conn())
            .await?,
    )
}

/// The fields of every schema, sorted for display.
pub async fn all_fields(tx: &mut TenantTx) -> Result<Vec<Field>> {
    Ok(
        sqlx::query_as("SELECT * FROM schemas.fields ORDER BY position, id")
            .fetch_all(tx.conn())
            .await?,
    )
}

/// Puts the active fields in the given order. Archived ones keep their place.
pub async fn reorder_fields(
    tx: &mut TenantTx,
    schema_id: Uuid,
    order: &[Uuid],
) -> Result<Vec<Field>> {
    get(tx, schema_id).await?;
    let mut expected: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM schemas.fields WHERE schema_id = $1 AND archived_at IS NULL FOR UPDATE",
    )
    .bind(schema_id)
    .fetch_all(tx.conn())
    .await?;
    let mut given = order.to_vec();
    expected.sort();
    given.sort();
    if given != expected {
        return Err(Error::conflict(Common::ListChanged));
    }
    let moved = sqlx::query(
        "UPDATE schemas.fields f SET position = o.position::int - 1
         FROM unnest($2::uuid[]) WITH ORDINALITY o (id, position)
         WHERE f.id = o.id AND f.schema_id = $1 AND f.position <> o.position - 1",
    )
    .bind(schema_id)
    .bind(order)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if moved > 0 {
        events::record(tx, objects::FIELDS_REORDERED, schema_id).await?;
    }
    fields(tx, schema_id).await
}

pub async fn list(tx: &mut TenantTx, archived: bool) -> Result<Vec<Schema>> {
    Ok(sqlx::query_as(
        "SELECT * FROM schemas.schemas WHERE (archived_at IS NOT NULL) = $1
         ORDER BY lower(name), id",
    )
    .bind(archived)
    .fetch_all(tx.conn())
    .await?)
}

pub async fn create(tx: &mut TenantTx, input: SchemaInput) -> Result<Schema> {
    let schema: Schema =
        sqlx::query_as("INSERT INTO schemas.schemas (id, name) VALUES ($1, $2) RETURNING *")
            .bind(Uuid::now_v7())
            .bind(required("name", input.name)?)
            .fetch_one(tx.conn())
            .await?;
    events::record(tx, objects::SCHEMA_CREATED, schema.id).await?;
    Ok(schema)
}

pub async fn rename(tx: &mut TenantTx, id: Uuid, input: SchemaInput) -> Result<Schema> {
    let schema: Schema =
        sqlx::query_as("UPDATE schemas.schemas SET name = $2 WHERE id = $1 RETURNING *")
            .bind(id)
            .bind(required("name", input.name)?)
            .fetch_optional(tx.conn())
            .await?
            .ok_or(Error::NotFound)?;
    events::record(tx, objects::SCHEMA_UPDATED, id).await?;
    Ok(schema)
}

/// Archives or restores a schema. Does nothing if already in that state.
pub async fn set_archived(tx: &mut TenantTx, id: Uuid, archived: bool) -> Result<Schema> {
    if archived && get(tx, id).await?.target.is_some() {
        return Err(Error::conflict(Reason::TableSchema));
    }
    let changed: Option<Schema> = sqlx::query_as(
        "UPDATE schemas.schemas SET archived_at = CASE WHEN $2 THEN now() END
         WHERE id = $1 AND (archived_at IS NOT NULL) <> $2 RETURNING *",
    )
    .bind(id)
    .bind(archived)
    .fetch_optional(tx.conn())
    .await?;
    let Some(schema) = changed else {
        return get(tx, id).await;
    };
    let kind = if archived {
        objects::SCHEMA_ARCHIVED
    } else {
        objects::SCHEMA_RESTORED
    };
    events::record(tx, kind, id).await?;
    Ok(schema)
}

pub async fn add_field(
    tx: &mut TenantTx,
    tables: &[Table],
    schema_id: Uuid,
    input: FieldInput,
) -> Result<Field> {
    let language = culture::reference(tx).await?.language();
    let mut input = input.validated(language)?;
    let table = lock(tx, tables, schema_id).await?;
    check_labels(tx, table, schema_id, &input.labels, None).await?;
    if let Some(nested_id) = input.nested_schema_id {
        check_nesting(tx, schema_id, nested_id).await?;
    } else if input.field_type == FieldType::Object {
        let name = input.labels.get(language).unwrap_or(&input.key).to_owned();
        input.nested_schema_id = Some(create(tx, SchemaInput { name }).await?.id);
    }
    let column_name = match table {
        Some(_) => Some(new_column(tx, &input.key).await?),
        None => None,
    };
    let field: Field = sqlx::query_as(
        "INSERT INTO schemas.fields
             (id, schema_id, key, labels, type, multiple, required, options, nested_schema_id,
              column_name, position)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $11, COALESCE($10,
             (SELECT LEAST(max(position)::bigint + 1, 2147483647)::int
              FROM schemas.fields WHERE schema_id = $2), 0))
         ON CONFLICT (schema_id, key) DO NOTHING RETURNING *",
    )
    .bind(Uuid::now_v7())
    .bind(schema_id)
    .bind(&input.key)
    .bind(Json(input.labels))
    .bind(input.field_type)
    .bind(input.multiple)
    .bind(input.required)
    .bind(Json(input.options))
    .bind(input.nested_schema_id)
    .bind(input.position)
    .bind(&column_name)
    .fetch_optional(tx.conn())
    .await?
    .ok_or_else(|| Error::conflict(Reason::KeyTaken { key: input.key }).on("key"))?;
    if let (Some(table), Some(column)) = (table, column_name) {
        let column_type = column_type(field.field_type, field.multiple);
        alter(tx, table, &format!("ADD COLUMN \"{column}\" {column_type}")).await?;
    }
    events::record(tx, objects::FIELD_ADDED, schema_id).await?;
    Ok(field)
}

/// A name for the column of a property, that no other ever had in any table:
/// the history still holds the values of those deleted. The prefix keeps it
/// apart from the columns of the modules, present and to come.
async fn new_column(tx: &mut TenantTx, key: &str) -> Result<String> {
    Ok(sqlx::query_scalar(
        // At most 63 bytes, all of them ASCII.
        "SELECT candidate FROM (
             SELECT i, 'x_' || left($1, 54) || CASE WHEN i > 1 THEN '_' || i ELSE '' END
                 AS candidate
             FROM generate_series(1, 100000) i
         ) candidates
         WHERE NOT EXISTS (SELECT FROM schemas.fields_history
                           WHERE data ->> 'column_name' = candidate)
         ORDER BY i LIMIT 1",
    )
    .bind(key)
    .fetch_one(tx.conn())
    .await?)
}

/// Changes the columns of a table, once nobody is using it. Everybody else
/// waits behind, so it gives up quickly.
async fn alter(tx: &mut TenantTx, table: &Table, change: &str) -> Result<()> {
    wait_shortly(tx).await?;
    // `change` is made of names in [a-z0-9_].
    sqlx::query(AssertSqlSafe(format!(
        "ALTER TABLE {} {change}",
        table.name
    )))
    .execute(tx.conn())
    .await
    .map_err(|error| match code(&error).as_deref() {
        Some("54011") => Error::conflict(Reason::TooManyProperties),
        _ => busy(error),
    })?;
    Ok(())
}

async fn wait_shortly(tx: &mut TenantTx) -> Result<()> {
    sqlx::query("SET LOCAL lock_timeout = '3s'")
        .execute(tx.conn())
        .await?;
    Ok(())
}

fn code(error: &sqlx::Error) -> Option<String> {
    Some(error.as_database_error()?.code()?.into_owned())
}

fn busy(error: sqlx::Error) -> Error {
    match code(&error).as_deref() {
        Some("55P03") => Error::conflict(Reason::TableBusy),
        _ => error.into(),
    }
}

/// Makes the other changes of a schema wait. Returns the table it extends.
async fn lock<'a>(
    tx: &mut TenantTx,
    tables: &'a [Table],
    schema_id: Uuid,
) -> Result<Option<&'a Table>> {
    let target: Option<String> =
        sqlx::query_scalar("SELECT target FROM schemas.schemas WHERE id = $1 FOR UPDATE")
            .bind(schema_id)
            .fetch_optional(tx.conn())
            .await?
            .ok_or(Error::NotFound)?;
    Ok(tables
        .iter()
        .find(|table| Some(table.target) == target.as_deref()))
}

/// Refuses a name already borne, in the same language, by the table itself or by another property,
/// even archived.
async fn check_labels(
    tx: &mut TenantTx,
    table: Option<&Table>,
    schema_id: Uuid,
    labels: &Labels,
    except: Option<Uuid>,
) -> Result<()> {
    let columns = table.map_or(&[][..], |table| table.columns);
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT language, theirs.value
         FROM jsonb_array_elements($1) c, jsonb_each_text(c -> 'names') theirs (language, value)
         JOIN jsonb_each_text($2) ours (language, value) USING (language)
         WHERE schemas.plain_label(theirs.value) = schemas.plain_label(ours.value) LIMIT 1",
    )
    .bind(Json(columns))
    .bind(Json(labels))
    .fetch_optional(tx.conn())
    .await?;
    if let (Some((language, name)), Some(table)) = (taken, table) {
        let table = table.target;
        return Err(
            Error::conflict(Reason::ColumnExists { name, table }).on(format!("labels.{language}"))
        );
    }
    let taken: Option<(String, String, bool)> = sqlx::query_as(
        "SELECT language, theirs.value, archived_at IS NOT NULL
         FROM schemas.fields, jsonb_each_text(labels) theirs (language, value)
         JOIN jsonb_each_text($3) ours (language, value) USING (language)
         WHERE schema_id = $1 AND id IS DISTINCT FROM $2
             AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
         ORDER BY archived_at NULLS FIRST LIMIT 1",
    )
    .bind(schema_id)
    .bind(except)
    .bind(Json(labels))
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name, archived)) => {
            let reason = Reason::PropertyExists { name, archived };
            Err(Error::conflict(reason).on(format!("labels.{language}")))
        }
    }
}

/// A schema cannot contain itself, even through others.
async fn check_nesting(tx: &mut TenantTx, schema_id: Uuid, nested_id: Uuid) -> Result<()> {
    // Two simultaneous additions could form a loop together: one at a time.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('schemas.nesting', 0))")
        .execute(tx.conn())
        .await?;
    let nested = load(tx, nested_id)
        .await?
        .filter(|nested| nested.schema.archived_at.is_none())
        .ok_or_else(|| Error::invalid(Reason::UnknownSchema).on("nested_schema_id"))?;
    if nested_id == schema_id || nested.contains(schema_id) {
        return Err(Error::invalid(Reason::SchemaInItself).on("nested_schema_id"));
    }
    Ok(())
}

/// Fields with a value in at least one record, among all of them or only one.
///
/// Inside a structure, any property of that name in the same value counts: at
/// worst a field that could be deleted is only archived.
pub async fn used_fields(
    tx: &mut TenantTx,
    tables: &[Table],
    only: Option<Uuid>,
) -> Result<Vec<Uuid>> {
    let mut used = Vec::new();
    for table in tables {
        // Each field, the column where its values are, and its key when they
        // are inside a structure.
        let places: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
            "WITH RECURSIVE inside AS (
                 SELECT f.column_name, f.nested_schema_id AS schema_id
                 FROM schemas.fields f JOIN schemas.schemas s ON s.id = f.schema_id
                 WHERE s.target = $1 AND f.nested_schema_id IS NOT NULL
                 UNION
                 SELECT i.column_name, f.nested_schema_id
                 FROM inside i JOIN schemas.fields f ON f.schema_id = i.schema_id
                 WHERE f.nested_schema_id IS NOT NULL
             ), places AS (
                 SELECT f.id, f.column_name, NULL AS key
                 FROM schemas.fields f JOIN schemas.schemas s ON s.id = f.schema_id
                 WHERE s.target = $1
                 UNION ALL
                 SELECT f.id, i.column_name, f.key
                 FROM inside i JOIN schemas.fields f ON f.schema_id = i.schema_id
             )
             SELECT id, column_name, key FROM places WHERE $2::uuid IS NULL OR id = $2",
        )
        .bind(table.target)
        .bind(only)
        .fetch_all(tx.conn())
        .await?;
        if places.is_empty() {
            continue;
        }
        let checks: Vec<String> = places
            .iter()
            .map(|(id, column, key)| {
                let filled = match key {
                    None => format!("\"{column}\" IS NOT NULL"),
                    Some(key) => format!("jsonb_path_exists(\"{column}\", '$.**.\"{key}\"')"),
                };
                let name = table.name;
                format!("SELECT '{id}'::uuid WHERE EXISTS (SELECT FROM {name} WHERE {filled})")
            })
            .collect();
        // Names only come from the code, columns and keys are in [a-z0-9_].
        let found: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(checks.join(" UNION ")))
            .fetch_all(tx.conn())
            .await?;
        used.extend(found);
    }
    Ok(used)
}

/// Number of records with a value for each field of a table.
pub async fn counts(tx: &mut TenantTx, table: &Table) -> Result<HashMap<Uuid, i64>> {
    let columns: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT f.id, f.column_name FROM schemas.fields f
         JOIN schemas.schemas s ON s.id = f.schema_id
         WHERE s.target = $1 AND f.column_name IS NOT NULL",
    )
    .bind(table.target)
    .fetch_all(tx.conn())
    .await?;
    if columns.is_empty() {
        return Ok(HashMap::new());
    }
    let counted: Vec<_> = columns
        .iter()
        .map(|(_, column)| format!("count(\"{column}\")"))
        .collect();
    // Names only come from the code, columns are in [a-z0-9_].
    let numbers: Vec<i64> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT ARRAY[{}] FROM {}",
        counted.join(", "),
        table.name
    )))
    .fetch_one(tx.conn())
    .await?;
    Ok(columns.into_iter().map(|(id, _)| id).zip(numbers).collect())
}

/// Deletes a field that no record uses, with the structure made for it.
pub async fn delete_field(
    tx: &mut TenantTx,
    tables: &[Table],
    schema_id: Uuid,
    id: Uuid,
) -> Result<()> {
    let table = lock(tx, tables, schema_id).await?;
    if let Some(table) = table {
        // From now on, nobody can store a value for it.
        wait_shortly(tx).await?;
        sqlx::query(AssertSqlSafe(format!(
            "LOCK TABLE {} IN ACCESS EXCLUSIVE MODE",
            table.name
        )))
        .execute(tx.conn())
        .await
        .map_err(busy)?;
    }
    let field: Field =
        sqlx::query_as("SELECT * FROM schemas.fields WHERE id = $1 AND schema_id = $2 FOR UPDATE")
            .bind(id)
            .bind(schema_id)
            .fetch_optional(tx.conn())
            .await?
            .ok_or(Error::NotFound)?;
    if !used_fields(tx, tables, Some(id)).await?.is_empty() {
        return Err(Error::conflict(Reason::PropertyUsed));
    }
    sqlx::query("DELETE FROM schemas.fields WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    if let (Some(table), Some(column)) = (table, &field.column_name) {
        alter(tx, table, &format!("DROP COLUMN \"{column}\"")).await?;
    }
    events::record(tx, objects::FIELD_DELETED, schema_id).await?;
    let mut left: Vec<Uuid> = field.nested_schema_id.into_iter().collect();
    while let Some(nested) = left.pop() {
        let shared: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM schemas.fields WHERE nested_schema_id = $1)",
        )
        .bind(nested)
        .fetch_one(tx.conn())
        .await?;
        if shared {
            continue;
        }
        let inner: Vec<Option<Uuid>> = sqlx::query_scalar(
            "DELETE FROM schemas.fields WHERE schema_id = $1 RETURNING nested_schema_id",
        )
        .bind(nested)
        .fetch_all(tx.conn())
        .await?;
        left.extend(inner.into_iter().flatten());
        sqlx::query("DELETE FROM schemas.schemas WHERE id = $1")
            .bind(nested)
            .execute(tx.conn())
            .await?;
        events::record(tx, objects::SCHEMA_DELETED, nested).await?;
    }
    Ok(())
}

pub async fn update_field(
    tx: &mut TenantTx,
    tables: &[Table],
    schema_id: Uuid,
    id: Uuid,
    input: FieldUpdate,
) -> Result<Field> {
    let language = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    let (field_type, Json(before)): (FieldType, Json<Labels>) =
        sqlx::query_as("SELECT type, labels FROM schemas.fields WHERE id = $1 AND schema_id = $2")
            .bind(id)
            .bind(schema_id)
            .fetch_optional(tx.conn())
            .await?
            .ok_or(Error::NotFound)?;
    let options = validated_options(field_type, input.options, language)?;
    // One named before the table had the same column can still be changed.
    let changed = labels.changed_from(&before);
    if changed != Labels::default() {
        let table = lock(tx, tables, schema_id).await?;
        check_labels(tx, table, schema_id, &changed, Some(id)).await?;
    }
    let field: Field = sqlx::query_as(
        "UPDATE schemas.fields SET labels = $2, required = $3, options = $4, position = $5
         WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .bind(Json(labels))
    .bind(input.required)
    .bind(Json(options))
    .bind(input.position)
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, objects::FIELD_UPDATED, schema_id).await?;
    Ok(field)
}

/// Archives or restores a field. Stored values are kept in both cases.
pub async fn set_field_archived(
    tx: &mut TenantTx,
    schema_id: Uuid,
    id: Uuid,
    archived: bool,
) -> Result<Field> {
    let field: Field = sqlx::query_as(
        "UPDATE schemas.fields
         SET archived_at = CASE WHEN $3 THEN COALESCE(archived_at, now()) END
         WHERE id = $1 AND schema_id = $2 RETURNING *",
    )
    .bind(id)
    .bind(schema_id)
    .bind(archived)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)?;
    let kind = if archived {
        objects::FIELD_ARCHIVED
    } else {
        objects::FIELD_RESTORED
    };
    events::record(tx, kind, schema_id).await?;
    Ok(field)
}

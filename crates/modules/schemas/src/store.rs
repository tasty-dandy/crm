use std::collections::HashMap;

use chrono::{DateTime, Utc};
use crm_kernel::text::required;
use crm_kernel::{Error, Result, TenantTx, events, history};
use serde::Deserialize;
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::model::{
    Field, FieldInput, FieldType, FieldUpdate, Schema, SchemaInput, validated_options,
};
use crate::{Definition, Table};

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
    let created: Option<Schema> = sqlx::query_as(
        "INSERT INTO schemas.schemas (id, target, name) VALUES ($1, $2, $3)
         ON CONFLICT (tenant_id, target) DO NOTHING RETURNING *",
    )
    .bind(Uuid::now_v7())
    .bind(table.target)
    .bind(table.name)
    .fetch_optional(tx.conn())
    .await?;
    if let Some(schema) = created {
        events::record(tx, "schema.created", schema.id).await?;
        return Ok(schema);
    }
    Ok(
        sqlx::query_as("SELECT * FROM schemas.schemas WHERE target = $1")
            .bind(table.target)
            .fetch_one(tx.conn())
            .await?,
    )
}

/// Keys of the properties that were active at the given time, by field id.
pub async fn active_keys_at(
    tx: &mut TenantTx,
    target: &str,
    at: DateTime<Utc>,
) -> Result<HashMap<Uuid, String>> {
    #[derive(Deserialize)]
    struct PastField {
        id: Uuid,
        key: String,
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
        .map(|field| (field.id, field.key))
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
        return Err(Error::Conflict(
            "les propriétés ont changé entre-temps, rechargez la page".to_owned(),
        ));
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
        events::record(tx, "schema.fields_reordered", schema_id).await?;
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
    events::record(tx, "schema.created", schema.id).await?;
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
    events::record(tx, "schema.updated", id).await?;
    Ok(schema)
}

/// Archives or restores a schema. Does nothing if already in that state.
pub async fn set_archived(tx: &mut TenantTx, id: Uuid, archived: bool) -> Result<Schema> {
    if archived && get(tx, id).await?.target.is_some() {
        return Err(Error::Conflict(
            "ce schéma est celui d'une table : archivez plutôt ses propriétés".to_owned(),
        ));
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
        "schema.archived"
    } else {
        "schema.restored"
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
    let mut input = input.validated()?;
    check_label(tx, tables, schema_id, &input.label, None).await?;
    if let Some(nested_id) = input.nested_schema_id {
        check_nesting(tx, schema_id, nested_id).await?;
    } else if input.field_type == FieldType::Object {
        let name = input.label.clone();
        input.nested_schema_id = Some(create(tx, SchemaInput { name }).await?.id);
    }
    let field: Field = sqlx::query_as(
        "INSERT INTO schemas.fields
             (id, schema_id, key, label, type, multiple, required, options, nested_schema_id, position)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, COALESCE($10,
             (SELECT LEAST(max(position)::bigint + 1, 2147483647)::int
              FROM schemas.fields WHERE schema_id = $2), 0))
         ON CONFLICT (tenant_id, schema_id, key) DO NOTHING RETURNING *",
    )
    .bind(Uuid::now_v7())
    .bind(schema_id)
    .bind(&input.key)
    .bind(input.label)
    .bind(input.field_type)
    .bind(input.multiple)
    .bind(input.required)
    .bind(input.options)
    .bind(input.nested_schema_id)
    .bind(input.position)
    .fetch_optional(tx.conn())
    .await?
    .ok_or_else(|| {
        Error::Conflict(format!(
            "la propriété « {} » existe déjà, peut-être archivée",
            input.key
        ))
    })?;
    events::record(tx, "schema.field_added", schema_id).await?;
    Ok(field)
}

/// Refuses a name already borne by the table itself or by another property,
/// even archived. Waits for whoever is changing the same schema.
async fn check_label(
    tx: &mut TenantTx,
    tables: &[Table],
    schema_id: Uuid,
    label: &str,
    except: Option<Uuid>,
) -> Result<()> {
    let target: Option<String> =
        sqlx::query_scalar("SELECT target FROM schemas.schemas WHERE id = $1 FOR UPDATE")
            .bind(schema_id)
            .fetch_optional(tx.conn())
            .await?
            .ok_or(Error::NotFound)?;
    let table = tables
        .iter()
        .find(|table| Some(table.target) == target.as_deref());
    let taken: Option<String> = sqlx::query_scalar(
        "SELECT name FROM unnest($1::text[]) name
         WHERE schemas.plain_label(name) = schemas.plain_label($2)",
    )
    .bind(table.map_or(&[][..], |table| table.columns))
    .bind(label)
    .fetch_optional(tx.conn())
    .await?;
    if let (Some(name), Some(table)) = (taken, table) {
        return Err(Error::Conflict(format!(
            "label : le champ « {name} » existe déjà dans la table {}",
            table.name
        )));
    }
    let taken: Option<(String, bool)> = sqlx::query_as(
        "SELECT label, archived_at IS NOT NULL FROM schemas.fields
         WHERE schema_id = $1 AND id IS DISTINCT FROM $2
             AND schemas.plain_label(label) = schemas.plain_label($3)
         ORDER BY archived_at NULLS FIRST LIMIT 1",
    )
    .bind(schema_id)
    .bind(except)
    .bind(label)
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((name, false)) => Err(Error::Conflict(format!(
            "label : la propriété « {name} » existe déjà"
        ))),
        Some((name, true)) => Err(Error::Conflict(format!(
            "label : la propriété « {name} » existe déjà, archivée. Restaurez-la"
        ))),
    }
}

/// A schema cannot contain itself, even through others.
async fn check_nesting(tx: &mut TenantTx, schema_id: Uuid, nested_id: Uuid) -> Result<()> {
    // Two simultaneous additions could form a loop together: one at a time.
    let tenant_id = tx.tenant_id();
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('schemas.nesting:' || $1, 0))")
        .bind(tenant_id.to_string())
        .execute(tx.conn())
        .await?;
    let nested = load(tx, nested_id)
        .await?
        .filter(|nested| nested.schema.archived_at.is_none())
        .ok_or_else(|| Error::invalid("nested_schema_id : schéma introuvable ou archivé"))?;
    if nested_id == schema_id || nested.contains(schema_id) {
        return Err(Error::invalid(
            "nested_schema_id : un schéma ne peut pas se contenir lui-même",
        ));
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
        // The name of the table only comes from the code.
        let values = table.values;
        let found: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
            "WITH RECURSIVE inside AS (
                 SELECT f.id AS root, f.nested_schema_id AS schema_id
                 FROM schemas.fields f JOIN schemas.schemas s ON s.id = f.schema_id
                 WHERE s.target = $1 AND f.nested_schema_id IS NOT NULL
                 UNION
                 SELECT i.root, f.nested_schema_id
                 FROM inside i JOIN schemas.fields f ON f.schema_id = i.schema_id
                 WHERE f.nested_schema_id IS NOT NULL
             )
             SELECT f.id FROM schemas.fields f
             WHERE ($2::uuid IS NULL OR f.id = $2) AND (
                 EXISTS (SELECT FROM {values} v WHERE v.field_id = f.id)
                 OR EXISTS (
                     SELECT FROM inside i JOIN {values} v ON v.field_id = i.root
                     WHERE i.schema_id = f.schema_id
                         AND jsonb_path_exists(v.value, format('$.**.%I', f.key)::jsonpath)
                 )
             )"
        )))
        .bind(table.target)
        .bind(only)
        .fetch_all(tx.conn())
        .await?;
        used.extend(found);
    }
    Ok(used)
}

/// Deletes a field that no record uses, with the structure made for it.
pub async fn delete_field(
    tx: &mut TenantTx,
    tables: &[Table],
    schema_id: Uuid,
    id: Uuid,
) -> Result<()> {
    // From now on, nobody can store a value for it.
    let field: Field =
        sqlx::query_as("SELECT * FROM schemas.fields WHERE id = $1 AND schema_id = $2 FOR UPDATE")
            .bind(id)
            .bind(schema_id)
            .fetch_optional(tx.conn())
            .await?
            .ok_or(Error::NotFound)?;
    if !used_fields(tx, tables, Some(id)).await?.is_empty() {
        return Err(Error::Conflict(format!(
            "la propriété « {} » est utilisée dans une fiche : archivez-la",
            field.label
        )));
    }
    sqlx::query("DELETE FROM schemas.fields WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(tx, "schema.field_deleted", schema_id).await?;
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
        events::record(tx, "schema.deleted", nested).await?;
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
    let label = required("label", input.label)?;
    let (field_type, before): (FieldType, String) =
        sqlx::query_as("SELECT type, label FROM schemas.fields WHERE id = $1 AND schema_id = $2")
            .bind(id)
            .bind(schema_id)
            .fetch_optional(tx.conn())
            .await?
            .ok_or(Error::NotFound)?;
    let options = validated_options(field_type, input.options)?;
    // One named before the table had the same column can still be changed.
    if label != before {
        check_label(tx, tables, schema_id, &label, Some(id)).await?;
    }
    let field: Field = sqlx::query_as(
        "UPDATE schemas.fields SET label = $2, required = $3, options = $4, position = $5
         WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .bind(label)
    .bind(input.required)
    .bind(options)
    .bind(input.position)
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, "schema.field_updated", schema_id).await?;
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
        "schema.field_archived"
    } else {
        "schema.field_restored"
    };
    events::record(tx, kind, schema_id).await?;
    Ok(field)
}

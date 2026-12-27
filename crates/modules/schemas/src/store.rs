use crm_kernel::text::required;
use crm_kernel::{Error, Result, TenantTx, events};
use uuid::Uuid;

use crate::Definition;
use crate::model::{
    Field, FieldInput, FieldType, FieldUpdate, Schema, SchemaInput, validated_options,
};

/// Loads a schema of the current tenant, archived or not, and everything
/// nested in it.
pub async fn load(tx: &mut TenantTx, id: Uuid) -> Result<Option<Definition>> {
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
    events::record(tx, "schema.created", schema.id, &schema).await?;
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
    events::record(tx, "schema.updated", id, &schema).await?;
    Ok(schema)
}

/// Archives or restores a schema. Does nothing if already in that state.
pub async fn set_archived(tx: &mut TenantTx, id: Uuid, archived: bool) -> Result<Schema> {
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
    events::record(tx, kind, id, &schema).await?;
    Ok(schema)
}

pub async fn add_field(tx: &mut TenantTx, schema_id: Uuid, input: FieldInput) -> Result<Field> {
    let input = input.validated()?;
    get(tx, schema_id).await?;
    if let Some(nested_id) = input.nested_schema_id {
        check_nesting(tx, schema_id, nested_id).await?;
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
    events::record(tx, "schema.field_added", schema_id, &field).await?;
    Ok(field)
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

pub async fn update_field(
    tx: &mut TenantTx,
    schema_id: Uuid,
    id: Uuid,
    input: FieldUpdate,
) -> Result<Field> {
    let label = required("label", input.label)?;
    let field_type: FieldType =
        sqlx::query_scalar("SELECT type FROM schemas.fields WHERE id = $1 AND schema_id = $2")
            .bind(id)
            .bind(schema_id)
            .fetch_optional(tx.conn())
            .await?
            .ok_or(Error::NotFound)?;
    let options = validated_options(field_type, input.options)?;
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
    events::record(tx, "schema.field_updated", schema_id, &field).await?;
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
    events::record(tx, kind, schema_id, &field).await?;
    Ok(field)
}

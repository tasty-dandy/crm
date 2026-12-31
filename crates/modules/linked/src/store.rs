use chrono::{DateTime, Utc};
use crm_kernel::{Assignment, Error, Result, TenantTx, events};
use crm_schemas::{LINKED_OWNER as OWNER, Reason, Table};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

/// A row of a linked table: it only has the fields that were added to it.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "LinkedRow")]
pub struct Row {
    pub id: Uuid,
    /// Values of the fields, by key.
    pub extended: Map<String, Value>,
}

/// A linked table, with what its object says of its records.
pub struct Place {
    table: &'static Table,
    /// Who may see and change the records, and what tells that one changed.
    pub assignment: &'static Assignment,
}

/// The table with this name, among those that the tenant linked to objects.
pub async fn find(tx: &mut TenantTx, known: &'static [Table], name: &str) -> Result<Place> {
    let linked = crm_schemas::linked_tables(tx, known).await?;
    let mut tables = linked.into_iter().map(|own| &own.table);
    let table = tables.find(|table| table.target == name);
    let table = table.ok_or(Error::NotFound)?;
    let records = tx.records().await?;
    let mut records = records.iter();
    let record = records.find(|record| record.object.table == table.object);
    let assignment = record.and_then(|record| record.in_charge);
    let assignment = assignment
        .ok_or_else(|| Error::Internal(format!("nobody is in charge of {}", table.object)))?;
    Ok(Place { table, assignment })
}

/// Whether the record is archived. Not found if the person does not see it. It
/// stays so until the end of the transaction.
async fn archived(tx: &mut TenantTx, place: &Place, record: Uuid) -> Result<bool> {
    let Assignment {
        table,
        column,
        read,
        ..
    } = place.assignment;
    let owners = tx.owners_seen(*read);
    // Names only come from the code, or were checked: see `Linked::table`.
    let found = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT archived_at IS NOT NULL FROM {table}
         WHERE id = $1 AND ($2::uuid[] IS NULL OR {column} = ANY ($2)) FOR SHARE"
    )))
    .bind(record)
    .bind(owners)
    .fetch_optional(tx.conn())
    .await?;
    found.ok_or(Error::NotFound)
}

/// Refuses to change anything in an archived record.
pub async fn check_open(tx: &mut TenantTx, place: &Place, record: Uuid) -> Result<()> {
    match archived(tx, place, record).await? {
        true => Err(Error::conflict(Reason::ArchivedRecord)),
        false => Ok(()),
    }
}

/// The rows of a record, the oldest first: as they are, or as they were.
pub async fn all(
    tx: &mut TenantTx,
    place: &Place,
    record: Uuid,
    at: Option<DateTime<Utc>>,
) -> Result<Vec<Row>> {
    #[derive(Deserialize)]
    struct Past {
        id: Uuid,
    }
    let table = place.table;
    archived(tx, place, record).await?;
    if let Some(at) = at {
        let rows = table.rows_at(tx, record, at).await?.into_iter();
        let rows = rows.map(|(Past { id }, extended)| Row { id, extended });
        return Ok(rows.collect());
    }
    let definition = table.definition(tx).await?;
    let ids: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT id FROM {} WHERE {OWNER} = $1 ORDER BY id",
        table.name
    )))
    .bind(record)
    .fetch_all(tx.conn())
    .await?;
    let mut values = table.read_all(tx, &ids, definition.as_ref()).await?;
    let rows = ids.into_iter().map(|id| Row {
        id,
        extended: values.remove(&id).unwrap_or_default(),
    });
    Ok(rows.collect())
}

/// What happens to a row is told of its record.
async fn tell(tx: &mut TenantTx, place: &Place, record: Uuid) -> Result<()> {
    events::record(tx, place.assignment.changed, record).await
}

pub async fn add(
    tx: &mut TenantTx,
    place: &Place,
    record: Uuid,
    extended: &Map<String, Value>,
) -> Result<Row> {
    let table = place.table;
    let definition = table.definition(tx).await?;
    let extended = crm_schemas::validate(definition.as_ref(), extended, &Map::new())?;
    let id = Uuid::now_v7();
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO {} (id, {OWNER}) VALUES ($1, $2)",
        table.name
    )))
    .bind(id)
    .bind(record)
    .execute(tx.conn())
    .await?;
    table
        .save(tx, id, definition.as_ref(), &extended, &Map::new())
        .await?;
    tell(tx, place, record).await?;
    Ok(Row { id, extended })
}

pub async fn update(
    tx: &mut TenantTx,
    place: &Place,
    (record, id): (Uuid, Uuid),
    extended: &Map<String, Value>,
) -> Result<Row> {
    let table = place.table;
    let known = sqlx::query(AssertSqlSafe(format!(
        "SELECT FROM {} WHERE id = $1 AND {OWNER} = $2 FOR UPDATE",
        table.name
    )))
    .bind(id)
    .bind(record)
    .fetch_optional(tx.conn())
    .await?;
    known.ok_or(Error::NotFound)?;
    let definition = table.definition(tx).await?;
    let current = table.read(tx, id, definition.as_ref()).await?;
    let extended = crm_schemas::validate(definition.as_ref(), extended, &current)?;
    if extended == current {
        return Ok(Row { id, extended });
    }
    table
        .save(tx, id, definition.as_ref(), &extended, &current)
        .await?;
    tell(tx, place, record).await?;
    Ok(Row { id, extended })
}

pub async fn remove(tx: &mut TenantTx, place: &Place, (record, id): (Uuid, Uuid)) -> Result<()> {
    let removed = sqlx::query(AssertSqlSafe(format!(
        "DELETE FROM {} WHERE id = $1 AND {OWNER} = $2",
        place.table.name
    )))
    .bind(id)
    .bind(record)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if removed == 0 {
        return Err(Error::NotFound);
    }
    tell(tx, place, record).await
}

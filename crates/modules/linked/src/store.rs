use chrono::{DateTime, Utc};
use crm_kernel::{Assignment, Error, Result, TenantTx, acts, events, seen};
use crm_schemas::{LINKED_OWNER as OWNER, LinkedKind, OwnTable, Reason, Table};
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
    pub table: &'static Table,
    /// Who may see and change the records, and what tells that one changed.
    pub assignment: &'static Assignment,
    /// Type of its records, and its key among their linked tables.
    object: &'static str,
    field: &'static str,
}

/// To call before anything is done to its rows.
async fn check(tx: &mut TenantTx, place: &Place, record: Uuid) -> Result<()> {
    acts::check_rows(tx, place.object, record, place.field).await
}

/// The same for those that have lines. A specialization has none to add: its values are saved
/// with the record.
pub async fn with_lines(tx: &mut TenantTx, known: &'static [Table], name: &str) -> Result<Place> {
    let linked = crm_schemas::linked_tables(tx, known).await?;
    let is = |own: &&OwnTable| own.table.target == name && own.kind == LinkedKind::Lines;
    match linked.into_iter().any(|own| is(&own)) {
        true => find(tx, known, name).await,
        false => Err(Error::NotFound),
    }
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
    let nobody = || Error::Internal(format!("nobody is in charge of {}", table.object));
    let record = record.ok_or_else(nobody)?;
    let mut parts = record.object.parts.iter();
    let part = parts.find(|part| part.table == table.name);
    Ok(Place {
        table,
        assignment: record.in_charge.ok_or_else(nobody)?,
        object: record.object.name,
        field: part.ok_or(Error::NotFound)?.field,
    })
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
         WHERE id = $1 AND {} FOR SHARE",
        seen(table, column, "", 2)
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
    let ids = ids(tx, place, record).await?;
    let mut values = table.read_all(tx, &ids, definition.as_ref()).await?;
    let rows = ids.into_iter().map(|id| Row {
        id,
        extended: values.remove(&id).unwrap_or_default(),
    });
    Ok(rows.collect())
}

/// Those of the rows of a record, the oldest first.
pub async fn ids(tx: &mut TenantTx, place: &Place, record: Uuid) -> Result<Vec<Uuid>> {
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT id FROM {} WHERE {OWNER} = $1 ORDER BY id",
        place.table.name
    )))
    .bind(record)
    .fetch_all(tx.conn())
    .await?)
}

/// What happens to a row is told of its record. Once is enough for all that a transaction
/// does to its rows.
pub async fn tell(tx: &mut TenantTx, place: &Place, record: Uuid) -> Result<()> {
    events::record(tx, place.assignment.changed, record).await
}

pub async fn add(
    tx: &mut TenantTx,
    place: &Place,
    record: Uuid,
    extended: &Map<String, Value>,
) -> Result<Row> {
    let id = Uuid::now_v7();
    let extended = put(tx, place, (record, id), extended).await?;
    tell(tx, place, record).await?;
    Ok(Row { id, extended })
}

/// Adds a row with this id, made by [`Uuid::now_v7`], without telling it: see [`tell`].
pub async fn put(
    tx: &mut TenantTx,
    place: &Place,
    (record, id): (Uuid, Uuid),
    extended: &Map<String, Value>,
) -> Result<Map<String, Value>> {
    let table = place.table;
    let definition = table.definition(tx).await?;
    let given = table
        .given(tx, None, definition.as_ref(), extended, &Map::new())
        .await?;
    check(tx, place, record).await?;
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO {} (id, {OWNER}) VALUES ($1, $2)",
        table.name
    )))
    .bind(id)
    .bind(record)
    .execute(tx.conn())
    .await?;
    table
        .save(tx, id, definition.as_ref(), &given, &Map::new())
        .await?;
    Ok(crm_schemas::told(definition.as_ref(), given.into_now()))
}

pub async fn update(
    tx: &mut TenantTx,
    place: &Place,
    row: (Uuid, Uuid),
    extended: &Map<String, Value>,
) -> Result<Row> {
    let (extended, changed) = replace(tx, place, row, |_| extended.clone()).await?;
    let (record, id) = row;
    if changed {
        tell(tx, place, record).await?;
    }
    Ok(Row { id, extended })
}

/// Changes these fields of a row, without telling it: see [`tell`]. Returns whether
/// anything did.
pub async fn change(
    tx: &mut TenantTx,
    place: &Place,
    row: (Uuid, Uuid),
    values: &Map<String, Value>,
) -> Result<bool> {
    let over = |mut current: Map<String, Value>| {
        current.extend(values.clone());
        current
    };
    Ok(replace(tx, place, row, over).await?.1)
}

/// `input` gives all its values, from those that it has.
async fn replace(
    tx: &mut TenantTx,
    place: &Place,
    (record, id): (Uuid, Uuid),
    input: impl FnOnce(Map<String, Value>) -> Map<String, Value>,
) -> Result<(Map<String, Value>, bool)> {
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
    let input = input(current.clone());
    let given = table
        .given(tx, Some(id), definition.as_ref(), &input, &current)
        .await?;
    let same = *given.now() == current;
    if same && !given.waits() {
        return Ok((current, false));
    }
    check(tx, place, record).await?;
    table
        .save(tx, id, definition.as_ref(), &given, &current)
        .await?;
    Ok((
        crm_schemas::told(definition.as_ref(), given.into_now()),
        !same,
    ))
}

pub async fn remove(tx: &mut TenantTx, place: &Place, (record, id): (Uuid, Uuid)) -> Result<()> {
    take_out(tx, place, record, &[id]).await?;
    tell(tx, place, record).await
}

/// Removes these rows of a record for good, without telling it: see [`tell`]. The history
/// keeps what they held. Not found if one of them is not there.
pub async fn take_out(tx: &mut TenantTx, place: &Place, record: Uuid, rows: &[Uuid]) -> Result<()> {
    check(tx, place, record).await?;
    let removed = sqlx::query(AssertSqlSafe(format!(
        "DELETE FROM {} WHERE id = ANY ($1) AND {OWNER} = $2",
        place.table.name
    )))
    .bind(rows)
    .bind(record)
    .execute(tx.conn())
    .await?
    .rows_affected();
    match usize::try_from(removed) == Ok(rows.len()) {
        true => crm_schemas::rows_removed(tx, rows).await,
        false => Err(Error::NotFound),
    }
}

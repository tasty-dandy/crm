use chrono::{DateTime, Utc};
use crm_kernel::records::{self, EXTENDED, SPECIALIZATIONS, Values};
use crm_kernel::{Assignment, Error, Permission, Result, TenantTx, acts, events, seen};
use crm_schemas::{
    Heirs, LINKED_OWNER as OWNER, LinkedKind, OwnTable, Reason, Specialization, Specializations,
    Table,
};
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
    /// What only some rows have.
    pub specializations: Vec<Specialization>,
}

/// What a row takes.
#[derive(Debug, Default, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "LinkedRowInput")]
pub struct Input {
    /// Values of the fields, by key.
    #[serde(default)]
    pub extended: Map<String, Value>,
    /// Values of the specializations of its rows, by key then by property. Those that are not
    /// there stay as they are.
    #[serde(default)]
    pub specializations: Map<String, Value>,
}

impl Input {
    /// From values that are all side by side: those of the specializations are together, as
    /// in an [`Input`].
    fn of(values: &Map<String, Value>) -> Result<Self> {
        records::input(&beside(values))
    }
}

/// The same values, as an [`Input`] has them.
fn beside(values: &Map<String, Value>) -> Values {
    let mut extended = values.clone();
    let specializations = extended.remove(SPECIALIZATIONS);
    let specializations = specializations.map(|all| (SPECIALIZATIONS.to_owned(), all));
    let extended = (EXTENDED.to_owned(), Value::Object(extended));
    std::iter::once(extended).chain(specializations).collect()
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
        let mut theirs = crm_schemas::specializations_of_rows_at(tx, table, record, at).await?;
        let rows = rows.map(|(Past { id }, extended)| Row {
            id,
            extended,
            specializations: theirs.remove(&id).unwrap_or_default(),
        });
        return Ok(rows.collect());
    }
    let definition = table.definition(tx).await?;
    let ids = ids(tx, place, record).await?;
    let mut values = table.read_all(tx, &ids, definition.as_ref()).await?;
    let mut theirs = crm_schemas::specializations_of_rows(tx, table, &ids).await?;
    let rows = ids.into_iter().map(|id| Row {
        id,
        extended: values.remove(&id).unwrap_or_default(),
        specializations: theirs.remove(&id).unwrap_or_default(),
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

pub async fn add(tx: &mut TenantTx, place: &Place, record: Uuid, input: &Input) -> Result<Row> {
    let id = Uuid::now_v7();
    let extended = insert(tx, place, (record, id), input).await?;
    tell(tx, place, record).await?;
    row(tx, place, id, extended).await
}

async fn row(
    tx: &mut TenantTx,
    place: &Place,
    id: Uuid,
    extended: Map<String, Value>,
) -> Result<Row> {
    Ok(Row {
        id,
        extended,
        specializations: crm_schemas::specializations(tx, place.table, id).await?,
    })
}

/// Adds a row with this id, made by [`Uuid::now_v7`], without telling it: see [`tell`]. Its
/// values are side by side, with those of its specializations under `specializations`.
pub async fn put(
    tx: &mut TenantTx,
    place: &Place,
    row: (Uuid, Uuid),
    values: &Map<String, Value>,
) -> Result<()> {
    insert(tx, place, row, &Input::of(values)?).await?;
    Ok(())
}

async fn insert(
    tx: &mut TenantTx,
    place: &Place,
    (record, id): (Uuid, Uuid),
    input: &Input,
) -> Result<Map<String, Value>> {
    let table = place.table;
    let definition = table.definition(tx).await?;
    let given = table
        .given(tx, None, definition.as_ref(), &input.extended, &Map::new())
        .await?;
    let specializations = Specializations::of(tx, table, None, &input.specializations).await?;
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
    specializations.save(tx, id).await?;
    table.read(tx, id, definition.as_ref()).await
}

/// `needs`: to change more than the specializations of the row that have rights of their own,
/// unless it was checked.
pub async fn update(
    tx: &mut TenantTx,
    place: &Place,
    (record, id): (Uuid, Uuid),
    input: Input,
    needs: Option<Permission>,
) -> Result<Row> {
    let who = Who::Person(needs);
    let (extended, changed) = replace(tx, place, (record, id), who, |_| Ok(input)).await?;
    if changed {
        tell(tx, place, record).await?;
    }
    row(tx, place, id, extended).await
}

/// Changes these fields of a row as a message asks, without telling it: see [`tell`]. What a
/// row always has goes to another one if it has to. Returns whether anything changed. The values are told as for [`put`].
pub async fn change(
    tx: &mut TenantTx,
    place: &Place,
    row: (Uuid, Uuid),
    values: &Map<String, Value>,
) -> Result<bool> {
    let values = beside(values);
    let specializations =
        crm_schemas::specializations_given(tx, place.table, row.1, &values).await?;
    let over = |extended| {
        let current = Input {
            extended,
            specializations,
        };
        records::input_over(&current, &values)
    };
    Ok(replace(tx, place, row, Who::Alone, over).await?.1)
}

/// Who changes a row.
#[derive(Clone, Copy)]
enum Who {
    /// See [`update`].
    Person(Option<Permission>),
    /// Nobody is there to say which row takes over.
    Alone,
}

/// `input` gives all that it takes, from the values that it has.
async fn replace(
    tx: &mut TenantTx,
    place: &Place,
    (record, id): (Uuid, Uuid),
    who: Who,
    input: impl FnOnce(Map<String, Value>) -> Result<Input>,
) -> Result<(Map<String, Value>, bool)> {
    let table = place.table;
    crm_schemas::hold_rows(tx, record).await?;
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
    let mut input = input(current.clone())?;
    if let Who::Alone = who {
        let (row, wanted) = ((record, id), &mut input.extended);
        crm_schemas::hand_over(tx, table, row, definition.as_ref(), wanted, &current).await?;
    }
    let given = table
        .given(tx, Some(id), definition.as_ref(), &input.extended, &current)
        .await?;
    let specializations = Specializations::of(tx, table, Some(id), &input.specializations).await?;
    let kept = *given.now() == current;
    if let Who::Person(needs) = who {
        specializations.check(tx, needs, !kept || given.waits())?;
    }
    let same = kept && !specializations.change();
    if same && !given.waits() && !specializations.waits() {
        return Ok((current, false));
    }
    check(tx, place, record).await?;
    table
        .save(tx, id, definition.as_ref(), &given, &current)
        .await?;
    specializations.save(tx, id).await?;
    Ok((
        crm_schemas::told(definition.as_ref(), given.into_now()),
        !same,
    ))
}

pub async fn remove(
    tx: &mut TenantTx,
    place: &Place,
    (record, id): (Uuid, Uuid),
    heirs: &Heirs,
) -> Result<()> {
    take_out(tx, place, (record, &[id]), heirs).await?;
    tell(tx, place, record).await
}

/// Removes these rows of a record for good, without telling it: see [`tell`]. The history
/// keeps what they held. Not found if one of them is not there.
pub async fn take_out(
    tx: &mut TenantTx,
    place: &Place,
    (record, rows): (Uuid, &[Uuid]),
    heirs: &Heirs,
) -> Result<()> {
    check(tx, place, record).await?;
    let leaving = crm_schemas::leaving(tx, place.table, (record, rows), heirs).await?;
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
        true => leaving.gone(tx).await,
        false => Err(Error::NotFound),
    }
}

use chrono::{DateTime, Utc};
use crm_guards::Narrowing;
use crm_kernel::events::EventType;
use crm_kernel::measures::Measure;
use crm_kernel::records::{self, Values};
use crm_kernel::{
    Charged, Context, Error, IN_CHARGE, Permission, Reason, Result, TenantTx, acts,
    check_in_charge, events, history, seen,
};
use crm_schemas::{Own, Specializations};
use serde_json::{Map, Value, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::model::{Delivered, Extended, Input, Record};

/// Columns of a [`Record`]. Never `*`: tenants add columns to the table.
const COLUMNS: &str = "id, name, assigned_user_id, version, created_at, updated_at, archived_at,
    anonymised_at";

/// The object with these keys, among those of the tenant.
pub async fn object(tx: &mut TenantTx, module: &str, key: &str) -> Result<&'static Own> {
    let name = format!("{}{module}:{key}", crm_kernel::OWN_PREFIX);
    named(tx, &name).await?.ok_or(Error::NotFound)
}

/// The same with the name of its type of record. `None` for one of the program.
pub async fn named(tx: &mut TenantTx, name: &str) -> Result<Option<&'static Own>> {
    if !name.starts_with(crm_kernel::OWN_PREFIX) {
        return Ok(None);
    }
    let own = crm_schemas::own_objects(tx).await?;
    Ok(own.into_iter().find(|own| own.object.object.name == name))
}

/// What happens to the records of an object, in the order it tells them.
#[derive(Clone, Copy)]
enum What {
    Created,
    Updated,
    Archived,
    Restored,
}

async fn tell(tx: &mut TenantTx, own: &'static Own, what: What, id: Uuid) -> Result<()> {
    let [created, updated, archived, restored, ..] = own.object.object.events else {
        return Err(Error::Internal("an object without its events".to_owned()));
    };
    let event: &EventType = match what {
        What::Created => created,
        What::Updated => updated,
        What::Archived => archived,
        What::Restored => restored,
    };
    events::record(tx, *event, id).await
}

fn owners(tx: &TenantTx, own: &'static Own) -> Option<Vec<Uuid>> {
    tx.owners_seen(own.table.read)
}

/// Nothing changes a record any more once it is anonymised, even what the database would let
/// through: a value of a group only.
fn check_open(record: &Record) -> Result<()> {
    match record.anonymised_at {
        Some(_) => Err(Error::conflict(Reason::Anonymised)),
        None => Ok(()),
    }
}

/// Archived or not. Not found too if the person does not see it.
pub async fn get(tx: &mut TenantTx, own: &'static Own, id: Uuid) -> Result<Record> {
    let owners = owners(tx, own);
    let found = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM {} WHERE id = $1 AND {}",
        own.table.name,
        seen(own.table.name, IN_CHARGE.key, "", 2)
    )))
    .bind(id)
    .bind(owners)
    .fetch_optional(tx.conn())
    .await?;
    found.ok_or(Error::NotFound)
}

pub struct Filter {
    pub search: Option<String>,
    pub assigned_user_id: Option<Uuid>,
    /// Only those with a value that does not respect what this property asks.
    pub off_rule: Option<Uuid>,
    /// Only those that a calculated field comes from: see `crm_schemas::narrowed`.
    pub counted_by: Option<String>,
    /// A calculated field, when they are not in their usual order: see `crm_schemas::order_by`.
    pub by: Option<String>,
    /// A guard that they meet, and where they are in their workflows.
    pub narrowing: Narrowing,
    /// Fields that name people, each with who it must name: see `crm_schemas::people_asked`.
    pub people: Vec<(String, String)>,
    pub archived: bool,
    pub sort: Sort,
    pub descending: bool,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Clone, Copy, Debug)]
pub enum Sort {
    Name,
    CreatedAt,
    UpdatedAt,
}

impl Sort {
    /// As the address of a list has it.
    pub fn read(name: Option<&str>) -> Result<Self> {
        match name {
            None | Some("name") => Ok(Self::Name),
            Some("created_at") => Ok(Self::CreatedAt),
            Some("updated_at") => Ok(Self::UpdatedAt),
            // After what is measured: see [`Narrowing`].
            Some(measure) if Measure::is_one(measure) => Ok(Self::Name),
            Some(_) => Err(Error::NotFound),
        }
    }

    fn sql(self) -> &'static str {
        match self {
            Self::Name => "lower(r.name)",
            Self::CreatedAt => "r.created_at",
            Self::UpdatedAt => "r.updated_at",
        }
    }
}

/// One page of records, and the total number of matches.
pub async fn list(
    tx: &mut TenantTx,
    ctx: &Context,
    own: &'static Own,
    filter: &Filter,
) -> Result<(Vec<Extended>, i64)> {
    let only = crm_schemas::narrowed(
        tx,
        &own.table,
        &[],
        filter.off_rule,
        filter.counted_by.as_deref(),
        filter.archived,
    )
    .await?;
    let owners = owners(tx, own);
    let people = crm_schemas::naming_all(tx, &own.table, "r", &filter.people).await?;
    let (guard, first) = (filter.narrowing)
        .sql(tx, ctx, own.object.object.name, "r", 6)
        .await?;
    let masked =
        crm_schemas::found_by_value(tx, &own.table, "r.id", filter.search.as_deref()).await?;
    let matches = format!(
        "FROM {} r
         WHERE ($1::text IS NULL OR strpos(lower(r.name), lower($1)) > 0 OR {masked})
           AND (r.archived_at IS NOT NULL) = $2
           AND ($3::uuid IS NULL OR r.assigned_user_id = $3)
           AND ($4::uuid[] IS NULL OR r.id = ANY ($4))
           AND {} AND {people}
           AND {}",
        own.table.name,
        seen(own.table.name, IN_CHARGE.key, "r", 5),
        guard.sql
    );
    let total = sqlx::query_scalar(AssertSqlSafe(format!("SELECT count(*) {matches}")))
        .bind(&filter.search)
        .bind(filter.archived)
        .bind(filter.assigned_user_id)
        .bind(&only)
        .bind(&owners)
        .bind(&guard.input)
        .fetch_one(tx.conn())
        .await?;
    let order = match &filter.by {
        Some(by) => crm_schemas::order_by(tx, &own.table, "r", by).await?,
        None => {
            let way = if filter.descending { "DESC" } else { "ASC" };
            format!("{} {way}", filter.sort.sql())
        }
    };
    let records: Vec<Record> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} {matches} ORDER BY {first}{order}, r.id LIMIT $7 OFFSET $8"
    )))
    .bind(&filter.search)
    .bind(filter.archived)
    .bind(filter.assigned_user_id)
    .bind(&only)
    .bind(&owners)
    .bind(&guard.input)
    .bind(filter.limit)
    .bind(filter.offset)
    .fetch_all(tx.conn())
    .await?;
    let ids: Vec<Uuid> = records.iter().map(|record| record.id).collect();
    let definition = own.table.definition(tx).await?;
    let mut values = own.table.read_all(tx, &ids, definition.as_ref()).await?;
    let mut delivered = crm_schemas::delivered(tx, own, &ids).await?;
    let records = records.into_iter().map(|record| {
        let extended = values.remove(&record.id).unwrap_or_default();
        let delivered = delivered.remove(&record.id);
        Extended {
            delivered: delivered.map(|one| Delivered::of(one, &record, &extended)),
            extended,
            record,
        }
    });
    Ok((records.collect(), total))
}

/// The same record, with what its module says of it. Masked values are only told in part,
/// even those that were just typed.
async fn told(
    tx: &mut TenantTx,
    own: &'static Own,
    record: Record,
    extended: Map<String, Value>,
) -> Result<Extended> {
    let definition = own.table.definition(tx).await?;
    let extended = crm_schemas::told(definition.as_ref(), extended);
    let mut delivered = crm_schemas::delivered(tx, own, &[record.id]).await?;
    let delivered = delivered.remove(&record.id);
    Ok(Extended {
        delivered: delivered.map(|one| Delivered::of(one, &record, &extended)),
        record,
        extended,
    })
}

pub async fn create(tx: &mut TenantTx, own: &'static Own, input: Input) -> Result<Extended> {
    create_as(tx, own, Uuid::now_v7(), input).await
}

/// The same with an id that was chosen before.
async fn create_as(
    tx: &mut TenantTx,
    own: &'static Own,
    id: Uuid,
    input: Input,
) -> Result<Extended> {
    let input = input.validated()?;
    check_in_charge(tx, own.table.read, input.assigned_user_id, None).await?;
    let definition = own.table.definition(tx).await?;
    let given = own
        .table
        .given(tx, None, definition.as_ref(), &input.extended, &Map::new())
        .await?;
    let specializations = Specializations::of(tx, &own.table, None, &input.specializations).await?;
    let record = sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO {} (id, name, assigned_user_id) VALUES ($1, $2, $3) RETURNING {COLUMNS}",
        own.table.name
    )))
    .bind(id)
    .bind(input.name)
    .bind(input.assigned_user_id)
    .fetch_one(tx.conn())
    .await?;
    own.table
        .save(tx, id, definition.as_ref(), &given, &Map::new())
        .await?;
    specializations.save(tx, id).await?;
    acts::check_new(tx, own.object.object.name, id).await?;
    tell(tx, own, What::Created, id).await?;
    told(tx, own, record, given.into_now()).await
}

/// Replaces all editable fields, provided nobody changed the record since the
/// client read `version`. Does nothing if they are already as requested.
pub async fn update(
    tx: &mut TenantTx,
    own: &'static Own,
    id: Uuid,
    version: i32,
    input: Input,
    needs: Option<Permission>,
) -> Result<Extended> {
    let input = input.validated()?;
    let before = get(tx, own, id).await?;
    check_open(&before)?;
    if before.version != version {
        return Err(Error::conflict(Reason::RecordChanged));
    }
    check_in_charge(
        tx,
        own.table.read,
        input.assigned_user_id,
        Some(Charged {
            table: own.table.name,
            id,
            in_charge: before.assigned_user_id,
        }),
    )
    .await?;
    let definition = own.table.definition(tx).await?;
    let current = own.table.read(tx, id, definition.as_ref()).await?;
    let given = own
        .table
        .given(tx, Some(id), definition.as_ref(), &input.extended, &current)
        .await?;
    let specializations =
        Specializations::of(tx, &own.table, Some(id), &input.specializations).await?;
    let kept = input.matches(&before) && *given.now() == current;
    specializations.check(tx, needs, !kept || given.waits())?;
    let same = kept && !specializations.change();
    if same && !given.waits() && !specializations.waits() {
        return told(tx, own, before, current).await;
    }
    let wanted = given.all();
    let (had, has) = ((&before, &current), (&input, &wanted));
    let parts = specializations.changed();
    acts::check_fields(tx, own.object.object.name, id, had, has, &parts).await?;
    if same {
        // All that changes waits: the record stays as it is.
        own.table
            .save(tx, id, definition.as_ref(), &given, &current)
            .await?;
        specializations.save(tx, id).await?;
        return told(tx, own, before, current).await;
    }
    let (name, owner) = (input.name, input.assigned_user_id);
    let record = write(tx, own, (id, version), &name, owner).await?;
    own.table
        .save(tx, id, definition.as_ref(), &given, &current)
        .await?;
    specializations.save(tx, id).await?;
    tell(tx, own, What::Updated, id).await?;
    told(tx, own, record, given.into_now()).await
}

/// Adds a record, or changes some fields of one: see [`crm_kernel::records`].
pub async fn write_values(
    tx: &mut TenantTx,
    own: &'static Own,
    id: Option<Uuid>,
    values: &Values,
) -> Result<Uuid> {
    let Some(id) = id else {
        let id = Uuid::now_v7();
        add_values(tx, own, id, values).await?;
        return Ok(id);
    };
    change_values(tx, own, id, values).await?;
    Ok(id)
}

/// Adds a record with this id, made by [`Uuid::now_v7`].
pub async fn add_values(
    tx: &mut TenantTx,
    own: &'static Own,
    id: Uuid,
    values: &Values,
) -> Result<()> {
    create_as(tx, own, id, records::input(values)?).await?;
    Ok(())
}

/// Changes these fields of a record. Nothing is said if they already have these values.
pub async fn change_values(
    tx: &mut TenantTx,
    own: &'static Own,
    id: Uuid,
    values: &Values,
) -> Result<()> {
    let record = get(tx, own, id).await?;
    let definition = own.table.definition(tx).await?;
    let current = Input {
        name: record.name,
        assigned_user_id: record.assigned_user_id,
        extended: own.table.read(tx, id, definition.as_ref()).await?,
        specializations: crm_schemas::specializations_given(tx, &own.table, id, values).await?,
    };
    let input = records::input_over(&current, values)?;
    update(tx, own, id, record.version, input, None).await?;
    Ok(())
}

/// Gives back to a record the name and the values that its module has for it.
/// Nothing is asked of them: they were checked when they were typed. Whoever is
/// in charge of it stays so.
pub async fn take_back(
    tx: &mut TenantTx,
    own: &'static Own,
    id: Uuid,
    version: i32,
) -> Result<Extended> {
    let before = get(tx, own, id).await?;
    check_open(&before)?;
    let definition = own.table.definition(tx).await?;
    let mut delivered = crm_schemas::delivered(tx, own, &[id]).await?;
    let delivered = delivered.remove(&id).ok_or(Error::NotFound)?;
    if before.version != version {
        return Err(Error::conflict(Reason::RecordChanged));
    }
    let current = own.table.read(tx, id, definition.as_ref()).await?;
    if !Delivered::of(delivered.clone(), &before, &current).changed {
        return told(tx, own, before, current).await;
    }
    // It has nothing to say of the masked ones, which stay.
    let current = delivered.open(current);
    let owner = before.assigned_user_id;
    let (had, has) = (
        json!({ "name": before.name }),
        json!({ "name": delivered.name }),
    );
    let parts: Vec<_> = delivered.changed_tables.iter().cloned().collect();
    let (had, has) = ((&had, &current), (&has, &delivered.extended));
    acts::check_fields(tx, own.object.object.name, id, had, has, &parts).await?;
    let record = write(tx, own, (id, version), &delivered.name, owner).await?;
    let given = (own.table)
        .sorted(
            tx,
            Some(id),
            definition.as_ref(),
            delivered.extended,
            &current,
        )
        .await?;
    own.table
        .save(tx, id, definition.as_ref(), &given, &current)
        .await?;
    crm_schemas::take_back_rows(tx, own, id).await?;
    tell(tx, own, What::Updated, id).await?;
    let extended = own.table.read(tx, id, definition.as_ref()).await?;
    told(tx, own, record, extended).await
}

/// Changes what a record has of its own.
async fn write(
    tx: &mut TenantTx,
    own: &'static Own,
    (id, version): (Uuid, i32),
    name: &str,
    owner: Option<Uuid>,
) -> Result<Record> {
    // The version is checked again: someone else may have saved meanwhile.
    let changed = sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE {} SET name = $3, assigned_user_id = $4,
             version = version + 1, updated_at = now()
         WHERE id = $1 AND version = $2 RETURNING {COLUMNS}",
        own.table.name
    )))
    .bind(id)
    .bind(version)
    .bind(name)
    .bind(owner)
    .fetch_optional(tx.conn())
    .await?;
    changed.ok_or_else(|| Error::conflict(Reason::RecordChanged))
}

/// Archives or restores a record. Does nothing if already in that state.
pub async fn set_archived(
    tx: &mut TenantTx,
    own: &'static Own,
    id: Uuid,
    archived: bool,
) -> Result<Record> {
    let before = get(tx, own, id).await?;
    if before.archived_at.is_some() == archived {
        return Ok(before);
    }
    check_open(&before)?;
    acts::check_archiving(tx, own.object.object.name, id, archived).await?;
    let owners = owners(tx, own);
    let changed = sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE {}
         SET archived_at = CASE WHEN $2 THEN now() END, version = version + 1, updated_at = now()
         WHERE id = $1 AND (archived_at IS NOT NULL) <> $2 AND {}
         RETURNING {COLUMNS}",
        own.table.name,
        seen(own.table.name, IN_CHARGE.key, "", 3)
    )))
    .bind(id)
    .bind(archived)
    .bind(owners)
    .fetch_optional(tx.conn())
    .await?;
    let Some(record) = changed else {
        return get(tx, own, id).await;
    };
    let what = if archived {
        What::Archived
    } else {
        What::Restored
    };
    tell(tx, own, what, id).await?;
    crm_schemas::refuse_duplicates(tx, own.table.name, None, id).await?;
    Ok(record)
}

pub async fn get_extended(tx: &mut TenantTx, own: &'static Own, id: Uuid) -> Result<Extended> {
    let record = get(tx, own, id).await?;
    let definition = own.table.definition(tx).await?;
    let extended = own.table.read(tx, id, definition.as_ref()).await?;
    told(tx, own, record, extended).await
}

/// The whole record as it was at a past time, for those who see it now.
pub async fn get_at(
    tx: &mut TenantTx,
    own: &'static Own,
    id: Uuid,
    at: DateTime<Utc>,
) -> Result<Extended> {
    get(tx, own, id).await?;
    let record = history::row_at(tx, own.table.name, id, at).await?;
    let record = record.ok_or(Error::NotFound)?;
    let extended = own.table.read_at(tx, id, at).await?;
    // What the module says is about the record of today.
    Ok(Extended {
        record,
        extended,
        delivered: None,
    })
}

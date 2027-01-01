//! Records that a member is in charge of, whatever the module. The kernel finds
//! them, and gives them to someone else when their member leaves.

use serde::Serialize;
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::auth::is_active_member;
use crate::culture::{Labels, Names};
use crate::events::{self, Column, EventType};
use crate::{Error, Permission, Reason, Result, TenantTx, own};

/// The column that every object has for the person in charge.
pub const IN_CHARGE: Column = Column {
    key: "assigned_user_id",
    names: Names::new(
        "Responsable",
        "Owner",
        "Responsable",
        "Verantwortlich",
        "Responsabile",
    ),
};

/// The condition for the rows of a table of records to be seen by whoever asks. The
/// parameter with this number is [`TenantTx::owners_seen`]: those of these people, and
/// those with a field that names whoever asks, if it opens its records. `row` is the name
/// of the row, or nothing.
pub fn seen(table: &str, column: &str, row: &str, parameter: usize) -> String {
    let dot = if row.is_empty() { "" } else { "." };
    format!(
        "(${parameter}::uuid[] IS NULL OR {row}{dot}\"{column}\" = ANY (${parameter})
          OR {row}{dot}id IN (SELECT {table}_open()))"
    )
}

/// A record before it is saved.
pub struct Charged<'a> {
    /// Full name of its table.
    pub table: &'a str,
    pub id: Uuid,
    pub in_charge: Option<Uuid>,
}

/// Only an active member can be put in charge. Someone who left stays in charge
/// of their records until these are given to someone else.
///
/// Whoever saves a record must still see it afterwards. `read` is the permission
/// to see records of this type, and `before` is missing for a new one.
pub async fn check_in_charge(
    tx: &mut TenantTx,
    read: Permission,
    user_id: Option<Uuid>,
    before: Option<Charged<'_>>,
) -> Result<()> {
    if before.as_ref().is_some_and(|one| one.in_charge == user_id) {
        return Ok(());
    }
    if let Some(id) = user_id
        && !is_active_member(tx, id).await?
    {
        return Err(Error::invalid(Reason::UnknownMember).on(IN_CHARGE.key));
    }
    match tx.owners_seen(read) {
        Some(seen) if user_id.is_none_or(|id| !seen.contains(&id)) => {
            let open = match before {
                Some(before) => is_open(tx, before.table, before.id).await?,
                None => false,
            };
            match open {
                true => Ok(()),
                false => Err(Error::invalid(Reason::OwnerOutOfSight).on(IN_CHARGE.key)),
            }
        }
        _ => Ok(()),
    }
}

/// Whether a field of this record names whoever asks, and opens it to them.
async fn is_open(tx: &mut TenantTx, table: &str, id: Uuid) -> Result<bool> {
    // These names come from the code of the modules, or were checked: see `OwnObject`.
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT $1 IN (SELECT {table}_open())"
    )))
    .bind(id)
    .fetch_one(tx.conn())
    .await?)
}

/// Tells that each record of a table has someone in charge. The table must have
/// the columns `id`, `version` and `updated_at`.
#[derive(Debug)]
pub struct Assignment {
    /// Name of the type of these records, e.g. `account`.
    pub object: &'static str,
    /// Full name of their table.
    pub table: &'static str,
    /// Holds the id of the person, or NULL.
    pub column: &'static str,
    /// Recorded for each one that changes hands.
    pub changed: EventType,
    /// Lets see them. Roles can limit it to those of a team, or of the person:
    /// see [`TenantTx::owners_seen`].
    pub read: Permission,
    /// Lets change them, and what is linked to them.
    pub write: Permission,
}

/// Those of the modules, then those of the objects that the tenant made.
pub(crate) async fn all(
    tx: &mut TenantTx,
    known: &[&'static Assignment],
) -> Result<Vec<&'static Assignment>> {
    let own = own::all(tx).await?.into_iter().map(|own| &own.assignment);
    Ok(known.iter().copied().chain(own).collect())
}

/// Who a field can name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    Member,
    Team,
}

/// A field of the records that names members, or teams.
#[derive(Clone, Debug)]
pub struct Naming {
    pub field: Uuid,
    pub labels: Labels,
    pub names: Named,
    /// Nobody sees it any more. Whoever leaves goes away from there too.
    pub archived: bool,
    /// Type of the records that have it, and their full table.
    pub object: &'static str,
    pub records: &'static str,
    /// The table that has the field: `records`, or one whose rows belong to them by this
    /// column.
    pub table: String,
    pub owner: Option<&'static str>,
    pub place: NamingPlace,
    /// Recorded for each record that changes.
    pub changed: EventType,
}

#[derive(Clone, Debug)]
pub enum NamingPlace {
    /// A column of the table.
    Column(String),
    /// This table, with a row for each one: `parent_id`, `position` and `value`.
    Rows(String),
}

impl Naming {
    /// The records that have it, by the rows that hold this condition on `value`.
    fn records_where(&self, condition: &str) -> String {
        let id = self.owner.unwrap_or("id");
        let table = &self.table;
        match &self.place {
            NamingPlace::Column(column) => {
                let condition = condition.replace("value", &format!("t.\"{column}\""));
                format!("SELECT t.\"{id}\" FROM {table} t WHERE {condition}")
            }
            NamingPlace::Rows(values) => {
                let condition = condition.replace("value", "v.value");
                format!(
                    "SELECT t.\"{id}\" FROM {values} v JOIN {table} t ON t.id = v.parent_id
                     WHERE {condition}"
                )
            }
        }
    }

    async fn count(&self, tx: &mut TenantTx, who: Uuid) -> Result<i64> {
        let found = self.records_where("value = $1");
        Ok(sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT count(DISTINCT id) FROM ({found}) r (id)"
        )))
        .bind(who)
        .fetch_one(tx.conn())
        .await?)
    }

    /// Puts someone else wherever this one is, or nobody. Never twice the same.
    async fn give(&self, tx: &mut TenantTx, from: Uuid, to: Option<Uuid>) -> Result<()> {
        let records = self.records;
        // Before any row, so as not to wait for someone who waits for them.
        sqlx::query(AssertSqlSafe(format!(
            "LOCK TABLE {records} IN SHARE ROW EXCLUSIVE MODE"
        )))
        .execute(tx.conn())
        .await?;
        let found = self.records_where("value = $1");
        let ids: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
            "UPDATE {records} SET version = version + 1, updated_at = now()
             WHERE id IN ({found}) RETURNING id"
        )))
        .bind(from)
        .fetch_all(tx.conn())
        .await?;
        if ids.is_empty() {
            return Ok(());
        }
        let steps = match &self.place {
            NamingPlace::Column(column) => vec![format!(
                "UPDATE {} SET \"{column}\" = $2 WHERE \"{column}\" = $1",
                self.table
            )],
            NamingPlace::Rows(values) => vec![
                format!(
                    "DELETE FROM {values} v WHERE value = $1 AND ($2::uuid IS NULL OR EXISTS
                         (SELECT FROM {values} o WHERE o.parent_id = v.parent_id AND o.value = $2))"
                ),
                format!("UPDATE {values} SET value = $2 WHERE value = $1"),
            ],
        };
        for step in steps {
            sqlx::query(AssertSqlSafe(step))
                .bind(from)
                .bind(to)
                .execute(tx.conn())
                .await?;
        }
        events::record_all(tx, self.changed, &ids).await
    }
}

/// Every field that names members, or teams, whatever the module.
async fn naming(tx: &mut TenantTx, names: Named) -> Result<Vec<Naming>> {
    let settings = tx.settings();
    let mut all = Vec::new();
    for module in settings.modules() {
        all.extend(module.naming(tx).await?);
    }
    all.retain(|one| one.names == names);
    Ok(all)
}

/// How many records of a type someone is in charge of, or how many have a field that names
/// them.
#[derive(Serialize, TS)]
#[ts(export)]
pub(crate) struct Assigned {
    object: &'static str,
    #[ts(type = "number")]
    count: i64,
    /// That of the person in charge if missing.
    field: Option<AssignedField>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct AssignedField {
    id: Uuid,
    labels: Labels,
}

/// The records with a field that names this one. Archived ones count, as for the person
/// in charge. Fields without any are left out.
pub(crate) async fn count_named(
    tx: &mut TenantTx,
    names: Named,
    who: Uuid,
) -> Result<Vec<Assigned>> {
    let mut all = Vec::new();
    for one in naming(tx, names).await? {
        let count = match one.archived {
            true => 0,
            false => one.count(tx, who).await?,
        };
        if count > 0 {
            all.push(Assigned {
                object: one.object,
                count,
                field: Some(AssignedField {
                    id: one.field,
                    labels: one.labels,
                }),
            });
        }
    }
    Ok(all)
}

/// Puts someone else, or another team, in the fields that name this one. `to` tells who
/// for each field: nobody if it says nothing.
pub(crate) async fn give_named(
    tx: &mut TenantTx,
    names: Named,
    from: Uuid,
    to: impl Fn(Uuid) -> Option<Uuid>,
) -> Result<()> {
    for one in naming(tx, names).await? {
        one.give(tx, from, to(one.field)).await?;
    }
    Ok(())
}

/// Archived records count: they can be restored. Types without any are left out.
pub(crate) async fn count(
    tx: &mut TenantTx,
    assignments: &[&'static Assignment],
    user_id: Uuid,
) -> Result<Vec<Assigned>> {
    let mut assigned = Vec::new();
    for Assignment {
        object,
        table,
        column,
        ..
    } in assignments
    {
        // These names come from the code of the modules, or were checked: see
        // `OwnObject`.
        let count: i64 = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT count(*) FROM {table} WHERE {column} = $1"
        )))
        .bind(user_id)
        .fetch_one(tx.conn())
        .await?;
        if count > 0 {
            assigned.push(Assigned {
                object,
                count,
                field: None,
            });
        }
    }
    Ok(assigned)
}

/// Gives all of them to someone else, or to nobody.
pub(crate) async fn hand_over(
    tx: &mut TenantTx,
    assignments: &[&'static Assignment],
    from: Uuid,
    to: Option<Uuid>,
) -> Result<()> {
    for Assignment {
        table,
        column,
        changed,
        ..
    } in assignments
    {
        // Before any row, so as not to wait for someone who waits for them.
        sqlx::query(AssertSqlSafe(format!(
            "LOCK TABLE {table} IN SHARE ROW EXCLUSIVE MODE"
        )))
        .execute(tx.conn())
        .await?;
        let records: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
            "UPDATE {table} SET {column} = $2, version = version + 1, updated_at = now()
             WHERE {column} = $1 RETURNING id"
        )))
        .bind(from)
        .bind(to)
        .fetch_all(tx.conn())
        .await?;
        events::record_all(tx, *changed, &records).await?;
    }
    Ok(())
}

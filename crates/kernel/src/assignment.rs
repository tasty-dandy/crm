//! Records that a member is in charge of, whatever the module. The kernel finds
//! them, and gives them to someone else when their member leaves.

use serde::Serialize;
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::auth::is_active_member;
use crate::culture::Names;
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

/// Only an active member can be put in charge. Someone who left stays in charge
/// of their records until these are given to someone else.
///
/// Whoever saves a record must still see it afterwards. `read` is the permission
/// to see records of this type.
pub async fn check_in_charge(
    tx: &mut TenantTx,
    read: Permission,
    user_id: Option<Uuid>,
    current: Option<Uuid>,
) -> Result<()> {
    if let Some(id) = user_id
        && user_id != current
        && !is_active_member(tx, id).await?
    {
        return Err(Error::invalid(Reason::UnknownMember).on(IN_CHARGE.key));
    }
    match tx.owners_seen(read) {
        Some(seen) if user_id.is_none_or(|id| !seen.contains(&id)) => {
            Err(Error::invalid(Reason::OwnerOutOfSight).on(IN_CHARGE.key))
        }
        _ => Ok(()),
    }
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

/// How many records of a type someone is in charge of.
#[derive(Serialize, TS)]
#[ts(export)]
pub(crate) struct Assigned {
    object: &'static str,
    #[ts(type = "number")]
    count: i64,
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
            assigned.push(Assigned { object, count });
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

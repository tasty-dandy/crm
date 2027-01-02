//! What the specializations with rights of their own have, for whoever may not see them: it
//! is told nowhere, nor that it is there. See [`crm_kernel::OwnPart::rights`].

use crm_kernel::{Result, TenantTx};
use sqlx::types::Json;
use uuid::Uuid;

use crate::WRITE;
use crate::linked::{self, Linked};

/// Names of those that whoever asks may not see. Those that are gone too: the history still
/// has their values.
pub async fn targets(tx: &mut TenantTx) -> Result<Vec<String>> {
    let mut all = apart(tx).await?;
    all.retain(|name| !tx.allows_named(&linked::rights_of(name).0));
    Ok(all)
}

/// Names of all those that have rights of their own.
async fn apart(tx: &mut TenantTx) -> Result<Vec<String>> {
    let all: Vec<Json<Linked>> = sqlx::query_scalar(
        "SELECT data FROM (
             SELECT DISTINCT ON (row_id) data FROM schemas.linked_tables_history
             ORDER BY row_id, tracking_id DESC) last
         WHERE (data ->> 'own_rights')::boolean",
    )
    .fetch_all(tx.conn())
    .await?;
    let all = all.into_iter().filter_map(|Json(one)| one.table());
    Ok(all.collect())
}

/// The tables that do not follow the rights of their record, with those of their fields, and
/// the permission that lets see each one.
pub async fn rights_apart(tx: &mut TenantTx) -> Result<Vec<(String, String)>> {
    let mut all = Vec::new();
    for name in apart(tx).await? {
        let (read, _) = linked::rights_of(&name);
        let inner = inner(tx, std::slice::from_ref(&name)).await?;
        all.extend(inner.into_iter().map(|inner| (inner, read.clone())));
        all.push((name, read));
    }
    Ok(all)
}

/// A field with several values has a table with the name of its column.
async fn inner(tx: &mut TenantTx, targets: &[String]) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT split_part(s.target, '.', 1) || '.' || (f.data ->> 'column_name')
         FROM schemas.fields_history f JOIN schemas.schemas s
             ON s.id = (f.data ->> 'schema_id')::uuid
         WHERE s.target = ANY ($1) AND f.data ->> 'column_name' IS NOT NULL",
    )
    .bind(targets)
    .fetch_all(tx.conn())
    .await?)
}

/// Those that whoever asks may not know of: to change the modules, one has to know what is in
/// them, if not what the records have there.
pub async fn unknown(tx: &mut TenantTx) -> Result<Vec<String>> {
    match tx.allows(WRITE) {
        true => Ok(Vec::new()),
        false => targets(tx).await,
    }
}

/// Full names of the tables where their values are, and of those that the history knows.
pub async fn tables(tx: &mut TenantTx) -> Result<Vec<String>> {
    let mut found = targets(tx).await?;
    if found.is_empty() {
        return Ok(found);
    }
    let inner = inner(tx, &found).await?;
    found.extend(inner);
    Ok(found)
}

/// The changes that wait or waited there for a record, and who had a masked value shown.
pub async fn followers(tx: &mut TenantTx, record: Uuid) -> Result<Vec<Uuid>> {
    let unseen = targets(tx).await?;
    if unseen.is_empty() {
        return Ok(Vec::new());
    }
    Ok(sqlx::query_scalar(
        "SELECT id FROM schemas.change_requests WHERE record_id = $1 AND target = ANY ($2)
         UNION ALL
         SELECT v.id FROM schemas.shown_values v
         WHERE v.record_id = $1 AND EXISTS (
             SELECT FROM schemas.fields_history f JOIN schemas.schemas s
                 ON s.id = (f.data ->> 'schema_id')::uuid
             WHERE f.row_id = v.field_id AND s.target = ANY ($2))",
    )
    .bind(record)
    .bind(&unseen)
    .fetch_all(tx.conn())
    .await?)
}

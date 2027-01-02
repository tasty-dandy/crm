//! The last records that each person opened, on whatever computer. They are for them alone:
//! nobody else is told, and nothing else comes of it.

use chrono::{DateTime, Utc};
use crm_kernel::merging::{Merge, Moved};
use crm_kernel::{Error, Result, TenantTx, views};
use crm_schemas::{AskedRecords, records_seen};
use crm_views::Words;
use serde::Serialize;
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

/// How many are told.
const TOLD: usize = 10;
/// How many are kept: some of them may be archived since then, or out of sight.
const KEPT: i64 = 50;

/// A record that someone opened.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct OpenedRecord {
    pub object: String,
    /// Name of its type.
    pub of_type: String,
    pub id: Uuid,
    pub name: String,
    pub opened_at: DateTime<Utc>,
}

/// Those of whoever asks that they still see, the last one first.
pub async fn last(tx: &mut TenantTx, words: &Words) -> Result<Vec<OpenedRecord>> {
    let opened: Vec<(String, Uuid, DateTime<Utc>)> = sqlx::query_as(
        "SELECT object, record_id, opened_at FROM search.opened WHERE user_id = $1
         ORDER BY opened_at DESC, record_id",
    )
    .bind(tx.context().user_id())
    .fetch_all(tx.conn())
    .await?;
    let records = tx.records().await?;
    let mut all = Vec::new();
    for record in records.iter() {
        let object = record.object.name;
        let of_it = opened.iter().filter(|(of, ..)| of == object);
        let ids: Vec<Uuid> = of_it.map(|(_, id, _)| *id).collect();
        if ids.is_empty() {
            continue;
        }
        let seen = records_seen(tx, record, AskedRecords::Ids(&ids)).await?;
        for one in seen.into_iter().filter(|one| !one.archived) {
            let when = opened.iter().find(|(_, id, _)| *id == one.id);
            all.extend(when.map(|(_, id, opened_at)| OpenedRecord {
                object: object.to_owned(),
                of_type: record.object.names.get(words.language).to_owned(),
                id: *id,
                name: one.name,
                opened_at: *opened_at,
            }));
        }
    }
    all.sort_by_key(|one| std::cmp::Reverse(one.opened_at));
    all.truncate(TOLD);
    Ok(all)
}

/// Whoever asks opens this record. Not found if they do not see it.
pub async fn note(tx: &mut TenantTx, object: &str, id: Uuid) -> Result<()> {
    let record = views::record(tx, object).await?;
    let seen = records_seen(tx, &record, AskedRecords::Ids(&[id])).await?;
    if seen.is_empty() {
        return Err(Error::NotFound);
    }
    let person = tx.context().user_id();
    sqlx::query(
        "INSERT INTO search.opened (user_id, object, record_id) VALUES ($1, $2, $3)
         ON CONFLICT (user_id, record_id) DO UPDATE SET opened_at = now()",
    )
    .bind(person)
    .bind(object)
    .bind(id)
    .execute(tx.conn())
    .await?;
    sqlx::query(AssertSqlSafe(format!(
        "DELETE FROM search.opened WHERE user_id = $1 AND record_id IN (
             SELECT record_id FROM search.opened WHERE user_id = $1
             ORDER BY opened_at DESC OFFSET {KEPT})"
    )))
    .bind(person)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Those who opened the other record find the one that is kept.
pub async fn merge(tx: &mut TenantTx, merge: &Merge<'_>) -> Result<Vec<Moved>> {
    sqlx::query(
        "WITH gone AS (DELETE FROM search.opened WHERE record_id = $2
                       RETURNING user_id, object, opened_at)
         INSERT INTO search.opened AS o (user_id, object, record_id, opened_at)
         SELECT user_id, object, $1, opened_at FROM gone
         ON CONFLICT (user_id, record_id) DO UPDATE
             SET opened_at = GREATEST(o.opened_at, excluded.opened_at)",
    )
    .bind(merge.kept)
    .bind(merge.other)
    .execute(tx.conn())
    .await?;
    Ok(Vec::new())
}

/// Nothing stays of what was opened by those who no longer have access.
pub async fn leave(tx: &mut TenantTx) -> Result<()> {
    sqlx::query(
        "DELETE FROM search.opened o USING kernel.members m
         WHERE m.user_id = o.user_id AND NOT m.active",
    )
    .execute(tx.conn())
    .await?;
    Ok(())
}

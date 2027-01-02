//! Two contacts are merged, or two accounts: what was linked to one is linked to the one that
//! stays. An e-mail, a phone or an account that both contacts have is there once.

use crm_kernel::merging::{Holding, Merge, Moved};
use crm_kernel::{Result, TenantTx};
use crm_schemas::{Heirs, SameRows};
use uuid::Uuid;

use crate::anonymising::CONTACT;
use crate::{EMAIL_TABLE, LINKS, PHONE_TABLE, TABLE};

const OWNER: &str = "contact_id";

pub const HOLDINGS: &[Holding] = &[
    Holding::follows(EMAIL_TABLE.name, OWNER),
    Holding::follows(PHONE_TABLE.name, OWNER),
    Holding::follows(LINKS.name, OWNER),
    Holding::follows(LINKS.name, "account_id"),
    Holding::stays("contacts.activity", OWNER, "a merge counts as an activity"),
    Holding::stays(
        "contacts.announced",
        OWNER,
        "nobody who was merged goes alone",
    ),
];

pub async fn merge(tx: &mut TenantTx, merge: &Merge<'_>) -> Result<Vec<Moved>> {
    match merge.object() {
        CONTACT => {
            let mut all = Vec::new();
            for (table, known_by) in [
                (&EMAIL_TABLE, "value"),
                (&PHONE_TABLE, "value"),
                (&LINKS, "account_id"),
            ] {
                let same = SameRows::On(known_by);
                all.push(crm_schemas::move_rows(tx, merge, table, same, &[]).await?);
            }
            Ok(all)
        }
        "account" => Ok(vec![accounts(tx, merge).await?]),
        _ => Ok(Vec::new()),
    }
}

/// Nothing of someone who was anonymised changes: they stay linked to the other account.
async fn accounts(tx: &mut TenantTx, merge: &Merge<'_>) -> Result<Moved> {
    let both: Vec<(Uuid, Uuid, Uuid)> = sqlx::query_as(
        "SELECT o.contact_id, o.id, k.id FROM contacts.links o
             JOIN contacts.links k ON k.contact_id = o.contact_id AND k.account_id = $1
             JOIN contacts.contacts c ON c.id = o.contact_id AND c.anonymised_at IS NULL
         WHERE o.account_id = $2 ORDER BY o.contact_id",
    )
    .bind(merge.kept)
    .bind(merge.other)
    .fetch_all(tx.conn())
    .await?;
    for (contact, gone, stays) in &both {
        crm_schemas::hold_rows(tx, *contact).await?;
        crm_schemas::hand_ticks_over(tx, &LINKS, (*gone, *stays)).await?;
        let rows = (*contact, &[*gone][..]);
        let leaving = crm_schemas::leaving(tx, &LINKS, rows, &Heirs::Oldest).await?;
        sqlx::query("DELETE FROM contacts.links WHERE id = $1")
            .bind(gone)
            .execute(tx.conn())
            .await?;
        leaving.gone(tx).await?;
    }
    let moved = sqlx::query(
        "UPDATE contacts.links l SET account_id = $1 FROM contacts.contacts c
         WHERE c.id = l.contact_id AND c.anonymised_at IS NULL AND l.account_id = $2",
    )
    .bind(merge.kept)
    .bind(merge.other)
    .execute(tx.conn())
    .await?;
    let total: i64 =
        sqlx::query_scalar("SELECT count(*) FROM contacts.links WHERE account_id = $1")
            .bind(merge.kept)
            .fetch_one(tx.conn())
            .await?;
    Ok(Moved {
        same: i64::try_from(both.len()).unwrap_or(i64::MAX),
        total: Some(total),
        ..Moved::new(
            TABLE.names,
            i64::try_from(moved.rows_affected()).unwrap_or(i64::MAX),
        )
    })
}

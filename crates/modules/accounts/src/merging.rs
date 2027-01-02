//! Two accounts are merged: the addresses of both are those of the one that stays, and so are
//! the accounts under them. One that is under the other, however far, is not merged with it.

use crm_kernel::culture::Names;
use crm_kernel::merging::{Holding, Merge, Moved};
use crm_kernel::{Error, Result, TenantTx};
use crm_schemas::SameRows;

use crate::{ADDRESSES, Reason, TABLE, store};

const PARENT: &str = "parent_id";

pub const HOLDINGS: &[Holding] = &[
    Holding::follows(TABLE.name, PARENT),
    Holding::follows(ADDRESSES.name, "account_id"),
];

const UNDER: Names = Names::new(
    "Comptes rattachés",
    "Accounts under it",
    "Cuentas dependientes",
    "Untergeordnete Firmen",
    "Aziende dipendenti",
);

pub async fn merge(tx: &mut TenantTx, merge: &Merge<'_>) -> Result<Vec<Moved>> {
    let (kept, other) = (merge.kept, merge.other);
    for (one, above) in [(kept, other), (other, kept)] {
        if store::with_those_above(tx, one).await?.contains(&above) {
            return Err(Error::conflict(Reason::MergedWithItsGroup));
        }
    }
    // The same one may have been checked on one side only.
    let same = SameRows::Without(&[
        "is_verified",
        "latitude",
        "longitude",
        "is_position_outdated",
    ]);
    let addresses = crm_schemas::move_rows(tx, merge, &ADDRESSES, same, &["is_primary"]).await?;
    let under = sqlx::query(
        "UPDATE accounts.accounts
         SET parent_id = $1, version = version + 1, updated_at = now() WHERE parent_id = $2",
    )
    .bind(kept)
    .bind(other)
    .execute(tx.conn())
    .await?;
    let under = i64::try_from(under.rows_affected()).unwrap_or(i64::MAX);
    Ok(vec![addresses, Moved::new(UNDER, under)])
}

//! What can be done with the record of an object that a module brought with it: see
//! [`crm_kernel::deeds`].

use crm_kernel::culture::Names;
use crm_kernel::deeds::{Asks, Deed, Done, Place};
use crm_kernel::{Result, TenantTx};

use crate::store;

const TAKE_BACK: &str = "take_back";
const TAKES_BACK: Names = Names::new(
    "Reprendre la version du module",
    "Go back to the module's version",
    "Recuperar la versión del módulo",
    "Version des Moduls übernehmen",
    "Riprendi la versione del modulo",
);

pub async fn at(tx: &mut TenantTx, place: &Place) -> Result<Vec<Deed>> {
    let Some(id) = place.open() else {
        return Ok(Vec::new());
    };
    let Some(own) = store::named(tx, place.object()).await? else {
        return Ok(Vec::new());
    };
    let record = store::get_extended(tx, own, id).await?;
    let changed = record.delivered.is_some_and(|delivered| delivered.changed);
    let [_, write, _] = own.object.permissions;
    let deed = changed.then(|| place.deed(tx, TAKE_BACK, TAKES_BACK, write));
    Ok(deed.into_iter().collect())
}

/// What people changed is lost: it has to be what was told.
pub fn asks(place: &Place, key: &str) -> Option<Asks> {
    (key == TAKE_BACK).then(|| Asks {
        version: place.on.map(|one| one.version.to_string()),
        ..Asks::default()
    })
}

pub async fn act(tx: &mut TenantTx, place: &Place, key: &str) -> Result<Option<Done>> {
    let Some(one) = place.on.filter(|_| key == TAKE_BACK) else {
        return Ok(None);
    };
    let Some(own) = store::named(tx, place.object()).await? else {
        return Ok(None);
    };
    store::take_back(tx, own, one.id, one.version).await?;
    Ok(Some(Done {
        object: place.object().to_owned(),
        id: one.id,
    }))
}

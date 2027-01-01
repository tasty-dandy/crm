//! What can be done with an account, besides what can be done with any record: see
//! [`crm_kernel::deeds`].

use crm_kernel::culture::Names;
use crm_kernel::deeds::{Deed, Done, Place};
use crm_kernel::records::{self, Values};
use crm_kernel::{Result, TenantTx};
use serde_json::json;

use crate::model::Status;
use crate::{WRITE, store};

pub const MAKE_CUSTOMER: &str = "make_customer";

const CUSTOMER: Names = Names::new(
    "Passer en client",
    "Mark as customer",
    "Convertir en cliente",
    "Zum Kunden machen",
    "Rendi cliente",
);
const CUSTOMER_AGAIN: Names = Names::new(
    "Repasser en client",
    "Mark as customer again",
    "Volver a convertir en cliente",
    "Wieder zum Kunden machen",
    "Rendi di nuovo cliente",
);

pub async fn at(tx: &mut TenantTx, place: &Place) -> Result<Vec<Deed>> {
    let Some(id) = place.open().filter(|_| place.object() == "account") else {
        return Ok(Vec::new());
    };
    let names = match store::get(tx, id).await?.status {
        Status::Prospect => CUSTOMER,
        Status::Inactive => CUSTOMER_AGAIN,
        Status::Customer => return Ok(Vec::new()),
    };
    Ok(vec![place.deed(tx, MAKE_CUSTOMER, names, WRITE)])
}

pub async fn act(tx: &mut TenantTx, place: &Place, key: &str) -> Result<Option<Done>> {
    let Some(id) = place.open().filter(|_| key == MAKE_CUSTOMER) else {
        return Ok(None);
    };
    let customer = Values::from_iter([("status".to_owned(), json!(Status::Customer))]);
    records::change(tx, place.object(), id, &customer).await?;
    Ok(Some(Done {
        object: place.object().to_owned(),
        id,
    }))
}

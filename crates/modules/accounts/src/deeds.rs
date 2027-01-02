//! What can be done with an account, besides what can be done with any record: see
//! [`crm_kernel::deeds`].

use crm_kernel::auth::identity;
use crm_kernel::culture::Names;
use crm_kernel::deeds::{Asks, Deed, Done, Place};
use crm_kernel::records::{self, Values};
use crm_kernel::{Result, TenantTx};
use crm_schemas::{Doing, Heirs, Line, Rows, line_of, row_input};
use serde_json::json;
use uuid::Uuid;

use crate::model::{Address, Status};
use crate::{ADDRESS_TYPES, ADDRESSES, WRITE, store};

const MAKE_CUSTOMER: &str = "make_customer";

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

const ADDRESS: &str = "address";
const ADDS_ADDRESS: Names = Names::new(
    "Ajouter une adresse",
    "Add an address",
    "Añadir una dirección",
    "Adresse hinzufügen",
    "Aggiungi un indirizzo",
);
const EDITS_ADDRESS: Names = Names::new(
    "Modifier l'adresse",
    "Edit the address",
    "Modificar la dirección",
    "Adresse bearbeiten",
    "Modifica l'indirizzo",
);
const REMOVES_ADDRESS: Names = Names::new(
    "Retirer l'adresse",
    "Remove the address",
    "Quitar la dirección",
    "Adresse entfernen",
    "Rimuovi l'indirizzo",
);

/// The account of this page, if it can be changed.
fn account(place: &Place) -> Option<Uuid> {
    place.open().filter(|_| place.object() == "account")
}

pub async fn at(tx: &mut TenantTx, place: &Place) -> Result<Vec<Deed>> {
    let Some(id) = account(place) else {
        return Ok(Vec::new());
    };
    let names = match store::get(tx, id).await?.status {
        Status::Prospect => Some(CUSTOMER),
        Status::Inactive => Some(CUSTOMER_AGAIN),
        Status::Customer => None,
    };
    let customer = names.map(|names| place.deed(tx, MAKE_CUSTOMER, names, WRITE));
    let any = !store::addresses(tx, id).await?.is_empty();
    let addresses = Rows {
        name: ADDRESS.to_owned(),
        adds: ADDS_ADDRESS.into(),
        edits: EDITS_ADDRESS.into(),
        removes: REMOVES_ADDRESS.into(),
        needs: WRITE,
        edit: crm_schemas::edit_needs(tx, ADDRESSES.target, WRITE).await?,
    };
    let addresses = addresses.deeds(tx, place, any);
    Ok(customer.into_iter().chain(addresses).collect())
}

pub async fn asks(
    tx: &mut TenantTx,
    place: &Place,
    key: &str,
    given: &Values,
) -> Result<Option<Asks>> {
    let Some(id) = account(place) else {
        return Ok(None);
    };
    if key == MAKE_CUSTOMER {
        return Ok(Some(Asks::default()));
    }
    let Some(doing) = Doing::of(key, ADDRESS) else {
        return Ok(None);
    };
    let mut lines = Vec::new();
    for one in store::addresses(tx, id).await? {
        let Address { line1, city, .. } = &one.address;
        lines.push(Line::new(one.address.id, format!("{line1}, {city}"), &one)?);
    }
    let mut start = Values::from_iter([
        ("country".to_owned(), json!(identity(tx).await?.country)),
        ("is_primary".to_owned(), json!(false)),
    ]);
    let kind = ADDRESS_TYPES.first(tx).await?;
    start.extend(kind.map(|kind| ("kind".to_owned(), json!(kind))));
    let one = ADDRESSES.one;
    let asks = doing.asks(tx, &ADDRESSES, one, lines, start, given).await?;
    Ok(Some(asks))
}

pub async fn act(
    tx: &mut TenantTx,
    place: &Place,
    key: &str,
    values: &Values,
) -> Result<Option<Done>> {
    let Some(id) = account(place) else {
        return Ok(None);
    };
    match Doing::of(key, ADDRESS) {
        Some(Doing::Add) => {
            store::add_address(tx, id, row_input(values)?).await?;
        }
        Some(Doing::Edit) => {
            store::update_address(tx, (id, line_of(values)?), row_input(values)?, None).await?;
        }
        Some(Doing::Remove) => {
            let heirs = Heirs::given(values)?;
            store::remove_address(tx, id, line_of(values)?, &heirs).await?;
        }
        None if key == MAKE_CUSTOMER => {
            let customer = Values::from_iter([("status".to_owned(), json!(Status::Customer))]);
            records::change(tx, place.object(), id, &customer).await?;
        }
        None => return Ok(None),
    }
    Ok(Some(Done::new(place.object(), id)))
}

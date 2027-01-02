//! How the accounts are listed, and what their page tells: see [`crm_kernel::views`].

use crm_guards::Narrowing;
use crm_kernel::culture::Names;
use crm_kernel::records::RecordType;
use crm_kernel::views::{
    Asked, Column, Kind, Line, Lines, Listing, Page, Part, Sheet, Sort, Table,
};
use crm_kernel::{Error, IN_CHARGE, Result, TenantTx, views};
use crm_schemas::{columns, named_values, people_filters};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::model::{Account, Address};
use crate::{ACCOUNT, ADDRESSES, store};

const TABLE: &str = crate::TABLE.name;

const BY_NAME: Names = Names::new(
    "Nom, de A à Z",
    "Name, A to Z",
    "Nombre, de la A a la Z",
    "Name, von A bis Z",
    "Nome, dalla A alla Z",
);
const LAST_CHANGE: Names = Names::new(
    "Dernière modification",
    "Last change",
    "Última modificación",
    "Letzte Änderung",
    "Ultima modifica",
);
/// Of its main address.
const CITY: &str = "city";

async fn record(tx: &mut TenantTx) -> Result<RecordType> {
    views::record(tx, "account").await
}

/// The fields that the program gives to an address, in the order of the screen.
fn address_columns(record: &RecordType) -> Vec<Column> {
    record.part_columns(ADDRESSES.name)
}

pub async fn listing(tx: &mut TenantTx) -> Result<Listing> {
    let record = record(tx).await?;
    let column = |key| record.column(key);
    let mut city = address_columns(&record).into_iter();
    let city = city.find(|column| column.key == CITY);
    let city = city.ok_or_else(|| Error::Internal("an address without a city".to_owned()))?;
    let mut filters = vec![
        column("status")?,
        column(IN_CHARGE.key)?,
        column("industry")?,
    ];
    filters.extend(people_filters(tx, &crate::TABLE).await?);
    let mut sorts = vec![Sort::new("name", BY_NAME)];
    sorts.extend(crm_schemas::calculated_sorts(tx, &crate::TABLE).await?);
    Ok(Listing {
        columns: vec![
            Column::new("name", ACCOUNT, Kind::Text).about(TABLE, &["name"]),
            column("status")?,
            column(IN_CHARGE.key)?,
            Column::new("updated_at", LAST_CHANGE, Kind::Moment),
        ],
        filters,
        sorts,
        head: vec![
            column("industry")?,
            city,
            column("website")?,
            column("country")?,
            column("registration_number")?,
            column("vat_number")?,
            column("parent_id")?,
            column("status")?,
        ],
    })
}

pub async fn lines(tx: &mut TenantTx, asked: &Asked) -> Result<Lines> {
    let status = asked.text("status").map(Value::String);
    let filter = store::Filter {
        search: asked.search.clone(),
        status: status.map(serde_json::from_value).transpose()?,
        assigned_user_id: asked.id(IN_CHARGE.key)?,
        industry: asked.text("industry"),
        off_rule: asked.off_rule,
        counted_by: asked.counted_by.clone(),
        by: crm_schemas::by_field(asked.sort.as_deref(), false),
        narrowing: Narrowing::of(asked),
        people: crm_schemas::people_asked(&asked.filters),
        archived: asked.archived,
        limit: asked.page.limit,
        offset: asked.page.offset,
    };
    let ctx = tx.context().clone();
    let (accounts, total) = store::list(tx, &ctx, &filter).await?;
    let lines = accounts.iter().map(|account| {
        Ok(Line {
            id: Some(account.id),
            values: values(account)?,
        })
    });
    let lines = lines.collect::<Result<_>>()?;
    Ok(Lines { lines, total })
}

/// All that it has, under the keys of the columns.
fn values(of: &impl serde::Serialize) -> Result<Map<String, Value>> {
    match serde_json::to_value(of)? {
        Value::Object(values) => Ok(values),
        other => Err(Error::Internal(format!("not a record: {other}"))),
    }
}

pub async fn sheet(tx: &mut TenantTx, id: Uuid) -> Result<Sheet> {
    let account: Account = store::get(tx, id).await?;
    let addresses = store::addresses(tx, id).await?;
    let addresses: Vec<Address> = addresses.into_iter().map(|one| one.address).collect();
    let mut values = values(&account)?;
    values.insert(CITY.to_owned(), json!(city_of(&addresses)));
    Ok(Sheet {
        name: account.name,
        version: account.version,
        in_charge: account.assigned_user_id,
        created_at: account.created_at,
        updated_at: account.updated_at,
        archived_at: account.archived_at,
        values,
    })
}

/// That of the main address, else of the one for invoices, else of the first one. The
/// screens do the same.
fn city_of(addresses: &[Address]) -> Option<&str> {
    let main = addresses.iter().find(|address| address.is_primary);
    let billing = addresses.iter().find(|address| address.kind == "billing");
    let address = main.or(billing).or(addresses.first())?;
    Some(&address.city)
}

/// The addresses are all that this module gives by itself.
pub async fn part(tx: &mut TenantTx, key: &str, id: Uuid, page: Page) -> Result<Option<Part>> {
    if key != "accounts.addresses" {
        return Ok(None);
    }
    let record = record(tx).await?;
    let mut shown = address_columns(&record);
    let own: Vec<String> = shown.iter().map(|column| column.key.clone()).collect();
    let own: Vec<&str> = own.iter().map(String::as_str).collect();
    let definition = ADDRESSES.definition(tx).await?;
    shown.extend(columns(tx, definition.as_ref(), &own).await?);
    shown.extend(crm_schemas::specialized_columns(tx, &ADDRESSES).await?);
    let addresses = store::addresses(tx, id).await?;
    let total = i64::try_from(addresses.len()).unwrap_or(i64::MAX);
    let lines = page.of(addresses).into_iter().map(|one| {
        let mut values = values(&one.address)?;
        values.extend(named_values(&own, one.extended));
        values.extend(crm_schemas::specialized_values(one.specializations));
        Ok(Line {
            id: Some(one.address.id),
            values,
        })
    });
    Ok(Some(Part::Lines(Table {
        object: None,
        columns: shown,
        lines: Lines {
            lines: lines.collect::<Result<_>>()?,
            total,
        },
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(kind: &str, city: &str, is_primary: bool) -> Address {
        let address = json!({
            "id": Uuid::nil(), "kind": kind, "line1": "1", "line2": null,
            "postal_code": null, "city": city, "country": "FR", "is_primary": is_primary,
        });
        serde_json::from_value(address).unwrap()
    }

    #[test]
    fn the_city_is_that_of_the_main_address() {
        let [first, billing, main] = [
            address("delivery", "Nantes", false),
            address("billing", "Lyon", false),
            address("delivery", "Paris", true),
        ];
        assert_eq!(city_of(&[]), None);
        assert_eq!(city_of(std::slice::from_ref(&first)), Some("Nantes"));
        let mut all = vec![first, billing];
        assert_eq!(city_of(&all), Some("Lyon"));
        all.push(main);
        assert_eq!(city_of(&all), Some("Paris"));
    }
}

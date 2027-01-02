use chrono::{DateTime, Utc};
use crm_kernel::Result;
use crm_kernel::text::{optional, required};
use crm_schemas::Specialization;
use crm_schemas::formats::{Kind, Written};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[ts(export)]
pub enum Status {
    Prospect,
    Customer,
    Inactive,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Account {
    pub id: Uuid,
    pub name: String,
    pub status: Status,
    /// Tells how the two numbers below are written. Two-letter ISO 3166 code.
    pub country: Option<String>,
    /// Official company number (SIREN in France).
    pub registration_number: Option<String>,
    pub vat_number: Option<String>,
    pub website: Option<String>,
    /// Key of its industry.
    pub industry: Option<String>,
    /// Group this company belongs to.
    pub parent_id: Option<Uuid>,
    /// Member in charge of this account.
    pub assigned_user_id: Option<Uuid>,
    /// Incremented by each change, to detect concurrent edits.
    pub version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub archived_at: Option<DateTime<Utc>>,
}

/// An account with the values of its custom properties.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ExtendedAccount {
    #[serde(flatten)]
    pub account: Account,
    pub extended: Map<String, Value>,
    /// Its values that are not as its country writes them. They can stay.
    pub off_format: Vec<Kind>,
}

impl ExtendedAccount {
    pub fn new(account: Account, extended: Map<String, Value>) -> Self {
        let off = account.numbers().into_iter();
        let off = off.filter(|(kind, number)| number.is_off(*kind));
        Self {
            off_format: off.map(|(kind, _)| kind).collect(),
            account,
            extended,
        }
    }
}

impl Account {
    /// Its two numbers, with the country that tells how to write them.
    pub fn numbers(&self) -> [(Kind, Written<'_>); 2] {
        let country = self.country.as_deref();
        [
            (Kind::RegistrationNumber, &self.registration_number),
            (Kind::VatNumber, &self.vat_number),
        ]
        .map(|(kind, value)| {
            let value = value.as_deref();
            (kind, Written { value, country })
        })
    }
}

/// Editable fields, as sent by the client.
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct AccountInput {
    pub name: String,
    pub status: Status,
    /// Two-letter ISO 3166 code, among those of the reference.
    pub country: Option<String>,
    pub registration_number: Option<String>,
    pub vat_number: Option<String>,
    pub website: Option<String>,
    /// Key of its industry.
    pub industry: Option<String>,
    pub parent_id: Option<Uuid>,
    pub assigned_user_id: Option<Uuid>,
    /// Values of the custom properties, by property key.
    #[serde(default)]
    pub extended: Map<String, Value>,
    /// Values of the specializations, by key then by property. Those that are not there stay
    /// as they are.
    #[serde(default)]
    pub specializations: Map<String, Value>,
}

impl AccountInput {
    /// Whether saving this input would leave the account's own fields as is.
    pub fn matches(&self, account: &Account) -> bool {
        self.name == account.name
            && self.status == account.status
            && self.country == account.country
            && self.registration_number == account.registration_number
            && self.vat_number == account.vat_number
            && self.website == account.website
            && self.industry == account.industry
            && self.parent_id == account.parent_id
            && self.assigned_user_id == account.assigned_user_id
    }

    pub fn validated(self) -> Result<Self> {
        Ok(Self {
            name: required("name", self.name)?,
            status: self.status,
            country: optional("country", self.country)?.map(|iso2| iso2.to_ascii_uppercase()),
            registration_number: optional("registration_number", self.registration_number)?,
            vat_number: optional("vat_number", self.vat_number)?,
            website: optional("website", self.website)?,
            industry: self.industry,
            parent_id: self.parent_id,
            assigned_user_id: self.assigned_user_id,
            extended: self.extended,
            specializations: self.specializations,
        })
    }
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Address {
    pub id: Uuid,
    /// Key of an address type.
    pub kind: String,
    pub line1: String,
    pub line2: Option<String>,
    pub postal_code: Option<String>,
    pub city: String,
    pub country: String,
    /// The main one of the account, which has one at most.
    // The past ones from before this column do not have it.
    #[serde(default)]
    pub is_primary: bool,
}

/// An address with the values of its custom properties.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ExtendedAddress {
    #[serde(flatten)]
    pub address: Address,
    pub extended: Map<String, Value>,
    /// Its values that are not as its country writes them. They can stay.
    pub off_format: Vec<Kind>,
    /// What only some addresses have.
    pub specializations: Vec<Specialization>,
}

impl ExtendedAddress {
    pub fn new(
        address: Address,
        extended: Map<String, Value>,
        specializations: Vec<Specialization>,
    ) -> Self {
        let mut off_format = vec![Kind::PostalCode];
        off_format.retain(|kind| address.postal().is_off(*kind));
        Self {
            address,
            extended,
            off_format,
            specializations,
        }
    }
}

impl Address {
    /// Its postal code, with the country that tells how to write it.
    pub fn postal(&self) -> Written<'_> {
        Written {
            value: self.postal_code.as_deref(),
            country: Some(&self.country),
        }
    }
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct AddressInput {
    /// Key of an address type.
    pub kind: String,
    pub line1: String,
    pub line2: Option<String>,
    pub postal_code: Option<String>,
    pub city: String,
    /// Two-letter ISO 3166 code, among those of the reference.
    pub country: String,
    /// The one that was the main one no longer is.
    #[serde(default)]
    pub is_primary: bool,
    /// Values of the custom properties, by property key.
    #[serde(default)]
    pub extended: Map<String, Value>,
    /// Values of the specializations of its rows, by key then by property. Those that are not
    /// there stay as they are.
    #[serde(default)]
    pub specializations: Map<String, Value>,
}

impl AddressInput {
    pub fn validated(self) -> Result<Self> {
        Ok(Self {
            kind: self.kind,
            line1: required("line1", self.line1)?,
            line2: optional("line2", self.line2)?,
            postal_code: optional("postal_code", self.postal_code)?,
            city: required("city", self.city)?,
            country: required("country", self.country)?.to_ascii_uppercase(),
            is_primary: self.is_primary,
            extended: self.extended,
            specializations: self.specializations,
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_past_address_can_be_from_before_there_were_main_ones() {
        let past = json!({ "id": Uuid::nil(), "kind": "billing", "line1": "1 rue X", "line2": null,
                           "postal_code": null, "city": "Lyon", "country": "FR" });
        let address: Address = serde_json::from_value(past).unwrap();
        assert!(!address.is_primary);
    }
}

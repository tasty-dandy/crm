use chrono::{DateTime, Utc};
use crm_kernel::Result;
use crm_kernel::text::{optional, required};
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
}

/// Editable fields, as sent by the client.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct AccountInput {
    pub name: String,
    pub status: Status,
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
}

impl AccountInput {
    /// Whether saving this input would leave the account's own fields as is.
    pub fn matches(&self, account: &Account) -> bool {
        self.name == account.name
            && self.status == account.status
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
            registration_number: optional("registration_number", self.registration_number)?,
            vat_number: optional("vat_number", self.vat_number)?,
            website: optional("website", self.website)?,
            industry: self.industry,
            parent_id: self.parent_id,
            assigned_user_id: self.assigned_user_id,
            extended: self.extended,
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
}

/// An address with the values of its custom properties.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ExtendedAddress {
    #[serde(flatten)]
    pub address: Address,
    pub extended: Map<String, Value>,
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
    /// Values of the custom properties, by property key.
    #[serde(default)]
    pub extended: Map<String, Value>,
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
            extended: self.extended,
        })
    }
}

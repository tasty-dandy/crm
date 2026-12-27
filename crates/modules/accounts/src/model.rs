use chrono::{DateTime, Utc};
use crm_kernel::{Error, Result};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Status {
    Prospect,
    Customer,
    Inactive,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Account {
    pub id: Uuid,
    pub name: String,
    pub status: Status,
    /// Official company number (SIREN in France).
    pub registration_number: Option<String>,
    pub vat_number: Option<String>,
    pub website: Option<String>,
    pub phone: Option<String>,
    pub industry: Option<String>,
    /// Group this company belongs to.
    pub parent_id: Option<Uuid>,
    /// Incremented by each change, to detect concurrent edits.
    pub version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub archived_at: Option<DateTime<Utc>>,
}

/// Editable fields, as sent by the client.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountInput {
    pub name: String,
    pub status: Status,
    pub registration_number: Option<String>,
    pub vat_number: Option<String>,
    pub website: Option<String>,
    pub phone: Option<String>,
    pub industry: Option<String>,
    pub parent_id: Option<Uuid>,
}

impl AccountInput {
    pub fn validated(self) -> Result<Self> {
        Ok(Self {
            name: required("name", self.name)?,
            status: self.status,
            registration_number: optional("registration_number", self.registration_number)?,
            vat_number: optional("vat_number", self.vat_number)?,
            website: optional("website", self.website)?,
            phone: optional("phone", self.phone)?,
            industry: optional("industry", self.industry)?,
            parent_id: self.parent_id,
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum AddressKind {
    Billing,
    Shipping,
    Other,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Address {
    pub id: Uuid,
    pub kind: AddressKind,
    pub line1: String,
    pub line2: Option<String>,
    pub postal_code: Option<String>,
    pub city: String,
    pub country: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddressInput {
    pub kind: AddressKind,
    pub line1: String,
    pub line2: Option<String>,
    pub postal_code: Option<String>,
    pub city: String,
    /// Two-letter ISO 3166 code.
    pub country: String,
}

impl AddressInput {
    pub fn validated(self) -> Result<Self> {
        let country = required("country", self.country)?.to_ascii_uppercase();
        if country.len() != 2 || !country.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(Error::invalid(
                "country : code pays à deux lettres attendu (ex. FR)",
            ));
        }
        Ok(Self {
            kind: self.kind,
            line1: required("line1", self.line1)?,
            line2: optional("line2", self.line2)?,
            postal_code: optional("postal_code", self.postal_code)?,
            city: required("city", self.city)?,
            country,
        })
    }
}

const MAX_LENGTH: usize = 255;

fn required(field: &str, value: String) -> Result<String> {
    optional(field, Some(value))?.ok_or_else(|| Error::invalid(format!("{field} : obligatoire")))
}

/// Trims the value; an empty one counts as absent.
fn optional(field: &str, value: Option<String>) -> Result<Option<String>> {
    let Some(value) = value else { return Ok(None) };
    let value = value.trim();
    if value.chars().count() > MAX_LENGTH {
        return Err(Error::invalid(format!(
            "{field} : {MAX_LENGTH} caractères maximum"
        )));
    }
    if value.chars().any(char::is_control) {
        return Err(Error::invalid(format!("{field} : caractère interdit")));
    }
    Ok((!value.is_empty()).then(|| value.to_owned()))
}

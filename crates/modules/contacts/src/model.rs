use chrono::{DateTime, Utc};
use crm_kernel::Result;
use crm_kernel::text::{normalized_email, optional, required};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Contact {
    pub id: Uuid,
    pub first_name: Option<String>,
    pub last_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub mobile: Option<String>,
    /// Incremented by each change, to detect concurrent edits.
    pub version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub archived_at: Option<DateTime<Utc>>,
}

/// A contact with the values of its custom properties.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ExtendedContact {
    #[serde(flatten)]
    pub contact: Contact,
    pub extended: Map<String, Value>,
}

/// An account someone works with.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ContactAccount {
    pub account_id: Uuid,
    pub name: String,
    /// What the person does there.
    pub job_title: Option<String>,
}

/// Editable fields, as sent by the client.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ContactInput {
    pub first_name: Option<String>,
    pub last_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub mobile: Option<String>,
    /// Values of the custom properties, by property key.
    #[serde(default)]
    pub extended: Map<String, Value>,
}

impl ContactInput {
    /// Whether saving this input would leave the contact's own fields as is.
    pub fn matches(&self, contact: &Contact) -> bool {
        self.first_name == contact.first_name
            && self.last_name == contact.last_name
            && self.email == contact.email
            && self.phone == contact.phone
            && self.mobile == contact.mobile
    }

    pub fn validated(self) -> Result<Self> {
        Ok(Self {
            first_name: optional("first_name", self.first_name)?,
            last_name: required("last_name", self.last_name)?,
            email: optional("email", self.email)?
                .map(|email| normalized_email(&email))
                .transpose()?,
            phone: optional("phone", self.phone)?,
            mobile: optional("mobile", self.mobile)?,
            extended: self.extended,
        })
    }
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct LinkInput {
    pub account_id: Uuid,
    pub job_title: Option<String>,
}

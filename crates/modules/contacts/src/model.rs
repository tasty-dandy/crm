use chrono::{DateTime, Utc};
use crm_kernel::Result;
use crm_kernel::text::{optional, required};
use crm_schemas::Specialization;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

use crate::anonymising::Done;
use crate::reach::{ExtendedReach, ReachInput};

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Contact {
    pub id: Uuid,
    pub first_name: Option<String>,
    pub last_name: String,
    /// Member in charge of this contact.
    pub assigned_user_id: Option<Uuid>,
    /// Incremented by each change, to detect concurrent edits.
    pub version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub archived_at: Option<DateTime<Utc>>,
    /// Nobody can tell who it was: their name is gone, and nothing changes any more.
    #[serde(default)]
    pub anonymised_at: Option<DateTime<Utc>>,
}

/// A contact with the values of its custom properties.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ExtendedContact {
    #[serde(flatten)]
    pub contact: Contact,
    pub extended: Map<String, Value>,
}

/// Someone, and how to reach them.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct NewContact {
    pub contact: ContactInput,
    #[serde(default)]
    pub emails: Vec<ReachInput>,
    #[serde(default)]
    pub phones: Vec<ReachInput>,
    /// First account of the contact.
    pub account: Option<LinkInput>,
}

/// An account someone works with.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ContactAccount {
    /// Of the link itself.
    pub link_id: Uuid,
    pub account_id: Uuid,
    pub name: String,
    /// What the person does there.
    pub job_title: Option<String>,
    /// Values of the custom properties of the link.
    pub extended: Map<String, Value>,
    /// What only some links have.
    pub specializations: Vec<Specialization>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ContactDetail")]
pub struct Detail {
    #[serde(flatten)]
    pub contact: ExtendedContact,
    /// In the order of their types, like the phones.
    pub emails: Vec<ExtendedReach>,
    pub phones: Vec<ExtendedReach>,
    /// Empty for people who may not see accounts.
    pub accounts: Vec<ContactAccount>,
    pub anonymised: Option<Done>,
    pub specializations: Vec<Specialization>,
}

/// Editable fields, as sent by the client.
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ContactInput {
    pub first_name: Option<String>,
    pub last_name: String,
    pub assigned_user_id: Option<Uuid>,
    /// Values of the custom properties, by property key.
    #[serde(default)]
    pub extended: Map<String, Value>,
    /// Values of the specializations, by key then by property. Those that are not there stay
    /// as they are.
    #[serde(default)]
    pub specializations: Map<String, Value>,
}

impl ContactInput {
    /// Whether saving this input would leave the contact's own fields as is.
    pub fn matches(&self, contact: &Contact) -> bool {
        self.first_name == contact.first_name
            && self.last_name == contact.last_name
            && self.assigned_user_id == contact.assigned_user_id
    }

    pub fn validated(self) -> Result<Self> {
        Ok(Self {
            first_name: optional("first_name", self.first_name)?,
            last_name: required("last_name", self.last_name)?,
            assigned_user_id: self.assigned_user_id,
            extended: self.extended,
            specializations: self.specializations,
        })
    }
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct LinkInput {
    pub account_id: Uuid,
    pub job_title: Option<String>,
    /// Values of the custom properties, by property key.
    #[serde(default)]
    pub extended: Map<String, Value>,
    /// Values of the specializations of its rows, by key then by property. Those that are not
    /// there stay as they are.
    #[serde(default)]
    pub specializations: Map<String, Value>,
}

/// What can be changed in the link with an account.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct LinkUpdate {
    pub job_title: Option<String>,
    #[serde(default)]
    pub extended: Map<String, Value>,
    /// Values of the specializations of its rows, by key then by property. Those that are not
    /// there stay as they are.
    #[serde(default)]
    pub specializations: Map<String, Value>,
}

use chrono::{DateTime, Utc};
use crm_kernel::Result;
use crm_kernel::text::required;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

/// What the record of any object has.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export, rename = "OwnRecord")]
pub struct Record {
    pub id: Uuid,
    pub name: String,
    /// Member in charge of it.
    pub assigned_user_id: Option<Uuid>,
    /// Incremented by each change, to detect concurrent edits.
    pub version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub archived_at: Option<DateTime<Utc>>,
}

/// A record with the values of the properties of its object.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ExtendedOwnRecord")]
pub struct Extended {
    #[serde(flatten)]
    pub record: Record,
    pub extended: Map<String, Value>,
}

/// Editable fields, as sent by the client.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "OwnRecordInput")]
pub struct Input {
    pub name: String,
    pub assigned_user_id: Option<Uuid>,
    /// Values of the properties, by key.
    #[serde(default)]
    pub extended: Map<String, Value>,
}

impl Input {
    /// Whether saving this input would leave the record's own fields as is.
    pub fn matches(&self, record: &Record) -> bool {
        self.name == record.name && self.assigned_user_id == record.assigned_user_id
    }

    pub fn validated(self) -> Result<Self> {
        Ok(Self {
            name: required("name", self.name)?,
            ..self
        })
    }
}

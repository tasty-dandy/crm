use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use crm_kernel::Result;
use crm_kernel::text::required;
use crm_schemas::{Original, Specialization, same_values};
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
    /// When its personal data was emptied, for good.
    pub anonymised_at: Option<DateTime<Utc>>,
}

/// A record with the values of the properties of its object.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ExtendedOwnRecord")]
pub struct Extended {
    #[serde(flatten)]
    pub record: Record,
    pub extended: Map<String, Value>,
    /// What the module says of it, when it came with it.
    pub delivered: Option<Delivered>,
}

/// The same with all that it has, for its page.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "OwnRecordDetail")]
pub struct Detail {
    #[serde(flatten)]
    pub record: Extended,
    pub specializations: Vec<Specialization>,
}

/// A record as the module of its object has it.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "DeliveredVersion")]
pub struct Delivered {
    pub name: String,
    pub extended: Map<String, Value>,
    /// Whether people changed the record: it stays so whatever the module says.
    pub changed: bool,
    /// Keys of the linked tables where its rows are no longer the same.
    pub changed_tables: BTreeSet<String>,
}

impl Delivered {
    pub fn of(original: Original, record: &Record, extended: &Map<String, Value>) -> Self {
        let extended = original.open(extended.clone());
        let Original {
            name,
            extended: delivered,
            changed_tables,
            ..
        } = original;
        Self {
            changed: name != record.name
                || !same_values(&delivered, &extended)
                || !changed_tables.is_empty(),
            name,
            extended: delivered,
            changed_tables,
        }
    }
}

/// Editable fields, as sent by the client.
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "OwnRecordInput")]
pub struct Input {
    pub name: String,
    pub assigned_user_id: Option<Uuid>,
    /// Values of the properties, by key.
    #[serde(default)]
    pub extended: Map<String, Value>,
    /// Values of the specializations, by key then by property. Those that are not there stay
    /// as they are.
    #[serde(default)]
    pub specializations: Map<String, Value>,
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

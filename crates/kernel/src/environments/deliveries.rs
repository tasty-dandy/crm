//! What a version of the settings does to the records that come with it.

use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use super::settings::{Settings, SettingsState};
use crate::culture::Labels;
use crate::{Result, TenantTx};

/// The records of one type that a version brings, corrects or leaves as people
/// made them.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Delivery {
    /// One of them, then several.
    pub labels: Labels,
    pub plurals: Labels,
    pub added: Vec<Delivered>,
    pub corrected: Vec<Delivered>,
    /// Changed there: what stays is `after`.
    pub kept: Vec<Delivered>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "DeliveredRecord")]
pub struct Delivered {
    pub name: String,
    /// If it is not the same.
    pub old_name: Option<String>,
    /// Those that differ. None for a new record.
    pub fields: Vec<DeliveredField>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct DeliveredField {
    pub labels: Labels,
    /// Type of its values.
    pub kind: &'static str,
    /// Whether its values are told: not when there can be several.
    pub short: bool,
    /// For a list, the names of the value.
    #[ts(as = "Option<Value>")]
    pub before: Option<Value>,
    #[ts(as = "Option<Value>")]
    pub after: Option<Value>,
}

impl Delivery {
    pub fn new(labels: Labels, plurals: Labels) -> Self {
        Self {
            labels,
            plurals,
            added: Vec::new(),
            corrected: Vec::new(),
            kept: Vec::new(),
        }
    }
}

impl Delivered {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            old_name: None,
            fields: Vec::new(),
        }
    }
}

impl Settings {
    pub(super) async fn deliveries(
        &self,
        tx: &mut TenantTx,
        before: &SettingsState,
        after: &SettingsState,
    ) -> Result<Vec<Delivery>> {
        let mut all = Vec::new();
        for module in self.modules() {
            all.extend(module.deliveries(tx, before, after).await?);
        }
        Ok(all)
    }
}

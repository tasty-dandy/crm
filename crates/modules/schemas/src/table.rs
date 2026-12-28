use chrono::{DateTime, Utc};
use crm_kernel::culture::Names;
use crm_kernel::events::{BoxFuture, Column, Properties};
use crm_kernel::{Result, TenantTx};
use serde::Serialize;
use std::collections::HashMap;
use ts_rs::TS;
use uuid::Uuid;

use crate::store;

/// A type of record that tenants can extend with their own properties.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ExtendableTable")]
pub struct Table {
    /// Name of the type of record in the schemas, e.g. `accounts`.
    pub target: &'static str,
    pub names: Names,
    /// What every record already has: a property cannot bear the same name.
    pub columns: &'static [Column],
    /// Full name of the table of the values, with its columns `field_id`,
    /// `value`, and `owner`.
    #[serde(skip)]
    #[ts(skip)]
    pub values: &'static str,
    /// Its column pointing to the record, e.g. `account_id`.
    #[serde(skip)]
    #[ts(skip)]
    pub owner: &'static str,
}

impl Table {
    /// Has the events of the records tell their custom properties.
    pub const fn properties(&self) -> Properties {
        Properties {
            target: self.target,
            values: self.values,
            owner: self.owner,
            keys,
        }
    }
}

fn keys<'a>(
    tx: &'a mut TenantTx,
    target: &'static str,
    at: DateTime<Utc>,
) -> BoxFuture<'a, Result<HashMap<Uuid, String>>> {
    Box::pin(store::active_keys_at(tx, target, at))
}

use chrono::{DateTime, Utc};
use crm_kernel::culture::Names;
use crm_kernel::events::{BoxFuture, Column, Properties};
use crm_kernel::{Permission, Result, SettingsState, TenantTx};
use std::collections::HashMap;

use crate::{store, structure};

/// A type of record that tenants can extend with their own properties.
#[derive(Debug)]
pub struct Table {
    /// Name of the type of record in the schemas, e.g. `accounts`.
    pub target: &'static str,
    pub names: Names,
    /// What every record already has: a property cannot bear the same name.
    pub columns: &'static [Column],
    /// Full name of the table of the records, e.g. `accounts.accounts`. Each
    /// property is a column of it, so queries name the columns they read.
    pub name: &'static str,
    /// Needed to see the records.
    pub read: Permission,
}

impl Table {
    /// Has the events of the records tell their custom properties.
    pub const fn properties(&self) -> Properties {
        Properties {
            target: self.target,
            columns,
        }
    }

    /// Columns of the properties where anything can be written: nobody knows
    /// what they say of someone.
    pub fn free_columns(&self, settings: &SettingsState) -> Vec<String> {
        structure::free_columns(self, settings)
    }
}

fn columns<'a>(
    tx: &'a mut TenantTx,
    target: &'static str,
    at: DateTime<Utc>,
) -> BoxFuture<'a, Result<HashMap<String, String>>> {
    Box::pin(store::active_columns_at(tx, target, at))
}

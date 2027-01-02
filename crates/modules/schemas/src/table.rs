use chrono::{DateTime, Utc};
use crm_kernel::culture::Names;
use crm_kernel::events::{BoxFuture, Column, Properties};
use crm_kernel::{CopiedTable, Mask, Permission, Result, SettingsState, TenantTx};
use std::collections::HashMap;

use crate::named::named;
use crate::{store, structure};

/// A type of record that tenants can extend with their own properties: an
/// object, or a table linked to one.
#[derive(Debug)]
pub struct Table {
    /// Name of the type of record in the schemas, e.g. `accounts`. For a linked
    /// table, its full name: those of another module can have the same one.
    pub target: &'static str,
    pub names: Names,
    /// One of its rows.
    pub one: Names,
    /// What every record already has: a property cannot bear the same name.
    pub columns: &'static [Column],
    /// Full name of the table of the records, e.g. `accounts.accounts`. A
    /// migration of its module calls `kernel.allow_inner`. Each property with a
    /// single value is a column of it, so queries name the columns they read.
    /// The others have a table of their own, in the same schema.
    pub name: &'static str,
    /// The table of the object that the records are, or belong to: `name`, but
    /// for a linked table.
    pub object: &'static str,
    /// Needed to see the records.
    pub read: Permission,
    /// For a linked table: its column that leads to the object that has the
    /// row, with the name of this object.
    pub owner: Option<Column>,
    /// Each record is someone, or a part of what is known of someone.
    pub people: bool,
}

/// A table for the values of a property, that belong to the records.
#[derive(Debug)]
pub struct Inner {
    /// The full one.
    pub name: String,
    /// Anything can be written there, or in the groups around it, or it names people.
    pub free: bool,
    /// It names members or teams, or has what the rows of a linked table lead to: never in a
    /// copy.
    pub people: bool,
    /// Name in the schemas of what its values lead to, if they do.
    pub target: Option<String>,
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

    /// The records that these lead to go with them in a copy, whatever the object
    /// among these.
    pub(crate) fn with_links(
        &self,
        copied: CopiedTable,
        settings: &SettingsState,
        objects: &[&Table],
    ) -> CopiedTable {
        let links = structure::links(self, settings).into_iter();
        links.fold(copied, |copied, (column, target)| {
            // As for whoever is in charge, nobody is named in a copy.
            if named(&target).is_some() {
                return copied.mask(Mask::Empty(column));
            }
            let mut objects = objects.iter();
            match objects.find(|object| object.target == target) {
                Some(object) => copied.leads(column, object.name),
                None => copied,
            }
        })
    }

    /// The same for its records that lead to several in a single field.
    pub(crate) fn inner_links(
        &self,
        settings: &SettingsState,
        objects: &[&Table],
    ) -> Vec<CopiedTable> {
        let inner = self.inner_tables(settings).into_iter();
        let links = inner.filter(|inner| !inner.people).filter_map(|inner| {
            let target = inner.target?;
            let mut objects = objects.iter();
            let object = objects.find(|object| object.target == target)?;
            let values = CopiedTable::new(inner.name).part_of("parent_id", self.name);
            Some(values.leads("value", object.name))
        });
        links.collect()
    }

    /// The tables of the properties that are not columns, each one after the
    /// one it belongs to: they are copied with the records.
    pub fn inner_tables(&self, settings: &SettingsState) -> Vec<Inner> {
        structure::inner_tables(self, settings)
    }
}

fn columns<'a>(
    tx: &'a mut TenantTx,
    target: &'static str,
    at: DateTime<Utc>,
) -> BoxFuture<'a, Result<HashMap<String, String>>> {
    Box::pin(store::active_columns_at(tx, target, at))
}

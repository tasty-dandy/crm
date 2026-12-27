use serde::Serialize;
use ts_rs::TS;

/// A type of record that tenants can extend with their own properties.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ExtendableTable")]
pub struct Table {
    /// Name of the type of record in the schemas, e.g. `accounts`.
    pub target: &'static str,
    /// Name shown to people.
    pub name: &'static str,
    /// What every record already has, as shown to people: a property cannot
    /// bear the same name.
    pub columns: &'static [&'static str],
    /// Full name of the table of the values, with its columns `field_id` and
    /// `value`. Only read, to know whether a property is used.
    #[serde(skip)]
    #[ts(skip)]
    pub values: &'static str,
}

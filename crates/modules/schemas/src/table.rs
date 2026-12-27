use crm_kernel::culture::Names;
use serde::Serialize;
use ts_rs::TS;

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

/// Something that every record of a table has.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "TableColumn")]
pub struct Column {
    pub key: &'static str,
    /// As shown to people.
    pub names: Names,
}

//! The lists of values: all in the same table, each value with the key of its
//! list.

use crm_kernel::SettingsState;
use serde_json::Value;

/// Full name of the table of the values.
pub const VALUES: &str = "schemas.list_values";

/// The values of a list among the settings.
pub fn values_of(state: &SettingsState, list: &str) -> Vec<Value> {
    let values = state.get(VALUES).into_iter().flatten();
    values.filter(|row| row["list"] == list).cloned().collect()
}

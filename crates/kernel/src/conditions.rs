//! The conditions that the tenant wrote under a name. A module keeps them, and
//! the settings of any other one can name them, even those that it is made on.

use serde_json::Value;
use sqlx::types::Json;

use crate::culture::Labels;
use crate::{Error, Result, TenantTx};

/// What a query needs to have a condition on its rows.
#[derive(Clone, Copy, Debug)]
pub struct Asked<'a> {
    pub key: &'a str,
    /// Type of the records that it has to be about.
    pub object: &'a str,
    /// How the query calls their rows.
    pub row: &'a str,
    /// Number of the parameter to bind [`Condition::input`] to.
    pub parameter: usize,
}

pub struct Condition {
    pub labels: Labels,
    pub sql: String,
    pub input: Json<Value>,
}

/// The condition with this key, for whoever asks. Refused if there is none about
/// these records. The query still has to keep to those that the person sees.
pub async fn find(tx: &mut TenantTx, asked: Asked<'_>) -> Result<Condition> {
    let settings = tx.settings();
    for module in settings.modules() {
        if let Some(condition) = module.condition(tx, &asked).await? {
            return Ok(condition);
        }
    }
    Err(Error::Internal("no module keeps conditions".to_owned()))
}

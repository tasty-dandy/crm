//! The conditions that the tenant wrote under a name. A module keeps them, and
//! the settings of any other one can name them, even those that it is made on.

use serde_json::Value;
use sqlx::types::Json;

use crate::culture::Labels;
use crate::records::Way;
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
    /// About this record instead, as the API has it, whether it is saved or not: the query
    /// has no rows, and the condition is a value of its own.
    pub draft: Option<&'a Value>,
}

pub struct Condition {
    pub labels: Labels,
    pub sql: String,
    pub input: Json<Value>,
    /// It is about whoever looks: « I am in charge of it ».
    pub is_about_person: bool,
    /// What it reads besides the rows of the query.
    pub reads: Vec<Reading>,
    /// The properties that it looks at, wherever they are: the name of the table that has each
    /// one among those of the tenant, and its key.
    pub properties: Vec<(&'static str, String)>,
}

/// Other rows that a condition reads, and how a row of the query leads there.
#[derive(Clone, Debug)]
pub struct Reading {
    /// Full name.
    pub table: String,
    pub way: Way,
}

/// The same whoever asks, with what nobody in particular sees: for what is worked out once for
/// everyone. The query must not tell whether one record meets it to someone who does not see it.
pub async fn for_everyone(tx: &mut TenantTx, asked: Asked<'_>) -> Result<Condition> {
    let all = tx.context().seeing_all();
    let whoever = tx.change_context(all);
    let found = find(tx, asked).await;
    tx.change_context(whoever);
    found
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

/// Keys and names of those that are about this type of record alone, the oldest first.
pub async fn about(tx: &mut TenantTx, object: &str) -> Result<Vec<(String, Labels)>> {
    let settings = tx.settings();
    let mut all = Vec::new();
    for module in settings.modules() {
        all.extend(module.conditions_about(tx, object).await?);
    }
    Ok(all)
}

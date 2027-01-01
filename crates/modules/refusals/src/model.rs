//! What a rule is.

use crm_kernel::culture::Labels;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Refuses an action on the records that meet a guard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export, rename = "RefusalRule")]
pub struct Rule {
    pub id: Uuid,
    /// Type of record that it is about.
    pub object: String,
    /// Made from its name. Never changes.
    pub key: String,
    #[sqlx(json)]
    pub labels: Labels,
    /// `create`, `edit`, `archive`, `restore`, or a button of the record.
    pub action: String,
    /// To edit: `status`, `extended.size`, or `parts.addresses` for a linked table. Any of
    /// them if it is empty.
    pub fields: Vec<String>,
    /// Key of the guard that refuses the records that meet it.
    pub guard: String,
    #[sqlx(json)]
    pub message: Labels,
    /// The roles that can go on anyway, by saying why. Nobody if it is empty.
    pub roles: Vec<Uuid>,
}

#[derive(Clone, Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "RefusalRuleUpdate")]
pub struct RuleUpdate {
    pub labels: Labels,
    pub action: String,
    /// Only to edit.
    #[serde(default)]
    pub fields: Vec<String>,
    pub guard: String,
    pub message: Labels,
    #[serde(default)]
    pub roles: Vec<Uuid>,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export, rename = "RefusalRuleInput")]
pub struct RuleInput {
    /// Type of record that it is about. It never changes.
    pub object: String,
    #[serde(flatten)]
    pub rest: RuleUpdate,
}

impl Rule {
    /// Whether it is about these fields, when a record is edited.
    pub fn covers(&self, fields: &[String]) -> bool {
        self.fields.is_empty() || self.fields.iter().any(|field| fields.contains(field))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn rule(action: &str, fields: &[&str]) -> Rule {
        Rule {
            id: Uuid::nil(),
            object: "account".to_owned(),
            key: "blocked".to_owned(),
            labels: Labels::default(),
            action: action.to_owned(),
            fields: fields.iter().map(|one| (*one).to_owned()).collect(),
            guard: "is_blocked".to_owned(),
            message: Labels::default(),
            roles: Vec::new(),
        }
    }

    #[test]
    fn a_rule_without_fields_is_about_all_of_them() {
        let changed = ["name".to_owned(), "parts.addresses".to_owned()];
        assert!(rule("edit", &[]).covers(&changed));
        assert!(rule("edit", &["parts.addresses", "status"]).covers(&changed));
        assert!(!rule("edit", &["status"]).covers(&changed));
    }
}

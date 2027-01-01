use std::collections::BTreeSet;

use crm_kernel::culture::Labels;
use crm_kernel::uses::Usage;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;

#[derive(Clone, Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Guard {
    pub id: Uuid,
    /// What uses it by. Never changes, nor does the type of record.
    pub key: String,
    /// Type of record that it is about.
    pub object: String,
    /// Type of the other record that it compares with, given by its user.
    pub other: Option<String>,
    #[sqlx(json)]
    pub labels: Labels,
    #[ts(as = "Group")]
    pub definition: Json<Group>,
}

impl Guard {
    /// What it looks at on the record itself: its fields, and the relations that start from it.
    pub fn looks_at(&self) -> (BTreeSet<&str>, BTreeSet<&str>) {
        let mut found = (BTreeSet::new(), BTreeSet::new());
        let mut left: Vec<&Condition> = self.definition.conditions.iter().collect();
        while let Some(condition) = left.pop() {
            match condition {
                Condition::Field { field, .. } => drop(found.0.insert(field.as_str())),
                Condition::Group { conditions, .. } => left.extend(conditions),
                Condition::Related { relation, .. } => drop(found.1.insert(relation.as_str())),
            }
        }
        found
    }

    /// Whether the same record can meet it for someone, and not for someone else: « est moi ».
    pub fn depends_on_who_looks(&self) -> bool {
        let mut left: Vec<&Condition> = self.definition.conditions.iter().collect();
        while let Some(condition) = left.pop() {
            match condition {
                Condition::Field { is, .. } if *is == Comparison::Me => return true,
                Condition::Field { .. } => (),
                Condition::Group { conditions, .. } | Condition::Related { conditions, .. } => {
                    left.extend(conditions);
                }
            }
        }
        false
    }
}

/// A guard for the screens.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct GuardDetail {
    #[serde(flatten)]
    pub guard: Guard,
    pub used_by: Vec<Usage>,
    /// Why it cannot be used: it names something that is not there.
    pub problem: Option<Reason>,
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct GuardInput {
    /// Made from its name by default.
    #[ts(optional)]
    pub key: Option<String>,
    pub object: String,
    #[ts(optional = nullable)]
    pub other: Option<String>,
    pub labels: Labels,
    pub definition: Group,
}

/// What may change once it exists.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct GuardUpdate {
    pub labels: Labels,
    pub definition: Group,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Matching {
    #[default]
    All,
    Any,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "GuardGroup")]
pub struct Group {
    pub matching: Matching,
    pub conditions: Vec<Condition>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, rename = "GuardCondition")]
pub enum Condition {
    /// On an information of the record.
    Field {
        /// Its key: a column, or `extended.` and the key of a property.
        field: String,
        is: Comparison,
        /// The key of a choice, not its name. A list for « one of », its two
        /// ends for « between ». None if the comparison needs none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        value: Option<Value>,
        /// Instead of a value, an information of the other record.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        other: Option<String>,
        /// Whether « Quai » and « quai » are different texts.
        #[serde(default, skip_serializing_if = "is_false")]
        #[ts(optional, as = "Option<bool>")]
        case_sensitive: bool,
        /// Whether « Société » and « Societe » are different texts.
        #[serde(default, skip_serializing_if = "is_false")]
        #[ts(optional, as = "Option<bool>")]
        accent_sensitive: bool,
    },
    Group {
        matching: Matching,
        conditions: Vec<Condition>,
    },
    /// On the records that a relation leads to.
    Related {
        relation: String,
        quantity: Quantity,
        /// For « at least ».
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        least: Option<u32>,
        /// All of them are about the same related record.
        matching: Matching,
        conditions: Vec<Condition>,
    },
}

/// Left out: a guard has a single form.
fn is_false(value: &bool) -> bool {
    !value
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "GuardQuantity")]
pub enum Quantity {
    Some,
    None,
    AtLeast,
}

/// Without a value, a record meets none of them but `Empty`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "GuardComparison")]
pub enum Comparison {
    Is,
    IsNot,
    /// Some text, or one value among several.
    Contains,
    NotContains,
    Above,
    Below,
    /// Both ends included.
    Between,
    /// This value or that one. For several values, at least one of them is.
    OneOf,
    /// A value of a tree, or one below it.
    Within,
    /// The person who looks.
    Me,
    Empty,
    Filled,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_guard_about_me_is_found_wherever_it_says_so() {
        let guard = |conditions: Value| Guard {
            id: Uuid::nil(),
            key: "mine".to_owned(),
            object: "account".to_owned(),
            other: None,
            labels: Labels::default(),
            definition: Json(
                serde_json::from_value(json!({ "matching": "all", "conditions": conditions }))
                    .unwrap(),
            ),
        };
        let me = json!({ "type": "field", "field": "owner_id", "is": "me" });
        let filled = json!({ "type": "field", "field": "owner_id", "is": "filled" });
        let related = json!({ "type": "related", "relation": "contacts", "quantity": "some",
                              "matching": "all", "conditions": [me] });
        let inside = json!({ "type": "group", "matching": "any", "conditions": [filled, related] });
        assert!(guard(json!([me])).depends_on_who_looks());
        assert!(guard(json!([inside])).depends_on_who_looks());
        assert!(!guard(json!([filled])).depends_on_who_looks());
    }
}

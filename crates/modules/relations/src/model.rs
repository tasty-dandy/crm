//! What a type of relation is.

use chrono::{DateTime, Utc};
use crm_kernel::culture::Labels;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// How many records can be there, on one side of a type of relation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export, rename = "RelationCount")]
pub enum Count {
    One,
    Many,
}

/// What can be between two objects, in the module that it belongs to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export, rename = "RelationType")]
pub struct Type {
    pub id: Uuid,
    /// Key of its module.
    pub module: String,
    pub key: String,
    /// What the source is to the target.
    #[sqlx(json)]
    pub labels: Labels,
    /// What the target is to the source.
    #[sqlx(json)]
    pub inverse: Labels,
    /// Types of record.
    pub source: String,
    pub target: String,
    /// How many sources a target can have.
    pub sources: Count,
    /// How many targets a source can have.
    pub targets: Count,
    /// Type of the record that tells more of each relation.
    pub middle: Option<String>,
    /// Key of the guard of the sources that can have one.
    pub guard: Option<String>,
    /// The same for those that it is offered to. Only for the screens.
    pub offer_guard: Option<String>,
    /// The same for the targets. It can compare them with the source.
    pub search_guard: Option<String>,
    pub archived_at: Option<DateTime<Utc>>,
}

/// What can be typed for a type. Nothing but the names and the guards changes once it is
/// used, nor can « many » become « one » for records that have several.
#[derive(Clone, Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "RelationTypeUpdate")]
pub struct TypeUpdate {
    pub labels: Labels,
    pub inverse: Labels,
    pub source: String,
    pub target: String,
    pub sources: Count,
    pub targets: Count,
    pub middle: Option<String>,
    pub guard: Option<String>,
    pub offer_guard: Option<String>,
    pub search_guard: Option<String>,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export, rename = "RelationTypeInput")]
pub struct TypeInput {
    /// Key of its module. It never changes.
    pub module: String,
    #[serde(flatten)]
    pub rest: TypeUpdate,
}

/// Which way a relation is seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "RelationSide")]
pub enum Side {
    /// From the source.
    Forward,
    /// From the target.
    Inverse,
}

impl Side {
    pub const BOTH: [Self; 2] = [Self::Forward, Self::Inverse];
}

impl Type {
    /// The type of the records that see it this way.
    pub fn here(&self, side: Side) -> &str {
        match side {
            Side::Forward => &self.source,
            Side::Inverse => &self.target,
        }
    }

    pub fn there(&self, side: Side) -> &str {
        match side {
            Side::Forward => &self.target,
            Side::Inverse => &self.source,
        }
    }

    /// What the record here is to the other.
    pub fn name(&self, side: Side) -> &Labels {
        match side {
            Side::Forward => &self.labels,
            Side::Inverse => &self.inverse,
        }
    }

    /// How many others a record can have, seen this way.
    pub fn others(&self, side: Side) -> Count {
        match side {
            Side::Forward => self.targets,
            Side::Inverse => self.sources,
        }
    }

    /// The types of record that it is between, and that of the middle.
    pub fn objects(&self) -> impl Iterator<Item = &str> {
        [&*self.source, &*self.target]
            .into_iter()
            .chain(self.middle.as_deref())
    }

    pub fn guards(&self) -> impl Iterator<Item = &str> {
        [&self.guard, &self.offer_guard, &self.search_guard]
            .into_iter()
            .flatten()
            .map(String::as_str)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn brought() -> Type {
        let fr = |text: &str| serde_json::from_value(serde_json::json!({ "fr": text })).unwrap();
        Type {
            id: Uuid::nil(),
            module: "sales".to_owned(),
            key: "brought_by".to_owned(),
            labels: fr("A été apporté par"),
            inverse: fr("A apporté"),
            source: "account".to_owned(),
            target: "contact".to_owned(),
            sources: Count::Many,
            targets: Count::One,
            middle: Some("m_sales.introduction".to_owned()),
            guard: None,
            offer_guard: None,
            search_guard: None,
            archived_at: None,
        }
    }

    #[test]
    fn a_type_is_read_both_ways() {
        let one = brought();
        assert_eq!(one.there(Side::Forward), "contact");
        assert_eq!(one.there(Side::Inverse), "account");
        assert_eq!(one.others(Side::Forward), Count::One);
        assert_eq!(one.others(Side::Inverse), Count::Many);
        assert_eq!(one.name(Side::Inverse), &one.inverse);
        assert_eq!(one.objects().count(), 3);
    }
}

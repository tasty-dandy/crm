//! What a condition can be about: the information of each type of record, and
//! its relations, as the modules and the tenant made them.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crm_kernel::culture::Labels;
use crm_kernel::records::{RecordType, Relation};
use crm_kernel::structure::{Choice, FieldKind, PartLook, Shown};
use crm_kernel::{Permission, Result, TenantTx};
use crm_schemas::{Field, FieldType};
use serde::Serialize;
use ts_rs::TS;

use crate::Reason;
use crate::model::Comparison;

/// Before the key of a property, to keep it apart from the columns.
const EXTENDED: &str = "extended.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "InformationKind")]
pub enum Kind {
    Text,
    Number,
    Date,
    Boolean,
    /// Among those of the program.
    Choice,
    /// A value of a list.
    List,
    /// A value of a list where values contain others.
    Tree,
    /// A member.
    Person,
    /// Rows of a linked table, such as addresses.
    Rows,
}

impl Kind {
    pub fn comparisons(self) -> &'static [Comparison] {
        use Comparison::*;
        match self {
            Self::Text => &[Is, IsNot, Contains, Empty, Filled],
            Self::Number | Self::Date => &[Is, IsNot, Above, Below, Between, Empty, Filled],
            Self::Choice | Self::List => &[Is, IsNot, OneOf, Empty, Filled],
            Self::Boolean => &[Is],
            Self::Tree => &[Is, Within, Empty],
            Self::Person => &[Me, Empty, Filled],
            Self::Rows => &[Empty, Filled],
        }
    }

    /// Type of its values in the database.
    pub fn sql(self) -> &'static str {
        match self {
            Self::Text | Self::Choice | Self::List | Self::Tree => "text",
            Self::Number => "numeric",
            Self::Date => "date",
            Self::Boolean => "boolean",
            Self::Person => "uuid",
            Self::Rows => "jsonb",
        }
    }
}

/// Something that a record says.
#[derive(Clone, Debug)]
pub struct Information {
    pub key: String,
    pub labels: Labels,
    pub kind: Kind,
    /// Key of the list of its values.
    pub list: Option<String>,
    pub choices: &'static [Choice],
    /// A property put away: still there for the guards that have it.
    pub archived: bool,
    pub place: Place,
}

/// Where it is, in SQL.
#[derive(Clone, Debug)]
pub enum Place {
    /// A column of the records.
    Column(String),
    /// Several values: this column of the rows of this table that belong to the
    /// record by this other one.
    Rows {
        table: String,
        owner: &'static str,
        column: &'static str,
    },
}

/// Everything that conditions can be about in the database of a tenant.
pub struct Catalogue {
    types: Arc<[RecordType]>,
    information: HashMap<&'static str, Vec<Information>>,
    /// The keys of the values of each list, if they were asked for.
    values: HashMap<String, HashSet<String>>,
}

impl Catalogue {
    pub async fn load(tx: &mut TenantTx) -> Result<Self> {
        let types = tx.records();
        let properties = crm_schemas::fields_by_target(tx).await?;
        let trees: Vec<String> = sqlx::query_scalar("SELECT key FROM schemas.lists WHERE tree")
            .fetch_all(tx.conn())
            .await?;
        let kind_of = |list: &str| match trees.iter().any(|tree| tree == list) {
            true => Kind::Tree,
            false => Kind::List,
        };
        let mut information = HashMap::new();
        for record in types.iter() {
            let shown = record.table.fields.iter();
            let mut found: Vec<_> = shown
                .filter_map(|shown| native(record, shown, kind_of))
                .collect();
            found.extend(parts(record));
            let target = record.object.properties.as_ref().map(|p| p.target);
            let properties = target.and_then(|target| properties.get(target));
            found.extend(
                (properties.into_iter().flatten())
                    .filter_map(|field| property(record, field, kind_of)),
            );
            information.insert(record.object.name, found);
        }
        Ok(Self {
            types,
            information,
            values: HashMap::new(),
        })
    }

    /// The same with the values of the lists, to check new conditions.
    pub async fn load_with_values(tx: &mut TenantTx) -> Result<Self> {
        let mut catalogue = Self::load(tx).await?;
        let values: Vec<(String, String)> =
            sqlx::query_as("SELECT list, key FROM schemas.list_values")
                .fetch_all(tx.conn())
                .await?;
        for (list, key) in values {
            catalogue.values.entry(list).or_default().insert(key);
        }
        Ok(catalogue)
    }

    pub fn has_value(&self, list: &str, key: &str) -> bool {
        self.values.get(list).is_some_and(|keys| keys.contains(key))
    }

    pub fn types(&self) -> impl Iterator<Item = &RecordType> {
        self.types.iter()
    }

    pub fn record(&self, object: &str) -> std::result::Result<&RecordType, Reason> {
        let mut types = self.types.iter();
        let found = types.find(|record| record.object.name == object);
        found.ok_or(Reason::UnknownRecordType)
    }

    pub fn all_of(&self, object: &str) -> &[Information] {
        self.information.get(object).map_or(&[], Vec::as_slice)
    }

    pub fn information(
        &self,
        object: &str,
        key: &str,
    ) -> std::result::Result<&Information, Reason> {
        let mut all = self.all_of(object).iter();
        all.find(|information| information.key == key)
            .ok_or_else(|| Reason::UnknownInformation {
                key: key.to_owned(),
            })
    }

    pub fn relation(
        &self,
        object: &str,
        key: &str,
    ) -> std::result::Result<&'static Relation, Reason> {
        let relations = self.record(object)?.relations.iter();
        let mut relations = relations.copied();
        relations
            .find(|relation| relation.key == key)
            .ok_or_else(|| Reason::UnknownRelation {
                key: key.to_owned(),
            })
    }
}

fn native(
    record: &RecordType,
    shown: &Shown,
    kind_of: impl Fn(&str) -> Kind,
) -> Option<Information> {
    let mut columns = record.object.fields.iter();
    let column = columns.find(|column| column.key == shown.key)?;
    let mut lists = record.lists.iter();
    let list = lists.find(|(key, _)| *key == shown.key).map(|(_, l)| *l);
    let kind = match (shown.kind, list) {
        (_, Some(list)) => kind_of(list),
        (FieldKind::Text | FieldKind::Url, _) => Kind::Text,
        (FieldKind::Number, _) => Kind::Number,
        (FieldKind::Date, _) => Kind::Date,
        (FieldKind::Boolean, _) => Kind::Boolean,
        (FieldKind::Choice, _) => Kind::Choice,
        (FieldKind::Object, _) if record.object.links.contains(&(shown.key, "user")) => {
            Kind::Person
        }
        // Another record is reached by a relation. No record has a country, only
        // its addresses do.
        (FieldKind::Object | FieldKind::Value | FieldKind::Country, _) => return None,
    };
    Some(Information {
        key: shown.key.to_owned(),
        labels: column.names.into(),
        kind,
        list: list.map(str::to_owned),
        choices: shown.choices,
        archived: false,
        place: Place::Column(format!("\"{}\"", shown.key)),
    })
}

/// The linked tables: whether there is anything in them.
fn parts(record: &RecordType) -> impl Iterator<Item = Information> {
    record.table.parts.iter().filter_map(|shown| {
        let PartLook::Table(names) = shown.look else {
            return None;
        };
        let mut parts = record.object.parts.iter();
        let part = parts.find(|part| part.field == shown.field)?;
        Some(Information {
            key: part.field.to_owned(),
            labels: names.into(),
            kind: Kind::Rows,
            list: None,
            choices: &[],
            archived: false,
            place: Place::Rows {
                table: part.table.to_owned(),
                owner: part.owner,
                column: "id",
            },
        })
    })
}

fn property(
    record: &RecordType,
    field: &Field,
    kind_of: impl Fn(&str) -> Kind,
) -> Option<Information> {
    let kind = match field.field_type {
        FieldType::Text => Kind::Text,
        FieldType::Number => Kind::Number,
        FieldType::Boolean => Kind::Boolean,
        FieldType::Date => Kind::Date,
        FieldType::List => kind_of(field.list.as_deref()?),
        // Several values that go together: no single one to compare.
        FieldType::Object => return None,
    };
    let place = match field.values_table(record.object.table) {
        Some(table) => Place::Rows {
            table,
            owner: "parent_id",
            column: "value",
        },
        None => Place::Column(format!("\"{}\"", field.column_name.as_ref()?)),
    };
    Some(Information {
        key: format!("{EXTENDED}{}", field.key),
        labels: field.labels.clone(),
        kind,
        list: field.list.clone(),
        choices: &[],
        archived: field.archived_at.is_some(),
        place,
    })
}

/// The key of a property, for an information that is one.
pub fn property_key(information: &str) -> Option<&str> {
    information.strip_prefix(EXTENDED)
}

/// A type of record for the screens.
#[derive(Serialize, TS)]
#[ts(export, rename = "GuardRecordType")]
pub struct TypeView {
    object: &'static str,
    /// One of them.
    one: Labels,
    /// Several.
    many: Labels,
    /// Permission needed to see them.
    read: &'static str,
    information: Vec<InformationView>,
    relations: Vec<RelationView>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "GuardInformation")]
struct InformationView {
    key: String,
    labels: Labels,
    kind: Kind,
    /// Those that go with it.
    comparisons: &'static [Comparison],
    list: Option<String>,
    choices: Vec<ChoiceView>,
    archived: bool,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "GuardChoice")]
struct ChoiceView {
    key: &'static str,
    labels: Labels,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "GuardRelation")]
struct RelationView {
    key: &'static str,
    labels: Labels,
    /// Type of record.
    to: &'static str,
    many: bool,
}

impl Catalogue {
    pub fn view(&self) -> Vec<TypeView> {
        let view = |record: &RecordType| {
            let information = self.all_of(record.object.name).iter();
            TypeView {
                object: record.object.name,
                one: record.object.names.into(),
                many: record.table.names.into(),
                read: record.table.read.name(),
                information: information.map(InformationView::from).collect(),
                relations: (record.relations.iter())
                    .map(|relation| RelationView {
                        key: relation.key,
                        labels: relation.names.into(),
                        to: relation.to,
                        many: relation.many,
                    })
                    .collect(),
            }
        };
        self.types().map(view).collect()
    }
}

impl From<&Information> for InformationView {
    fn from(information: &Information) -> Self {
        let choices = information.choices.iter().map(|choice| ChoiceView {
            key: choice.key,
            labels: choice.names.into(),
        });
        Self {
            key: information.key.clone(),
            labels: information.labels.clone(),
            kind: information.kind,
            comparisons: information.kind.comparisons(),
            list: information.list.clone(),
            choices: choices.collect(),
            archived: information.archived,
        }
    }
}

/// Permission to see a type of record.
pub fn read(record: &RecordType) -> Permission {
    record.table.read
}

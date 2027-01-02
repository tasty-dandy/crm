//! What a condition can be about: the information of each type of record, and
//! what it leads to, as the modules and the tenant made them.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use crm_kernel::culture::{Labels, Names};
use crm_kernel::events::{Column, Part, Properties};
use crm_kernel::measures::Measure;
use crm_kernel::records::{RecordType, Way};
use crm_kernel::structure::{Choices, FieldKind, PartLook, PartTable, Shown};
use crm_kernel::{Named, Permission, Result, TenantTx, countries, measures, report_readers};
use crm_schemas::{BusinessEvent, Field, FieldType};
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::model::Comparison;

/// Before the key of a property, to keep it apart from the columns.
const EXTENDED: &str = "extended.";
/// The same for what a table that links two records says of their link.
const LINK: &str = "link.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "InformationKind")]
pub enum Kind {
    Text,
    Number,
    /// A number of days, that may have a part of one.
    Duration,
    Date,
    Boolean,
    /// Among those of the program.
    Choice,
    Country,
    /// A value of a list.
    List,
    /// A value of a list where values contain others.
    Tree,
    /// A member.
    Person,
    Team,
    /// A file, or several.
    File,
    /// Rows of a linked table, such as addresses.
    Rows,
}

impl Kind {
    /// Type of its values in the database.
    pub fn sql(self) -> &'static str {
        match self {
            Self::Text | Self::Choice | Self::Country | Self::List | Self::Tree => "text",
            Self::Number | Self::Duration => "numeric",
            Self::Date => "date",
            Self::Boolean => "boolean",
            Self::Person | Self::Team | Self::File => "uuid",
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
    pub choices: Choices,
    /// A property put away: still there for the guards that have it.
    pub archived: bool,
    /// The property that it is, if the tenant added it.
    pub property: Option<Property>,
    /// The table that links two records tells it: it is about their link.
    pub of_link: bool,
    pub place: Place,
}

/// What the settings of the tenant call a property.
#[derive(Clone, Debug)]
pub struct Property {
    /// Of the type of record that has it.
    pub target: &'static str,
    pub key: String,
    pub id: Uuid,
    pub masked: Option<Masked>,
    /// A single row of each record has it at yes.
    pub only_one: bool,
}

/// Only the last characters of a property are told.
#[derive(Clone, Debug)]
pub struct Masked {
    pub shown: usize,
    /// The table that has the whole value.
    pub table: String,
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
    /// Worked out from the id of the record, with the rows that it reads: see [`measures`].
    Measure(Arc<str>, (&'static str, &'static str)),
}

impl Information {
    /// What gives it for the record with this id, if it is worked out.
    pub fn measured(&self, id: &str) -> Option<String> {
        match &self.place {
            Place::Measure(sql, _) => Some(measures::of(sql, id)),
            _ => None,
        }
    }

    pub fn is_measure(&self) -> bool {
        matches!(self.place, Place::Measure(..))
    }

    /// The column that tells it when a row of the records is told. `None` for the rows
    /// of a linked table.
    pub fn told_in(&self) -> Option<&str> {
        match &self.place {
            Place::Column(column) => Some(column),
            // The table of the values has the name that a column would.
            Place::Rows { table, .. } => {
                self.property.as_ref()?;
                Some(table.split_once('.')?.1.trim_matches('"'))
            }
            Place::Measure(..) => None,
        }
    }

    pub fn masked(&self) -> Option<&Masked> {
        self.property.as_ref()?.masked.as_ref()
    }

    /// There can be several values.
    pub fn several(&self) -> bool {
        matches!(self.place, Place::Rows { .. })
    }

    pub fn comparisons(&self) -> &'static [Comparison] {
        use Comparison::*;
        match (self.kind, self.several()) {
            // Part of a masked value would tell the rest, try after try.
            (Kind::Text, _) if self.masked().is_some() => &[Is, IsNot, OneOf, Empty, Filled],
            (Kind::Text, _) => &[Is, IsNot, Contains, OneOf, Empty, Filled],
            (Kind::Number | Kind::Date, _) => &[Is, IsNot, Above, Below, Between, Empty, Filled],
            // Nobody knows one to the second.
            (Kind::Duration, _) => &[Above, Below, Between, Empty, Filled],
            (Kind::Choice | Kind::Country | Kind::List, false) => {
                &[Is, IsNot, OneOf, Empty, Filled]
            }
            (Kind::Tree, false) => &[Is, IsNot, OneOf, Within, Empty, Filled],
            (Kind::Tree, true) => &[Contains, NotContains, OneOf, Within, Empty, Filled],
            (Kind::Choice | Kind::Country | Kind::List, true) => {
                &[Contains, NotContains, OneOf, Empty, Filled]
            }
            (Kind::Boolean, _) => &[Is],
            (Kind::Person | Kind::Team, _) => &[Me, Empty, Filled],
            (Kind::Rows | Kind::File, _) => &[Empty, Filled],
        }
    }

    /// The comparison that means the same here, for a guard made when a list
    /// could not have the same number of values: it goes on working.
    pub fn suited(&self, is: Comparison) -> Option<Comparison> {
        use Comparison::*;
        let same = match (self.kind, self.several(), is) {
            (Kind::List | Kind::Tree, true, Is) => Contains,
            (Kind::List | Kind::Tree, true, IsNot) => NotContains,
            (Kind::List | Kind::Tree, false, Contains) => Is,
            (Kind::List | Kind::Tree, false, NotContains) => IsNot,
            _ => is,
        };
        self.comparisons().contains(&same).then_some(same)
    }
}

impl From<Measure> for Information {
    fn from(one: Measure) -> Self {
        let (kind, choices) = match one.kind {
            measures::Kind::Step(steps) => (Kind::Choice, Choices::Tenant(steps)),
            measures::Kind::Duration => (Kind::Duration, Choices::NONE),
            measures::Kind::Flag => (Kind::Boolean, Choices::NONE),
            measures::Kind::Text => (Kind::Text, Choices::NONE),
            measures::Kind::Number => (Kind::Number, Choices::NONE),
        };
        Self {
            key: one.key,
            labels: one.labels,
            kind,
            list: None,
            choices,
            archived: false,
            property: None,
            of_link: false,
            place: Place::Measure(one.sql, one.reads),
        }
    }
}

/// The information that has this key.
pub fn find<'a>(all: &'a [Information], key: &str) -> std::result::Result<&'a Information, Reason> {
    let mut all = all.iter();
    all.find(|information| information.key == key)
        .ok_or_else(|| Reason::UnknownInformation {
            key: key.to_owned(),
        })
}

/// What a type of record leads to: other records, or the rows of a table linked
/// to it.
#[derive(Clone, Debug)]
pub struct Link {
    pub key: &'static str,
    pub labels: Labels,
    /// One of what is there.
    pub one: Labels,
    pub many: bool,
    pub via: Via,
    /// Of what is there.
    pub information: Vec<Information>,
    /// The field of the tenant that makes it, if one does.
    pub field: Option<Property>,
    /// This field was put away: still there for the paths that go through it.
    pub archived: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Via {
    Records {
        /// Type of what is there.
        object: &'static str,
        table: &'static str,
        /// Needed to see them.
        read: Permission,
        way: Way,
    },
    /// Whoever sees the record sees them.
    Rows {
        table: &'static str,
        owner: &'static str,
    },
    /// The record that a row of a linked table belongs to. Whoever sees the row sees it, and
    /// it counts even archived: the row does not change with it.
    Owner {
        table: &'static str,
        /// The column of the row that leads to it.
        column: &'static str,
    },
}

/// A table linked to a type of record: conditions can be about one of its rows, for what
/// only some of them have.
#[derive(Clone, Debug)]
pub struct RowType {
    /// Its name in the schemas. The guards about its rows have it as their object.
    pub target: &'static str,
    table: &'static str,
    /// The column that leads to the record, and the table of this one.
    owner: &'static str,
    of: &'static str,
    /// Needed to see the records.
    read: Permission,
    one: Labels,
    many: Labels,
}

/// Where the records, or the rows, that conditions are about are. The query calls them `t`.
pub struct Site {
    pub table: &'static str,
    pub read: Permission,
    /// For those that are not archived, and for those that the person sees.
    pub open: String,
    pub seen: String,
}

/// Key of the way from a row to its record.
const RECORD: &str = "record";

/// An event that the tenant made: conditions can be about its fields, for what knows one
/// that was sent.
#[derive(Clone, Debug)]
pub struct SentType {
    /// Key of the event.
    pub key: String,
    /// Name of its fields in the schemas. The guards about it have it as their object.
    pub target: &'static str,
    pub labels: Labels,
}

/// Whose records are seen.
enum Seen {
    Of(Vec<Uuid>),
    /// Those of the people that this permission gives to whoever reads, asked in the SQL.
    Asked(Permission),
}

/// Everything that conditions can be about in the database of a tenant.
#[derive(Default)]
pub struct Catalogue {
    types: Arc<[RecordType]>,
    rows: Vec<RowType>,
    events: Vec<SentType>,
    information: HashMap<&'static str, Vec<Information>>,
    links: HashMap<&'static str, Vec<Link>>,
    /// Those that the fields of the tenant make: see [`Catalogue::ways`].
    by_fields: HashMap<&'static str, Vec<Link>>,
    /// The tables whose records the person does not all see: the column of the
    /// one in charge, and those whose records are seen.
    owners: HashMap<&'static str, (&'static str, Seen)>,
    /// See [`Catalogue::for_readers`].
    for_readers: bool,
    /// Those below are only there if they were asked for.
    values: HashMap<String, HashSet<String>>,
    countries: HashSet<String>,
}

impl Catalogue {
    pub async fn load(tx: &mut TenantTx) -> Result<Self> {
        let types = tx.records().await?;
        let properties = crm_schemas::fields_by_target(tx).await?;
        let trees = crm_schemas::trees(tx).await?;
        let kind_of = |list: &str| kind_of(&trees, list);
        let added = Added {
            fields: &properties,
            trees: &trees,
        };
        let mut measured = measures::all(tx).await?;
        let mut information = HashMap::new();
        for record in types.iter() {
            let object = record.object;
            let of = Native {
                columns: object.fields,
                links: object.links,
                lists: &record.lists,
                table: object.table,
            };
            let mut found = of.all(record.table.fields, kind_of);
            found.extend(parts(record));
            found.extend(added.of(object.table, object.properties.as_ref()));
            // Last: see `all_of`.
            found.extend(
                measured
                    .remove(object.name)
                    .into_iter()
                    .flatten()
                    .map(Information::from),
            );
            information.insert(object.name, found);
        }
        let mut links: HashMap<_, _> = (types.iter())
            .map(|record| {
                let links = links(record, &types, &information, &added);
                (record.object.name, links)
            })
            .collect();
        let mut rows = Vec::new();
        for record in types.iter() {
            for (part, shown) in with_rows(record) {
                let Some(target) = part.properties.as_ref().map(|one| one.target) else {
                    continue;
                };
                rows.push(RowType::new(record, part, shown, target));
                let ways = from_rows(record, part, shown, &types, &information);
                links.insert(target, ways);
                information.insert(target, of_part(record, part, shown, &added));
            }
        }
        let by_fields = by_fields(&types, &properties);
        let owners = types.iter().filter_map(|record| {
            let assignment = record.in_charge?;
            let owners = tx.owners_seen(assignment.read)?;
            Some((record.object.table, (assignment.column, Seen::Of(owners))))
        });
        let owners = owners.collect();
        let mut events = Vec::new();
        // Most companies have none.
        if properties
            .keys()
            .any(|target| crm_schemas::event_in(target).is_some())
        {
            for event in crm_schemas::business_events(tx).await? {
                let event = SentType::from(event);
                information.insert(event.target, added.of_event(event.target));
                events.push(event);
            }
        }
        Ok(Self {
            types,
            rows,
            events,
            information,
            links,
            by_fields,
            owners,
            for_readers: false,
            values: HashMap::new(),
            countries: HashSet::new(),
        })
    }

    /// The same with the values of the lists, to check new conditions.
    pub async fn load_with_values(tx: &mut TenantTx) -> Result<Self> {
        let mut catalogue = Self::load(tx).await?;
        catalogue.values = crm_schemas::value_keys(tx).await?;
        catalogue.countries = countries::codes(tx).await?;
        Ok(catalogue)
    }

    /// Whether a key is among those that an information can have.
    pub fn has_value(&self, information: &Information, key: &str) -> bool {
        match information.kind {
            Kind::Choice => information.choices.keys().any(|known| known == key),
            Kind::Country => self.countries.contains(key),
            _ => {
                let list = information.list.as_ref();
                let values = list.and_then(|list| self.values.get(list));
                values.is_some_and(|keys| keys.contains(key))
            }
        }
    }

    pub fn records(&self) -> &[RecordType] {
        &self.types
    }

    /// What a type of record leads to.
    pub fn links(&self, object: &str) -> &[Link] {
        self.links.get(object).map_or(&[], Vec::as_slice)
    }

    pub fn record(&self, object: &str) -> std::result::Result<&RecordType, Reason> {
        let mut types = self.types.iter();
        let found = types.find(|record| record.object.name == object);
        found.ok_or(Reason::UnknownRecordType)
    }

    /// The same for the views that people read with accounts of their own in the database: see
    /// [`crm_kernel::report_readers`]. What each one may see is not known here: the SQL asks
    /// for it each time that it runs. To load with every right.
    pub fn for_readers(self) -> Self {
        let owners = self.types.iter().filter_map(|record| {
            let assignment = record.in_charge?;
            let seen = Seen::Asked(assignment.read);
            Some((record.object.table, (assignment.column, seen)))
        });
        let owners = owners.collect();
        Self {
            owners,
            for_readers: true,
            ..self
        }
    }

    /// The condition for whoever reads to have a permission, if only the SQL can tell.
    pub fn allowed(&self, permission: Permission) -> Option<String> {
        self.for_readers
            .then(|| report_readers::allowed(permission.name()))
    }

    /// The condition for a row of a table of records, under this name, to be seen
    /// by the person. `None` if they see them all.
    pub fn seen(&self, table: &str, row: &str) -> Option<String> {
        let (column, seen) = self.owners.get(table)?;
        match seen {
            Seen::Of(owners) => {
                let owners: Vec<_> = owners.iter().map(|id| format!("'{id}'")).collect();
                let owners = owners.join(", ");
                Some(format!(
                    "(COALESCE({row}.\"{column}\" = ANY (ARRAY[{owners}]::uuid[]), false)
              OR {row}.id IN (SELECT {table}_open()))"
                ))
            }
            Seen::Asked(read) => Some(report_readers::seen(read.name(), table, column, row)),
        }
    }

    /// The tables whose records are not all seen by everyone.
    pub fn with_owners(&self) -> impl Iterator<Item = &'static str> {
        self.owners.keys().copied()
    }

    pub fn events(&self) -> &[SentType] {
        &self.events
    }

    /// All that conditions can be about, each with what one of them is called.
    pub fn about(&self) -> impl Iterator<Item = (&str, Labels)> {
        let types = self.types.iter().map(|one| one.object);
        let types = types.map(|one| (one.name, one.names.into()));
        let rows = self.rows.iter().map(|one| (one.target, one.one.clone()));
        let events = self.events.iter();
        let events = events.map(|one| (one.target, one.labels.clone()));
        types.chain(rows).chain(events)
    }

    /// The one with this key.
    pub fn event(&self, key: &str) -> Option<&SentType> {
        self.events.iter().find(|event| event.key == key)
    }

    /// Whether conditions can be about this: a type of record, the rows of a linked table, or
    /// an event.
    pub fn knows(&self, object: &str) -> std::result::Result<(), Reason> {
        let is_event = self.events.iter().any(|event| event.target == object);
        match is_event || self.row_type(object).is_some() {
            true => Ok(()),
            false => self.record(object).map(drop),
        }
    }

    fn row_type(&self, target: &str) -> Option<&RowType> {
        self.rows.iter().find(|rows| rows.target == target)
    }

    /// Where to look for what conditions are about. Nowhere for an event.
    pub fn site(&self, object: &str) -> std::result::Result<Site, Reason> {
        let all = || "true".to_owned();
        let Some(rows) = self.row_type(object) else {
            let record = self.record(object)?;
            let table = record.object.table;
            return Ok(Site {
                table,
                read: read(record),
                open: "t.archived_at IS NULL".to_owned(),
                seen: self.seen(table, "t").unwrap_or_else(all),
            });
        };
        let RowType {
            table, owner, of, ..
        } = *rows;
        let record = |condition: &str| {
            format!("EXISTS (SELECT FROM {of} o WHERE o.id = t.\"{owner}\" AND {condition})")
        };
        Ok(Site {
            table,
            read: rows.read,
            open: record("o.archived_at IS NULL"),
            seen: self.seen(of, "o").map_or_else(all, |seen| record(&seen)),
        })
    }

    /// What its records say themselves: what can be read there, copied and followed.
    pub fn all_of(&self, object: &str) -> &[Information] {
        let all = self.known_of(object);
        let measured = all.iter().position(Information::is_measure);
        &all[..measured.unwrap_or(all.len())]
    }

    /// The same, with what the modules work out about them: see [`measures`]. It is all
    /// that conditions can be about, and that a widget can show.
    pub fn known_of(&self, object: &str) -> &[Information] {
        self.information.get(object).map_or(&[], Vec::as_slice)
    }

    pub fn link(&self, object: &str, key: &str) -> std::result::Result<&Link, Reason> {
        let mut links = self.links(object).iter();
        links
            .find(|link| link.key == key)
            .ok_or_else(|| Reason::UnknownRelation {
                key: key.to_owned(),
            })
    }
}

impl Catalogue {
    /// Everything that a path can go through: the relations of the modules, then
    /// what the links of the objects of the tenant lead to, both ways. Conditions
    /// only know the first ones.
    pub fn ways(&self, object: &str) -> impl Iterator<Item = &Link> {
        let by_fields = self.by_fields.get(object).into_iter().flatten();
        self.links(object).iter().chain(by_fields)
    }

    pub fn way(&self, object: &str, key: &str) -> std::result::Result<&Link, Reason> {
        let mut ways = self.ways(object);
        ways.find(|link| link.key == key)
            .ok_or_else(|| Reason::UnknownRelation {
                key: key.to_owned(),
            })
    }
}

impl RowType {
    fn new(
        record: &RecordType,
        part: &'static Part,
        shown: &PartTable,
        target: &'static str,
    ) -> Self {
        let record_names = record.object.names;
        let of = |names: Names| {
            Labels::in_each(|language| {
                let record = record_names.get(language);
                format!("{} ({record})", names.get(language))
            })
        };
        Self {
            target,
            table: part.table,
            owner: part.owner,
            of: record.object.table,
            read: read(record),
            one: of(part.names),
            many: of(shown.look.names()),
        }
    }
}

/// The linked tables of a type of record that can have any number of rows.
fn with_rows(
    record: &RecordType,
) -> impl Iterator<Item = (&'static Part, &'static PartTable)> + use<> {
    let (parts, shown) = (record.object.parts, record.table.parts);
    shown.iter().filter_map(move |shown| {
        let any = matches!(shown.look, PartLook::Table(_) | PartLook::Relation { .. });
        let part = parts.iter().find(|part| part.field == shown.field)?;
        any.then_some((part, shown))
    })
}

/// What a row of a linked table leads to: its record, and the one at the other end of a link.
fn from_rows(
    record: &RecordType,
    part: &'static Part,
    shown: &PartTable,
    types: &[RecordType],
    information: &HashMap<&'static str, Vec<Information>>,
) -> Vec<Link> {
    let known = |object: &str| information.get(object).cloned().unwrap_or_default();
    let names = Labels::from(record.object.names);
    let mut ways = vec![Link {
        key: RECORD,
        labels: names.clone(),
        one: names,
        many: false,
        via: Via::Owner {
            table: record.object.table,
            column: part.owner,
        },
        information: known(record.object.name),
        field: None,
        archived: false,
    }];
    let PartLook::Relation { to: column, .. } = shown.look else {
        return ways;
    };
    let mut leads = part.links.iter();
    let to = leads.find(|(key, _)| *key == column);
    let to = to.and_then(|(_, to)| types.iter().find(|one| one.object.name == *to));
    ways.extend(to.map(|to| Link {
        key: column,
        labels: to.object.names.into(),
        one: to.object.names.into(),
        many: false,
        via: Via::Records {
            object: to.object.name,
            table: to.object.table,
            read: read(to),
            way: Way::Column(column),
        },
        information: known(to.object.name),
        field: None,
        archived: false,
    }));
    ways
}

impl From<BusinessEvent> for SentType {
    fn from(event: BusinessEvent) -> Self {
        Self {
            target: lasting(event.target()),
            key: event.key,
            labels: event.labels,
        }
    }
}

fn kind_of(trees: &[String], list: &str) -> Kind {
    match trees.iter().any(|tree| tree == list) {
        true => Kind::Tree,
        false => Kind::List,
    }
}

/// What the tenant added.
struct Added<'a> {
    /// By target.
    fields: &'a HashMap<String, Vec<Field>>,
    /// The lists where values contain others.
    trees: &'a [String],
}

impl Added<'_> {
    /// To the rows of a table: records, or what is linked to them.
    fn of(&self, table: &str, properties: Option<&Properties>) -> Vec<Information> {
        let Some(target) = properties.map(|properties| properties.target) else {
            return Vec::new();
        };
        let fields = self.fields.get(target).into_iter().flatten();
        fields
            .filter_map(|field| self.one(table, target, field))
            .collect()
    }

    /// To an event. No table has its values: they are always read as if they were typed.
    fn of_event(&self, target: &'static str) -> Vec<Information> {
        let fields = self.fields.get(target).into_iter().flatten();
        let fields = fields.filter_map(|field| {
            let place = match field.multiple {
                true => Place::Rows {
                    table: String::new(),
                    owner: "parent_id",
                    column: "value",
                },
                false => Place::Column(String::new()),
            };
            self.placed("", target, field, place)
        });
        fields.collect()
    }

    fn one(&self, table: &str, target: &'static str, field: &Field) -> Option<Information> {
        let place = match field.values_table(table) {
            Some(table) => Place::Rows {
                table,
                owner: "parent_id",
                column: "value",
            },
            None => Place::Column(field.column_name.clone()?),
        };
        self.placed(table, target, field, place)
    }

    fn placed(
        &self,
        table: &str,
        target: &'static str,
        field: &Field,
        place: Place,
    ) -> Option<Information> {
        let kind = match field.field_type {
            FieldType::Text => Kind::Text,
            FieldType::Number => Kind::Number,
            FieldType::Boolean => Kind::Boolean,
            FieldType::Date => Kind::Date,
            FieldType::List => kind_of(self.trees, field.list.as_deref()?),
            // Another record, or several values that go together: no single one
            // to compare.
            FieldType::Link => match field.names()? {
                Named::Member => Kind::Person,
                Named::Team => Kind::Team,
            },
            FieldType::File => Kind::File,
            FieldType::Object => return None,
        };
        Some(Information {
            key: format!("{EXTENDED}{}", field.key),
            labels: field.labels.clone(),
            kind,
            list: field.list.clone(),
            choices: Choices::NONE,
            archived: field.archived_at.is_some(),
            property: Some(Property {
                target,
                key: field.key.clone(),
                id: field.id,
                masked: field.shown().map(|shown| Masked {
                    shown,
                    table: table.to_owned(),
                }),
                only_one: field.only_one,
            }),
            of_link: false,
            place,
        })
    }
}

/// What a module tells of the columns of a table.
struct Native<'a> {
    columns: &'static [Column],
    links: &'static [(&'static str, &'static str)],
    lists: &'a [(&'static str, &'static str, &'static str)],
    table: &'static str,
}

impl Native<'_> {
    fn all(&self, shown: &[Shown], kind_of: impl Fn(&str) -> Kind) -> Vec<Information> {
        let shown = shown.iter();
        shown.filter_map(|one| self.one(one, &kind_of)).collect()
    }

    fn one(&self, shown: &Shown, kind_of: impl Fn(&str) -> Kind) -> Option<Information> {
        let mut columns = self.columns.iter();
        let column = columns.find(|column| column.key == shown.key)?;
        let mut lists = self.lists.iter();
        let list = lists.find(|(table, key, _)| *table == self.table && *key == shown.key);
        let list = list.map(|(.., list)| *list);
        let kind = match (shown.kind, list) {
            (_, Some(list)) => kind_of(list),
            (FieldKind::Text | FieldKind::Url, _) => Kind::Text,
            (FieldKind::Number, _) => Kind::Number,
            (FieldKind::Date, _) => Kind::Date,
            (FieldKind::Boolean, _) => Kind::Boolean,
            (FieldKind::Choice, _) => Kind::Choice,
            (FieldKind::Country, _) => Kind::Country,
            (FieldKind::Object, _) if self.links.contains(&(shown.key, "user")) => Kind::Person,
            // Another record is reached by a relation.
            (FieldKind::Object | FieldKind::Value, _) => return None,
        };
        Some(Information {
            key: shown.key.to_owned(),
            labels: column.names.into(),
            kind,
            list: list.map(str::to_owned),
            choices: shown.choices.into(),
            archived: false,
            property: None,
            of_link: false,
            place: Place::Column(shown.key.to_owned()),
        })
    }
}

/// What the rows of a table linked to these records say.
fn of_part(record: &RecordType, part: &Part, shown: &PartTable, added: &Added) -> Vec<Information> {
    let native = Native {
        columns: part.columns,
        links: part.links,
        lists: &record.lists,
        table: part.table,
    };
    let mut found = native.all(shown.fields, |list| kind_of(added.trees, list));
    found.extend(added.of(part.table, part.properties.as_ref()));
    found
}

/// Whether there is anything in the linked tables: all that can be asked of them
/// where relations cannot be followed.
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
            choices: Choices::NONE,
            archived: false,
            property: None,
            of_link: false,
            place: Place::Rows {
                table: part.table.to_owned(),
                owner: part.owner,
                column: "id",
            },
        })
    })
}

fn links(
    record: &RecordType,
    types: &[RecordType],
    information: &HashMap<&'static str, Vec<Information>>,
    added: &Added,
) -> Vec<Link> {
    let relations = record.relations.iter().filter_map(|relation| {
        let to = types.iter().find(|to| to.object.name == relation.to)?;
        let mut information = information.get(relation.to).cloned().unwrap_or_default();
        if let Way::Table { name, .. } = relation.way {
            information.extend(of_link(types, name, added));
        }
        Some(Link {
            key: relation.key,
            labels: relation.names.into(),
            one: to.object.names.into(),
            many: relation.many,
            via: Via::Records {
                object: to.object.name,
                table: to.object.table,
                read: read(to),
                way: relation.way,
            },
            information,
            field: None,
            archived: false,
        })
    });
    let rows = record.table.parts.iter().filter_map(|shown| {
        let PartLook::Table(names) = shown.look else {
            return None;
        };
        let mut parts = record.object.parts.iter();
        let part = parts.find(|part| part.field == shown.field)?;
        Some(Link {
            key: part.field,
            labels: names.into(),
            one: part.names.into(),
            many: true,
            via: Via::Rows {
                table: part.table,
                owner: part.owner,
            },
            information: of_part(record, part, shown, added),
            field: None,
            archived: false,
        })
    });
    relations.chain(rows).collect()
}

/// The same text for as long as the program runs, kept once.
fn lasting(text: String) -> &'static str {
    static KNOWN: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(Mutex::default);
    // Nothing can be left half-written there.
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(text) = known.get(text.as_str()) {
        return text;
    }
    let text: &'static str = Box::leak(text.into_boxed_str());
    known.insert(text);
    text
}

/// The key of the way back from what a field leads to starts with the type of the
/// records that have the field: this one, if it is such a key.
pub fn way_back_from(key: &str) -> Option<&str> {
    Some(key.split_once(':').and(key.rsplit_once('.'))?.0)
}

/// What the links in the records of the tenant lead to, and the way back.
fn by_fields(
    types: &[RecordType],
    properties: &HashMap<String, Vec<Field>>,
) -> HashMap<&'static str, Vec<Link>> {
    let mut ways: HashMap<_, Vec<Link>> = HashMap::new();
    for record in types {
        let Some(target) = record.object.properties.as_ref().map(|p| p.target) else {
            continue;
        };
        let fields = properties.get(target).into_iter().flatten();
        let fields: Vec<_> = fields
            .filter(|field| field.field_type == FieldType::Link)
            .filter_map(|field| {
                let to = field.target.as_deref()?;
                let is = |one: &&RecordType| {
                    let properties = one.object.properties.as_ref();
                    properties.is_some_and(|properties| properties.target == to)
                };
                let to = types.iter().find(is)?;
                Some((field, to))
            })
            .collect();
        for (field, to) in &fields {
            let Some(column) = field.column_name.clone() else {
                continue;
            };
            let column = lasting(column);
            // Those that lead to several have their links in a table.
            let values = field.values_table(record.object.table).map(lasting);
            let (many, there, back) = match values {
                Some(name) => (
                    true,
                    Way::Table {
                        name,
                        from: "parent_id",
                        to: "value",
                    },
                    Way::Table {
                        name,
                        from: "value",
                        to: "parent_id",
                    },
                ),
                None => (false, Way::Column(column), Way::Back(column)),
            };
            let link = |key: String, labels, to: &RecordType, many, way| Link {
                key: lasting(key),
                labels,
                one: to.object.names.into(),
                many,
                via: Via::Records {
                    object: to.object.name,
                    table: to.object.table,
                    read: read(to),
                    way,
                },
                information: Vec::new(),
                field: Some(Property {
                    target,
                    key: field.key.clone(),
                    id: field.id,
                    masked: None,
                    only_one: false,
                }),
                archived: field.archived_at.is_some(),
            };
            let key = format!("{EXTENDED}{}", field.key);
            let one = link(key, field.labels.clone(), to, many, there);
            ways.entry(record.object.name).or_default().push(one);
            let same = |other: &&(&Field, &RecordType)| other.1.object.name == to.object.name;
            let alone = fields.iter().filter(same).count() == 1;
            let names = Labels::from(record.table.names);
            let labels = names.iter().map(|(language, name)| {
                let field = field.labels.get(language).filter(|_| !alone);
                let whole = field.map(|field| format!("{name} – {field}"));
                (language, whole.unwrap_or_else(|| name.to_owned()))
            });
            let key = format!("{}.{}", record.object.name, field.key);
            let back = link(key, labels.collect(), record, true, back);
            ways.entry(to.object.name).or_default().push(back);
        }
    }
    ways
}

/// What the table that links two records says of their link, such as a job title.
fn of_link(types: &[RecordType], table: &str, added: &Added) -> Vec<Information> {
    for record in types {
        let mut parts = record.object.parts.iter();
        let Some(part) = parts.find(|part| part.table == table) else {
            continue;
        };
        let mut shown = record.table.parts.iter();
        let Some(shown) = shown.find(|shown| shown.field == part.field) else {
            continue;
        };
        let found = of_part(record, part, shown, added).into_iter();
        return found
            .map(|information| Information {
                key: format!("{LINK}{}", information.key),
                of_link: true,
                ..information
            })
            .collect();
    }
    Vec::new()
}

/// Permission to see a type of record.
pub fn read(record: &RecordType) -> Permission {
    record.table.read
}

/// A type of record for the screens, or an event that the tenant made.
#[derive(Serialize, TS)]
#[ts(export, rename = "GuardRecordType")]
pub struct TypeView {
    object: &'static str,
    /// Nothing is there to try the conditions on: they are about what an event says.
    is_event: bool,
    /// They are about the rows of a linked table, that have no name of their own to choose
    /// one to try them on.
    is_row: bool,
    /// One of them.
    one: Labels,
    /// Several.
    many: Labels,
    /// Permission needed to see them.
    read: &'static str,
    information: Vec<InformationView>,
    relations: Vec<LinkView>,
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
    key: String,
    labels: Labels,
}

/// Records of another type, or the rows of a table linked to these ones.
#[derive(Serialize, TS)]
#[ts(export, rename = "GuardRelation")]
struct LinkView {
    key: &'static str,
    labels: Labels,
    /// One of what is there.
    one: Labels,
    many: bool,
    /// Of what is there.
    information: Vec<InformationView>,
}

impl Catalogue {
    pub fn view(&self) -> Vec<TypeView> {
        let relations = |object: &str| {
            let links = self.links(object).iter();
            let links = links.map(|link| LinkView {
                key: link.key,
                labels: link.labels.clone(),
                one: link.one.clone(),
                many: link.many,
                information: views(&link.information),
            });
            links.collect()
        };
        let view = |record: &RecordType| TypeView {
            object: record.object.name,
            is_event: false,
            is_row: false,
            one: record.object.names.into(),
            many: record.table.names.into(),
            read: record.table.read.name(),
            information: views(self.known_of(record.object.name)),
            relations: relations(record.object.name),
        };
        let rows = self.rows.iter().map(|rows| TypeView {
            object: rows.target,
            is_event: false,
            is_row: true,
            one: rows.one.clone(),
            many: rows.many.clone(),
            read: rows.read.name(),
            information: views(self.known_of(rows.target)),
            relations: relations(rows.target),
        });
        let events = self.events.iter().map(|event| TypeView {
            object: event.target,
            is_event: true,
            is_row: false,
            one: event.labels.clone(),
            many: event.labels.clone(),
            read: Permission::Member.name(),
            information: views(self.known_of(event.target)),
            relations: Vec::new(),
        });
        let types = self.types.iter().map(view);
        types.chain(rows).chain(events).collect()
    }
}

fn views(information: &[Information]) -> Vec<InformationView> {
    information.iter().map(InformationView::from).collect()
}

impl From<&Information> for InformationView {
    fn from(information: &Information) -> Self {
        let choices = information.choices.iter().map(|(key, labels)| ChoiceView {
            key: key.to_owned(),
            labels,
        });
        Self {
            key: information.key.clone(),
            labels: information.labels.clone(),
            kind: information.kind,
            comparisons: information.comparisons(),
            list: information.list.clone(),
            choices: choices.collect(),
            archived: information.archived,
        }
    }
}

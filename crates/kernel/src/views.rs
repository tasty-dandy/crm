//! What a list and a page tell of the records of a type: their columns, their filters and
//! what they are made of. It is only told here. The screens and the programs that work for
//! someone read the same thing, so a column that changes does for all of them.
//!
//! Modules give raw values: the key of a value of a list, the id of a record or of a
//! person. Whoever answers finds their names, for those that the person sees.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::culture::{Labels, Names};
use crate::events::{self, link_of};
use crate::measures::{self, Measure};
use crate::records::RecordType;
use crate::structure::{Choices, FieldKind, Shown};
use crate::{Error, Result, TenantTx};

/// A value of a record, and how to read it.
#[derive(Clone, Debug)]
pub struct Column {
    /// Never changes.
    pub key: String,
    pub labels: Labels,
    pub kind: Kind,
    /// The value is a list.
    pub many: bool,
    /// Key of the property that it is, when the tenant added it.
    pub property: Option<String>,
    /// The id of this property, there or inside a group.
    pub added: Option<Uuid>,
    /// The fields of the program that it tells: the full name of their table, and their key.
    /// Those of a record or of a person that it names are not among them.
    pub about: Vec<(String, String)>,
    /// What gives it is not one of the fields of the record: see [`crate::measures`].
    pub measured: bool,
    /// A list only has it when the tenant chose it.
    pub extra: bool,
}

#[derive(Clone, Debug)]
pub enum Kind {
    Text,
    Url,
    Number,
    /// A number of days, that may have a part of one.
    Duration,
    Boolean,
    /// A day.
    Date,
    /// A day and a time.
    Moment,
    /// Among those of the program.
    Choice(Choices),
    /// The value of a list of the tenant, by the key of this one.
    List(String),
    Country,
    Person,
    Team,
    /// The id of a record, with the name of its type.
    Record(String),
    /// The id of a file.
    File,
    /// Several values together.
    Group(Vec<Column>),
    /// A name in several languages.
    Labels,
    /// Something of the settings: its `key` and its `labels`.
    Named,
    /// Given as it is.
    Raw,
}

impl Column {
    pub fn new(key: impl Into<String>, labels: impl Into<Labels>, kind: Kind) -> Self {
        Self {
            key: key.into(),
            labels: labels.into(),
            kind,
            many: false,
            property: None,
            added: None,
            about: Vec::new(),
            measured: false,
            extra: false,
        }
    }

    /// Says which fields of the program it tells.
    pub fn about(mut self, table: &str, keys: &[&str]) -> Self {
        let fields = keys.iter().map(|key| (table.to_owned(), (*key).to_owned()));
        self.about.extend(fields);
        self
    }

    pub fn many(mut self) -> Self {
        self.many = true;
        self
    }
}

/// How the records of a type are listed, and what is at the top of the page of one.
#[derive(Debug, Default)]
pub struct Listing {
    /// In the order of the screen.
    pub columns: Vec<Column>,
    /// Besides the search by name and the archived ones, which all of them have.
    pub filters: Vec<Column>,
    /// The first one is the usual one.
    pub sorts: Vec<Sort>,
    pub head: Vec<Column>,
}

#[derive(Clone, Debug)]
pub struct Sort {
    /// A column, after a « - » for the last ones first.
    pub key: String,
    pub labels: Labels,
}

impl Sort {
    pub fn new(key: impl Into<String>, names: impl Into<Labels>) -> Self {
        Self {
            key: key.into(),
            labels: names.into(),
        }
    }
}

/// Which records to list. All of it was checked with the [`Listing`].
#[derive(Debug, Default)]
pub struct Asked {
    pub search: Option<String>,
    /// By the key of the filter.
    pub filters: BTreeMap<String, String>,
    pub archived: bool,
    /// Only those with a value that does not respect what this property asks.
    pub off_rule: Option<Uuid>,
    /// Only those that a calculated field comes from: its id, then that of its record.
    pub counted_by: Option<String>,
    /// Key of a guard that they meet, for the person who asks.
    pub guard: Option<String>,
    /// This one alone, if the others keep it.
    pub only: Option<Uuid>,
    /// One of the sorts, the usual one otherwise.
    pub sort: Option<String>,
    pub page: Page,
}

impl Asked {
    pub fn text(&self, filter: &str) -> Option<String> {
        self.filters.get(filter).cloned()
    }

    pub fn id(&self, filter: &str) -> Result<Option<Uuid>> {
        let id = self.filters.get(filter).map(|id| id.parse()).transpose();
        id.map_err(|_| Error::Internal(format!("{filter} was not checked")))
    }
}

/// A part of the lines.
#[derive(Clone, Copy, Debug, Default)]
pub struct Page {
    pub limit: i64,
    pub offset: i64,
}

impl Page {
    /// Its part of lines that are all there.
    pub fn of<T>(self, lines: Vec<T>) -> Vec<T> {
        let many = |number| usize::try_from(number).unwrap_or(0);
        let lines = lines.into_iter().skip(many(self.offset));
        lines.take(many(self.limit)).collect()
    }
}

#[derive(Debug)]
pub struct Line {
    /// `None` for what nobody can name again, such as a total.
    pub id: Option<Uuid>,
    /// By the key of the column. One that is missing is empty.
    pub values: Map<String, Value>,
}

/// Some lines, and how many there are in all.
#[derive(Debug, Default)]
pub struct Lines {
    pub lines: Vec<Line>,
    pub total: i64,
}

/// What a module shows in a part of the page of a record.
#[derive(Debug)]
pub enum Part {
    /// Some information about it.
    Fields(Vec<Column>, Map<String, Value>),
    Lines(Table),
}

/// Lines that belong to a record.
#[derive(Debug, Default)]
pub struct Table {
    /// Type of the records that the lines are, if they have a page.
    pub object: Option<&'static str>,
    pub columns: Vec<Column>,
    pub lines: Lines,
}

/// A record, without what the parts of its page tell.
#[derive(Debug)]
pub struct Sheet {
    pub name: String,
    pub version: i32,
    pub in_charge: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub archived_at: Option<DateTime<Utc>>,
    /// By the key of the columns of [`Listing::head`].
    pub values: Map<String, Value>,
}

/// What a widget that a module supplies has: see [`crate::screens::Supplied`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    /// The properties that the tenant gave to the record.
    Properties,
    /// Who is in charge.
    Owner,
    History,
    /// What its module gives: see [`crate::Module::part`].
    Part,
}

/// How a type of record is listed. Not found for one that has no list.
pub async fn listing(tx: &mut TenantTx, object: &str) -> Result<Listing> {
    for module in tx.settings().modules() {
        if let Some(mut listing) = module.listing(tx, object).await? {
            let measures = measures::all(tx).await?.remove(object).unwrap_or_default();
            listing.measure(&measures);
            return Ok(listing);
        }
    }
    Err(Error::NotFound)
}

const LONGEST: Names = Names::new(
    "le plus long d'abord",
    "longest first",
    "el más largo primero",
    "längste zuerst",
    "il più lungo per primo",
);
const SHORTEST: Names = Names::new(
    "le plus court d'abord",
    "shortest first",
    "el más corto primero",
    "kürzeste zuerst",
    "il più breve per primo",
);

impl Listing {
    /// Adds what the modules work out about these records: where they are, and for how long.
    fn measure(&mut self, measures: &[Measure]) {
        for one in measures {
            let (kind, usual) = match &one.kind {
                measures::Kind::Step(steps) => (Kind::Choice(Choices::Tenant(steps.clone())), true),
                measures::Kind::Duration => (Kind::Duration, one.key.ends_with(measures::SINCE)),
                measures::Kind::Flag => (Kind::Boolean, false),
                measures::Kind::Text => (Kind::Text, false),
                measures::Kind::Number => (Kind::Number, false),
            };
            let column = Column {
                measured: true,
                extra: !usual,
                ..Column::new(&one.key, one.labels.clone(), kind)
            };
            if matches!(one.kind, measures::Kind::Duration) {
                for (way, names) in [("-", LONGEST), ("", SHORTEST)] {
                    let labels = Labels::in_each(|language| {
                        let any = || one.labels.iter().next().map(|(_, name)| name);
                        let name = one.labels.get(language).or_else(any);
                        format!("{} – {}", name.unwrap_or_default(), names.get(language))
                    });
                    self.sorts
                        .push(Sort::new(format!("{way}{}", one.key), labels));
                }
            } else if !matches!(one.kind, measures::Kind::Number) {
                self.filters.push(column.clone());
            }
            self.columns.push(column);
        }
        for one in measures {
            use measures::Kind::{Number, Step, Text};
            if matches!(one.kind, Step(_) | Text | Number) {
                self.sorts.push(Sort::new(&one.key, one.labels.clone()));
            }
        }
    }
}

/// Some records of a type, among those that the person sees.
pub async fn lines(tx: &mut TenantTx, object: &str, asked: &Asked) -> Result<Lines> {
    for module in tx.settings().modules() {
        if let Some(lines) = module.lines(tx, object, asked).await? {
            return Ok(lines);
        }
    }
    Err(Error::NotFound)
}

/// One of them, archived or not. Not found if the person does not see it.
pub async fn sheet(tx: &mut TenantTx, object: &str, id: Uuid) -> Result<Sheet> {
    for module in tx.settings().modules() {
        if let Some(sheet) = module.sheet(tx, object, id).await? {
            return Ok(sheet);
        }
    }
    Err(Error::NotFound)
}

/// What a supplied widget shows of a record that the person sees.
pub async fn part(
    tx: &mut TenantTx,
    key: &str,
    object: &str,
    id: Uuid,
    page: Page,
) -> Result<Part> {
    for module in tx.settings().modules() {
        if let Some(part) = module.part(tx, key, object, id, page).await? {
            return Ok(part);
        }
    }
    Err(Error::Internal(format!("no module tells what {key} shows")))
}

/// The types of record whose list is in the menu of every tenant, in order.
pub fn in_menu(tx: &TenantTx) -> Vec<&'static str> {
    let settings = tx.settings();
    let modules = settings.modules().iter();
    modules
        .flat_map(|module| module.in_menu())
        .copied()
        .collect()
}

/// The names of an event, when the program makes it.
pub fn event_names(tx: &TenantTx, kind: &str) -> Option<Names> {
    let settings = tx.settings();
    let mut events = settings.objects().flat_map(|object| object.events);
    events
        .find(|event| event.name() == kind)
        .map(|one| one.names)
}

/// The type of record with this name.
pub async fn record(tx: &mut TenantTx, object: &str) -> Result<RecordType> {
    let records = tx.records().await?;
    let mut records = records.iter();
    let record = records.find(|record| record.object.name == object);
    record.cloned().ok_or(Error::NotFound)
}

impl RecordType {
    /// Its own fields.
    pub fn own(&self) -> Vec<&'static str> {
        self.table.fields.iter().map(|shown| shown.key).collect()
    }

    /// One of them, named as the program does.
    pub fn column(&self, key: &str) -> Result<Column> {
        let object = self.object;
        let found = self.told(
            object.table,
            object.fields,
            object.links,
            self.table.fields,
            key,
        );
        found.ok_or_else(|| Error::Internal(format!("{} has no {key}", object.name)))
    }

    /// Those of the rows of a table that belong to it: those with names.
    pub fn part_columns(&self, table: &str) -> Vec<Column> {
        let mut parts = self.object.parts.iter();
        let Some(part) = parts.find(|part| part.table == table) else {
            return Vec::new();
        };
        let mut told = self.table.parts.iter();
        let shown = told.find(|told| told.field == part.field);
        let shown = shown.map_or(&[][..], |told| told.fields);
        let keys = shown.iter().map(|shown| shown.key);
        keys.filter_map(|key| self.told(table, part.columns, part.links, shown, key))
            .collect()
    }

    fn told(
        &self,
        table: &str,
        names: &[events::Column],
        links: events::Links,
        shown: &[Shown],
        key: &str,
    ) -> Option<Column> {
        let shown = shown.iter().find(|shown| shown.key == key)?;
        let names = names.iter().find(|column| column.key == key)?.names;
        let mut lists = self.lists.iter();
        let list = lists.find(|(of, column, _)| *of == table && *column == key);
        let kind = match (shown.kind, list, link_of(links, key)) {
            (_, Some((_, _, list)), _) => Kind::List((*list).to_owned()),
            (_, _, Some("user")) => Kind::Person,
            (_, _, Some(object)) => Kind::Record(object.to_owned()),
            (FieldKind::Number, ..) => Kind::Number,
            (FieldKind::Boolean, ..) => Kind::Boolean,
            (FieldKind::Date, ..) => Kind::Date,
            (FieldKind::Choice, ..) => Kind::Choice(shown.choices.into()),
            (FieldKind::Url, ..) => Kind::Url,
            (FieldKind::Country, ..) => Kind::Country,
            _ => Kind::Text,
        };
        Some(Column::new(key, names, kind).about(table, &[key]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_a_part_of_the_lines() {
        let page = |limit, offset| Page { limit, offset }.of(vec![1, 2, 3, 4, 5]);
        assert_eq!(page(2, 0), [1, 2]);
        assert_eq!(page(2, 4), [5]);
        assert!(page(2, 6).is_empty());
    }
}

//! What the places of a component can receive from a type of record: its
//! information as the guards know it, its whole name, the day it was added, and
//! what the rows linked to it say, those that link it to other records included.

use std::sync::Arc;

use crm_guards::{Catalogue, Information, Kind, Place, Property, Via};
use crm_kernel::culture::{Labels, Names};
use crm_kernel::measures;
use crm_kernel::records::Way;
use crm_kernel::structure::{Choices, PartLook};
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

use crate::path::Path;

/// Before those that every type of record has. No column can have it: it has a dot.
const NAME: &str = "record.name";
const ADDED: &str = "record.created_at";

/// The rows of a linked table that a value is made of, at most.
const MOST_ROWS: usize = 10;

pub struct Offer {
    pub key: String,
    pub labels: Labels,
    pub kind: Kind,
    /// Key of the list of its values.
    pub list: Option<String>,
    pub choices: Choices,
    /// Put away: still there for the widgets that have it.
    pub archived: bool,
    /// Of the tenant.
    pub property: Option<Property>,
    /// The yes or no that tells which row it is about: the billing address.
    pub ticked: Option<Property>,
    /// Full name of the table of the records.
    table: &'static str,
    source: Source,
}

enum Source {
    Column(String),
    /// Several columns that make a single text.
    Name(&'static [&'static str]),
    /// The day of a moment.
    Day(&'static str),
    /// Worked out from the id of the record: see [`measures`].
    Measure(Arc<str>),
    /// A column of the rows of a table that belong to the record by this other one.
    Rows {
        table: String,
        owner: &'static str,
        column: String,
        /// Of a table that links records: only the links that the path went through
        /// tell something. Nothing until the path is known.
        through: Option<String>,
    },
    /// The same of the only row that has a yes in the column `ticked`.
    Row {
        table: String,
        owner: &'static str,
        column: String,
        ticked: String,
    },
}

impl Offer {
    /// The fields of the program that it is: see [`crm_kernel::views::Column::about`].
    pub fn about(&self) -> Vec<(String, String)> {
        let own = |key: &str| (self.table.to_owned(), key.to_owned());
        match &self.source {
            _ if self.property.is_some() => Vec::new(),
            Source::Measure(_) => Vec::new(),
            Source::Column(column) => vec![own(column)],
            Source::Name(columns) => columns.iter().map(|column| own(column)).collect(),
            Source::Day(column) => vec![own(column)],
            Source::Rows { table, column, .. } | Source::Row { table, column, .. } => {
                vec![(table.clone(), column.clone())]
            }
        }
    }

    /// At which step of a workflow the record is.
    pub fn is_step(&self) -> bool {
        self.kind == Kind::Choice && matches!(self.source, Source::Measure(_))
    }

    /// What is added up, and has an average.
    pub fn is_counted(&self) -> bool {
        matches!(self.kind, Kind::Number | Kind::Duration) && !self.several()
    }

    /// There can be several values.
    pub fn several(&self) -> bool {
        matches!(self.source, Source::Rows { .. })
    }

    /// The value for the record of this row, when there is one at most.
    pub fn single(&self, row: &str) -> Option<String> {
        match &self.source {
            Source::Column(column) => Some(self.told(format!("{row}.\"{column}\""))),
            Source::Name(columns) => {
                let columns: Vec<_> = columns.iter().map(|c| format!("{row}.\"{c}\"")).collect();
                Some(format!(
                    "NULLIF(concat_ws(' ', {}), '')",
                    columns.join(", ")
                ))
            }
            Source::Measure(sql) => Some(measures::of(sql, &format!("{row}.id"))),
            Source::Day(column) => Some(format!("({row}.\"{column}\" AT TIME ZONE 'UTC')::date")),
            // Several can have it once the field no longer asks for a single one.
            Source::Row {
                table,
                owner,
                column,
                ticked,
            } => Some(format!(
                "(SELECT {} FROM {table} i WHERE i.\"{owner}\" = {row}.id AND i.\"{ticked}\"
                  ORDER BY i.id LIMIT 1)",
                self.told(format!("i.\"{column}\""))
            )),
            Source::Rows { .. } => None,
        }
    }

    /// What is told of it: only its last characters if it is masked.
    fn told(&self, value: String) -> String {
        match self.property.as_ref().and_then(|one| one.masked.as_ref()) {
            Some(masked) => format!("schemas.masked({value}, {})", masked.shown),
            None => value,
        }
    }

    /// The value in JSON: a list if there can be several.
    pub fn json(&self, row: &str) -> String {
        match self.single(row) {
            Some(value) => format!("to_jsonb({value})"),
            None => {
                let rows = self.rows(row);
                format!(
                    "(SELECT jsonb_agg(m.v ORDER BY m.id)
                      FROM (SELECT i.id, v FROM {rows} ORDER BY i.id LIMIT {MOST_ROWS}) m)"
                )
            }
        }
    }

    /// Whether there is a value.
    pub fn filled(&self, row: &str) -> String {
        match self.single(row) {
            Some(value) => format!("{value} IS NOT NULL"),
            None => format!("EXISTS (SELECT FROM {})", self.rows(row)),
        }
    }

    /// What follows FROM to have each value once in the column `v` of `g`, or a
    /// single NULL.
    pub fn each(&self, row: &str) -> String {
        match self.single(row) {
            Some(value) => format!("CROSS JOIN LATERAL (SELECT {value} AS v) g"),
            None => format!(
                "LEFT JOIN LATERAL (SELECT DISTINCT v FROM {}) g ON true",
                self.rows(row)
            ),
        }
    }

    /// The rows `i` that belong to the record, each with a value `v`.
    fn rows(&self, row: &str) -> String {
        match &self.source {
            Source::Rows {
                table,
                owner,
                column,
                through,
            } => {
                let through = through.iter().map(|links| format!(" AND {links}"));
                format!(
                    "{table} i CROSS JOIN LATERAL (SELECT {} AS v) c
                     WHERE i.\"{owner}\" = {row}.id AND v IS NOT NULL{}",
                    self.told(format!("i.\"{column}\"")),
                    through.collect::<String>()
                )
            }
            _ => unreachable!("a single value is not in rows"),
        }
    }
}

/// Those of the records at the end of a path: what a link says is that of the link
/// that led there. A contact has one job title for each of its accounts.
pub fn along(catalogue: &Catalogue, path: &Path, from: Option<Uuid>) -> Vec<Offer> {
    let mut offers = of(catalogue, path.object);
    for offer in &mut offers {
        if let Source::Rows { table, through, .. } = &mut offer.source
            && through.is_some()
            && let Some(links) = path.links(table, from)
        {
            *through = Some(links);
        }
    }
    offers
}

/// Of a type of record, in the order shown to people.
pub fn of(catalogue: &Catalogue, object: &str) -> Vec<Offer> {
    let Ok(record) = catalogue.record(object) else {
        return Vec::new();
    };
    let title = record.object.title;
    let own = |key: &str, names: Names, kind, source| Offer {
        key: key.to_owned(),
        labels: names.into(),
        kind,
        list: None,
        choices: Choices::NONE,
        archived: false,
        property: None,
        ticked: None,
        table: record.object.table,
        source,
    };
    let mut offers = Vec::new();
    // Otherwise it is one of its columns.
    if title.len() > 1 {
        let names = Names::new(
            "Nom complet",
            "Full name",
            "Nombre completo",
            "Vollständiger Name",
            "Nome completo",
        );
        offers.push(own(NAME, names, Kind::Text, Source::Name(title)));
    }
    let information = catalogue.known_of(object).iter();
    offers.extend(information.filter_map(|one| offered(one, record.object.table, None)));
    for link in catalogue.links(object) {
        let (table, owner, links) = match link.via {
            Via::Rows { table, owner } => (table, owner, false),
            Via::Records {
                way: Way::Table { name, from, .. },
                ..
            } => (name, from, true),
            Via::Records { .. } | Via::Owner { .. } => continue,
        };
        let within = Within {
            key: link.key,
            labels: &link.labels,
            table,
            owner,
            links,
        };
        let information = link.information.iter().filter(|one| one.of_link == links);
        offers
            .extend(information.filter_map(|one| offered(one, record.object.table, Some(&within))));
        if !links {
            offers.extend(of_the_ticked(
                &link.information,
                record.object.table,
                &within,
            ));
        }
    }
    let names = Names::new(
        "Ajouté le",
        "Added on",
        "Añadido el",
        "Hinzugefügt am",
        "Aggiunto il",
    );
    offers.push(own(ADDED, names, Kind::Date, Source::Day("created_at")));
    offers
}

/// The table that rows linked to a record are in, or that links it to others.
struct Within<'a> {
    key: &'a str,
    labels: &'a Labels,
    table: &'a str,
    owner: &'static str,
    links: bool,
}

/// What the only row with a yes says, for each field that asks for a single one: the city of
/// the billing address. Put away for the others: the field may have asked it before.
fn of_the_ticked(all: &[Information], record: &'static str, within: &Within) -> Vec<Offer> {
    let mut offers = Vec::new();
    for tick in all.iter().filter(|one| one.kind == Kind::Boolean) {
        let (Some(property), Place::Column(ticked)) = (&tick.property, &tick.place) else {
            continue;
        };
        for one in all.iter().filter(|one| one.key != tick.key) {
            let Place::Column(column) = &one.place else {
                continue;
            };
            let labels = one.labels.iter().map(|(language, name)| {
                let tick = tick.labels.get(language);
                let whole = tick.map(|tick| format!("{tick} – {name}"));
                (language, whole.unwrap_or_else(|| name.to_owned()))
            });
            offers.push(Offer {
                key: format!("{}.{}.{}", within.key, tick.key, one.key),
                labels: labels.collect(),
                kind: one.kind,
                list: one.list.clone(),
                choices: one.choices.clone(),
                archived: one.archived || tick.archived || !property.only_one,
                property: one.property.clone(),
                ticked: Some(property.clone()),
                table: record,
                source: Source::Row {
                    table: within.table.to_owned(),
                    owner: within.owner,
                    column: column.clone(),
                    ticked: ticked.clone(),
                },
            });
        }
    }
    offers
}

fn offered(
    information: &Information,
    record: &'static str,
    within: Option<&Within>,
) -> Option<Offer> {
    // Whether there are rows is not something to show.
    if information.kind == Kind::Rows {
        return None;
    }
    let source = match (&information.place, within) {
        (Place::Measure(sql, _), None) => Source::Measure(Arc::clone(sql)),
        // Nothing is worked out about the rows of a table.
        (Place::Measure(..), Some(_)) => return None,
        (Place::Column(column), None) => Source::Column(column.clone()),
        (Place::Column(column), Some(within)) => Source::Rows {
            table: within.table.to_owned(),
            owner: within.owner,
            column: column.clone(),
            through: within.links.then(|| "false".to_owned()),
        },
        (
            Place::Rows {
                table,
                owner,
                column,
            },
            None,
        ) => Source::Rows {
            table: table.clone(),
            owner,
            column: (*column).to_owned(),
            through: None,
        },
        // Several values in each of several rows.
        (Place::Rows { .. }, Some(_)) => return None,
    };
    let (key, labels) = match within {
        None => (information.key.clone(), information.labels.clone()),
        Some(within) if within.links => (
            format!("{}.{}", within.key, information.key),
            information.labels.clone(),
        ),
        Some(within) => {
            let labels = information.labels.iter();
            let labels = labels.map(|(language, name)| {
                let table = within.labels.get(language);
                let whole = table.map(|table| format!("{table} – {name}"));
                (language, whole.unwrap_or_else(|| name.to_owned()))
            });
            (
                format!("{}.{}", within.key, information.key),
                labels.collect(),
            )
        }
    };
    Some(Offer {
        key,
        labels,
        kind: information.kind,
        list: information.list.clone(),
        choices: information.choices.clone(),
        archived: information.archived,
        property: information.property.clone(),
        ticked: None,
        table: record,
        source,
    })
}

pub fn find<'a>(offers: &'a [Offer], key: &str) -> Result<&'a Offer, crm_guards::Reason> {
    let mut offers = offers.iter();
    offers
        .find(|offer| offer.key == key)
        .ok_or_else(|| crm_guards::Reason::UnknownInformation {
            key: key.to_owned(),
        })
}

/// A type of record for the screens: what goes in places, and where to go next.
#[derive(Serialize, TS)]
#[ts(export, rename = "WidgetObject")]
pub struct ObjectView {
    object: &'static str,
    /// One of them.
    one: Labels,
    /// Several.
    names: Labels,
    information: Vec<OfferView>,
    relations: Vec<RelationView>,
    /// An exact duplicate rule tells when two of them are the same one, by what they have or
    /// by the rows that go with them.
    told_apart: bool,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "WidgetInformation")]
struct OfferView {
    key: String,
    labels: Labels,
    kind: Kind,
    several: bool,
    archived: bool,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "WidgetRelation")]
struct RelationView {
    key: &'static str,
    labels: Labels,
    /// Type of record that it leads to.
    to: &'static str,
    many: bool,
    /// Put away: still there for the paths that go through it.
    archived: bool,
}

/// Only the types of record that this person may see.
pub async fn views(
    tx: &mut crm_kernel::TenantTx,
    catalogue: &Catalogue,
) -> crm_kernel::Result<Vec<ObjectView>> {
    let ctx = &tx.context().clone();
    let compared = crm_schemas::compared_targets(tx).await?;
    let records = catalogue.records().iter();
    let seen = records.filter(|record| ctx.allows(crm_guards::read(record)));
    let all = seen.map(|record| {
        let object = record.object.name;
        let of_rows = record.table.parts.iter().filter_map(|shown| {
            let mut parts = record.object.parts.iter();
            let part = parts.find(|part| part.field == shown.field)?;
            matches!(shown.look, PartLook::Table(_)).then_some(part.properties?.target)
        });
        let own = record.object.properties.map(|one| one.target);
        let mut targets = own.into_iter().chain(of_rows);
        let offers = of(catalogue, object).into_iter();
        let links = catalogue.ways(object);
        ObjectView {
            object,
            one: record.object.names.into(),
            names: record.table.names.into(),
            information: offers
                .map(|offer| OfferView {
                    several: offer.several(),
                    key: offer.key,
                    labels: offer.labels,
                    kind: offer.kind,
                    archived: offer.archived,
                })
                .collect(),
            relations: links
                .filter_map(|link| match link.via {
                    Via::Records { object, read, .. } if ctx.allows(read) => Some(RelationView {
                        key: link.key,
                        labels: link.labels.clone(),
                        to: object,
                        many: link.many,
                        archived: link.archived,
                    }),
                    _ => None,
                })
                .collect(),
            told_apart: targets.any(|target| compared.contains(target)),
        }
    });
    Ok(all.collect())
}

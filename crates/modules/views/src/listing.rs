//! How a type of record is listed, and what a program asks of a view.

use std::collections::BTreeMap;

use crm_kernel::culture::{Labels, Names};
use crm_kernel::views::{self, Asked, Column, Kind, Lines, Listing, Page};
use crm_kernel::{Error, Permission, Reason, Result, TenantTx};
use crm_schemas::record_names;
use crm_widgets::reading::{self, ReportTable, Wanted};
use serde::Serialize;
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::contract::{FieldType, Filter, FilterValue, Sort, View, ViewSummary};
use crate::menu::{Listed, Shows};
use crate::reason;
use crate::teller::Teller;

pub const MAX_LINES: i64 = 200;
const USUAL_LINES: i64 = 50;

const SEARCH: &str = "search";
const ARCHIVED: &str = "archived";

const BY_NAME: Names = Names::new("Nom", "Name", "Nombre", "Name", "Nome");
const ME: Names = Names::new("Moi", "Me", "Yo", "Ich", "Io");
const DESCENDING: Names = Names::new(
    "décroissant",
    "descending",
    "descendente",
    "absteigend",
    "decrescente",
);
const ONLY_ARCHIVED: Names = Names::new(
    "Archivés",
    "Archived",
    "Archivados",
    "Archiviert",
    "Archiviati",
);

/// The same for the screens, that have their own way to draw each column.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ListingView {
    columns: Vec<ListingColumn>,
    /// Those that it only has when a page chooses them.
    more: Vec<ListingColumn>,
    filters: Vec<ListingColumn>,
    sorts: Vec<ListingSort>,
    /// What is at the top of the page of a record.
    head: Vec<ListingColumn>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ListingColumn {
    key: String,
    labels: Labels,
    /// Key of the property that it is, when the tenant added it.
    property: Option<String>,
    /// What the list of a page calls it: see [`crm_widgets::reading::RecordList`].
    setting: String,
    /// How to read it, for what the records do not have themselves: see [`Measured`].
    measured: Option<Measured>,
}

/// What a column tells of the workflow of a record, or of its zone.
#[derive(Debug, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, rename = "ListingMeasure")]
pub enum Measured {
    /// Key of the step where it is.
    Step {
        steps: Vec<MeasuredStep>,
    },
    /// A number of days.
    Duration,
    Flag,
    Text,
    Number,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct MeasuredStep {
    key: String,
    labels: Labels,
}

impl Measured {
    fn of(column: &Column) -> Option<Self> {
        column.measured.then(|| match &column.kind {
            Kind::Choice(steps) => {
                let steps = steps.iter().map(|(key, labels)| MeasuredStep {
                    key: key.to_owned(),
                    labels,
                });
                Self::Step {
                    steps: steps.collect(),
                }
            }
            Kind::Duration => Self::Duration,
            Kind::Text => Self::Text,
            Kind::Number => Self::Number,
            _ => Self::Flag,
        })
    }
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ListingSort {
    key: String,
    labels: Labels,
}

impl ListingView {
    pub async fn of(tx: &mut TenantTx, object: &str, chosen: Option<&[String]>) -> Result<Self> {
        let mut listing = views::listing(tx, object).await?;
        let extra = listing.columns.iter().filter(|column| column.extra);
        let extra = extra.cloned().collect();
        choose(&mut listing, chosen);
        let told = |columns: Vec<Column>| {
            let columns = columns.into_iter().map(|column| ListingColumn {
                setting: setting(&column),
                measured: Measured::of(&column),
                key: column.key,
                labels: column.labels,
                property: column.property,
            });
            columns.collect()
        };
        let sorts = listing.sorts.into_iter().map(|sort| ListingSort {
            key: sort.key,
            labels: sort.labels,
        });
        Ok(Self {
            more: told(extra),
            columns: told(listing.columns),
            filters: told(listing.filters),
            sorts: sorts.collect(),
            head: told(listing.head),
        })
    }
}

/// A property by its key, what is measured by its own, and what any record has after
/// « record. ».
pub fn setting(column: &Column) -> String {
    match &column.property {
        Some(property) => property.clone(),
        None if column.measured => column.key.clone(),
        None => format!("record.{}", column.key),
    }
}

/// How a list shows these records: with the columns that the tenant chose, after the
/// first one that is always there, or with all of them. One that is gone is left out.
pub async fn listing(
    tx: &mut TenantTx,
    object: &str,
    chosen: Option<&[String]>,
) -> Result<Listing> {
    let mut listing = views::listing(tx, object).await?;
    choose(&mut listing, chosen);
    Ok(listing)
}

fn choose(listing: &mut Listing, chosen: Option<&[String]>) {
    match chosen {
        Some(chosen) => listing.columns = among(std::mem::take(&mut listing.columns), chosen),
        None => listing.columns.retain(|column| !column.extra),
    }
}

/// Some of the records of a list, with what its columns measure.
pub async fn lines(
    tx: &mut TenantTx,
    object: &str,
    listing: &Listing,
    asked: &Asked,
) -> Result<Lines> {
    let mut found = views::lines(tx, object, asked).await?;
    let measured = listing.columns.iter().filter(|column| column.measured);
    let keys: Vec<String> = measured.map(|column| column.key.clone()).collect();
    let ids: Vec<Uuid> = found.lines.iter().filter_map(|line| line.id).collect();
    let mut values = crm_guards::measured(tx, object, &ids, &keys).await?;
    for line in &mut found.lines {
        let theirs = line.id.and_then(|id| values.remove(&id));
        line.values.extend(theirs.unwrap_or_default());
    }
    Ok(found)
}

fn among(columns: Vec<Column>, chosen: &[String]) -> Vec<Column> {
    let mut columns = columns.into_iter();
    let first = columns.next();
    let others: Vec<Column> = columns.collect();
    let chosen = chosen.iter().filter_map(|key| {
        let mut others = others.iter();
        others.find(|column| setting(column) == *key).cloned()
    });
    first.into_iter().chain(chosen).collect()
}

/// What programs are told of a view.
pub async fn describe(tx: &mut TenantTx, teller: &mut Teller, view: &Listed) -> Result<View> {
    let object = view.record.object.name;
    let columns = match &view.shows {
        Shows::List { columns } => columns.as_deref(),
        Shows::Report { key } => return describe_report(tx, teller, view, key).await,
    };
    let listing = listing(tx, object, columns).await?;
    tell(tx, teller, &view.summary, view.record.table.read, &listing).await
}

/// `read`: what it takes to see its records.
pub async fn tell(
    tx: &mut TenantTx,
    teller: &mut Teller,
    summary: &ViewSummary,
    read: Permission,
    listing: &Listing,
) -> Result<View> {
    let mut filters = Vec::new();
    for column in with_standard(listing) {
        let values = values_of(tx, teller, read, &column).await?;
        filters.push(Filter {
            label: teller.words.text(&column.labels),
            kind: FieldType::of(&column.kind),
            values,
            view: match &column.kind {
                Kind::Record(object) => teller.view_of(object),
                _ => None,
            },
            name: column.key,
        });
    }
    let sorts = listing.sorts.iter().map(|sort| Sort {
        name: sort.key.clone(),
        label: teller.words.text(&sort.labels),
    });
    Ok(View {
        summary: summary.clone(),
        columns: teller.fields(&listing.columns),
        filters,
        sorts: sorts.collect(),
        actions: Vec::new(),
        batch: None,
    })
}

/// Its guard already chose its records: it has no filter.
async fn describe_report(
    tx: &mut TenantTx,
    teller: &mut Teller,
    view: &Listed,
    key: &str,
) -> Result<View> {
    let ctx = tx.context().clone();
    let first = Page {
        limit: 1,
        offset: 0,
    };
    let wanted = Wanted {
        part: Some(first),
        sort: None,
    };
    let report = reading::report(tx, &ctx, key, wanted).await?;
    let sorts = report.sorts.iter().map(|(sort, labels)| {
        let name = teller.words.text(labels);
        Sort {
            name: name_of_sort(sort),
            label: match sort.descending {
                true => format!("{name} ({})", DESCENDING.get(teller.words.language)),
                false => name,
            },
        }
    });
    Ok(View {
        summary: view.summary.clone(),
        columns: teller.fields(&report.columns),
        filters: Vec::new(),
        sorts: sorts.collect(),
        actions: Vec::new(),
        batch: None,
    })
}

fn name_of_sort(
    reading::Sort {
        information,
        descending,
    }: &reading::Sort,
) -> String {
    format!("{}{information}", if *descending { "-" } else { "" })
}

/// What a program asks of a report, checked as for any other view.
pub async fn of_report(
    tx: &mut TenantTx,
    key: &str,
    parameters: Vec<(String, String)>,
) -> Result<(ReportTable, Page)> {
    let mut given = once(parameters)?;
    let page = page(given.remove("limit"), given.remove("offset"))?;
    let sort = given.remove("sort");
    if let Some(name) = given.keys().next() {
        return Err(reason::unknown_filter(name, &[]));
    }
    let ctx = tx.context().clone();
    let wanted = |sort| Wanted {
        part: Some(page),
        sort,
    };
    let Some(sort) = sort else {
        return Ok((reading::report(tx, &ctx, key, wanted(None)).await?, page));
    };
    let asked = reading::Sort::read(&sort);
    match reading::report(tx, &ctx, key, wanted(Some(asked))).await {
        Err(Error::Invalid(_)) => {
            let report = reading::report(tx, &ctx, key, wanted(None)).await?;
            let known = report.sorts.iter().map(|(sort, _)| name_of_sort(sort));
            Err(reason::unknown_sort(&sort, &known.collect::<Vec<_>>()))
        }
        report => Ok((report?, page)),
    }
}

/// Its filters, with those that all of them have.
fn with_standard(listing: &Listing) -> Vec<Column> {
    let mut filters = vec![Column::new(SEARCH, BY_NAME, Kind::Text)];
    filters.extend(listing.filters.iter().cloned());
    filters.push(Column::new(ARCHIVED, ONLY_ARCHIVED, Kind::Boolean));
    filters
}

/// What can be given to a filter, when it is among a few values.
async fn values_of(
    tx: &mut TenantTx,
    teller: &mut Teller,
    read: Permission,
    filter: &Column,
) -> Result<Option<Vec<FilterValue>>> {
    let language = teller.words.language;
    let plain = |key: &str, text: &str| FilterValue {
        key: key.to_owned(),
        text: text.to_owned(),
        parent: None,
        unavailable: None,
    };
    Ok(Some(match &filter.kind {
        Kind::Choice(choices) => choices
            .iter()
            .map(|(key, labels)| plain(key, &teller.words.text(&labels)))
            .collect(),
        Kind::List(key) => teller.active(tx, key).await?,
        Kind::Boolean => {
            let known = ["true", "false"].into_iter();
            known.map(|key| plain(key, key)).collect()
        }
        // A field that names people: whoever asks, then everyone, those who left too.
        Kind::Person | Kind::Team if filter.added.is_some() => {
            let (table, id) = match filter.kind {
                Kind::Team => ("kernel.teams", "id"),
                _ => ("kernel.members", "user_id"),
            };
            let all: Vec<(Uuid, String)> = sqlx::query_as(AssertSqlSafe(format!(
                "SELECT {id}, name FROM {table} ORDER BY lower(name), {id}"
            )))
            .fetch_all(tx.conn())
            .await?;
            let all = all.into_iter();
            let all = all.map(|(id, name)| plain(&id.to_string(), &name));
            let me = plain(crm_schemas::ME, ME.get(language));
            std::iter::once(me).chain(all).collect()
        }
        Kind::Person => {
            let people = people(tx, read).await?.into_iter();
            people
                .map(|(id, name)| plain(&id.to_string(), &name))
                .collect()
        }
        _ => return Ok(None),
    }))
}

/// Those who can be in charge of the records that the person sees.
async fn people(tx: &mut TenantTx, read: Permission) -> Result<Vec<(Uuid, String)>> {
    let seen = tx.owners_seen(read);
    Ok(sqlx::query_as(
        "SELECT user_id, name FROM kernel.members
         WHERE $1::uuid[] IS NULL OR user_id = ANY ($1) ORDER BY lower(name), user_id",
    )
    .bind(seen)
    .fetch_all(tx.conn())
    .await?)
}

fn once(parameters: Vec<(String, String)>) -> Result<BTreeMap<String, String>> {
    let mut given = BTreeMap::new();
    for (name, value) in parameters {
        if given.insert(name.clone(), value).is_some() {
            return Err(reason::given_twice(&name));
        }
    }
    Ok(given)
}

/// What the address of a call asks for, checked with what the view has. `read`: what it
/// takes to see its records.
pub async fn asked(
    tx: &mut TenantTx,
    teller: &mut Teller,
    read: Permission,
    listing: &Listing,
    parameters: Vec<(String, String)>,
) -> Result<Asked> {
    let filters = with_standard(listing);
    let mut given = once(parameters)?;
    let page = page(given.remove("limit"), given.remove("offset"))?;
    let sort = given.remove("sort");
    if let Some(sort) = &sort
        && !listing.sorts.iter().any(|one| one.key == *sort)
    {
        let known = listing.sorts.iter().map(|one| one.key.clone());
        return Err(reason::unknown_sort(sort, &known.collect::<Vec<_>>()));
    }
    let mut asked = Asked {
        sort,
        page,
        ..Asked::default()
    };
    for (name, value) in given {
        let Some(filter) = filters.iter().find(|filter| filter.key == name) else {
            let known = filters.iter().map(|filter| filter.key.clone());
            return Err(reason::unknown_filter(&name, &known.collect::<Vec<_>>()));
        };
        match name.as_str() {
            SEARCH => asked.search = text(&value)?,
            ARCHIVED => {
                let known = ["true".to_owned(), "false".to_owned()];
                let refused = |_| reason::unknown_value(&name, &value, &known);
                asked.archived = value.parse().map_err(refused)?;
            }
            _ => {
                check_value(tx, teller, read, filter, &value).await?;
                asked.filters.insert(name, value);
            }
        }
    }
    Ok(asked)
}

fn text(value: &str) -> Result<Option<String>> {
    if value.contains('\0') {
        return Err(Error::invalid(Reason::ForbiddenCharacter).on(SEARCH));
    }
    let text = value.trim();
    Ok((!text.is_empty()).then(|| text.to_owned()))
}

/// Which lines to read: see [`MAX_LINES`].
pub fn page(limit: Option<String>, offset: Option<String>) -> Result<views::Page> {
    let number = |name: &str, text: Option<String>, usual: i64, min: i64, max: i64| {
        let Some(text) = text else { return Ok(usual) };
        let number = text.parse().ok();
        let number = number.filter(|number| (min..=max).contains(number));
        number.ok_or_else(|| Error::invalid(Reason::OutOfRange { min, max }).on(name))
    };
    Ok(views::Page {
        limit: number("limit", limit, USUAL_LINES, 1, MAX_LINES)?,
        offset: number("offset", offset, 0, 0, i64::from(i32::MAX))?,
    })
}

async fn check_value(
    tx: &mut TenantTx,
    teller: &mut Teller,
    read: Permission,
    filter: &Column,
    value: &str,
) -> Result<()> {
    let refused = |known: &[String]| Err(reason::unknown_value(&filter.key, value, known));
    match &filter.kind {
        Kind::Record(object) => {
            let id = value.parse::<Uuid>();
            let linked = views::record(tx, object).await?;
            let names = match id {
                Ok(id) => record_names(tx, &linked, &[id]).await?,
                Err(_) => return refused(&[]),
            };
            if names.is_empty() {
                return refused(&[]);
            }
        }
        Kind::List(key) => {
            // What was archived is still the value of some records.
            let values = teller.list(tx, key).await?;
            if !values.iter().any(|one| one.key == value) {
                let active = values.iter().filter(|one| !one.archived);
                let known: Vec<_> = active.map(|one| one.key.clone()).collect();
                return refused(&known);
            }
        }
        _ => {
            let known = values_of(tx, teller, read, filter).await?;
            let Some(known) = known else {
                let kind = format!("the filter {} has no check", filter.key);
                return Err(Error::Internal(kind));
            };
            if !known.iter().any(|one| one.key == value) {
                let known: Vec<_> = known.into_iter().map(|one| one.key).collect();
                return refused(&known);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column(key: &str, property: Option<&str>) -> Column {
        Column {
            property: property.map(str::to_owned),
            ..Column::new(key, BY_NAME, Kind::Text)
        }
    }

    #[test]
    fn a_page_chooses_its_columns() {
        let all = || {
            vec![
                column("name", None),
                column("extended.status", Some("status")),
                column("size", Some("size")),
                column("updated_at", None),
            ]
        };
        let chosen = |keys: &[&str]| {
            let keys: Vec<_> = keys.iter().map(|&key| key.to_owned()).collect();
            let columns = among(all(), &keys).into_iter().map(|column| column.key);
            columns.collect::<Vec<_>>().join(" ")
        };
        assert_eq!(chosen(&[]), "name");
        assert_eq!(
            chosen(&["record.updated_at", "gone", "status"]),
            "name updated_at extended.status"
        );
    }

    #[test]
    fn a_page_of_lines_has_limits() {
        let read = |limit: &str, offset: &str| {
            let given = |text: &str| (!text.is_empty()).then(|| text.to_owned());
            page(given(limit), given(offset))
                .ok()
                .map(|page| (page.limit, page.offset))
        };
        assert_eq!(read("", ""), Some((USUAL_LINES, 0)));
        assert_eq!(read("200", "1000"), Some((200, 1000)));
        for (limit, offset) in [("0", ""), ("201", ""), ("x", ""), ("", "-1"), ("", "1.5")] {
            assert_eq!(read(limit, offset), None, "{limit} {offset}");
        }
    }
}

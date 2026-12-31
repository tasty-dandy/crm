//! What a rule can use of the records: their dates, what leads to an address, and what
//! they have to give to the event. The screens show it, and what is saved is checked
//! against the same.

use std::collections::HashMap;

use crm_guards::{Catalogue, Information, Kind, Via};
use crm_kernel::culture::Labels;
use crm_kernel::records::{EXTENDED, RecordType, Way};
use crm_kernel::timezone::Located;
use crm_kernel::{Result, TenantTx};
use crm_schemas::{BASE, BusinessEvent, Field, FieldType};
use serde::Serialize;
use ts_rs::TS;

use crate::rule::Place;

/// The record itself, as a source.
const RECORD: &str = "record";

/// A type of record, for a rule of an event.
#[derive(Serialize, TS)]
#[ts(export, rename = "DateObject")]
pub struct Object {
    object: &'static str,
    /// One of them.
    one: Labels,
    dates: Vec<Date>,
    /// Whose time zone can be taken, besides that of the tenant.
    places: Vec<PlaceView>,
    /// What the fields of the event can be given.
    sources: Vec<SourceView>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "DateField")]
struct Date {
    key: String,
    labels: Labels,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "DatePlace")]
struct PlaceView {
    #[serde(flatten)]
    place: Place,
    /// Of the link. None for the record itself.
    link_labels: Option<Labels>,
    /// One record of the type that has the address.
    one: Labels,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "DateSource")]
struct SourceView {
    /// `record.extended.amount`, `record.parent.fields.name`.
    key: String,
    /// Where it is: the record, or the link that leads there.
    from: Labels,
    labels: Labels,
    /// The fields of the event that can have it, by key.
    suits: Vec<String>,
}

/// The dates of a type of record: one value each, and no longer offered once archived.
pub fn dates<'a>(catalogue: &'a Catalogue, object: &str) -> impl Iterator<Item = &'a Information> {
    let all = catalogue.all_of(object).iter();
    all.filter(|one| one.kind == Kind::Date && !one.several() && !one.of_link)
}

/// What leads to a single other record, by the key of the link: its type, and the column.
fn links<'a>(
    catalogue: &'a Catalogue,
    object: &str,
) -> impl Iterator<
    Item = (
        &'static str,
        &'a crm_guards::Link,
        &'static str,
        &'static str,
    ),
> {
    let ways = catalogue.ways(object);
    ways.filter_map(|link| match link.via {
        Via::Records {
            object,
            way: Way::Column(column),
            ..
        } => Some((link.key, link, object, column)),
        _ => None,
    })
}

/// The column that leads from a record to the one of a place. `None` for the record
/// itself, and an error if nothing leads there.
pub fn column_to(
    catalogue: &Catalogue,
    object: &str,
    place: &Place,
) -> std::result::Result<Option<&'static str>, crate::Reason> {
    match &place.link {
        None if place.object == object => Ok(None),
        None => Err(crate::Reason::NoAddressThere),
        Some(key) => {
            let mut links = links(catalogue, object);
            let found = links.find(|(link, _, to, _)| link == key && *to == place.object);
            let (.., column) = found.ok_or(crate::Reason::NoAddressThere)?;
            Ok(Some(column))
        }
    }
}

/// Where a source is, and its key there: `record.parent.extended.region` is `region` of
/// the properties of what `parent` leads to.
pub struct Source<'a> {
    pub link: Option<&'a str>,
    /// As an information has it: `extended.region`.
    pub key: &'a str,
}

pub fn source(key: &str) -> Option<Source<'_>> {
    let (rest, field) = key.rsplit_once('.')?;
    let (place, group) = rest.rsplit_once('.')?;
    let key = match group {
        "fields" => field,
        EXTENDED => &key[place.len() + 1..],
        _ => return None,
    };
    let link = match place.strip_prefix(RECORD)? {
        "" => None,
        link => Some(link.strip_prefix('.')?),
    };
    Some(Source { link, key })
}

fn source_key(link: Option<&str>, key: &str) -> String {
    let place = link.map_or(RECORD.to_owned(), |link| format!("{RECORD}.{link}"));
    match key.starts_with(&format!("{EXTENDED}.")) {
        true => format!("{place}.{key}"),
        false => format!("{place}.fields.{key}"),
    }
}

/// The type of the record that a source is in, and the column that leads there.
pub fn place_of(
    catalogue: &Catalogue,
    object: &str,
    source: &Source<'_>,
) -> Option<(String, Option<&'static str>)> {
    match source.link {
        None => Some((object.to_owned(), None)),
        Some(link) => {
            let mut links = links(catalogue, object);
            let (_, _, to, column) = links.find(|(key, ..)| *key == link)?;
            Some((to.to_owned(), Some(column)))
        }
    }
}

/// Whether a field of the event can have what an information holds.
fn suits(field: &Field, there: &Information) -> bool {
    let kind = match field.field_type {
        FieldType::Text => there.kind == Kind::Text,
        FieldType::Number => there.kind == Kind::Number,
        FieldType::Boolean => there.kind == Kind::Boolean,
        FieldType::Date => there.kind == Kind::Date,
        FieldType::List => {
            matches!(there.kind, Kind::List | Kind::Tree) && field.list == there.list
        }
        FieldType::Link | FieldType::Object => false,
    };
    kind && field.multiple == there.several() && !there.of_link
}

/// Whether what the settings name can go in this field.
pub fn is_suited(catalogue: &Catalogue, object: &str, source_key: &str, field: &Field) -> bool {
    let found = source(source_key).and_then(|source| {
        let (object, _) = place_of(catalogue, object, &source)?;
        crm_guards::find(catalogue.all_of(&object), source.key).ok()
    });
    found.is_some_and(|there| suits(field, there))
}

/// Whether the module of an event can use the records of this type.
pub fn is_in_reach(module: &str, needs: &[String], object: &str) -> bool {
    let block = crm_schemas::block_of(object);
    block == module || needs.iter().any(|need| need == block)
}

/// All that a rule of this event can use.
pub async fn all(
    tx: &mut TenantTx,
    event: &BusinessEvent,
    fields: &[&Field],
) -> Result<Vec<Object>> {
    let catalogue = Catalogue::load(tx).await?;
    let needs = crm_schemas::needs_of(tx, &event.module).await?;
    let located: HashMap<&str, &Located> = located(tx);
    let records = catalogue.records().iter();
    let records = records.filter(|record| is_in_reach(&event.module, &needs, record.object.name));
    let views = records.map(|record| view(&catalogue, record, &located, fields));
    // The ones of the module first, then those with a date.
    let mut views: Vec<_> = views.collect();
    views.sort_by_key(|view| {
        let base = crm_schemas::block_of(view.object) == BASE;
        (view.dates.is_empty(), base)
    });
    Ok(views)
}

pub fn located(tx: &TenantTx) -> HashMap<&'static str, &'static Located> {
    let all = tx.located().into_iter();
    all.map(|one| (one.object, one)).collect()
}

fn view(
    catalogue: &Catalogue,
    record: &RecordType,
    located: &HashMap<&str, &Located>,
    fields: &[&Field],
) -> Object {
    let object = record.object.name;
    let one: Labels = record.object.names.into();
    let links: Vec<_> = links(catalogue, object)
        .filter(|(_, link, ..)| !link.archived)
        .collect();
    let own = located.contains_key(object).then(|| PlaceView {
        place: Place {
            object: object.to_owned(),
            link: None,
        },
        link_labels: None,
        one: one.clone(),
    });
    let linked = links
        .iter()
        .filter(|(_, _, to, _)| located.contains_key(to))
        .map(|(key, link, to, _)| PlaceView {
            place: Place {
                object: (*to).to_owned(),
                link: Some((*key).to_owned()),
            },
            link_labels: Some(link.labels.clone()),
            one: link.one.clone(),
        });
    let mut sources = Vec::new();
    let mut add = |link: Option<&str>, from: &Labels, of: &str| {
        let known = catalogue.all_of(of).iter().filter(|there| !there.archived);
        for there in known {
            let fields = fields.iter().filter(|field| suits(field, there));
            let suits: Vec<_> = fields.map(|field| field.key.clone()).collect();
            if !suits.is_empty() {
                sources.push(SourceView {
                    key: source_key(link, &there.key),
                    from: from.clone(),
                    labels: there.labels.clone(),
                    suits,
                });
            }
        }
    };
    add(None, &one, object);
    for (key, link, to, _) in &links {
        add(Some(key), &link.labels, to);
    }
    Object {
        object,
        dates: dates(catalogue, object)
            .filter(|date| !date.archived)
            .map(|date| Date {
                key: date.key.clone(),
                labels: date.labels.clone(),
            })
            .collect(),
        places: own.into_iter().chain(linked).collect(),
        sources,
        one,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_says_where_it_is() {
        for (key, link, field) in [
            ("record.fields.name", None, "name"),
            ("record.extended.amount", None, "extended.amount"),
            ("record.parent.fields.name", Some("parent"), "name"),
            (
                "record.extended.customer.extended.region",
                Some("extended.customer"),
                "extended.region",
            ),
        ] {
            let found = source(key).unwrap();
            assert_eq!((found.link, found.key), (link, field), "{key}");
            assert_eq!(source_key(link, field), key);
        }
        for wrong in [
            "",
            "record",
            "record.name",
            "made.x.fields.name",
            "records.fields.x",
        ] {
            assert!(source(wrong).is_none(), "{wrong}");
        }
    }
}

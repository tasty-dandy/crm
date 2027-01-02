//! What a rule can use of the records: their dates, what leads to an address, and what
//! they have to give to the event. The screens show it, and what is saved is checked
//! against the same.

use std::collections::HashMap;

use crm_filling::copies::{self, SourceView, links};
use crm_guards::{Catalogue, Information, Kind};
use crm_kernel::culture::Labels;
use crm_kernel::records::RecordType;
use crm_kernel::timezone::Located;
use crm_kernel::{Result, TenantTx};
use crm_schemas::{BASE, BusinessEvent, Field};
use serde::Serialize;
use ts_rs::TS;

use crate::rule::Place;

/// A type of record, for a rule of an event.
#[derive(Serialize, TS)]
#[ts(export, rename = "DateObject")]
pub struct Object {
    pub object: &'static str,
    /// One of them.
    pub one: Labels,
    pub dates: Vec<Date>,
    /// Whose time zone can be taken, besides that of the tenant.
    pub places: Vec<PlaceView>,
    /// What the fields of the event can be given.
    pub sources: Vec<SourceView>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "DateField")]
pub struct Date {
    pub key: String,
    pub labels: Labels,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "DatePlace")]
pub struct PlaceView {
    #[serde(flatten)]
    pub place: Place,
    /// Of the link. None for the record itself.
    pub link_labels: Option<Labels>,
    /// One record of the type that has the address.
    pub one: Labels,
}

/// The dates of a type of record: one value each, and no longer offered once archived.
pub fn dates<'a>(catalogue: &'a Catalogue, object: &str) -> impl Iterator<Item = &'a Information> {
    let all = catalogue.all_of(object).iter();
    all.filter(|one| one.kind == Kind::Date && !one.several() && !one.of_link)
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
        sources: copies::all(catalogue, record, fields),
        one,
    }
}

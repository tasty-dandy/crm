//! What the fields of an event can be given of a record: something of its own, or of
//! what it leads to. The screens show it, and what is saved is checked against the same.

use crm_guards::{Catalogue, Information, Kind, Via};
use crm_kernel::culture::Labels;
use crm_kernel::records::{EXTENDED, RecordType, Way};
use crm_kernel::{Error, Result, TenantTx};
use crm_presets::Look;
use crm_schemas::{Field, FieldType};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

/// The record itself, as a source.
const RECORD: &str = "record";

#[derive(Serialize, TS)]
#[ts(export, rename = "FieldSource")]
pub struct SourceView {
    /// `record.extended.amount`, `record.parent.fields.name`.
    pub key: String,
    /// Where it is: the record, or the link that leads there.
    pub from: Labels,
    pub labels: Labels,
    /// The fields of the event that can have it, by key.
    pub suits: Vec<String>,
}

/// What leads to a single other record, by the key of the link: its type, and the column.
pub fn links<'a>(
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

/// The properties that a source needs, each with the name of its table in the schemas: the
/// link that leads there, and what is read there.
pub fn properties<'k>(
    catalogue: &Catalogue,
    object: &str,
    key: &'k str,
) -> Vec<(&'static str, &'k str)> {
    let Some(source) = source(key) else {
        return Vec::new();
    };
    let link = source
        .link
        .and_then(|link| property(catalogue, object, link));
    let place = place_of(catalogue, object, &source);
    let read = place.and_then(|(there, _)| property(catalogue, &there, source.key));
    link.into_iter().chain(read).collect()
}

/// The property that an information is, if it is one: `extended.amount`.
pub fn property<'k>(
    catalogue: &Catalogue,
    object: &str,
    key: &'k str,
) -> Option<(&'static str, &'k str)> {
    let key = key.strip_prefix(EXTENDED)?.strip_prefix('.')?;
    let record = catalogue.record(object).ok()?;
    let target = record.object.properties.as_ref()?.target;
    Some((target, key))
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
        FieldType::Link | FieldType::File | FieldType::Object => false,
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

/// All that can go in one of these fields.
pub fn all(catalogue: &Catalogue, record: &RecordType, fields: &[&Field]) -> Vec<SourceView> {
    each(catalogue, record, |there| {
        let fields = fields.iter().filter(|field| suits(field, there));
        let suits: Vec<_> = fields.map(|field| field.key.clone()).collect();
        (!suits.is_empty()).then_some(suits)
    })
}

/// All that the holes of a text can read.
pub fn holes(catalogue: &Catalogue, record: &RecordType) -> Vec<SourceView> {
    each(catalogue, record, |there| {
        let is_told = !there.of_link && there.told_in().is_some();
        (is_told && crate::texts::suits(there.kind, Look::AsIs)).then(Vec::new)
    })
}

/// What the record has, then what it leads to. `suited`: none for what is left out.
fn each(
    catalogue: &Catalogue,
    record: &RecordType,
    suited: impl Fn(&Information) -> Option<Vec<String>>,
) -> Vec<SourceView> {
    let object = record.object.name;
    let mut sources = Vec::new();
    let mut add = |link: Option<&str>, from: &Labels, of: &str| {
        let known = catalogue.all_of(of).iter().filter(|there| !there.archived);
        sources.extend(known.filter_map(|there| {
            Some(SourceView {
                suits: suited(there)?,
                key: source_key(link, &there.key),
                from: from.clone(),
                labels: there.labels.clone(),
            })
        }));
    };
    add(None, &record.object.names.into(), object);
    for (key, link, to, _) in links(catalogue, object) {
        if !link.archived {
            add(Some(key), &link.labels, to);
        }
    }
    sources
}

/// What a source has now, for a record of this type. Nothing when whoever asks does not
/// see where it is.
pub async fn value(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    object: &str,
    id: Uuid,
    key: &str,
) -> Result<Option<Value>> {
    let Some(source) = source(key) else {
        return Ok(None);
    };
    let Some((there, column)) = place_of(catalogue, object, &source) else {
        return Ok(None);
    };
    let ctx = tx.context().clone();
    let record = catalogue.record(object).map_err(Error::conflict)?;
    let mut row = crm_presets::row(tx, &ctx, record, id).await?;
    if let Some(column) = column {
        let next = row.and_then(|row| row.value(column)?.as_str()?.parse().ok());
        let record = catalogue.record(&there).map_err(Error::conflict)?;
        row = match next {
            Some(next) => crm_presets::row(tx, &ctx, record, next).await?,
            None => None,
        };
    }
    Ok(row.and_then(|row| row.copied(source.key).cloned()))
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

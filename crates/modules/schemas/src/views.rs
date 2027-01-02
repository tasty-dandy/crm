//! The properties, told as [`crm_kernel::views`] does for the lists and the pages.

use std::collections::HashMap;

use crm_kernel::culture::{Labels, Names};
use crm_kernel::records::SPECIALIZATIONS;
use crm_kernel::views::{Column, Kind};
use crm_kernel::{Named, Result, TenantTx};
use serde_json::{Map, Value};

use crate::specializations::{self, Specialization};
use crate::{Definition, Field, FieldType, Table, store};

/// Those that every record has besides its own columns.
const STANDARD: [&str; 5] = ["id", "version", "created_at", "updated_at", "archived_at"];

/// What a property is called next to the fields that the program gives to the same row: its
/// key, unless one of them has it already.
pub fn property_name(own: &[&str], key: &str) -> String {
    match own.contains(&key) || STANDARD.contains(&key) {
        true => format!("extended.{key}"),
        false => key.to_owned(),
    }
}

/// The values of a row, under the names of its [`columns`].
pub fn named_values(own: &[&str], extended: Map<String, Value>) -> Map<String, Value> {
    let named = extended.into_iter();
    named
        .map(|(key, value)| (property_name(own, &key), value))
        .collect()
}

/// The active properties of a table, in their order. `own` are the keys of the fields that
/// the program gives to its rows.
pub async fn columns(
    tx: &mut TenantTx,
    definition: Option<&Definition>,
    own: &[&str],
) -> Result<Vec<Column>> {
    let all = with_columns(tx, definition, own).await?.into_iter();
    Ok(all.map(|(_, column)| column).collect())
}

/// What only some rows of a linked table have, as columns next to the others.
pub async fn specialized_columns(tx: &mut TenantTx, table: &Table) -> Result<Vec<Column>> {
    let mut all = Vec::new();
    for own in specializations::seen(tx, table).await? {
        let (names, key) = (own.part.part.names, own.part.part.field);
        for column in tracked(tx, own.table.target, &[]).await? {
            let (_, column) = column;
            all.push(Column {
                labels: specialized_name(names, &column.labels),
                key: format!("{SPECIALIZATIONS}.{key}.{}", column.key),
                property: None,
                ..column
            });
        }
    }
    Ok(all)
}

/// The name of a field of a specialization, among all those of what has it.
pub(crate) fn specialized_name(specialization: Names, field: &Labels) -> Labels {
    Labels::in_each(|language| {
        let field = field.get(language).unwrap_or_default();
        format!("{} – {field}", specialization.get(language))
    })
}

/// The values of a row, under the names of its [`specialized_columns`]. Those that no longer
/// apply to it are left out.
pub fn specialized_values(all: Vec<Specialization>) -> Map<String, Value> {
    let active = all.into_iter().filter(|one| one.active);
    let values = active.flat_map(|Specialization { key, extended, .. }| {
        let named = named_values(&[], extended).into_iter();
        named.map(move |(name, value)| (format!("{SPECIALIZATIONS}.{key}.{name}"), value))
    });
    values.collect()
}

/// The same for the history of a table, by the name of the column that it is there.
pub async fn tracked(
    tx: &mut TenantTx,
    target: &str,
    own: &[&str],
) -> Result<Vec<(String, Column)>> {
    let definition = store::for_target(tx, target).await?;
    with_columns(tx, definition.as_ref(), own).await
}

async fn with_columns(
    tx: &mut TenantTx,
    definition: Option<&Definition>,
    own: &[&str],
) -> Result<Vec<(String, Column)>> {
    let Some(definition) = definition else {
        return Ok(Vec::new());
    };
    let records = tx.records().await?;
    let objects: HashMap<&str, &str> = records
        .iter()
        .filter_map(|record| Some((record.object.properties?.target, record.object.name)))
        .collect();
    let fields = definition.active_fields();
    let fields = fields.map(|field| {
        let told = Column {
            key: property_name(own, &field.key),
            property: Some(field.key.clone()),
            ..column(definition, field, &objects)
        };
        (field.column_name.clone().unwrap_or_default(), told)
    });
    Ok(fields.collect())
}

fn column(definition: &Definition, field: &Field, objects: &HashMap<&str, &str>) -> Column {
    let named = |name: &Option<String>| name.clone().unwrap_or_default();
    let kind = match field.field_type {
        FieldType::Text => Kind::Text,
        FieldType::Number => Kind::Number,
        FieldType::Boolean => Kind::Boolean,
        FieldType::Date => Kind::Date,
        FieldType::List => Kind::List(named(&field.list)),
        FieldType::Link if field.names() == Some(Named::Member) => Kind::Person,
        FieldType::Link if field.names() == Some(Named::Team) => Kind::Team,
        FieldType::Link => {
            let target = named(&field.target);
            let object = objects.get(target.as_str());
            Kind::Record(object.map_or(target.clone(), |object| (*object).to_owned()))
        }
        FieldType::File => Kind::File,
        FieldType::Object => {
            let nested = definition.nested(field).iter();
            let active = nested.filter(|field| field.archived_at.is_none());
            Kind::Group(
                active
                    .map(|field| column(definition, field, objects))
                    .collect(),
            )
        }
    };
    let column = Column {
        added: Some(field.id),
        ..Column::new(&field.key, field.labels.clone(), kind)
    };
    match field.multiple {
        true => column.many(),
        false => column,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_property_never_hides_a_field_of_the_program() {
        let own = ["name", "status"];
        assert_eq!(property_name(&own, "surface"), "surface");
        assert_eq!(property_name(&own, "status"), "extended.status");
        assert_eq!(property_name(&[], "created_at"), "extended.created_at");
        let Value::Object(values) = json!({ "name": "A", "size": 1 }) else {
            unreachable!()
        };
        let named = Value::Object(named_values(&own, values));
        assert_eq!(named, json!({ "extended.name": "A", "size": 1 }));
    }
}

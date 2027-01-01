//! The relations of a record as a table of its page: see [`crm_kernel::views`].

use crm_kernel::culture::Names;
use crm_kernel::views::{Column, Kind, Line, Lines, Page, Part, Table};
use crm_kernel::{Result, TenantTx};
use serde_json::json;
use uuid::Uuid;

use crate::relating::{self, Here, Relation};

pub async fn part(tx: &mut TenantTx, object: &str, id: Uuid, page: Page) -> Result<Part> {
    let columns = vec![
        Column::new(
            "relation",
            Names::new("Liaison", "Relation", "Relación", "Beziehung", "Relazione"),
            Kind::Labels,
        ),
        Column::new(
            "record",
            Names::new("Fiche", "Record", "Ficha", "Eintrag", "Scheda"),
            Kind::Text,
        ),
        Column::new(
            "middle",
            Names::new(
                "Au milieu",
                "In the middle",
                "En medio",
                "In der Mitte",
                "Al centro",
            ),
            Kind::Text,
        ),
        Column::new(
            "off_guard",
            Names::new(
                "Hors conditions",
                "Off conditions",
                "Fuera de condiciones",
                "Außerhalb der Bedingungen",
                "Fuori condizioni",
            ),
            Kind::Boolean,
        ),
    ];
    let here = Here::of(tx, object, id).await?;
    let all = relating::all(tx, &here, None).await?;
    let total = i64::try_from(all.len()).unwrap_or(i64::MAX);
    let lines = page.of(all).into_iter().map(line).collect();
    Ok(Part::Lines(Table {
        object: None,
        columns,
        lines: Lines { lines, total },
    }))
}

fn line(one: Relation) -> Line {
    let values = [
        ("relation", json!(one.labels)),
        ("record", json!(one.record.name)),
        ("middle", json!(one.middle.map(|middle| middle.name))),
        ("off_guard", json!(one.off_guard)),
    ];
    let values = values.into_iter();
    Line {
        id: Some(one.id),
        values: values.map(|(key, value)| (key.to_owned(), value)).collect(),
    }
}

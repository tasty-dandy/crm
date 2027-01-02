//! What the linked tables show on the page of a record: see [`crm_kernel::views`].

use crm_kernel::views::{Line, Lines, Page, Part, Table as Shown};
use crm_kernel::{Result, TenantTx, screens};
use crm_schemas::{LinkedKind, Table, columns};
use uuid::Uuid;

use crate::store;

pub async fn part(
    tx: &mut TenantTx,
    known: &'static [Table],
    key: &str,
    id: Uuid,
    page: Page,
) -> Result<Option<Part>> {
    let Some(name) = key.strip_prefix(screens::LINKED) else {
        return Ok(None);
    };
    let place = store::find(tx, known, name).await?;
    let definition = place.table.definition(tx).await?;
    let mut columns = columns(tx, definition.as_ref(), &[]).await?;
    let object = crm_schemas::linked_tables(tx, known).await?;
    let own = object.into_iter().find(|own| own.table.target == name);
    if own.is_some_and(|own| own.kind == LinkedKind::Specialization) {
        // Whoever does not see the record does not see what it has there either.
        let rows = store::all(tx, &place, id, None).await?;
        let values = rows.into_iter().next().map(|row| row.extended);
        let values = crm_schemas::named_values(&[], values.unwrap_or_default());
        return Ok(Some(Part::Fields(columns, values)));
    }
    columns.extend(crm_schemas::specialized_columns(tx, place.table).await?);
    let rows = store::all(tx, &place, id, None).await?;
    let total = i64::try_from(rows.len()).unwrap_or(i64::MAX);
    let lines = page.of(rows).into_iter().map(|row| {
        let mut values = crm_schemas::named_values(&[], row.extended);
        values.extend(crm_schemas::specialized_values(row.specializations));
        Line {
            id: Some(row.id),
            values,
        }
    });
    Ok(Some(Part::Lines(Shown {
        object: None,
        columns,
        lines: Lines {
            lines: lines.collect(),
            total,
        },
    })))
}

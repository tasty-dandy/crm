//! What the linked tables show on the page of a record: see [`crm_kernel::views`].

use crm_kernel::views::{Line, Lines, Page, Part, Table as Shown};
use crm_kernel::{Result, TenantTx, screens};
use crm_schemas::{Table, columns};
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
    let columns = columns(tx, definition.as_ref(), &[]).await?;
    let rows = store::all(tx, &place, id, None).await?;
    let total = i64::try_from(rows.len()).unwrap_or(i64::MAX);
    let lines = page.of(rows).into_iter().map(|row| Line {
        id: Some(row.id),
        values: crm_schemas::named_values(&[], row.extended),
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

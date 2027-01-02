//! What the zone of a record tells of it, in each set: the one of its main address. Lists,
//! guards and reports read it as any other information, see [`crm_kernel::measures`].

use std::collections::HashMap;

use crm_kernel::culture::Labels;
use crm_kernel::measures::{Kind, Measure, ZONE};
use crm_kernel::{Result, TenantTx};

use super::contours;
use super::sets::Set;

/// A text in SQL.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

pub async fn measures(tx: &mut TenantTx) -> Result<HashMap<String, Vec<Measure>>> {
    let sets = Set::all(tx).await?;
    let mut all: HashMap<String, Vec<Measure>> = HashMap::new();
    if sets.is_empty() {
        return Ok(all);
    }
    for located in tx.located() {
        if located.position.is_none() {
            continue;
        }
        let of_it = all.entry(located.object.to_owned()).or_default();
        for set in &sets {
            for column in set.columns.iter() {
                let value = format!("z.properties ->> {}", quoted(&column.key));
                let (kind, value) = match column.kind {
                    contours::Kind::Text => (Kind::Text, value),
                    contours::Kind::Number => (Kind::Number, format!("({value})::numeric")),
                    contours::Kind::Boolean => (Kind::Flag, format!("({value})::boolean")),
                };
                let found = format!(
                    "(SELECT {value} FROM {table} a
                           JOIN territories.positions p
                                ON p.table_name = '{table}' AND p.row_id = a.id
                           JOIN territories.zones z
                                ON z.id = territories.zone_at('{set}', p.cell)
                      WHERE a.{owner} = #id AND a.{is_main})",
                    table = located.table,
                    owner = located.owner,
                    is_main = located.is_main,
                    set = set.id,
                );
                let sql = match kind {
                    Kind::Flag => format!("coalesce({found}, false)"),
                    _ => found,
                };
                let name = format!("{} – {}", set.name, column.name);
                of_it.push(Measure {
                    key: format!("{ZONE}{}.{}", set.key, column.key),
                    labels: Labels::in_each(|_| name.clone()),
                    kind,
                    sql: sql.into(),
                    reads: (located.table, located.owner),
                });
            }
        }
    }
    Ok(all)
}

//! The lists of records, sorted by a calculated field: nobody looks for one in it otherwise.

use crm_kernel::culture::Labels;
use crm_kernel::views::Sort;
use crm_kernel::{Error, Result, TenantTx};

use crate::duplicates::EXTENDED;
use crate::{Field, FieldType, Table};

/// Those of a table that can sort its records.
fn can_sort(field: &Field) -> bool {
    let types = [FieldType::Number, FieldType::Date, FieldType::Text];
    field.is_calculated()
        && field.archived_at.is_none()
        // The order would tell what is masked.
        && !field.masked
        && types.contains(&field.field_type)
}

/// By the calculated fields of a table: the largest first, then the smallest.
pub async fn calculated_sorts(tx: &mut TenantTx, table: &Table) -> Result<Vec<Sort>> {
    let Some(definition) = table.definition(tx).await? else {
        return Ok(Vec::new());
    };
    let fields = definition.active_fields().filter(|field| can_sort(field));
    let sorts = fields.flat_map(|field| {
        let sort = |before: &str, up: bool| Sort {
            key: format!("{before}{EXTENDED}{}", field.key),
            labels: labels(&field.labels, up),
        };
        [sort("-", false), sort("", true)]
    });
    Ok(sorts.collect())
}

fn labels(of: &Labels, up: bool) -> Labels {
    use crm_kernel::culture::Language::{De, En, Es, Fr, It};
    let of = of.iter().map(|(language, name)| {
        let way = match (language, up) {
            (Fr, true) => "croissant",
            (Fr, false) => "décroissant",
            (En, true) => "ascending",
            (En, false) => "descending",
            (Es, true) => "ascendente",
            (Es, false) => "descendente",
            (De, true) => "aufsteigend",
            (De, false) => "absteigend",
            (It, true) => "crescente",
            (It, false) => "decrescente",
        };
        (language, format!("{name}, {way}"))
    });
    of.collect()
}

/// The sort by a field that was added to the records, if this is one, as [`order_by`] has it.
pub fn by_field(sort: Option<&str>, descending: bool) -> Option<String> {
    let sort = sort?;
    let is = sort.trim_start_matches('-').starts_with(EXTENDED);
    is.then(|| match descending {
        true => format!("-{sort}"),
        false => sort.to_owned(),
    })
}

/// What follows ORDER BY for one of [`calculated_sorts`]. `row`: how the query calls the records.
/// Those without a value are the last ones.
pub async fn order_by(tx: &mut TenantTx, table: &Table, row: &str, sort: &str) -> Result<String> {
    let (key, way) = match sort.strip_prefix('-') {
        Some(key) => (key, "DESC"),
        None => (sort, "ASC"),
    };
    let definition = table.definition(tx).await?;
    let mut fields = definition.iter().flat_map(|one| one.active_fields());
    let field = key
        .strip_prefix(EXTENDED)
        .and_then(|key| fields.find(|field| field.key == key && can_sort(field)));
    let column = field.and_then(|field| field.column_name.as_deref());
    let column = column.ok_or(Error::NotFound)?;
    Ok(format!("{row}.\"{column}\" {way} NULLS LAST"))
}

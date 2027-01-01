//! What can be done with the rows of each table linked to a record: see
//! [`crm_kernel::deeds`]. The full name of the table tells them from the others, as in
//! `add_m_sales.account__visits`.

use crm_kernel::culture::{Labels, Language, Names};
use crm_kernel::deeds::{Asks, Deed, Done, Place as At};
use crm_kernel::records::{EXTENDED, Values};
use crm_kernel::{Result, TenantTx};
use crm_schemas::{Doing, Line, LinkedKind, OwnTable, Rows, Table, line_of, row_input};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::store::{self, Place};

const ROW: Names = Names::new("Ligne", "Line", "Línea", "Zeile", "Riga");

/// How many of its values tell a row from the others.
const TOLD: usize = 3;

fn adds(language: Language, table: &str) -> String {
    match language {
        Language::Fr => format!("Ajouter une ligne à « {table} »"),
        Language::En => format!("Add a line to “{table}”"),
        Language::Es => format!("Añadir una línea a «{table}»"),
        Language::De => format!("Zeile zu „{table}“ hinzufügen"),
        Language::It => format!("Aggiungi una riga a «{table}»"),
    }
}

fn edits(language: Language, table: &str) -> String {
    match language {
        Language::Fr => format!("Modifier une ligne de « {table} »"),
        Language::En => format!("Edit a line of “{table}”"),
        Language::Es => format!("Modificar una línea de «{table}»"),
        Language::De => format!("Zeile von „{table}“ bearbeiten"),
        Language::It => format!("Modifica una riga di «{table}»"),
    }
}

fn removes(language: Language, table: &str) -> String {
    match language {
        Language::Fr => format!("Retirer une ligne de « {table} »"),
        Language::En => format!("Remove a line of “{table}”"),
        Language::Es => format!("Retirar una línea de «{table}»"),
        Language::De => format!("Zeile von „{table}“ entfernen"),
        Language::It => format!("Rimuovi una riga da «{table}»"),
    }
}

/// The tables linked to the object of this record, if it can be changed.
async fn tables(
    tx: &mut TenantTx,
    known: &'static [Table],
    at: &At,
) -> Result<Vec<&'static OwnTable>> {
    if at.open().is_none() {
        return Ok(Vec::new());
    }
    let mut all = crm_schemas::linked_tables(tx, known).await?;
    all.retain(|own| own.kind == LinkedKind::Lines && own.table.object == at.record.object.table);
    Ok(all)
}

/// The record, its table that the key of a deed names, and what to do there.
async fn told(
    tx: &mut TenantTx,
    known: &'static [Table],
    at: &At,
    key: &str,
) -> Result<Option<(Uuid, Place, Doing)>> {
    let Some(id) = at.open() else {
        return Ok(None);
    };
    for own in tables(tx, known, at).await? {
        if let Some(doing) = Doing::of(key, own.table.name) {
            let place = store::find(tx, known, own.table.target).await?;
            return Ok(Some((id, place, doing)));
        }
    }
    Ok(None)
}

pub async fn at(tx: &mut TenantTx, known: &'static [Table], at: &At) -> Result<Vec<Deed>> {
    let mut all = Vec::new();
    for own in tables(tx, known, at).await? {
        let table = &own.table;
        // Nothing can be told of a row without any field.
        let definition = table.definition(tx).await?;
        let fields = definition.map_or(0, |definition| definition.active_fields().count());
        let (Some(id), Some(owner), 1..) = (at.open(), at.record.in_charge, fields) else {
            continue;
        };
        let place = store::find(tx, known, table.target).await?;
        let any = !store::ids(tx, &place, id).await?.is_empty();
        let named = |text: fn(Language, &str) -> String| {
            Labels::in_each(|language| text(language, table.names.get(language)))
        };
        let rows = Rows {
            name: table.name.to_owned(),
            adds: named(adds),
            edits: named(edits),
            removes: named(removes),
            needs: owner.write,
        };
        all.extend(rows.deeds(tx, at, any));
    }
    Ok(all)
}

pub async fn asks(
    tx: &mut TenantTx,
    known: &'static [Table],
    at: &At,
    key: &str,
    given: &Values,
) -> Result<Option<Asks>> {
    let Some((id, place, doing)) = told(tx, known, at, key).await? else {
        return Ok(None);
    };
    let mut lines = Vec::new();
    for (i, row) in store::all(tx, &place, id, None).await?.iter().enumerate() {
        let name = name_of(&row.extended, i);
        lines.push(Line::new(row.id, name, &json!({ EXTENDED: row.extended }))?);
    }
    let asks = doing.asks(tx, place.table, ROW, lines, Values::new(), given);
    asks.await.map(Some)
}

/// Its first values, or its place among the others.
fn name_of(extended: &Map<String, Value>, i: usize) -> String {
    let texts = extended.values().filter_map(|value| match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    });
    let texts: Vec<_> = texts.take(TOLD).collect();
    match &texts[..] {
        [] => format!("#{}", i + 1),
        texts => texts.join(", "),
    }
}

pub async fn act(
    tx: &mut TenantTx,
    known: &'static [Table],
    at: &At,
    key: &str,
    values: &Values,
) -> Result<Option<Done>> {
    let Some((id, place, doing)) = told(tx, known, at, key).await? else {
        return Ok(None);
    };
    store::check_open(tx, &place, id).await?;
    let extended = || -> Result<Map<String, Value>> {
        let mut input: Map<String, Value> = row_input(values)?;
        let extended = input.remove(EXTENDED);
        Ok(extended
            .and_then(|all| all.as_object().cloned())
            .unwrap_or_default())
    };
    match doing {
        Doing::Add => {
            store::add(tx, &place, id, &extended()?).await?;
        }
        Doing::Edit => {
            store::update(tx, &place, (id, line_of(values)?), &extended()?).await?;
        }
        Doing::Remove => store::remove(tx, &place, (id, line_of(values)?)).await?,
    }
    Ok(Some(Done {
        object: at.object().to_owned(),
        id,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_is_known_by_its_first_values() {
        let row = json!({ "day": "2026-01-02", "done": true, "size": 3 });
        assert_eq!(name_of(row.as_object().unwrap(), 0), "2026-01-02, 3");
        assert_eq!(name_of(&Map::new(), 1), "#2");
    }
}

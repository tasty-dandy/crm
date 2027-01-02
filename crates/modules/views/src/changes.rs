//! The history of a record: what happened, and what each event changed.

use std::collections::{BTreeMap, HashMap, HashSet};

use crm_kernel::culture::Names;
use crm_kernel::events::{Change, Event};
use crm_kernel::records::RecordType;
use crm_kernel::views::{self, Column, Kind};
use crm_kernel::{Result, TenantTx};
use crm_schemas::{history_page, tracked};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::contract::{Choice, Field, Line};
use crate::sheet::Wanted;
use crate::teller::Teller;

/// What is known of a table whose rows change.
struct Tracked {
    /// The part of the record that its rows are. `None` for the record itself.
    part: Option<(&'static str, Names)>,
    /// By the name of the column in the history.
    columns: Vec<(String, Column)>,
}

/// A field that an event changed, with its raw values.
struct Changed<'a> {
    column: &'a Column,
    before: Value,
    after: Value,
}

fn columns() -> Vec<Column> {
    let text = |key, names| Column::new(key, names, Kind::Text);
    let when = Names::new("Date", "Date", "Fecha", "Datum", "Data");
    let event = Names::new("Événement", "Event", "Evento", "Ereignis", "Evento");
    let person = Names::new("Personne", "Person", "Persona", "Person", "Persona");
    let connection = Names::new(
        "Connexion",
        "Connection",
        "Conexión",
        "Verbindung",
        "Connessione",
    );
    let origin = Names::new(
        "À l'origine",
        "At the origin",
        "En el origen",
        "Auslöser",
        "All'origine",
    );
    let of = Names::new("Sur", "About", "Sobre", "Zu", "Su");
    let changes = Names::new(
        "Modifications",
        "Changes",
        "Cambios",
        "Änderungen",
        "Modifiche",
    );
    let field = Names::new("Champ", "Field", "Campo", "Feld", "Campo");
    let before = Names::new("Avant", "Before", "Antes", "Vorher", "Prima");
    let after = Names::new("Après", "After", "Después", "Nachher", "Dopo");
    let changed = vec![
        Column::new("field", field, Kind::Named),
        Column::new("before", before, Kind::Raw),
        Column::new("after", after, Kind::Raw),
    ];
    vec![
        Column::new("occurred_at", when, Kind::Moment),
        Column::new("event", event, Kind::Named),
        text("person", person),
        text("connection", connection),
        text("origin", origin),
        text("record", of),
        Column::new("changes", changes, Kind::Group(changed)).many(),
    ]
}

/// The events of a record, the last ones first, and how many there are in all.
pub async fn history(
    tx: &mut TenantTx,
    teller: &mut Teller,
    record: &RecordType,
    id: Uuid,
    wanted: &Wanted,
) -> Result<(Vec<Field>, Vec<Line>, i64)> {
    let object = record.object.name;
    let (events, total) = history_page(tx, object, id, wanted.sources, wanted.page()?).await?;
    let mut tables = tables(tx, record).await?;
    let mut known = HashSet::from([object.to_owned()]);
    let records = tx.records().await?;
    for source in events.iter().filter_map(|event| event.of.as_ref()) {
        if !known.insert(source.object.clone()) {
            continue;
        }
        let mut records = records.iter();
        if let Some(record) = records.find(|one| one.object.name == source.object) {
            tables.extend(self::tables(tx, record).await?);
        }
    }
    let mut lines = Vec::new();
    for event in events {
        let changes = changes(tx, teller, &tables, &event).await?;
        lines.push(line(tx, teller, event, changes));
    }
    Ok((teller.fields(&columns()), lines, total))
}

fn line(tx: &TenantTx, teller: &Teller, event: Event, changes: Vec<Value>) -> Line {
    let words = &teller.words;
    let text = match (views::event_names(tx, &event.kind), &event.labels) {
        (_, Some(labels)) => words.text(labels),
        (Some(names), None) => names.get(words.language).to_owned(),
        (None, None) => event.kind.clone(),
    };
    let named = Choice {
        key: event.kind,
        text,
    };
    let values = [
        ("occurred_at", json!(event.occurred_at)),
        ("event", json!(named)),
        ("person", json!(event.actor_name)),
        ("connection", json!(event.connection)),
        ("origin", json!(event.origin_name)),
        ("record", json!(event.of.map(|source| source.name))),
        ("changes", Value::Array(changes)),
    ];
    let values = values.into_iter();
    Line {
        key: None,
        values: values
            .map(|(key, value)| (key.to_owned(), value))
            .collect::<BTreeMap<_, _>>(),
    }
}

/// The tables that the history of a record tells of.
async fn tables(tx: &mut TenantTx, record: &RecordType) -> Result<HashMap<&'static str, Tracked>> {
    let object = record.object;
    let own = record.own();
    let mut columns = Vec::new();
    for key in &own {
        // A part of it is told by its own rows.
        if let Ok(column) = record.column(key)
            && !object.parts.iter().any(|part| part.field == *key)
        {
            columns.push(((*key).to_owned(), column));
        }
    }
    if let Some(properties) = &object.properties {
        columns.extend(tracked(tx, properties.target, &own).await?);
    }
    let mut tables = HashMap::from([(
        object.table,
        Tracked {
            part: None,
            columns,
        },
    )]);
    for part in object.parts {
        let shown = record.part_columns(part.table);
        let own: Vec<String> = shown.iter().map(|column| column.key.clone()).collect();
        let own: Vec<&str> = own.iter().map(String::as_str).collect();
        let properties = match &part.properties {
            Some(properties) => tracked(tx, properties.target, &own).await?,
            None => Vec::new(),
        };
        let shown = shown.into_iter().map(|column| (column.key.clone(), column));
        let columns = shown.chain(properties).collect();
        let tracked = Tracked {
            part: Some((part.field, part.names)),
            columns,
        };
        tables.insert(part.table, tracked);
    }
    Ok(tables)
}

/// What an event changed: each field of the record, and each row of its parts.
async fn changes(
    tx: &mut TenantTx,
    teller: &mut Teller,
    tables: &HashMap<&'static str, Tracked>,
    event: &Event,
) -> Result<Vec<Value>> {
    let mut told = Vec::new();
    for (table, before, after) in rows(&event.changes) {
        let Some(tracked) = tables.get(table) else {
            continue;
        };
        let changed = differences(&tracked.columns, before, after);
        if changed.is_empty() {
            continue;
        }
        let values = changed.iter().flat_map(|one| {
            let column = one.column;
            [(column, &one.before), (column, &one.after)]
        });
        teller.learn(tx, &values.collect::<Vec<_>>()).await?;
        match tracked.part {
            None => told.extend(changed.iter().map(|one| {
                json!({
                    "field": Choice {
                        key: one.column.key.clone(),
                        text: teller.words.text(&one.column.labels),
                    },
                    "before": teller.tell(one.column, &one.before),
                    "after": teller.tell(one.column, &one.after),
                })
            })),
            Some((field, names)) => {
                let side = |is_there: bool, value: fn(&Changed<'_>) -> Value| {
                    let values = changed.iter().map(|one| {
                        let told = teller.tell(one.column, &value(one));
                        (one.column.key.clone(), told)
                    });
                    is_there.then(|| values.collect::<Map<_, _>>())
                };
                told.push(json!({
                    "field": Choice {
                        key: field.to_owned(),
                        text: names.get(teller.words.language).to_owned(),
                    },
                    "before": side(before.is_some(), |one| one.before.clone()),
                    "after": side(after.is_some(), |one| one.after.clone()),
                }));
            }
        }
    }
    Ok(told)
}

type Side<'a> = Option<&'a Value>;

/// Each row that changed, as it was and as it became: an operation may write it many
/// times.
fn rows(changes: &[Change]) -> Vec<(&str, Side<'_>, Side<'_>)> {
    let mut rows: Vec<(Uuid, (&str, Side<'_>, Side<'_>))> = Vec::new();
    for change in changes {
        let table = change.table_name.as_str();
        let known = rows
            .iter_mut()
            .find(|(id, (of, ..))| *id == change.row_id && *of == table);
        match known {
            Some((_, (_, _, after))) => *after = change.after.as_ref(),
            None => {
                let row = (table, change.before.as_ref(), change.after.as_ref());
                rows.push((change.row_id, row));
            }
        }
    }
    rows.into_iter().map(|(_, row)| row).collect()
}

fn differences<'a>(
    columns: &'a [(String, Column)],
    before: Side<'_>,
    after: Side<'_>,
) -> Vec<Changed<'a>> {
    let value = |side: Side<'_>, name: &str| {
        let value = side.and_then(|row| row.get(name));
        value.cloned().unwrap_or_default()
    };
    let changed = columns.iter().map(|(name, column)| Changed {
        column,
        before: value(before, name),
        after: value(after, name),
    });
    changed.filter(|one| one.before != one.after).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_changed_is_told() {
        let column = |key: &str| {
            let names = Names::new("a", "a", "a", "a", "a");
            (key.to_owned(), Column::new(key, names, Kind::Text))
        };
        let columns = [column("name"), column("city"), column("vat")];
        let before = json!({ "name": "A", "city": "Lyon", "version": 1 });
        let after = json!({ "name": "A", "city": "Nantes", "vat": null, "version": 2 });
        let changed = differences(&columns, Some(&before), Some(&after));
        let [city] = &changed[..] else {
            panic!("{} changes", changed.len())
        };
        assert_eq!(city.column.key, "city");
        assert_eq!(
            (&city.before, &city.after),
            (&json!("Lyon"), &json!("Nantes"))
        );
        let created = differences(&columns, None, Some(&after));
        let keys: Vec<_> = created.iter().map(|one| one.column.key.as_str()).collect();
        assert_eq!(keys, ["name", "city"]);
    }
}

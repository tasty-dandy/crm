//! The fields of an object or of a linked table, given all at once by a program when it makes
//! the table or changes it. Each line has the settings of one field: see [`field_building`].

use std::collections::HashSet;

use crm_kernel::building::{Parts, Wrong};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::parameters::{Parameter, ParameterKind};
use crm_kernel::{Error, Reason as Common, Result, TenantTx};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::agreeing::CONFIRMED;
use crate::asked::GENERAL;
use crate::building::point;
use crate::field_building::{
    self, AFTER, FIXED, KEY, Known, LIMITS, LIST, PERSONAL, Place, TARGET, TYPE, text, type_names,
};
use crate::list_building::{Became, moved, sorted};
use crate::model::FieldType;
use crate::{Reason, Table, own, personal, store};

pub const FIELDS: &str = "fields";

type Given = Map<String, Value>;

const NAMES: Names = Names::new("Champs", "Fields", "Campos", "Felder", "Campi");
const HELP: Names = Names::new(
    "Dans l'ordre voulu, sans ceux que le CRM fournit. Un champ se reconnaît à sa clé ; sans clé connue, il est ajouté. Un champ absent est gardé : le supprimer est une action de ce champ. Les champs d'un groupe s'ajoutent avec l'action « Ajouter un champ » de ce groupe.",
    "In the order wanted, without those that the CRM supplies. A field is known by its key; without a known key, it is added. One that is left out is kept: deleting it is an action of this field. The fields of a group are added with the action “Add a field” of this group.",
    "En el orden deseado, sin los que el CRM proporciona. Un campo se reconoce por su clave; sin clave conocida, se añade. Un campo ausente se conserva: eliminarlo es una acción de ese campo. Los campos de un grupo se añaden con la acción «Añadir un campo» de ese grupo.",
    "In der gewünschten Reihenfolge, ohne die vom CRM gelieferten. Ein Feld wird an seinem Schlüssel erkannt; ohne bekannten Schlüssel wird es hinzugefügt. Ein fehlendes Feld bleibt: Löschen ist eine Aktion dieses Felds. Die Felder einer Gruppe werden mit der Aktion „Feld hinzufügen“ dieser Gruppe hinzugefügt.",
    "Nell'ordine voluto, senza quelli forniti dal CRM. Un campo si riconosce dalla chiave; senza una chiave nota, viene aggiunto. Un campo assente resta: eliminarlo è un'azione di quel campo. I campi di un gruppo si aggiungono con l'azione «Aggiungi un campo» di quel gruppo.",
);
const KEY_NAMES: Names = Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave");
const KEY_HELP: Names = Names::new(
    "Pour un nouveau champ, elle est créée à partir du nom en anglais si elle n'est pas donnée.",
    "For a new field, it is made from the English name when it is not given.",
    "Para un campo nuevo, se crea a partir del nombre en inglés si no se indica.",
    "Bei einem neuen Feld wird er aus dem englischen Namen gebildet, wenn er fehlt.",
    "Per un nuovo campo, viene creata dal nome in inglese se non è indicata.",
);
const ONLY_FOR: Names = Names::new(
    "Seulement pour : {types}.",
    "Only for: {types}.",
    "Solo para: {types}.",
    "Nur für: {types}.",
    "Solo per: {types}.",
);

/// The lines that values give.
pub fn given_in(values: &Given) -> Vec<Given> {
    let lines = values.get(FIELDS).and_then(Value::as_array);
    let lines = lines.into_iter().flatten().filter_map(Value::as_object);
    lines.cloned().collect()
}

/// For which types a setting is, when it is not for all of them.
fn only_for(one: &Parameter) -> Option<Labels> {
    let when = one.when.iter().find(|when| when.key == TYPE)?;
    let types = when.values.iter();
    let types: Vec<Names> = types
        .filter_map(|value| serde_json::from_value::<FieldType>(json!(value)).ok())
        .map(type_names)
        .collect();
    Some(Labels::in_each(|language| {
        let names: Vec<_> = types.iter().map(|names| names.get(language)).collect();
        ONLY_FOR.get(language).replace("{types}", &names.join(", "))
    }))
}

/// What each line can have, whatever its type: the same setting can be there twice, with a
/// kind of its own for each type.
async fn columns(
    tx: &mut TenantTx,
    known: &'static [Table],
    place: &Place,
    lines: &[Given],
) -> Result<Vec<Parameter>> {
    let given: Vec<&Given> = lines.iter().collect();
    let has = place.others(None);
    let all = field_building::parameters_with(tx, known, place, None, &given, &has).await?;
    let key = Parameter::new(KEY, KEY_NAMES, GENERAL, ParameterKind::Text).help(KEY_HELP);
    // Its place is that of the line.
    let rest = all
        .into_iter()
        .filter(|one| one.key != KEY && one.key != AFTER);
    let personal = Parameter::new(PERSONAL, personal::NAMES, GENERAL, ParameterKind::YesNo);
    let searchable = field_building::searchable();
    let marks = [personal, searchable];
    let all = [key].into_iter().chain(rest).chain(marks);
    Ok(all
        .map(|one| Parameter {
            // None is required of a field that is known.
            required: false,
            detail: only_for(&one).into_iter().collect(),
            ..one
        })
        .collect())
}

/// What is asked for the fields of a table, and those that it has.
pub async fn parameter(
    tx: &mut TenantTx,
    known: &'static [Table],
    place: &Place,
    given: &Given,
) -> Result<(Parameter, Value)> {
    let columns = columns(tx, known, place, &given_in(given)).await?;
    let told = place.others(None).into_iter().map(|field| {
        let known = Known::alone(field);
        let mut line = started(place, Some(&known), &Given::new(), &columns);
        // A name in a language that the company no longer has stays without being told.
        line.retain(|key, _| columns.iter().any(|one| one.key == *key));
        Value::Object(line)
    });
    let told = told.collect();
    let lines = Parameter::new(FIELDS, NAMES, GENERAL, ParameterKind::Lines);
    Ok((lines.columns(columns).help(HELP), told))
}

/// What a field has until the line says something else, with only the settings of its type.
fn started(place: &Place, known: Option<&Known>, line: &Given, columns: &[Parameter]) -> Given {
    let mut start = field_building::start(place, known, line);
    start.remove(AFTER);
    let mut now = start.clone();
    now.extend(line.clone());
    start.retain(|key, _| {
        let mut asked = columns.iter().filter(|one| one.key == *key).peekable();
        asked.peek().is_none() || asked.any(|one| one.applies(&now))
    });
    start
}

/// A day tells by itself that the limit is a date.
fn with_kinds(mut line: Given, field_type: &Value) -> Given {
    for (kind, day) in LIMITS {
        let has_day = line.get(day).is_some_and(|day| !day.is_null());
        if has_day && *field_type == json!(FieldType::Date) && !line.contains_key(kind) {
            line.insert(kind.to_owned(), json!(FIXED));
        }
    }
    line
}

/// Adds and changes what the lines tell of the fields of this table, in their order. All that
/// is refused is told at once, and then whoever calls undoes it all. `agreed`: with what it
/// changes for those that send an event.
pub async fn merge(
    tx: &mut TenantTx,
    known: &'static [Table],
    target: &str,
    lines: &[Given],
    agreed: bool,
) -> Result<(Parts, Vec<Wrong>)> {
    let languages = culture::languages(tx).await?;
    let mut place = Place::at(tx, known, target, None).await?;
    let columns = columns(tx, known, &place, lines).await?;
    let supplied = supplied(tx, target).await?;
    let tables = own::tables(tx, known).await?;
    let (mut added, mut changed) = (HashSet::new(), HashSet::new());
    let (mut ids, mut seen, mut wrong) = (vec![None; lines.len()], HashSet::new(), Vec::new());
    // Those that are known first: a name that one of them gives up is free.
    let is_known = |at: &usize| {
        let key = text(&lines[*at], KEY);
        key.is_some_and(|key| place.others(None).iter().any(|one| one.key == key))
    };
    let (known_first, new): (Vec<usize>, Vec<usize>) = (0..lines.len()).partition(is_known);
    for at in known_first.into_iter().chain(new) {
        let line = &lines[at];
        let key = text(line, KEY);
        point(tx, "SAVEPOINT line").await?;
        let done = match key {
            Some(key) if !seen.insert(key) => {
                let key = key.to_owned();
                Err(Error::conflict(Reason::KeyTaken { key }).on(KEY))
            }
            _ => {
                let about = (&columns[..], &supplied, agreed);
                set(tx, &tables, &languages, &place, about, line).await
            }
        };
        match done {
            Ok(became) => {
                let id = match became {
                    Became::Added(id) => {
                        added.insert(id);
                        id
                    }
                    Became::Changed(id) => {
                        changed.insert(id);
                        id
                    }
                    Became::Kept(id) => id,
                };
                ids[at] = Some(id);
            }
            Err(error) if error.reason().is_some() => {
                point(tx, "ROLLBACK TO SAVEPOINT line").await?;
                wrong.push((at, error));
            }
            Err(error) => return Err(error),
        }
        place = Place::at(tx, known, target, None).await?;
    }
    wrong.sort_by_key(|(at, _)| *at);
    let wrong: Vec<_> = (wrong.into_iter())
        .map(|(at, error)| Wrong {
            field: match error.field() {
                Some(field) => format!("{FIELDS}[{at}].{field}"),
                None => format!("{FIELDS}[{at}]"),
            },
            error,
        })
        .collect();
    let now: Vec<Uuid> = place.others(None).iter().map(|one| one.id).collect();
    let given: Vec<Uuid> = ids.into_iter().flatten().collect();
    let wanted = sorted(&now, &given);
    if let Some(schema) = place.schema.filter(|_| wrong.is_empty() && wanted != now) {
        changed.extend(moved(&now, &wanted, &added));
        store::reorder_fields(tx, schema, &wanted).await?;
        place = Place::at(tx, known, target, None).await?;
    }
    let mut parts = Parts::default();
    for field in place.others(None) {
        let among = if added.contains(&field.id) {
            &mut parts.added
        } else if changed.contains(&field.id) {
            &mut parts.changed
        } else {
            &mut parts.kept
        };
        among.push(field.key.clone());
    }
    Ok((parts, wrong))
}

/// The keys of the fields that the program supplies to this table.
async fn supplied(tx: &mut TenantTx, target: &str) -> Result<HashSet<&'static str>> {
    let structure = tx.structure().await?;
    let mut tables = structure.tables.iter();
    let table = tables.find(|table| table.target == Some(target));
    let fields = table.into_iter().flat_map(|table| &table.fields);
    Ok(fields.map(|field| field.key).collect())
}

/// One line: changes the field that has its key, or adds it.
async fn set(
    tx: &mut TenantTx,
    tables: &[&'static Table],
    languages: &[Language],
    place: &Place,
    (columns, supplied, agreed): (&[Parameter], &HashSet<&'static str>, bool),
    line: &Given,
) -> Result<Became> {
    let key = text(line, KEY);
    let fields = place.others(None);
    let known = key.and_then(|key| fields.into_iter().find(|one| one.key == key));
    if known.is_none() && key.is_some_and(|key| supplied.contains(key)) {
        return Err(Error::conflict(Reason::SuppliedByCrm).on(KEY));
    }
    let known = known.map(Known::alone);
    let before = started(place, known.as_ref(), &Given::new(), columns);
    let field_type = line.get(TYPE).or_else(|| before.get(TYPE));
    let line = with_kinds(line.clone(), field_type.unwrap_or(&Value::Null));
    let mut now = started(place, known.as_ref(), &line, columns);
    now.extend(line);
    now.retain(|_, value| !value.is_null());
    if let Some(known) = &known
        && now == before
    {
        return Ok(Became::Kept(known.field.id));
    }
    for (name, field_type) in [(LIST, FieldType::List), (TARGET, FieldType::Link)] {
        if now.get(TYPE) == Some(&json!(field_type)) && text(&now, name).is_none() {
            return Err(Error::invalid(Common::Required).on(name));
        }
    }
    if agreed {
        now.insert(CONFIRMED.to_owned(), json!(true));
    }
    let (_, id) = field_building::write(tx, tables, languages, place, known.as_ref(), &now).await?;
    Ok(match known {
        Some(_) => Became::Changed(id),
        None => Became::Added(id),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(value: Value) -> Given {
        value.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn a_day_is_a_fixed_date() {
        let line = given(json!({ "minimum": "2027-01-01", "maximum": null }));
        let now = with_kinds(line.clone(), &json!("date"));
        assert_eq!(now["minimum.kind"], "fixed");
        assert!(!now.contains_key("maximum.kind"));
        let number = with_kinds(line, &json!("number"));
        assert!(!number.contains_key("minimum.kind"));
        let said = given(json!({ "minimum": "2027-01-01", "minimum.kind": "today" }));
        assert_eq!(with_kinds(said.clone(), &json!("date")), said);
    }

    #[test]
    fn a_setting_tells_its_types() {
        let one = Parameter::new("minimum", KEY_NAMES, GENERAL, ParameterKind::Number);
        assert!(only_for(&one).is_none());
        let told = only_for(&one.when(TYPE, &["number", "date"])).unwrap();
        assert_eq!(told.get(Language::En), Some("Only for: Number, Date."));
    }
}

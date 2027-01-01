//! What can be done with the relations of a record: see [`crm_kernel::deeds`].

use crm_kernel::culture::{Labels, Language, Names};
use crm_kernel::deeds::{Asks, Deed, Done, Place};
use crm_kernel::fields::{Choice, Field, Kind};
use crm_kernel::records::Values;
use crm_kernel::{Error, Result, TenantTx};
use crm_schemas::{Doing, LINE, Rows, edited, line_of};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::relating::{self, Here, Input, Relation};
use crate::{RELATION, store};

const TYPE: &str = "type";
const RECORD: &str = "record";
const MIDDLE: &str = "middle";

const ADD: Names = Names::new(
    "Relier à une fiche",
    "Relate to a record",
    "Relacionar con una ficha",
    "Mit einem Eintrag verbinden",
    "Collega a una scheda",
);
const EDIT: Names = Names::new(
    "Modifier une liaison",
    "Change a relation",
    "Modificar una relación",
    "Beziehung ändern",
    "Modifica una relazione",
);
const REMOVE: Names = Names::new(
    "Retirer une liaison",
    "Remove a relation",
    "Retirar una relación",
    "Beziehung entfernen",
    "Rimuovi una relazione",
);

fn here(place: &Place) -> Option<Here> {
    let record = place.record.clone();
    Some(Here {
        id: place.open()?,
        record,
    })
}

/// Those that can be changed.
async fn changeable(tx: &mut TenantTx, here: &Here) -> Result<Vec<Relation>> {
    let mut all = relating::all(tx, here, None).await?;
    all.retain(|one| one.off.is_none());
    Ok(all)
}

pub async fn at(tx: &mut TenantTx, place: &Place) -> Result<Vec<Deed>> {
    let Some(here) = here(place) else {
        return Ok(Vec::new());
    };
    let object = place.object();
    let types = store::all(tx).await?;
    let is_about = |one: &&crate::model::Type| one.source == object || one.target == object;
    let mut types = types.iter().filter(is_about).peekable();
    if types.peek().is_none() {
        return Ok(Vec::new());
    }
    let adds = types.any(|one| one.archived_at.is_none());
    let needs = relating::in_charge(&place.record)?.write;
    let rows = Rows {
        name: RELATION.to_owned(),
        adds: ADD.into(),
        edits: EDIT.into(),
        removes: REMOVE.into(),
        needs,
    };
    let there = changeable(tx, &here).await?;
    let middle = there.iter().any(|one| one.middle.is_some());
    let mut all = rows.deeds(tx, place, !there.is_empty());
    all.retain(|deed| match Doing::of(&deed.key, RELATION) {
        Some(Doing::Add) => adds,
        Some(Doing::Edit) => middle,
        _ => true,
    });
    Ok(all)
}

fn sentence(language: Language, middle: &str) -> String {
    match language {
        Language::Fr => format!("« {middle} » sera archivé."),
        Language::En => format!("“{middle}” will be archived."),
        Language::Es => format!("«{middle}» se archivará."),
        Language::De => format!("„{middle}“ wird archiviert."),
        Language::It => format!("«{middle}» sarà archiviato."),
    }
}

/// What to fill in for the record in the middle.
async fn middle_field(tx: &mut TenantTx, object: &str) -> Result<(Field, Values)> {
    let record = crm_kernel::views::record(tx, object).await?;
    let Asks {
        mut fields, start, ..
    } = crm_schemas::new_record(tx, &record).await?;
    for field in &mut fields {
        // It is named after both records.
        field.required &= field.key != "name";
    }
    let start = start.into_iter().filter(|(_, value)| !value.is_null());
    let field = Field {
        fields,
        ..Field::new(MIDDLE, record.object.names, Kind::Group)
    };
    Ok((field, start.collect()))
}

pub async fn asks(
    tx: &mut TenantTx,
    place: &Place,
    key: &str,
    given: &Values,
) -> Result<Option<Asks>> {
    let (Some(doing), Some(here)) = (Doing::of(key, RELATION), here(place)) else {
        return Ok(None);
    };
    if doing == Doing::Add {
        return adding(tx, &here, given).await.map(Some);
    }
    let mut lines = changeable(tx, &here).await?;
    if doing == Doing::Edit {
        lines.retain(|one| one.middle.is_some());
    }
    let choices = lines.iter().map(|one| Choice {
        key: one.id.to_string(),
        labels: Labels::in_each(|language| {
            let name = one
                .labels
                .get(language)
                .or(one.labels.iter().next().map(|(_, text)| text));
            format!("{}: {}", name.unwrap_or_default(), one.record.name)
        }),
    });
    let name = Names::new("Liaison", "Relation", "Relación", "Beziehung", "Relazione");
    let which = Field {
        choices: choices.collect(),
        ..Field::new(LINE, name, Kind::Choice).required()
    };
    let chosen = given.get(LINE).and_then(Value::as_str);
    let chosen = lines
        .into_iter()
        .find(|one| Some(&*one.id.to_string()) == chosen);
    let middle = chosen.as_ref().and_then(|one| one.middle.clone());
    if doing == Doing::Remove {
        let confirmation = middle
            .filter(|middle| !middle.archived)
            .map(|middle| Labels::in_each(|language| sentence(language, &middle.name)));
        return Ok(Some(Asks {
            confirmation,
            ..edited(which, Vec::new(), chosen.map(|_| Values::new()))
        }));
    }
    let Some(middle) = middle else {
        return Ok(Some(edited(which, Vec::new(), None)));
    };
    let (field, _) = middle_field(tx, &middle.object).await?;
    let extended = middle.extended.into_iter();
    let extended = extended.map(|(key, value)| (format!("extended.{key}"), value));
    let mut now: Values = extended.filter(|(_, value)| !value.is_null()).collect();
    now.insert("name".to_owned(), json!(middle.name));
    now.retain(|key, _| field.fields.iter().any(|field| field.key == *key));
    let now = Values::from_iter([(MIDDLE.to_owned(), Value::Object(now))]);
    Ok(Some(edited(which, vec![field], Some(now))))
}

/// The type first, then what it leads to, and what it has in the middle.
async fn adding(tx: &mut TenantTx, here: &Here, given: &Values) -> Result<Asks> {
    let offered = relating::offered(tx, here).await?;
    let choices = offered.iter().map(|one| Choice {
        key: one.key.clone(),
        labels: one.labels.clone(),
    });
    let which = Names::new("Liaison", "Relation", "Relación", "Beziehung", "Relazione");
    let mut fields = vec![Field {
        choices: choices.collect(),
        ..Field::new(TYPE, which, Kind::Choice).required()
    }];
    let mut start = Values::new();
    let chosen = given.get(TYPE).and_then(Value::as_str);
    if let Some(one) = offered.iter().find(|one| Some(&*one.key) == chosen) {
        let record = Names::new("Fiche", "Record", "Ficha", "Eintrag", "Scheda");
        fields.push(Field {
            object: Some(one.object.clone()),
            ..Field::new(RECORD, record, Kind::Record).required()
        });
        if let Some(middle) = &one.middle {
            let (field, usual) = middle_field(tx, middle).await?;
            if !usual.is_empty() {
                start.insert(MIDDLE.to_owned(), Value::Object(usual));
            }
            fields.push(field);
        }
    }
    Ok(Asks {
        fields,
        start,
        ..Asks::default()
    })
}

fn middle_of(values: &Values) -> Option<Values> {
    let given = values.get(MIDDLE)?.as_object()?;
    Some(crm_schemas::record_values(given))
}

pub async fn act(
    tx: &mut TenantTx,
    place: &Place,
    key: &str,
    values: &Values,
) -> Result<Option<Done>> {
    let (Some(doing), Some(here)) = (Doing::of(key, RELATION), here(place)) else {
        return Ok(None);
    };
    match doing {
        Doing::Add => {
            let offered = relating::offered(tx, &here).await?;
            let chosen = values.get(TYPE).and_then(Value::as_str);
            let one = offered.iter().find(|one| Some(&*one.key) == chosen);
            let one = one.ok_or(Error::NotFound)?;
            let other = values.get(RECORD).and_then(Value::as_str);
            let other = other.and_then(|id| Uuid::parse_str(id).ok());
            let input = Input {
                type_id: one.type_id,
                side: one.side,
                record: other.ok_or(Error::NotFound)?,
                middle: middle_of(values),
            };
            relating::relate(tx, &here, input).await?;
        }
        Doing::Edit => {
            let middle = middle_of(values).unwrap_or_default();
            relating::edit(tx, &here, line_of(values)?, &middle).await?;
        }
        Doing::Remove => relating::remove(tx, &here, line_of(values)?).await?,
    }
    Ok(Some(Done {
        object: place.object().to_owned(),
        id: here.id,
    }))
}

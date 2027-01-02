//! What a file has, for whoever settles where its columns go: nothing is saved.

use std::collections::BTreeMap;

use crm_kernel::culture::{Labels, Names};
use crm_kernel::masks::mask;
use crm_kernel::{Result, TenantTx};
use crm_schemas::{DuplicateRule, FieldType, Table};
use crm_transactions::Base;
use serde::Serialize;
use ts_rs::TS;

use crate::cell::Cell;
use crate::convert::{Form, Words, guess, plain};
use crate::file::{Sheet, same};
use crate::model::{Column, Object, Settings};
use crate::presets::{self, Offered};
use crate::refusals::{Sight, is_reasons};
use crate::slots;

/// Values of a column that are shown, and words that someone can settle at once.
const EXAMPLES: usize = 3;
const MOST_WORDS: usize = 100;
const LONGEST_EXAMPLE: usize = 80;

/// An object that an import can fill.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportObject")]
pub struct Fillable {
    /// Name of its type of record.
    pub name: &'static str,
    /// What has the properties of its records.
    pub target: &'static str,
    pub names: Names,
    pub plurals: Names,
    pub fields: Vec<Filled>,
    /// The ones that tell two records are the same.
    pub rules: Vec<Rule>,
    /// Those that the person can choose to complete its new records.
    pub presets: Vec<Offered>,
    /// Its records are people: nobody recognises someone who was anonymised.
    pub people: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportField")]
pub struct Filled {
    /// `name`, `extended.reference`, or `addresses.city` for what goes with the record.
    pub field: String,
    pub labels: Labels,
    #[serde(rename = "type")]
    pub field_type: FieldType,
    pub required: bool,
    /// An empty cell can empty it.
    pub clears: bool,
    /// The import can say it once for all the records that it makes.
    pub fixable: bool,
    /// For a list: those that can be chosen.
    pub values: Vec<Choice>,
    /// For a link: what its record can be found by.
    pub by: Vec<Choice>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportChoice")]
pub struct Choice {
    pub key: String,
    pub labels: Labels,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportRule")]
pub struct Rule {
    pub labels: Labels,
    /// It tells which record a row is. Otherwise, only what the row looks like.
    pub sure: bool,
    /// As the fields of the object are written.
    pub fields: Vec<String>,
}

/// A file as it was read.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportReading")]
pub struct Reading {
    pub sheets: Vec<String>,
    pub sheet: Option<String>,
    pub rows: usize,
    pub columns: Vec<ReadColumn>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportReadColumn")]
pub struct ReadColumn {
    pub examples: Vec<String>,
    /// As the import has it, or as its title and its cells say.
    pub proposed: Column,
    /// The import already had it.
    pub known: bool,
    /// How its cells seem to be written.
    pub date: Option<Form>,
    pub number: Option<Form>,
    /// By field of the object, its words that go to no value.
    pub unknown: BTreeMap<String, Vec<String>>,
}

pub async fn objects(tx: &mut TenantTx, tables: &'static [Table]) -> Result<Vec<Fillable>> {
    let mut all = Vec::new();
    for name in Object::all(tx).await? {
        if let Some(object) = Object::find(tx, tables, name).await? {
            all.push(fillable(tx, &object).await?);
        }
    }
    Ok(all)
}

async fn fillable(tx: &mut TenantTx, object: &Object) -> Result<Fillable> {
    let mut fields = Vec::new();
    for slot in &object.slots {
        let by = match slot.kind {
            FieldType::Link => object.found_by(tx, slot).await?,
            _ => Vec::new(),
        };
        // Nothing could find its records.
        if slot.kind == FieldType::Link && by.is_empty() {
            continue;
        }
        fields.push(Filled {
            field: slot.name.clone(),
            labels: slot.labels.clone(),
            field_type: slot.kind,
            required: slot.required,
            clears: slot.clears,
            fixable: slot.is_fixable(),
            values: slots::choices(tx, slot).await?,
            by: by
                .into_iter()
                .map(|(key, labels)| Choice { key, labels })
                .collect(),
        });
    }
    let rules = crm_schemas::all_duplicate_rules_of(tx, object.table().target).await?;
    let mut rules: Vec<Rule> = rules
        .into_iter()
        .map(|rule| Rule {
            sure: rule.is_sure(),
            labels: rule.labels,
            fields: rule.fields,
        })
        .collect();
    let mut beside: Vec<Base> = Vec::new();
    for (of, _) in object.slots.iter().filter_map(|slot| slot.part.as_ref()) {
        if !beside.contains(of) {
            beside.push(*of);
        }
    }
    for of in beside {
        for rule in crm_schemas::all_duplicate_rules_of(tx, of.table().target).await? {
            rules.extend(rules_beside(object, of, &rule));
        }
    }
    Ok(Fillable {
        presets: presets::offered(tx, object).await?,
        people: object.is_people(),
        name: object.name(),
        target: object.table().target,
        names: object.written.object().names,
        plurals: object.table().names,
        fields,
        rules,
    })
}

/// A rule on what goes with the record, by the columns that are enough for it: any type of
/// e-mail is, when it compares them. Nothing if it compares what no column fills.
fn rules_beside(object: &Object, of: Base, rule: &DuplicateRule) -> Vec<Rule> {
    let slots = object.slots.iter().filter(|slot| slot.of(of).is_some());
    let made = |fields| Rule {
        sure: rule.is_sure(),
        labels: rule.labels.clone(),
        fields,
    };
    if matches!(of, Base::Email | Base::Phone) {
        let known = |field: &String| ["kind", "value"].contains(&field.as_str());
        return match rule.fields.iter().all(known) {
            true => slots.map(|slot| made(vec![slot.name.clone()])).collect(),
            false => Vec::new(),
        };
    }
    let slots: Vec<_> = slots.collect();
    let fields = rule.fields.iter().map(|field| {
        let mut slots = slots.iter();
        let slot = slots.find(|slot| slot.of(of) == Some(field))?;
        Some(slot.name.clone())
    });
    let fields: Option<Vec<String>> = fields.collect();
    fields.map(made).into_iter().collect()
}

/// `settings`: those of the import that is being changed. `sight`: of a file that is not read
/// for the first time, what is told of its columns wherever they went.
pub async fn told(
    tx: &mut TenantTx,
    object: &Object,
    settings: Option<&Settings>,
    sight: Option<&Sight>,
    sheet: Sheet,
) -> Result<Reading> {
    // Once for each field: every column is looked at with all of them.
    let mut lists: Vec<(String, Words)> = Vec::new();
    for slot in &object.slots {
        if matches!(slot.kind, FieldType::List | FieldType::Boolean) {
            let words = slots::words_of(tx, slot, &BTreeMap::new()).await?;
            lists.push((slot.name.clone(), words));
        }
    }
    let masked = object.masked(tx).await?;
    let mut taken: Vec<String> = Vec::new();
    let mut columns = Vec::new();
    for (at, name) in sheet.headers.iter().enumerate() {
        if is_reasons(name) && at + 1 == sheet.headers.len() {
            continue;
        }
        let cells = sheet.rows.iter().filter_map(|row| row.cells.get(at));
        let cells = cells.filter(|cell| !cell.is_empty());
        let words = words(cells.clone());
        let unknown = lists.iter().map(|(field, known)| {
            let boolean = known.find("true") == Some("true");
            let unknown = words.iter().filter(|cell| match boolean {
                true => known.boolean(cell).is_err(),
                false => known.find(&cell.told()).is_none(),
            });
            (field.clone(), unknown.map(Cell::told).collect::<Vec<_>>())
        });
        let unknown = unknown.filter(|(_, words)| !words.is_empty()).collect();
        let (date, number) = (
            guess(&Form::DATES, cells.clone()),
            guess(&Form::NUMBERS, cells.clone()),
        );
        let before = settings.and_then(|settings| {
            let mut columns = settings.columns.iter();
            columns.find(|one| same(&one.name) == same(name))
        });
        let proposed = match before {
            Some(column) => column.clone(),
            // Nothing new is settled for an import that works.
            None if settings.is_some() => left_out(name),
            None => propose(tx, object, name, (date, number), &taken).await?,
        };
        taken.extend(proposed.field.clone());
        // Neither its examples nor its words tell more than the records do.
        let shown = proposed.field.as_ref().and_then(|field| masked.get(field));
        let sight = sight.filter(|sight| sight.hides(at) || sight.masks(at));
        let examples = cells.clone().take(EXAMPLES).map(|cell| {
            let told = match (sight, shown) {
                (Some(sight), _) => sight.told(at, cell.clone()).told(),
                (None, Some(shown)) => mask(cell.told().trim(), *shown),
                (None, None) => cell.told(),
            };
            match told.chars().count() > LONGEST_EXAMPLE {
                true => told.chars().take(LONGEST_EXAMPLE).chain(['…']).collect(),
                false => told,
            }
        });
        columns.push(ReadColumn {
            examples: examples.collect(),
            known: before.is_some(),
            proposed,
            date,
            number,
            unknown: match shown.is_some() || sight.is_some() {
                true => BTreeMap::new(),
                false => unknown,
            },
        });
    }
    Ok(Reading {
        sheets: sheet.sheets,
        sheet: sheet.name,
        rows: sheet.rows.len(),
        columns,
    })
}

/// The different ones, in the order of the file.
fn words<'a>(cells: impl Iterator<Item = &'a Cell>) -> Vec<Cell> {
    let mut seen = std::collections::HashSet::new();
    let words = cells.filter(|cell| seen.insert(plain(&cell.told())));
    words.take(MOST_WORDS).cloned().collect()
}

fn left_out(name: &str) -> Column {
    Column {
        name: name.to_owned(),
        field: None,
        clear: false,
        form: None,
        words: BTreeMap::new(),
        by: None,
    }
}

/// The field with the same name, in any language, if no column before has it.
async fn propose(
    tx: &mut TenantTx,
    object: &Object,
    name: &str,
    (date, number): (Option<Form>, Option<Form>),
    taken: &[String],
) -> Result<Column> {
    let mut column = left_out(name);
    let word = plain(name);
    let called = |labels: &Labels| labels.iter().any(|(_, label)| plain(label) == word);
    let free = |slot: &&slots::Slot| !taken.contains(&slot.name);
    // What a title says exactly goes before what it only could.
    let mut exact = object.slots.iter().filter(free);
    let exact = exact.find(|slot| called(&slot.labels) || plain(&slot.key) == word);
    let mut others = object.slots.iter().filter(free);
    let Some(slot) = exact.or_else(|| others.find(|slot| slot.also.iter().any(called))) else {
        return Ok(column);
    };
    match slot.kind {
        FieldType::Date => column.form = date,
        FieldType::Number => column.form = number,
        FieldType::Link => {
            let by = object.found_by(tx, slot).await?;
            // Nobody can settle it: left out, as the screen does.
            let Some((first, _)) = by.into_iter().next() else {
                return Ok(column);
            };
            column.by = Some(first);
        }
        _ => {}
    }
    column.field = Some(slot.name.clone());
    Ok(column)
}

//! What a file has, for whoever settles where its columns go: nothing is saved.

use std::collections::BTreeMap;

use crm_kernel::culture::{Labels, Names};
use crm_kernel::masks::mask;
use crm_kernel::{Result, TenantTx};
use crm_schemas::{FieldType, Table};
use serde::Serialize;
use ts_rs::TS;

use crate::cell::Cell;
use crate::convert::{Form, Words, guess, plain};
use crate::file::{Sheet, same};
use crate::model::{self, Column, NAME, Object, Settings, Target, extended_name};
use crate::refusals::{Sight, is_reasons};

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
    pub names: Names,
    pub plurals: Names,
    pub fields: Vec<Filled>,
    /// The ones that tell two records are the same.
    pub rules: Vec<Rule>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportField")]
pub struct Filled {
    /// `name`, or `extended.reference`.
    pub field: String,
    pub labels: Labels,
    #[serde(rename = "type")]
    pub field_type: FieldType,
    pub required: bool,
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
    for own in Object::all(tx).await? {
        if let Some(object) = Object::find(tx, tables, own.object.object.name).await? {
            all.push(fillable(tx, &object).await?);
        }
    }
    Ok(all)
}

async fn fillable(tx: &mut TenantTx, object: &Object) -> Result<Fillable> {
    let mut fields = vec![Filled {
        field: NAME.to_owned(),
        labels: object.label(NAME).unwrap_or_default(),
        field_type: FieldType::Text,
        required: true,
        values: Vec::new(),
        by: Vec::new(),
    }];
    for field in object.fields() {
        let values = match &field.list {
            Some(list) => crm_schemas::listed(tx, list).await?,
            None => Vec::new(),
        };
        let by = match field.field_type {
            FieldType::Link => {
                let linked = object.linked(tx, field).await?;
                linked.map(|linked| linked.told_by()).unwrap_or_default()
            }
            _ => Vec::new(),
        };
        // Nothing could find its records.
        if field.field_type == FieldType::Link && by.is_empty() {
            continue;
        }
        let values = values.into_iter().filter(|value| !value.archived);
        fields.push(Filled {
            field: extended_name(&field.key),
            labels: field.labels.clone(),
            field_type: field.field_type,
            required: field.required,
            values: values
                .map(|value| Choice {
                    key: value.key,
                    labels: value.labels,
                })
                .collect(),
            by: by
                .into_iter()
                .map(|(key, labels)| Choice { key, labels })
                .collect(),
        });
    }
    let rules = crm_schemas::duplicate_rules_of(tx, object.own.table.target).await?;
    Ok(Fillable {
        name: object.name(),
        names: object.own.object.object.names,
        plurals: object.own.table.names,
        fields,
        rules: rules
            .into_iter()
            .map(|rule| Rule {
                labels: rule.labels,
                fields: rule.fields,
            })
            .collect(),
    })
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
    for field in object.fields() {
        if matches!(field.field_type, FieldType::List | FieldType::Boolean) {
            let words = model::words_of(tx, field, &BTreeMap::new()).await?;
            lists.push((extended_name(&field.key), words));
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
    let called = |labels: &Labels| labels.iter().any(|(_, label)| plain(label) == plain(name));
    let is_name = object.label(NAME).is_some_and(|labels| called(&labels));
    let own = is_name.then(|| NAME.to_owned());
    let mut fields = object.fields();
    let field = fields.find(|field| called(&field.labels) || plain(name) == field.key);
    let found = own.or(field.map(|field| extended_name(&field.key)));
    let Some(found) = found.filter(|found| !taken.contains(found)) else {
        return Ok(column);
    };
    if let Some(Target::Field(field)) = object.target(&found) {
        match field.field_type {
            FieldType::Date => column.form = date,
            FieldType::Number => column.form = number,
            FieldType::Link => {
                let linked = object.linked(tx, field).await?;
                let by = linked.map(|linked| linked.told_by()).unwrap_or_default();
                // Nobody can settle it: left out, as the screen does.
                let Some((first, _)) = by.into_iter().next() else {
                    return Ok(column);
                };
                column.by = Some(first);
            }
            _ => {}
        }
    }
    column.field = Some(found);
    Ok(column)
}

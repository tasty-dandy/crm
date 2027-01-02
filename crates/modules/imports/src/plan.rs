//! What an import does with a row, without writing it: the values that its cells say, and the
//! record that it is already.

use std::collections::HashMap;

use crm_kernel::{Error, Named, Reason as Common, Result, TenantTx, auth};
use crm_schemas::{AskedPeople, AskedRecords, Definition, DuplicateRule, Field, FieldType, Table};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::cell::Cell;
use crate::convert::{self, Form, Words};
use crate::file::same;
use crate::model::{self, NAME, Object, OnExisting, Settings, Target};
use crate::problem::{Problem, Record, Wrong, required};

/// Records that a cell of a link can find, before it is known that there are too many.
const MOST_LINKED: i64 = 50;

pub type Values = Map<String, Value>;

/// Ready for the rows of a file.
pub struct Plan {
    pub object: Object,
    pub on_existing: OnExisting,
    parts: Vec<Part>,
    rules: Vec<DuplicateRule>,
    /// What a new record has, as in its form.
    usual: Values,
}

/// A column of the file that goes to a field.
struct Part {
    /// Place of its cell.
    at: usize,
    column: String,
    /// As [`crm_transactions::put`] wants it: without what tells the fields of the tenant.
    key: String,
    /// As the duplicate rules and the workflows tell it.
    field: String,
    required: bool,
    clear: bool,
    reads: Reads,
}

enum Reads {
    Text,
    Number(Form),
    Date(Form),
    List(Words),
    Boolean(Words),
    Link(Box<Link>),
    /// A member of the company by their e-mail, or a team by its name.
    People(Named, HashMap<String, Uuid>),
}

struct Link {
    record: usize,
    table: &'static Table,
    definition: Option<Definition>,
    by: String,
    /// Those of this batch, by what the cell says.
    found: HashMap<String, Uuid>,
}

/// What the duplicate rules say of a row.
pub struct Identity {
    pub rule: Uuid,
    pub hash: Vec<u8>,
    records: Vec<(Uuid, bool)>,
}

impl Plan {
    /// Refuses an import that what the tenant changed since keeps from working.
    pub async fn of(
        tx: &mut TenantTx,
        tables: &'static [Table],
        object: &str,
        settings: &Settings,
        headers: &[String],
    ) -> Result<Self> {
        let object = Object::of(tx, tables, object).await?;
        tx.context().require(object.own.object.permissions[1])?;
        object.check_still(settings)?;
        let mut parts = Vec::new();
        for column in &settings.columns {
            let Some(name) = &column.field else { continue };
            let Some(at) = headers
                .iter()
                .position(|one| same(one) == same(&column.name))
            else {
                let columns = vec![column.name.clone()];
                return Err(Error::conflict(crate::Reason::ColumnsMissing { columns }));
            };
            let form = column.form;
            let (required, reads) = match object.target(name) {
                Some(Target::Field(field)) => {
                    let reads = match field.field_type {
                        FieldType::Number => Reads::Number(form.unwrap_or(Form::NUMBERS[0])),
                        FieldType::Date => Reads::Date(form.unwrap_or(Form::DATES[0])),
                        FieldType::List => {
                            Reads::List(model::words_of(tx, field, &column.words).await?)
                        }
                        FieldType::Boolean => {
                            Reads::Boolean(model::words_of(tx, field, &column.words).await?)
                        }
                        FieldType::Link if let Some(names) = field.names() => {
                            Reads::People(names, HashMap::new())
                        }
                        FieldType::Link => {
                            let by = column.by.clone().unwrap_or_default();
                            Reads::Link(Box::new(Link::of(tx, &object, field, by).await?))
                        }
                        FieldType::Text | FieldType::File | FieldType::Object => Reads::Text,
                    };
                    (field.required, reads)
                }
                _ => (true, Reads::Text),
            };
            parts.push(Part {
                at,
                column: column.name.clone(),
                key: model::extended(name).unwrap_or(name).to_owned(),
                field: name.clone(),
                required,
                clear: column.clear,
                reads,
            });
        }
        let rules = crm_schemas::duplicate_rules_of(tx, object.own.table.target).await?;
        let filled = |field: &String| parts.iter().any(|part| part.field == *field);
        let rules = rules
            .into_iter()
            .filter(|rule| rule.fields.iter().all(filled));
        let rules = rules.collect();
        let usual = match object.record() {
            Some(record) => crm_schemas::usual(tx, record).await?,
            None => Values::new(),
        };
        Ok(Self {
            on_existing: settings.on_existing,
            parts,
            rules,
            usual,
            object,
        })
    }

    /// Title of the column that fills a field.
    pub fn column_of(&self, key: &str) -> Option<String> {
        let mut parts = self.parts.iter();
        let part = parts.find(|part| part.key == key)?;
        Some(part.column.clone())
    }

    /// What the cells of a row say, and all that is wrong with them.
    pub async fn read(
        &mut self,
        tx: &mut TenantTx,
        cells: &[Cell],
    ) -> Result<(Values, Vec<Problem>)> {
        let mut values = Values::new();
        let mut problems = Vec::new();
        let records = self.object.records.clone();
        for part in &mut self.parts {
            let cell = cells.get(part.at).unwrap_or(&Cell::Empty);
            let read = match (cell, &mut part.reads) {
                (Cell::Empty, _) => {
                    if part.clear {
                        values.insert(part.key.clone(), Value::Null);
                    }
                    continue;
                }
                (Cell::Fault { fault }, _) => {
                    let value = fault.clone();
                    Err(Wrong::FormulaFailed { value })
                }
                (_, Reads::Text) => Ok(cell.told().into()),
                (_, Reads::Number(form)) => convert::number(cell, *form),
                (_, Reads::Date(form)) => convert::date(cell, *form),
                (_, Reads::List(words)) => words.value(cell),
                (_, Reads::Boolean(words)) => words.boolean(cell),
                (_, Reads::Link(link)) => {
                    let record = &records[link.record];
                    let found = link.find(tx, record, &cell.told()).await?;
                    found.map(|id| id.to_string().into())
                }
                (_, Reads::People(names, known)) => {
                    let found = people(tx, *names, known, cell.told().trim()).await?;
                    found.map(|id| id.to_string().into())
                }
            };
            match read {
                Ok(value) => {
                    values.insert(part.key.clone(), value);
                }
                Err(wrong) => problems.push(Problem::new(Some(&part.column), wrong)),
            }
        }
        Ok((values, problems))
    }

    /// What tells this row from the others, for each rule whose fields all have a value.
    pub async fn identities(
        &self,
        tx: &mut TenantTx,
        values: &Values,
    ) -> Result<Vec<(Identity, &DuplicateRule)>> {
        let mut all = Vec::new();
        for rule in &self.rules {
            let mut compared = Values::new();
            for part in self
                .parts
                .iter()
                .filter(|part| rule.fields.contains(&part.field))
            {
                let value = values.get(&part.key).unwrap_or(&Value::Null);
                // A refused value is told with the row: no record has it.
                if let Ok(value) = self.kept(part, value, &Values::new()) {
                    compared.insert(part.field.clone(), value);
                }
            }
            if let Some(same) = crm_schemas::same_as(tx, rule, &compared).await? {
                let identity = Identity {
                    rule: rule.id,
                    hash: same.hash,
                    records: same.records,
                };
                all.push((identity, rule));
            }
        }
        Ok(all)
    }

    /// A value as the records have it once it is saved.
    fn kept(&self, part: &Part, value: &Value, current: &Values) -> Result<Value> {
        if let Value::String(text) = value
            && part.key == NAME
            && part.field == NAME
        {
            return Ok(text.trim().into());
        }
        let checked = match (&self.object.definition, &part.reads) {
            (_, Reads::Link(_) | Reads::People(..)) | (None, _) => return Ok(value.clone()),
            (Some(definition), _) => {
                let one = Values::from_iter([(part.key.clone(), value.clone())]);
                definition.validate_some(&one, current)?
            }
        };
        Ok(checked.get(&part.key).cloned().unwrap_or_default())
    }

    /// All that the record would refuse in these values, at once. `current`: what it has
    /// already, or nothing for a new one.
    pub fn check(&self, values: &Values, current: Option<&Values>) -> Result<Vec<Problem>> {
        let nothing = Values::new();
        let mut problems = Vec::new();
        for part in &self.parts {
            let value = values.get(&part.key).unwrap_or(&Value::Null);
            if value.is_null() {
                if part.required && current.is_none() {
                    problems.push(required(&part.column));
                }
                continue;
            }
            match self.kept(part, value, current.unwrap_or(&nothing)) {
                Ok(Value::Null) if part.required => problems.push(required(&part.column)),
                Ok(_) => {}
                Err(error) => match error.reason() {
                    Some(refusal) => problems.push(Problem {
                        column: Some(part.column.clone()),
                        refusal: refusal.clone(),
                    }),
                    None => return Err(error),
                },
            }
        }
        Ok(problems)
    }

    /// The same for the people that these values name. Those that the record names already stay,
    /// even if they left the team of the field.
    pub async fn check_people(
        &self,
        tx: &mut TenantTx,
        values: &Values,
        current: Option<&Values>,
    ) -> Result<Vec<Problem>> {
        let mut problems = Vec::new();
        for part in &self.parts {
            let Reads::People(names, _) = part.reads else {
                continue;
            };
            let value = values.get(&part.key);
            let now = current.and_then(|current| current.get(&part.key));
            let id = value.filter(|value| Some(*value) != now);
            let id = id.and_then(|id| id.as_str()?.parse().ok());
            let (Some(id), Some(Target::Field(field))) = (id, self.object.target(&part.field))
            else {
                continue;
            };
            let checked = crm_schemas::check_named(tx, field, names, id).await;
            let Err(error) = checked else { continue };
            match error.reason() {
                Some(refusal) => problems.push(Problem {
                    column: Some(part.column.clone()),
                    refusal: refusal.clone(),
                }),
                None => return Err(error),
            }
        }
        Ok(problems)
    }

    /// What a new record has, with what its form would propose.
    pub fn new_record(&self, values: Values) -> Values {
        let mut all = self.usual.clone();
        all.extend(values);
        all
    }

    /// The record that a row is already, or why nobody can say.
    pub async fn existing(
        &self,
        tx: &mut TenantTx,
        identities: &[(Identity, &DuplicateRule)],
    ) -> Result<std::result::Result<Option<Uuid>, Problem>> {
        let mut found: Vec<(Uuid, bool, &DuplicateRule)> = Vec::new();
        for (identity, rule) in identities {
            // An active one is the record, whatever those that were archived before.
            let mut records = identity.records.iter();
            let active = records.find(|(_, active)| *active);
            let one = active.or(identity.records.last());
            if let Some((id, active)) = one {
                found.push((*id, *active, rule));
            }
        }
        let Some((first, active, _)) = found.first().copied() else {
            return Ok(Ok(None));
        };
        let mut ids: Vec<Uuid> = found.iter().map(|(id, ..)| *id).collect();
        ids.sort();
        ids.dedup();
        if ids.len() == 1 && active {
            return Ok(Ok(Some(first)));
        }
        let seen = match self.object.record() {
            Some(record) => crm_schemas::records_seen(tx, record, AskedRecords::Ids(&ids)).await?,
            None => Vec::new(),
        };
        let mut records: Vec<Record> = seen
            .into_iter()
            .map(|one| Record {
                id: one.id,
                name: one.name,
            })
            .collect();
        let wrong = match ids.len() {
            1 => Wrong::ArchivedRecord {
                record: records.pop(),
            },
            _ => Wrong::TwoRecords {
                rules: found.iter().map(|(.., rule)| rule.labels.clone()).collect(),
                records,
            },
        };
        Ok(Err(Problem::new(None, wrong)))
    }
}

/// Who a cell tells. `known`: those of this batch.
async fn people(
    tx: &mut TenantTx,
    names: Named,
    known: &mut HashMap<String, Uuid>,
    word: &str,
) -> Result<std::result::Result<Uuid, Wrong>> {
    if let Some(id) = known.get(word) {
        return Ok(Ok(*id));
    }
    let value = word.to_owned();
    let found = match names {
        Named::Member => {
            let member = auth::member_with_email(tx, word).await?;
            member.ok_or(Wrong::UnknownMember { value })
        }
        Named::Team => {
            let teams = crm_schemas::people(tx, names, AskedPeople::Called(word)).await?;
            // Two names can only differ by their case.
            let exact = teams.iter().find(|team| team.name == word);
            match (exact, teams.as_slice()) {
                (Some(team), _) | (None, [team]) => Ok(team.id),
                (None, []) => Err(Wrong::UnknownTeam { value }),
                (None, _) => Err(Wrong::SeveralTeams { value }),
            }
        }
    };
    if let Ok(id) = found {
        known.insert(word.to_owned(), id);
    }
    Ok(found)
}

impl Link {
    async fn of(tx: &mut TenantTx, object: &Object, field: &Field, by: String) -> Result<Self> {
        let linked = object.linked(tx, field).await?;
        // Whoever asks does not see these records any more.
        let linked = linked.ok_or_else(|| Error::forbidden(Common::NoAccess));
        let linked = linked.map_err(|error| error.on(format!("extended.{}", field.key)))?;
        let known = linked.told_by().iter().any(|(name, _)| *name == by);
        if !known {
            let columns = vec![by];
            return Err(Error::conflict(crate::Reason::FieldsGone { columns }));
        }
        let mut records = object.records.iter();
        let record = records.position(|one| one.object.name == linked.record.object.name);
        Ok(Self {
            record: record.unwrap_or_default(),
            table: linked.table,
            definition: linked.definition,
            by,
            found: HashMap::new(),
        })
    }

    /// The only record that is not archived and has this value, among those that the person
    /// sees.
    async fn find(
        &mut self,
        tx: &mut TenantTx,
        record: &crm_kernel::records::RecordType,
        value: &str,
    ) -> Result<std::result::Result<Uuid, Wrong>> {
        if let Some(found) = self.found.get(value) {
            return Ok(Ok(*found));
        }
        let none = Wrong::NoRecord {
            value: value.to_owned(),
        };
        let key = model::extended(&self.by);
        let written = match (key, &self.definition) {
            (Some(key), Some(definition)) => {
                let mut fields = definition.active_fields();
                let is_number =
                    fields.any(|field| field.key == key && field.field_type == FieldType::Number);
                let value = match is_number {
                    true => value.parse::<f64>().map(Value::from).unwrap_or_default(),
                    false => value.into(),
                };
                definition.key_value(key, &value).ok().flatten()
            }
            _ => Some(value.to_owned()),
        };
        let found = match written {
            None => Err(none),
            Some(written) => {
                let values = [(key.unwrap_or(&self.by).to_owned(), written)];
                let definition = self.definition.as_ref();
                let ids = self
                    .table
                    .with_values(tx, definition, None, &values, MOST_LINKED)
                    .await?;
                let seen = match ids.is_empty() {
                    true => Vec::new(),
                    false => crm_schemas::records_seen(tx, record, AskedRecords::Ids(&ids)).await?,
                };
                let mut active = seen.into_iter().filter(|one| !one.archived);
                match (active.next(), active.next()) {
                    (None, _) => Err(none),
                    (Some(one), None) => Ok(one.id),
                    (Some(_), Some(_)) => Err(Wrong::SeveralRecords {
                        value: value.to_owned(),
                    }),
                }
            }
        };
        // One that is missing can be made by the next row.
        if let Ok(id) = found {
            self.found.insert(value.to_owned(), id);
        }
        Ok(found)
    }
}

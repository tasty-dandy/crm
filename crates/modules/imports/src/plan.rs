//! What an import does with a row, without writing it: the values that its cells say, and the
//! record that it is already.

use std::collections::HashMap;

use crm_kernel::{Error, IN_CHARGE, Named, Reason as Common, Result, TenantTx, auth};
use crm_schemas::{AskedPeople, AskedRecords, Definition, DuplicateRule, FieldType, Table};
use crm_transactions::{Along, Base};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::beside::{self, Chosen, Row};
use crate::cell::Cell;
use crate::convert::{self, Form, Words};
use crate::file::same;
use crate::model::{self, NAME, Object, OnExisting, Settings, is_of_address};
use crate::presets;
use crate::problem::{Problem, Record, Wrong, required};
use crate::slots::{self, ACCOUNT, Slot};
use crate::work::Whole;

/// Records that a cell of a link can find, before it is known that there are too many.
const MOST_LINKED: i64 = 50;

pub type Values = Map<String, Value>;

/// Ready for the rows of a file.
pub struct Plan {
    pub object: Object,
    pub on_existing: OnExisting,
    parts: Vec<Part>,
    /// Those that are sure.
    rules: Vec<DuplicateRule>,
    /// Others only tell what looks like a record.
    pub looks_alike: bool,
    /// What a new record has, as in its form.
    usual: Values,
    /// What the import says for all those that it makes.
    fixed: Values,
    /// What its preset gives to the same ones, where neither a column nor `fixed` does.
    preset: Values,
    settings: Settings,
}

/// A column of the file that goes to a field.
struct Part {
    /// Place of its cell.
    at: usize,
    column: String,
    /// As [`Slot::key`] tells it.
    key: String,
    /// As the duplicate rules and the workflows tell it.
    field: String,
    required: bool,
    clear: bool,
    reads: Reads,
    /// What goes with the record and has it: see [`Slot::part`].
    of: Option<(Base, String)>,
}

/// What a row writes in its record, and in what goes with it.
pub struct Written {
    pub values: Values,
    pub along: Vec<Along>,
    /// Those that it found among what the record has.
    pub found: Chosen,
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
    /// They stand for records that were merged: see [`crm_schemas::Same::merged`].
    merged: bool,
}

/// Those that say something: a record that has the values itself is the right one, whatever
/// those that were merged had.
fn telling<'a>(
    identities: &'a [(Identity, &'a DuplicateRule)],
) -> impl Iterator<Item = &'a (Identity, &'a DuplicateRule)> {
    let direct = |(one, _): &(Identity, _)| !one.merged && !one.records.is_empty();
    let has = identities.iter().any(direct);
    let found = identities.iter();
    found.filter(move |(one, _)| !has || !one.merged)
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
        tx.context().require(object.write())?;
        let preset = presets::still(tx, &object, settings).await?;
        object.check_still(settings, preset.as_ref())?;
        object.check_fixed(tx, settings).await?;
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
            let Some(slot) = object.slot(name) else {
                continue;
            };
            let form = column.form;
            let reads = match slot.kind {
                FieldType::Number => Reads::Number(form.unwrap_or(Form::NUMBERS[0])),
                FieldType::Date => Reads::Date(form.unwrap_or(Form::DATES[0])),
                FieldType::List => Reads::List(slots::words_of(tx, slot, &column.words).await?),
                FieldType::Boolean => {
                    Reads::Boolean(slots::words_of(tx, slot, &column.words).await?)
                }
                FieldType::Link if let Some(names) = slot.names() => {
                    Reads::People(names, HashMap::new())
                }
                FieldType::Link => {
                    let by = column.by.clone().unwrap_or_default();
                    Reads::Link(Box::new(Link::of(tx, &object, slot, by).await?))
                }
                FieldType::Text | FieldType::File | FieldType::Object => Reads::Text,
            };
            parts.push(Part {
                at,
                column: column.name.clone(),
                key: slot.key.clone(),
                field: name.clone(),
                required: slot.required,
                clear: column.clear,
                reads,
                of: slot.part.clone(),
            });
        }
        let fixed = settings.fixed.iter().filter_map(|(name, value)| {
            let slot = object.slot(name)?;
            Some((slot.key.clone(), Value::from(value.clone())))
        });
        let fixed: Values = fixed.collect();
        let mut targets = vec![object.table().target];
        for of in parts.iter().filter_map(|part| Some(part.of.as_ref()?.0)) {
            let target = of.table().target;
            if !targets.contains(&target) {
                targets.push(target);
            }
        }
        let mut rules = Vec::new();
        for target in targets {
            rules.extend(crm_schemas::all_duplicate_rules_of(tx, target).await?);
        }
        let all = rules.len();
        rules.retain(DuplicateRule::is_sure);
        let looks_alike = rules.len() < all;
        let mut usual = match object.record() {
            Some(record) => crm_schemas::usual(tx, record).await?,
            None => Values::new(),
        };
        // A file is not someone: only it or the import says who is in charge.
        usual.remove(IN_CHARGE.key);
        Ok(Self {
            on_existing: settings.on_existing,
            parts,
            rules,
            looks_alike,
            usual,
            fixed,
            preset: presets::values(preset.as_ref(), settings),
            settings: settings.clone(),
            object,
        })
    }

    /// Title of the column that fills a field.
    pub fn column_of(&self, key: &str) -> Option<String> {
        let mut parts = self.parts.iter();
        let part = parts.find(|part| part.key == key || part.field == key);
        match part {
            Some(part) => Some(part.column.clone()),
            // No column fills it: told by its name.
            None => {
                let property = || Some(self.object.property(key)?.labels.clone());
                let labels = self.object.label(key).or_else(property)?;
                labels.iter().next().map(|(_, name)| name.to_owned())
            }
        }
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
            for compared in self.compared(rule, values) {
                if let Some(same) = crm_schemas::same_as(tx, rule, &compared).await? {
                    let identity = Identity {
                        rule: rule.id,
                        hash: same.hash,
                        records: same.records,
                        merged: same.merged,
                    };
                    all.push((identity, rule));
                }
            }
        }
        Ok(all)
    }

    /// The values that a rule compares: once for the record, and once for each row that goes
    /// with it. Nothing if the file does not say them all.
    fn compared(&self, rule: &DuplicateRule, values: &Values) -> Vec<Values> {
        let country = self.country(values, None);
        if rule.target != self.object.table().target {
            let rows = self.rows_given(values, country.as_deref());
            let rows = rows.into_iter();
            return rows
                .filter(|(of, _)| of.table().target == rule.target)
                .filter_map(|(of, given)| {
                    // A refused value is told with the row: no record has it.
                    let kept = of.kept(&given).ok()?;
                    let known = |field: &String| kept.contains_key(field);
                    rule.fields.iter().all(known).then_some(kept)
                })
                .collect();
        }
        let mut compared = Values::new();
        for field in &rule.fields {
            let mut parts = self.parts.iter().filter(|part| part.of.is_none());
            let value = match parts.find(|part| part.field == *field) {
                Some(part) => {
                    let value = values.get(&part.key).unwrap_or(&Value::Null);
                    match self.kept(part, value, country.as_deref(), &Values::new()) {
                        Ok(value) => value,
                        Err(_) => continue,
                    }
                }
                None => match self.for_all(model::extended(field).unwrap_or(field)) {
                    Some(value) => value.clone(),
                    None => return Vec::new(),
                },
            };
            compared.insert(field.clone(), value);
        }
        vec![compared]
    }

    /// What the import gives to all the records that it makes.
    fn for_all(&self, key: &str) -> Option<&Value> {
        self.fixed.get(key).or_else(|| self.preset.get(key))
    }

    /// The country of the record, which says how its numbers are written.
    fn country(&self, values: &Values, current: Option<&Values>) -> Option<String> {
        let country = match (values.get("country"), current) {
            (Some(country), _) => Some(country),
            (None, Some(current)) => current.get("country"),
            (None, None) => self.for_all("country").or(self.usual.get("country")),
        };
        country.and_then(Value::as_str).map(str::to_owned)
    }

    /// What the cells of a row give for each row that goes with the record: an address, each
    /// e-mail and each phone, and an account. `country`: the one of an address without any.
    fn rows_given(&self, values: &Values, country: Option<&str>) -> Vec<(Base, Values)> {
        let mut all: Vec<(Base, Values)> = Vec::new();
        for of in [Base::Address, Base::Link] {
            let given = self.given(of, values);
            if of == Base::Address && is_given(&given) {
                let mut whole = given;
                let fixed = self.fixed.get("addresses.country").cloned();
                let country = fixed.or_else(|| country.map(Value::from));
                let country = country.unwrap_or_default();
                whole.entry("country").or_insert(country);
                whole.entry("kind").or_insert(self.kind_of_address());
                all.push((of, whole));
            } else if of == Base::Link && !given.is_empty() {
                all.push((of, given));
            }
        }
        for part in &self.parts {
            let Some((of @ (Base::Email | Base::Phone), kind)) = &part.of else {
                continue;
            };
            if let Some(value) = values.get(&part.key).filter(|value| !value.is_null()) {
                let row = [("kind", kind.as_str().into()), ("value", value.clone())];
                let row = row.into_iter().map(|(key, value)| (key.to_owned(), value));
                all.push((*of, row.collect()));
            }
        }
        all
    }

    fn kind_of_address(&self) -> Value {
        let kind = self.fixed.get("addresses.kind");
        kind.cloned().unwrap_or_default()
    }

    /// What the cells give for the fields of such a row, null for those to empty.
    fn given(&self, of: Base, values: &Values) -> Values {
        let parts = self.parts.iter().filter_map(|part| {
            let (one, field) = part.of.as_ref()?;
            let value = values.get(&part.key).filter(|_| *one == of)?;
            Some((field.clone(), value.clone()))
        });
        parts.collect()
    }

    /// What a row writes. `rows`: what goes with its record now, and nothing for a new one.
    pub fn written(
        &self,
        values: &Values,
        current: Option<&Values>,
        rows: &[Row],
    ) -> std::result::Result<Written, Problem> {
        let own = values.iter().filter(|(key, _)| {
            let mut parts = self.parts.iter();
            !parts.any(|part| part.of.is_some() && part.key == **key)
        });
        let own: Values = own
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        let mut written = Written {
            values: match current {
                Some(_) => own,
                None => self.new_record(own),
            },
            along: Vec::new(),
            found: Chosen::default(),
        };
        let country = self.country(values, current);
        for (of, mut given) in self.rows_given(values, country.as_deref()) {
            let mut there = rows.iter().filter(|row| row.of == of);
            let is = |row: &Row, field: &str| row.values.get(field) == given.get(field);
            let id = match of {
                Base::Address => {
                    let same: Vec<&Row> = there.filter(|row| is(row, "kind")).collect();
                    let mut exact = same.iter().filter(|row| is(row, "line1"));
                    match (same.as_slice(), exact.next(), exact.next()) {
                        ([], ..) => None,
                        ([one], ..) | (_, Some(one), None) => Some(one.id),
                        _ => return Err(Problem::new(None, Wrong::SeveralAddresses)),
                    }
                }
                Base::Link => match given.get("account_id") {
                    None | Some(Value::Null) => {
                        let has_job = given.get("job_title").is_some_and(|job| !job.is_null());
                        match has_job {
                            true => return Err(self.lacking(ACCOUNT)),
                            false => continue,
                        }
                    }
                    Some(_) => there.find(|row| is(row, "account_id")).map(|row| row.id),
                },
                _ => {
                    // The same one can be there with another type.
                    let value = of.kept(&given).unwrap_or_default().remove("value");
                    let has = |values: &Values| values.get("value") == value.as_ref();
                    let mut along = written.along.iter().filter(|one| one.of == of);
                    if there.any(|row| has(&row.values)) || along.any(|one| has(&one.values)) {
                        continue;
                    }
                    given.extend(value.map(|value| ("value".to_owned(), value)));
                    None
                }
            };
            match (of, id) {
                (Base::Address, Some(id)) => {
                    written.found.address = Some(id);
                    // What no column says stays as it is.
                    given = self.given(of, values);
                }
                (Base::Address, None) => {
                    given.retain(|_, value| !value.is_null());
                    let is_first = !rows.iter().any(|row| row.of == of);
                    let main = given.entry("is_primary");
                    main.or_insert(is_first.into());
                    if let Some(field) = of.lacks(&given) {
                        return Err(self.lacking(&format!("addresses.{field}")));
                    }
                }
                (Base::Link, id) => {
                    written.found.link = id;
                    if id.is_some() {
                        given.remove("account_id");
                    }
                }
                _ => {}
            }
            written.along.push(Along {
                of,
                id,
                values: given,
            });
        }
        Ok(written)
    }

    /// A record as a trial tells it, with what goes with it that the import fills. `chosen`:
    /// see [`beside::flat`].
    pub fn told(&self, whole: Whole, chosen: Option<Chosen>) -> Values {
        let slots = self.object.slots.iter();
        let slots = slots.filter(|slot| beside::is_filled(slot, &self.settings));
        let mut values = whole.values;
        values.extend(beside::flat(slots, &whole.rows, chosen));
        values
    }

    fn lacking(&self, field: &str) -> Problem {
        required(&self.column_of(field).unwrap_or_else(|| field.to_owned()))
    }

    /// A value as the records have it once it is saved.
    fn kept(
        &self,
        part: &Part,
        value: &Value,
        country: Option<&str>,
        current: &Values,
    ) -> Result<Value> {
        let of = match (&part.of, self.object.base()) {
            (Some((of @ (Base::Email | Base::Phone), _)), _) => Some((*of, "value")),
            // That of the address is only known with it.
            (Some((of, field)), _) => Some((*of, field.as_str())),
            (None, Some(base)) if base.is_own(&part.key) => Some((base, part.key.as_str())),
            (None, _) => None,
        };
        if let Some((of, field)) = of {
            let country = country.filter(|_| part.of.is_none());
            let mut one = Values::new();
            one.extend(country.map(|country| ("country".to_owned(), country.into())));
            one.insert(field.to_owned(), value.clone());
            return Ok(of.kept(&one)?.remove(field).unwrap_or_default());
        }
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
        let country = self.country(values, current);
        let mut problems = Vec::new();
        for part in &self.parts {
            let value = values.get(&part.key).unwrap_or(&Value::Null);
            if value.is_null() {
                if part.required && current.is_none() {
                    problems.push(required(&part.column));
                }
                continue;
            }
            match self.kept(part, value, country.as_deref(), current.unwrap_or(&nothing)) {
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
            let slot = self.object.slot(&part.field);
            // Who is in charge is checked when it is written.
            let (Some(id), Some(field)) = (id, slot.and_then(|slot| slot.field.as_ref())) else {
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

    /// What a new record has, with what the import says and what its form would propose.
    fn new_record(&self, values: Values) -> Values {
        let mut all = self.usual.clone();
        all.extend(self.preset.clone());
        let fixed = self.fixed.iter().filter(|(key, _)| !is_of_address(key));
        all.extend(fixed.map(|(key, value)| (key.clone(), value.clone())));
        all.extend(values);
        all
    }

    /// The fields that a record keeps as they are: they only tell which one it is, for a row
    /// about one that was merged into it.
    pub fn stays<'a>(
        &self,
        identities: &'a [(Identity, &'a DuplicateRule)],
    ) -> impl Iterator<Item = &'a str> {
        let target = self.object.table().target;
        let found =
            telling(identities).filter(move |(one, rule)| one.merged && rule.target == target);
        let fields = found.flat_map(|(_, rule)| rule.fields.iter());
        fields.map(|field| model::extended(field).unwrap_or(field))
    }

    /// The record that a row is already, or why nobody can say.
    pub async fn existing(
        &self,
        tx: &mut TenantTx,
        identities: &[(Identity, &DuplicateRule)],
    ) -> Result<std::result::Result<Option<Uuid>, Problem>> {
        let mut found: Vec<(Uuid, bool, &DuplicateRule)> = Vec::new();
        for (identity, rule) in telling(identities) {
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

/// Whether there is something of an address: neither its type nor that it is the main one are.
fn is_given(address: &Values) -> bool {
    let mut given = address.iter().filter(|(_, value)| !value.is_null());
    given.any(|(field, _)| !["kind", "is_primary"].contains(&field.as_str()))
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
    async fn of(tx: &mut TenantTx, object: &Object, slot: &Slot, by: String) -> Result<Self> {
        let linked = object.linked(tx, slot).await?;
        // Whoever asks does not see these records any more.
        let linked = linked.ok_or_else(|| Error::forbidden(Common::NoAccess));
        let linked = linked.map_err(|error| error.on(slot.name.clone()))?;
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

//! What a trial would make of each record: all that it would have, beside what it has now.
//! Each row can be looked at as soon as it was tried, without waiting for the end of its file.
//!
//! It is what the trial read before it took the row back, so nothing is worked out again here.
//! Everyone only gets the mask of a masked value: whether it changes was told by the whole
//! ones, which are not kept.

use std::collections::{BTreeMap, HashMap, HashSet};

use crm_kernel::culture::Labels;
use crm_kernel::masks::{self, is_mask, masked};
use crm_kernel::{Error, Named, Result, TenantTx};
use crm_schemas::{AskedPeople, AskedRecords, Definition, Field, FieldType};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::beside::is_filled;
use crate::model::{Object, extended_name};
use crate::plan::Values;
use crate::reading::Choice;
use crate::reason::Reason;
use crate::refusals::{CELLS, Sight};
use crate::runs::Run;
use crate::slots::{self, Slot};
use crate::work::changed;

/// Some of the rows that a trial went through.
const ASKED: &str = "FROM imports.rows r
    WHERE r.run_id = $1 AND r.state = ANY ($2)
        AND ($3::text IS NULL OR r.before ? $3)
        AND ($4::text IS NULL OR r.number::text = btrim($4) OR r.after @> ANY ($5)
            OR strpos(schemas.plain_label(concat_ws(' | ', {CELLS},
                CASE WHEN $7 THEN (SELECT string_agg(v.value, ' | ')
                    FROM jsonb_each_text(r.after) v WHERE v.key <> ALL ($8)) END)),
                schemas.plain_label($4)) > 0)";

/// Something happened to the record of a row after it was tried.
const SINCE: &str = "EXISTS (SELECT FROM kernel.events e
    WHERE e.entity_id = r.record_id AND e.id > COALESCE(r.last_event, 0))";

/// What a row would make of its record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[schemars(rename = "TriedRowState")]
#[ts(export, rename = "ImportTriedState")]
pub enum State {
    Created,
    Updated,
    /// Already as the file says, or left as it is on purpose.
    Unchanged,
    /// Nothing enters: the refused rows say why.
    Refused,
    /// It looks like a record: nothing enters until someone says whether it is the same one.
    Alike,
}

/// Which rows are looked at.
#[derive(Debug, Default, Deserialize)]
pub struct Asked {
    state: Option<State>,
    /// Key of a field that changes.
    field: Option<String>,
    /// The number of a row, or a word that it has.
    search: Option<String>,
}

impl Asked {
    fn states(&self, refused: bool) -> Vec<&'static str> {
        match self.state {
            Some(State::Created) => vec!["created"],
            Some(State::Updated) => vec!["updated"],
            Some(State::Unchanged) => vec!["unchanged"],
            Some(State::Refused) => vec!["refused"],
            Some(State::Alike) => vec!["alike"],
            None if refused => vec!["created", "updated", "unchanged", "refused", "alike"],
            None => vec!["created", "updated", "unchanged"],
        }
    }
}

/// A row that was tried.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[schemars(rename = "TriedRowSummary")]
#[ts(export, rename = "ImportTriedSummary")]
pub struct Summary {
    /// As the spreadsheet counts them: the titles are in the row 1.
    pub number: i32,
    pub state: State,
    /// The one that the record would have. Nothing for a refused row, nor for a record that
    /// the person does not see.
    pub name: Option<String>,
    /// The record that is already there.
    pub record: Option<Uuid>,
    /// How many of its fields would change.
    pub changes: i32,
    /// It changed after the trial: what it has when the file is imported is what counts.
    pub changed_since: bool,
}

/// What a row that was tried would make of its record.
#[derive(Debug, Serialize, JsonSchema, TS)]
#[schemars(rename = "TriedRow")]
#[ts(export, rename = "ImportTriedRow")]
pub struct Tested {
    #[serde(flatten)]
    pub row: Summary,
    /// All those of the record, in its order. None for a refused row.
    pub fields: Vec<Told>,
}

#[derive(Debug, Serialize, JsonSchema, TS)]
#[schemars(rename = "TriedField")]
#[ts(export, rename = "ImportTriedField")]
pub struct Told {
    /// `name`, `assigned_user_id`, `extended.reference` for a field of the company, or
    /// `addresses.city`, `emails.work` and `accounts.account_id` for what goes with an account
    /// or a contact.
    pub field: String,
    #[schemars(skip)]
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(as = "Labels")]
    pub labels: Option<Labels>,
    /// Title of the column of the file that fills it, or nothing.
    pub column: Option<String>,
    /// What it has now: nothing for a new record. A link is the `id` and the `name` of its
    /// record, and a masked value only tells its last characters.
    pub before: Value,
    /// What it would have.
    pub after: Value,
    /// What the values of a list of the CRM, and the countries, are called. Those of a field of
    /// the company are with its schema.
    #[schemars(skip)]
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(as = "BTreeMap<String, Labels>")]
    pub words: Option<BTreeMap<String, Labels>>,
    pub changed: bool,
    /// The record keeps `before` until someone else accepts `after`.
    pub needs_approval: bool,
    /// It leads to a record that the person does not see.
    pub hidden: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportTriedRows")]
pub struct Page {
    pub total: i32,
    pub rows: Vec<Summary>,
}

/// A field that some rows would change.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportTriedChange")]
pub struct Change {
    /// Its key, to ask for these rows.
    pub key: String,
    pub labels: Labels,
    pub rows: i32,
}

/// What is kept of a row that was tried.
pub struct Tried {
    after: Values,
    before: Option<Values>,
    /// Keys of the fields that keep what they have until someone else accepts it.
    waits: Vec<String>,
    last_event: Option<i64>,
}

impl Tried {
    /// `before`: what its record had. Nothing for a new one. All have the whole values.
    /// `waits`: what someone else has to accept. It is told as what the record will have.
    pub fn of(object: &Object, before: Option<&Values>, mut after: Values, waits: Values) -> Self {
        let mut before = before.map(|before| changed(before, &after));
        let keys = waits.keys().cloned().collect();
        for (key, asked) in waits {
            let now = after.insert(key.clone(), asked).unwrap_or_default();
            if let Some(before) = &mut before {
                before.insert(key, now);
            }
        }
        let fields = object.definition.iter().flat_map(Definition::active_fields);
        for (key, shown) in fields.filter_map(|field| Some((&field.key, field.shown()?))) {
            let whole = after.get(key).cloned().unwrap_or_default();
            let was = before.as_mut().and_then(|before| before.get_mut(key));
            let (told, now) = masks::change(was.as_deref().unwrap_or(&whole), &whole, shown);
            if let Some(was) = was {
                *was = told;
            }
            if !now.is_null() {
                after.insert(key.clone(), now);
            }
        }
        Self {
            after,
            before,
            waits: keys,
            last_event: None,
        }
    }

    /// Of a record that is there: its last event then.
    pub fn since(self, last_event: Option<i64>) -> Self {
        Self { last_event, ..self }
    }
}

pub async fn save(tx: &mut TenantTx, run: Uuid, number: i32, tried: Tried) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE imports.rows SET after = $3, before = $4, last_event = $5, waits = $6
         WHERE run_id = $1 AND number = $2",
    )
    .bind(run)
    .bind(number)
    .bind(Json(tried.after))
    .bind(tried.before.map(Json))
    .bind(tried.last_event)
    .bind(tried.waits)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Of a record.
pub async fn last_event(tx: &mut TenantTx, record: Uuid) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar("SELECT max(id) FROM kernel.events WHERE entity_id = $1")
        .bind(record)
        .fetch_one(tx.conn())
        .await
}

/// How many records of a trial changed since.
pub async fn changed_since(tx: &mut TenantTx, run: Uuid) -> Result<i32> {
    let query = format!(
        "SELECT count(*) FROM imports.rows r
         WHERE r.run_id = $1 AND r.record_id IS NOT NULL AND {SINCE}"
    );
    let count: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .bind(run)
        .fetch_one(tx.conn())
        .await?;
    Ok(i32::try_from(count).unwrap_or(i32::MAX))
}

#[derive(sqlx::FromRow)]
struct Found {
    number: i32,
    state: State,
    record_id: Option<Uuid>,
    before: Option<Json<Values>>,
    after: Option<Json<Values>>,
    waits: Option<Vec<String>>,
    since: bool,
}

/// A trial, as whoever asks sees it.
pub struct Preview<'a> {
    pub run: &'a Run,
    pub object: &'a Object,
    pub sight: &'a Sight,
}

impl<'a> Preview<'a> {
    /// Once it is imported, its rows are records.
    pub fn of(run: &'a Run, object: Option<&'a Object>, sight: &'a Sight) -> Result<Self> {
        if !run.trial {
            return Err(Error::conflict(Reason::AlreadyImported));
        }
        let object = object.ok_or_else(|| Error::conflict(Reason::ObjectGone))?;
        Ok(Self { run, object, sight })
    }

    /// Those of the record, and of what goes with it when the import fills it.
    fn slots(&self) -> impl Iterator<Item = &'a Slot> {
        let slots = self.object.slots.iter();
        slots.filter(|slot| is_filled(slot, &self.run.settings))
    }

    /// Those that the tenant made, even the ones that no column can fill.
    fn fields(&self) -> impl Iterator<Item = &'a Field> {
        let definition = self.object.definition.iter();
        definition.flat_map(Definition::active_fields)
    }

    /// Whether only some of the records are seen: nobody finds a value of the others.
    fn is_limited(&self, tx: &TenantTx) -> bool {
        let in_charge = self.object.record().and_then(|record| record.in_charge);
        in_charge.is_some_and(|one| tx.owners_seen(one.read).is_some())
    }

    /// What a word is for the lists: the values that it names, as the records have them.
    async fn named(&self, tx: &mut TenantTx, word: &str) -> Result<Vec<Json<Value>>> {
        let mut all = Vec::new();
        for slot in self.slots().filter(|slot| !slot.is_masked()) {
            for value in slots::called(tx, slot, word).await? {
                all.push(Json(json!({ &slot.key: value })));
            }
        }
        for field in self
            .fields()
            .filter(|field| field.multiple && !field.masked)
        {
            let Some(list) = &field.list else { continue };
            for value in slots::in_list(tx, list, word).await? {
                all.push(Json(json!({ &field.key: [value] })));
            }
        }
        Ok(all)
    }

    /// `refused`: with the rows that would not enter.
    pub async fn page(
        &self,
        tx: &mut TenantTx,
        asked: &Asked,
        refused: bool,
        (limit, offset): (i64, i64),
    ) -> Result<(i32, Vec<Tested>)> {
        let search = asked.search.as_deref().map(str::trim);
        let search = search.filter(|text| !text.is_empty());
        let all = !self.is_limited(tx);
        let named = match search {
            Some(word) if all => self.named(tx, word).await?,
            _ => Vec::new(),
        };
        // Neither what is only told in part, nor ids.
        let mut apart: Vec<String> = self.masks(tx).await?.into_keys().collect();
        apart.extend(self.links().into_iter().map(|(key, _)| key));
        let files = self
            .fields()
            .filter(|one| one.field_type == FieldType::File);
        apart.extend(files.map(|field| field.key.clone()));
        let from = ASKED.replace("{CELLS}", &CELLS.replace("{HIDDEN}", "$6"));
        // A search reads the whole file, so it goes through it only once.
        let query = format!(
            "WITH found AS MATERIALIZED (SELECT r.number {from})
             SELECT (SELECT count(*) FROM found),
                 ARRAY(SELECT number FROM found ORDER BY number LIMIT $9 OFFSET $10)"
        );
        let (total, numbers): (i64, Vec<i32>) = sqlx::query_as(sqlx::AssertSqlSafe(query))
            .bind(self.run.id)
            .bind(asked.states(refused))
            .bind(&asked.field)
            .bind(search)
            .bind(&named)
            .bind(self.sight.ranks())
            .bind(all)
            .bind(&apart)
            .bind(limit)
            .bind(offset)
            .fetch_one(tx.conn())
            .await?;
        let query = format!(
            "SELECT r.number, r.state, r.record_id, r.before, r.after, r.waits, {SINCE} AS since
             FROM imports.rows r WHERE r.run_id = $1 AND r.number = ANY ($2) ORDER BY r.number"
        );
        let rows = sqlx::query_as(sqlx::AssertSqlSafe(query))
            .bind(self.run.id)
            .bind(&numbers)
            .fetch_all(tx.conn())
            .await?;
        let total = i32::try_from(total).unwrap_or(i32::MAX);
        Ok((total, self.told(tx, rows).await?))
    }

    pub async fn row(&self, tx: &mut TenantTx, number: i32) -> Result<Tested> {
        let query = format!(
            "SELECT r.number, r.state, r.record_id, r.before, r.after, r.waits, {SINCE} AS since
             FROM imports.rows r WHERE r.run_id = $1 AND r.number = $2 AND r.after IS NOT NULL"
        );
        let found: Option<Found> = sqlx::query_as(sqlx::AssertSqlSafe(query))
            .bind(self.run.id)
            .bind(number)
            .fetch_optional(tx.conn())
            .await?;
        let told = self.told(tx, found.into_iter().collect()).await?;
        told.into_iter().next().ok_or(Error::NotFound)
    }

    /// The fields that change, in the order of the record, each with how many rows change it.
    pub async fn changes(&self, tx: &mut TenantTx) -> Result<Vec<Change>> {
        let counts: Vec<(String, i64)> = sqlx::query_as(
            "SELECT k.key, count(*) FROM imports.rows r, jsonb_object_keys(r.before) k (key)
             WHERE r.run_id = $1 AND r.state = 'updated' GROUP BY 1",
        )
        .bind(self.run.id)
        .fetch_all(tx.conn())
        .await?;
        let mut counts: HashMap<String, i64> = counts.into_iter().collect();
        let all = self.keys().into_iter();
        Ok(all
            .filter_map(|(key, _, labels)| {
                let rows = i32::try_from(counts.remove(&key)?).unwrap_or(i32::MAX);
                Some(Change { key, labels, rows })
            })
            .collect())
    }

    /// All that a record has: its key, its name among the columns of an import, and for people.
    fn keys(&self) -> Vec<(String, String, Labels)> {
        let told = |slot: &Slot| (slot.key.clone(), slot.name.clone(), slot.labels.clone());
        // The fields of the tenant all come, in their order.
        let own = self.slots().filter(|slot| slot.field.is_none());
        let (beside, own): (Vec<_>, Vec<_>) = own.partition(|slot| slot.part.is_some());
        let fields = self.fields();
        let fields = fields.map(|one| {
            let name = extended_name(&one.key);
            (one.key.clone(), name, one.labels.clone())
        });
        let own = own.into_iter().map(told).chain(fields);
        own.chain(beside.into_iter().map(told)).collect()
    }

    /// The fields that lead to a record, to someone or to a team, by key, with the name in the
    /// schemas of what they lead to.
    fn links(&self) -> Vec<(String, String)> {
        let own = self.slots().filter(|slot| slot.field.is_none());
        let own = own.filter_map(|slot| Some((slot.key.clone(), slot.target.clone()?)));
        let fields = self
            .fields()
            .filter(|field| field.field_type == FieldType::Link);
        let fields = fields.filter_map(|one| Some((one.key.clone(), one.target.clone()?)));
        own.chain(fields).collect()
    }

    /// The values that these rows have in the fields of the program, with their names.
    async fn words(
        &self,
        tx: &mut TenantTx,
        rows: &[Found],
    ) -> Result<HashMap<String, Vec<Choice>>> {
        let mut words = HashMap::new();
        for slot in self.slots().filter(|slot| slot.field.is_none()) {
            let mut all = rows.iter().flat_map(|row| [&row.before, &row.after]);
            let has = |values: &Option<Json<Values>>| {
                let value = values.as_ref().and_then(|values| values.get(&slot.key));
                value.is_some_and(Value::is_string)
            };
            if all.any(has) {
                words.insert(slot.key.clone(), slots::named(tx, slot).await?);
            }
        }
        Ok(words)
    }

    /// How much is told of what is masked now, or was. By key.
    async fn masks(&self, tx: &mut TenantTx) -> Result<HashMap<String, usize>> {
        crm_schemas::masked_keys(tx, self.object.table().target).await
    }

    /// Takes away from these rows what the person does not see.
    async fn told(&self, tx: &mut TenantTx, rows: Vec<Found>) -> Result<Vec<Tested>> {
        let ids: Vec<Uuid> = rows.iter().filter_map(|row| row.record_id).collect();
        let seen: HashSet<Uuid> = match self.object.record() {
            Some(record) if !ids.is_empty() => {
                let seen = crm_schemas::records_seen(tx, record, AskedRecords::Ids(&ids)).await?;
                seen.into_iter().map(|one| one.id).collect()
            }
            _ => HashSet::new(),
        };
        let masks = self.masks(tx).await?;
        let names = self.names(tx, &rows).await?;
        let keys = self.keys();
        let words = self.words(tx, &rows).await?;
        let columns: HashMap<&str, &str> = self
            .run
            .settings
            .columns
            .iter()
            .filter_map(|column| Some((column.field.as_deref()?, column.name.as_str())))
            .collect();
        let rows = rows.into_iter().map(|row| {
            let shown = row.record_id.is_none_or(|id| seen.contains(&id));
            let after = row.after.filter(|_| shown).map(|Json(after)| after);
            let before = row.before.map(|Json(before)| before).unwrap_or_default();
            let changes = before.len();
            let waits = row.waits.unwrap_or_default();
            let name = after.as_ref().and_then(|after| self.object.title(after));
            let summary = Summary {
                number: row.number,
                state: row.state,
                name,
                record: row.record_id.filter(|_| shown),
                changes: i32::try_from(changes).unwrap_or(i32::MAX),
                changed_since: row.since,
            };
            let told = |key: &str, value: &Value| match masks.get(key) {
                // One that was not masked yet when it was tried.
                Some(shown) if !is_mask(value) => Some(masked(value, *shown)),
                Some(_) => Some(value.clone()),
                None => names.told(key, value),
            };
            let fields = after.iter().flat_map(|after| {
                keys.iter().map(|(key, field, labels)| {
                    let now = after.get(key).unwrap_or(&Value::Null);
                    let changed = before.contains_key(key);
                    let was = match row.state {
                        State::Created | State::Alike => &Value::Null,
                        _ => before.get(key).unwrap_or(now),
                    };
                    let (was, now) = (told(key, was), told(key, now));
                    let hidden = was.is_none() || now.is_none();
                    let called = words.get(key).into_iter().flatten();
                    let called = called.filter(|one| {
                        [&was, &now]
                            .iter()
                            .any(|value| value.as_ref().and_then(Value::as_str) == Some(&one.key))
                    });
                    Told {
                        words: Some(
                            called
                                .map(|one| (one.key.clone(), one.labels.clone()))
                                .collect(),
                        ),
                        field: field.clone(),
                        labels: Some(labels.clone()),
                        column: columns.get(field.as_str()).map(|&title| title.to_owned()),
                        before: was.filter(|_| !hidden).unwrap_or_default(),
                        after: now.filter(|_| !hidden).unwrap_or_default(),
                        changed,
                        needs_approval: waits.contains(key),
                        hidden,
                    }
                })
            });
            Tested {
                fields: fields.collect(),
                row: summary,
            }
        });
        Ok(rows.collect())
    }

    /// Those of the records that these rows lead to.
    async fn names(&self, tx: &mut TenantTx, rows: &[Found]) -> Result<LinkNames> {
        let links = self.links();
        let values = |key: &str| {
            let rows = rows.iter().flat_map(|row| [&row.before, &row.after]);
            let values = rows.filter_map(|values| values.as_ref()?.get(key));
            values.flat_map(ids_in).collect::<HashSet<Uuid>>()
        };
        let mut asked: BTreeMap<&str, HashSet<Uuid>> = BTreeMap::new();
        let mut members = HashSet::new();
        let mut teams = HashSet::new();
        for (key, target) in &links {
            let ids = values(key);
            match crm_schemas::names_people(target) {
                Some(Named::Member) => members.extend(ids),
                Some(Named::Team) => teams.extend(ids),
                None => asked.entry(target).or_default().extend(ids),
            }
        }
        let mut names = HashMap::new();
        for (target, ids) in asked {
            let ids: Vec<Uuid> = ids.into_iter().collect();
            let mut records = self.object.records.iter();
            let record = records.find(|record| {
                let properties = record.object.properties;
                properties.is_some_and(|properties| properties.target == target)
            });
            if let Some(record) = record.filter(|_| !ids.is_empty()) {
                names.extend(crm_schemas::record_names(tx, record, &ids).await?);
            }
        }
        for (who, ids) in [(Named::Member, members), (Named::Team, teams)] {
            if ids.is_empty() {
                continue;
            }
            let ids: Vec<Uuid> = ids.into_iter().collect();
            let found = crm_schemas::people(tx, who, AskedPeople::Ids(&ids)).await?;
            names.extend(found.into_iter().map(|one| (one.id, one.name)));
        }
        Ok(LinkNames {
            keys: links.into_iter().map(|(key, _)| key).collect(),
            names,
        })
    }
}

fn ids_in(value: &Value) -> Vec<Uuid> {
    match value {
        Value::Array(all) => all.iter().flat_map(ids_in).collect(),
        Value::String(id) => id.parse().ok().into_iter().collect(),
        _ => Vec::new(),
    }
}

/// Of the records that the person sees, among those that links lead to.
struct LinkNames {
    /// The fields that are links.
    keys: HashSet<String>,
    names: HashMap<Uuid, String>,
}

impl LinkNames {
    /// The value of a field as it is told: that of a link has the name of its record. `None`
    /// when it leads to a record that the person does not see.
    fn told(&self, key: &str, value: &Value) -> Option<Value> {
        if value.is_null() || !self.keys.contains(key) {
            return Some(value.clone());
        }
        if let Value::Array(all) = value {
            return all.iter().map(|one| self.told(key, one)).collect();
        }
        let id: Uuid = value.as_str()?.parse().ok()?;
        Some(json!({ "id": id, "name": self.names.get(&id)? }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_is_told_by_the_name_of_its_record() {
        let (one, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let names = LinkNames {
            keys: HashSet::from(["supplier".to_owned()]),
            names: HashMap::from([(one, "Lumen".to_owned())]),
        };
        let told = json!({ "id": one, "name": "Lumen" });
        assert_eq!(names.told("supplier", &json!(one)), Some(told.clone()));
        assert_eq!(names.told("supplier", &json!([one])), Some(json!([told])));
        assert_eq!(names.told("supplier", &Value::Null), Some(Value::Null));
        assert_eq!(names.told("reference", &json!(one)), Some(json!(one)));
        // Not even that there are others.
        assert_eq!(names.told("supplier", &json!(other)), None);
        assert_eq!(names.told("supplier", &json!([one, other])), None);
    }
}

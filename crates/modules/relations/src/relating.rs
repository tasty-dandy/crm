//! The relations of a record: those that it has, those that it can have, and what changes
//! them. Whoever relates two records changes the one where they are, and only has to see the
//! other.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Utc};
use crm_guards::Subject;
use crm_kernel::culture::Labels;
use crm_kernel::events;
use crm_kernel::records::{self, RecordType, Values};
use crm_kernel::{Assignment, Error, Result, TenantTx, history, views};
use crm_schemas::{AskedRecords, LinkedRecord, Own, RECORD_CONDITION};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::model::{Count, Side, Type};
use crate::objects::{RELATION_CREATED, RELATION_DELETED, RELATION_UPDATED};
use crate::{RELATIONS, Reason, TYPES, store};

/// As long as the name of a record can be.
const MAX_NAME: usize = 200;

/// The record where someone is.
#[derive(Clone, Debug)]
pub struct Here {
    pub record: RecordType,
    pub id: Uuid,
}

#[derive(Clone, Debug, Deserialize, sqlx::FromRow)]
pub(crate) struct Row {
    pub id: Uuid,
    pub type_id: Uuid,
    source_id: Uuid,
    target_object: String,
    target_id: Uuid,
    source_object: String,
    pub middle_object: Option<String>,
    pub middle_id: Option<Uuid>,
}

impl Row {
    /// Which way a record sees it.
    pub fn side(&self, here: Uuid) -> Side {
        match self.source_id == here {
            true => Side::Forward,
            false => Side::Inverse,
        }
    }

    pub fn other(&self, here: Uuid) -> (&str, Uuid) {
        match self.side(here) {
            Side::Forward => (&self.target_object, self.target_id),
            Side::Inverse => (&self.source_object, self.source_id),
        }
    }
}

/// What tells more of a relation: a record of its own.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "RelationMiddle")]
pub struct Middle {
    /// Type of record.
    pub object: String,
    pub id: Uuid,
    pub name: String,
    pub archived: bool,
    /// Values of its fields, by key.
    pub extended: Map<String, Value>,
}

/// A relation, seen from one of its records.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "RecordRelation")]
pub struct Relation {
    pub id: Uuid,
    /// Id of its type.
    #[serde(rename = "type")]
    pub type_id: Uuid,
    pub side: Side,
    /// What the record here is to the other.
    pub labels: Labels,
    /// Type of the other record.
    pub object: String,
    pub record: LinkedRecord,
    /// None without any, or for whoever does not see it.
    pub middle: Option<Middle>,
    /// One of the records no longer meets what the type asks. The relation stays.
    pub off_guard: bool,
    /// Why it cannot be changed, as in a refusal. `None` if it can.
    #[ts(type = "{ reason: string } | null")]
    pub off: Option<Map<String, Value>>,
}

/// A type that a record can have one more relation of.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "OfferedRelation")]
pub struct Offered {
    /// Id of the type.
    #[serde(rename = "type")]
    pub type_id: Uuid,
    /// `sales.brought_by`, or `sales.brought_by.inverse`.
    pub key: String,
    pub side: Side,
    pub labels: Labels,
    /// Type of the records that it leads to.
    pub object: String,
    /// Type of the record to fill in with it.
    pub middle: Option<String>,
    /// What these meet: the others are not proposed.
    pub guard: Option<Labels>,
}

pub fn in_charge(record: &RecordType) -> Result<&'static Assignment> {
    let missing = || Error::Internal(format!("nobody is in charge of {}", record.object.name));
    record.in_charge.ok_or_else(missing)
}

pub(crate) async fn known(tx: &mut TenantTx, object: &str) -> Result<Option<RecordType>> {
    let records = tx.records().await?;
    let mut records = records.iter();
    Ok(records.find(|one| one.object.name == object).cloned())
}

/// The object in the middle. None once it is archived.
async fn own(tx: &mut TenantTx, object: &str) -> Result<Option<&'static Own>> {
    let own = crm_schemas::own_objects(tx).await?;
    Ok(own.into_iter().find(|own| own.object.object.name == object))
}

impl Here {
    /// Not found for a record that the person does not see.
    pub async fn of(tx: &mut TenantTx, object: &str, id: Uuid) -> Result<Self> {
        let record = views::record(tx, object).await?;
        tx.context().require(record.table.read)?;
        if one(tx, &record, id).await?.is_none() {
            return Err(Error::NotFound);
        }
        Ok(Self { record, id })
    }

    fn object(&self) -> &'static str {
        self.record.object.name
    }
}

/// Any of a type, if the person sees it.
pub(crate) async fn one(
    tx: &mut TenantTx,
    record: &RecordType,
    id: Uuid,
) -> Result<Option<LinkedRecord>> {
    let found = crm_schemas::records_seen(tx, record, AskedRecords::Ids(&[id])).await?;
    Ok(found.into_iter().next())
}

pub(crate) async fn rows(
    tx: &mut TenantTx,
    id: Uuid,
    at: Option<DateTime<Utc>>,
) -> Result<Vec<Row>> {
    let Some(at) = at else {
        let all = sqlx::query_as(
            "SELECT * FROM relations.relations WHERE source_id = $1 OR target_id = $1 ORDER BY id",
        );
        return Ok(all.bind(id).fetch_all(tx.conn()).await?);
    };
    let mut all: Vec<Row> = history::children_at(tx, RELATIONS, "source_id", id, at).await?;
    all.extend(history::children_at(tx, RELATIONS, "target_id", id, at).await?);
    all.sort_by_key(|row| row.id);
    Ok(all)
}

/// The types of these relations, as they were then.
async fn types_of(
    tx: &mut TenantTx,
    rows: &[Row],
    at: Option<DateTime<Utc>>,
) -> Result<HashMap<Uuid, Type>> {
    let all = store::all(tx).await?.into_iter();
    let mut types: HashMap<_, _> = all.map(|one| (one.id, one)).collect();
    if let Some(at) = at {
        for row in rows {
            let then: Option<Type> = history::row_at(tx, TYPES, row.type_id, at).await?;
            types.extend(then.map(|one| (one.id, one)));
        }
    }
    Ok(types)
}

/// Those that a record has, or had then: only those whose other record the person sees.
pub async fn all(
    tx: &mut TenantTx,
    here: &Here,
    at: Option<DateTime<Utc>>,
) -> Result<Vec<Relation>> {
    let rows = rows(tx, here.id, at).await?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let types = types_of(tx, &rows, at).await?;
    let mut others: BTreeMap<String, Vec<Uuid>> = BTreeMap::new();
    let mut middles: BTreeMap<String, Vec<Uuid>> = BTreeMap::new();
    for row in &rows {
        let (object, id) = row.other(here.id);
        others.entry(object.to_owned()).or_default().push(id);
        if let (Some(object), Some(id)) = (&row.middle_object, row.middle_id) {
            middles.entry(object.clone()).or_default().push(id);
        }
    }
    let mut seen = HashMap::new();
    for (object, ids) in others {
        if let Some(record) = known(tx, &object).await? {
            let found = crm_schemas::records_seen(tx, &record, AskedRecords::Ids(&ids)).await?;
            seen.extend(found.into_iter().map(|one| (one.id, one)));
        }
    }
    let middles = self::middles(tx, middles, at).await?;
    let off = match at {
        None => off_guard(tx, here, &rows, &types).await?,
        Some(_) => Vec::new(),
    };
    let relations = rows.into_iter().filter_map(|row| {
        let side = row.side(here.id);
        let (object, id) = row.other(here.id);
        let record = seen.get(&id)?.clone();
        let refused = Error::conflict(Reason::RelatedRecordArchived);
        Some(Relation {
            id: row.id,
            type_id: row.type_id,
            side,
            labels: types.get(&row.type_id)?.name(side).clone(),
            object: object.to_owned(),
            off: record.archived.then(|| refused.told()),
            record,
            middle: row.middle_id.and_then(|id| middles.get(&id).cloned()),
            off_guard: off.contains(&row.id),
        })
    });
    Ok(relations.collect())
}

async fn middles(
    tx: &mut TenantTx,
    asked: BTreeMap<String, Vec<Uuid>>,
    at: Option<DateTime<Utc>>,
) -> Result<HashMap<Uuid, Middle>> {
    let mut all = HashMap::new();
    for (object, ids) in asked {
        let (Some(record), Some(own)) = (known(tx, &object).await?, own(tx, &object).await?) else {
            continue;
        };
        let definition = own.table.definition(tx).await?;
        let mut values = match at {
            None => own.table.read_all(tx, &ids, definition.as_ref()).await?,
            Some(_) => HashMap::new(),
        };
        for one in crm_schemas::records_seen(tx, &record, AskedRecords::Ids(&ids)).await? {
            let extended = match at {
                Some(at) => own.table.read_at(tx, one.id, at).await?,
                None => values.remove(&one.id).unwrap_or_default(),
            };
            let middle = Middle {
                object: object.clone(),
                id: one.id,
                name: one.name,
                archived: one.archived,
                extended,
            };
            all.insert(one.id, middle);
        }
    }
    Ok(all)
}

/// What a guard that means nothing any more says: the administrators are told elsewhere.
fn unless_unsound(met: Result<bool>) -> Result<bool> {
    match met {
        Err(error @ (Error::Database(_) | Error::Internal(_))) => Err(error),
        Err(_) => Ok(true),
        met => met,
    }
}

/// Which of these records meet a guard.
async fn meeting(
    tx: &mut TenantTx,
    key: &str,
    object: &str,
    ids: &[Uuid],
    other: Uuid,
) -> Result<Vec<Uuid>> {
    let Some(record) = known(tx, object).await? else {
        return Ok(ids.to_vec());
    };
    let ctx = tx.context().clone();
    let filter = match crm_guards::filter(tx, &ctx, key, object, Some(other), "t", 1).await {
        Ok(filter) => filter,
        Err(error @ (Error::Database(_) | Error::Internal(_))) => return Err(error),
        Err(_) => return Ok(ids.to_vec()),
    };
    // Names only come from the code, or were checked.
    let sql = format!(
        "SELECT t.id FROM {} t WHERE t.id = ANY ($2) AND ({})",
        record.object.table, filter.sql
    );
    let met = sqlx::query_scalar(AssertSqlSafe(sql));
    let met = met.bind(filter.input).bind(ids);
    Ok(met.fetch_all(tx.conn()).await?)
}

/// The relations whose records do not meet what their type asks any more.
async fn off_guard(
    tx: &mut TenantTx,
    here: &Here,
    rows: &[Row],
    types: &HashMap<Uuid, Type>,
) -> Result<Vec<Uuid>> {
    let ctx = tx.context().clone();
    let mut groups: BTreeMap<(Uuid, bool), Vec<&Row>> = BTreeMap::new();
    for row in rows {
        let forward = row.side(here.id) == Side::Forward;
        groups.entry((row.type_id, forward)).or_default().push(row);
    }
    let mut off = Vec::new();
    for ((type_id, forward), rows) in groups {
        let Some(one) = types.get(&type_id) else {
            continue;
        };
        let side = if forward {
            Side::Forward
        } else {
            Side::Inverse
        };
        let there = one.there(side).to_owned();
        let (mine, theirs) = match side {
            Side::Forward => (&one.guard, &one.search_guard),
            Side::Inverse => (&one.search_guard, &one.guard),
        };
        if let Some(key) = theirs {
            let ids: Vec<_> = rows.iter().map(|row| row.other(here.id).1).collect();
            let met = meeting(tx, key, &there, &ids, here.id).await?;
            let lost = rows
                .iter()
                .filter(|row| !met.contains(&row.other(here.id).1));
            off.extend(lost.map(|row| row.id));
        }
        if let Some(key) = mine {
            // That of a target can compare it with each source.
            for row in rows {
                let (subject, other) = (Subject::Saved(here.id), Some(row.other(here.id).1));
                let met = crm_guards::is_met(tx, &ctx, key, here.object(), subject, other).await;
                if !unless_unsound(met)? {
                    off.push(row.id);
                }
            }
        }
    }
    Ok(off)
}

/// The types that this record can have one more relation of, and that its guards offer.
pub async fn offered(tx: &mut TenantTx, here: &Here) -> Result<Vec<Offered>> {
    let types = store::all(tx).await?;
    let rows = rows(tx, here.id, None).await?;
    let names = crm_guards::names(tx).await?;
    let ctx = tx.context().clone();
    let mut all = Vec::new();
    for one in types.iter().filter(|one| one.archived_at.is_none()) {
        for side in Side::BOTH {
            let turned = side == Side::Inverse && one.source == one.target;
            // The same both ways: it is only offered once.
            if one.here(side) != here.object() || (turned && one.labels == one.inverse) {
                continue;
            }
            let has = |row: &Row| row.type_id == one.id && row.side(here.id) == side;
            if one.others(side) == Count::One && rows.iter().any(has) {
                continue;
            }
            let Some(there) = known(tx, one.there(side)).await? else {
                continue;
            };
            if !tx.allows(there.table.read) {
                continue;
            }
            let guards = match side {
                Side::Forward => [&one.guard, &one.offer_guard],
                Side::Inverse => [&None, &None],
            };
            let mut met = true;
            for key in guards.into_iter().flatten() {
                let subject = Subject::Saved(here.id);
                let found = crm_guards::is_met(tx, &ctx, key, here.object(), subject, None).await;
                met = met && unless_unsound(found)?;
            }
            if !met {
                continue;
            }
            let guard = match side {
                Side::Forward => &one.search_guard,
                Side::Inverse => &one.guard,
            };
            all.push(Offered {
                type_id: one.id,
                key: key_of(one, side),
                side,
                labels: one.name(side).clone(),
                object: one.there(side).to_owned(),
                middle: one.middle.clone(),
                guard: guard.as_ref().and_then(|key| names.get(key)).cloned(),
            });
        }
    }
    Ok(all)
}

pub fn key_of(one: &Type, side: Side) -> String {
    let Type { module, key, .. } = one;
    match side {
        Side::Forward => format!("{module}.{key}"),
        Side::Inverse => format!("{module}.{key}.inverse"),
    }
}

/// The records that this one can be related with, ten at most, by name.
pub async fn candidates(
    tx: &mut TenantTx,
    here: &Here,
    (type_id, side): (Uuid, Side),
    search: &str,
) -> Result<Vec<LinkedRecord>> {
    let one = store::current(tx, type_id).await?;
    if one.here(side) != here.object() {
        return Err(Error::NotFound);
    }
    let there = known(tx, one.there(side)).await?.ok_or(Error::NotFound)?;
    let key = match side {
        Side::Forward => &one.search_guard,
        Side::Inverse => &one.guard,
    };
    let (met, input) = match key {
        Some(key) => {
            let ctx = tx.context().clone();
            let (object, other) = (one.there(side), Some(here.id));
            let filter =
                crm_guards::filter(tx, &ctx, key, object, other, "t", RECORD_CONDITION).await?;
            (filter.sql, filter.input)
        }
        None => (
            format!("${RECORD_CONDITION}::jsonb IS NOT NULL"),
            Json(Value::Null),
        ),
    };
    let (mine, type_id) = (here.id, one.id);
    let taken = match (side, one.sources, one.targets) {
        (Side::Forward, Count::One, _) => "OR r.target_id = t.id",
        (Side::Inverse, _, Count::One) => "OR r.source_id = t.id",
        _ => "",
    };
    let sql = format!(
        "({met}) AND t.id <> '{mine}' AND NOT EXISTS (
             SELECT FROM relations.relations r WHERE r.type_id = '{type_id}'
                 AND ((r.source_id = '{mine}' AND r.target_id = t.id)
                      OR (r.target_id = '{mine}' AND r.source_id = t.id) {taken}))"
    );
    let asked = AskedRecords::Search(search, Some((sql, input)));
    crm_schemas::records_seen(tx, &there, asked).await
}

/// Refuses an archived record. None of them is until the end of the transaction.
async fn check_open(tx: &mut TenantTx, records: [(&RecordType, Uuid); 2]) -> Result<()> {
    let mut records = records;
    // Always in the same order: two people never wait for each other.
    records.sort_by_key(|(_, id)| *id);
    for (record, id) in records {
        let archived: Option<bool> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT archived_at IS NOT NULL FROM {} WHERE id = $1 FOR SHARE",
            record.object.table
        )))
        .bind(id)
        .fetch_optional(tx.conn())
        .await?;
        if archived.ok_or(Error::NotFound)? {
            return Err(Error::conflict(Reason::RelatedRecordArchived));
        }
    }
    Ok(())
}

/// Refuses records that do not meet what the type asks, with the name of the guard.
async fn check_guards(tx: &mut TenantTx, one: &Type, side: Side, ids: [Uuid; 2]) -> Result<()> {
    let [source, target] = ids;
    let ctx = tx.context().clone();
    for (guard, of, object, id, other) in [
        (&one.guard, Side::Forward, &one.source, source, None),
        (
            &one.search_guard,
            Side::Inverse,
            &one.target,
            target,
            Some(source),
        ),
    ] {
        let Some(key) = guard else { continue };
        // About the record here, or about the one that was chosen.
        let field = if of == side { "type" } else { "record" };
        let met = crm_guards::is_met(tx, &ctx, key, object, Subject::Saved(id), other).await;
        if !met.map_err(|error| error.on(field))? {
            let guard = crm_guards::names(tx).await?.remove(key).unwrap_or_default();
            return Err(Error::invalid(Reason::RelationOffGuard { guard }).on(field));
        }
    }
    Ok(())
}

/// What is asked of someone who relates two records.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "RelationInput")]
pub struct Input {
    /// Id of the type.
    #[serde(rename = "type")]
    pub type_id: Uuid,
    pub side: Side,
    /// Id of the other record.
    pub record: Uuid,
    /// What is in the middle, if the type has something there: the fields of its record.
    #[serde(default)]
    #[ts(type = "Record<string, unknown> | null")]
    pub middle: Option<Values>,
}

fn short(name: String) -> String {
    match name.char_indices().nth(MAX_NAME) {
        Some((end, _)) => name[..end].to_owned(),
        None => name,
    }
}

/// The record in the middle is saved with the relation, or nothing is.
pub async fn relate(tx: &mut TenantTx, here: &Here, input: Input) -> Result<Uuid> {
    tx.context().require(in_charge(&here.record)?.write)?;
    let Input {
        type_id,
        side,
        record: other,
        middle,
    } = input;
    let one = store::current(tx, type_id).await?;
    if one.here(side) != here.object() {
        return Err(Error::NotFound);
    }
    if one.archived_at.is_some() {
        return Err(Error::conflict(Reason::RelationTypeArchived).on("type"));
    }
    if other == here.id {
        return Err(Error::invalid(Reason::RelatedToItself).on("record"));
    }
    let there = known(tx, one.there(side)).await?.ok_or(Error::NotFound)?;
    let unknown = || Error::invalid(crm_schemas::Reason::UnknownRecord).on("record");
    let found = self::one(tx, &there, other).await?.ok_or_else(unknown)?;
    check_open(tx, [(&here.record, here.id), (&there, other)]).await?;
    let (source, target) = match side {
        Side::Forward => (here.id, other),
        Side::Inverse => (other, here.id),
    };
    check_guards(tx, &one, side, [source, target]).await?;

    let middle_id = match (&one.middle, middle) {
        (None, None) => None,
        (None, Some(_)) => return Err(Error::invalid(Reason::NothingInTheMiddle).on("middle")),
        (Some(object), values) => {
            let record = known(tx, object).await?.ok_or(Error::NotFound)?;
            tx.context().require(in_charge(&record)?.write)?;
            let mut values = values.unwrap_or_default();
            if values
                .get("name")
                .and_then(Value::as_str)
                .is_none_or(str::is_empty)
            {
                let mine = self::one(tx, &here.record, here.id).await?;
                let mine = mine.ok_or(Error::NotFound)?.name;
                let (from, to) = match side {
                    Side::Forward => (mine, found.name),
                    Side::Inverse => (found.name, mine),
                };
                values.insert("name".to_owned(), json!(short(format!("{from} · {to}"))));
            }
            let created = records::create(tx, object, &values).await;
            Some(created.map_err(|error| error.within("middle"))?)
        }
    };
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO relations.relations (id, type_id, source_object, source_id, target_object,
                                          target_id, middle_object, middle_id, one_source,
                                          one_target)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(id)
    .bind(one.id)
    .bind(&one.source)
    .bind(source)
    .bind(&one.target)
    .bind(target)
    .bind(middle_id.and(one.middle.as_ref()))
    .bind(middle_id)
    .bind(one.sources == Count::One)
    .bind(one.targets == Count::One)
    .execute(tx.conn())
    .await
    .map_err(|error| refused(error, side))?;
    let about = [(&*one.source, source), (&*one.target, target)];
    events::record_about(tx, RELATION_CREATED, id, &about).await?;
    Ok(id)
}

/// What the database refuses, in words: it alone knows what others do at the same time.
fn refused(error: sqlx::Error, side: Side) -> Error {
    let constraint = error.as_database_error().and_then(|one| one.constraint());
    let (reason, field) = match (constraint, side) {
        (Some("relations_pair_idx"), _) => (Reason::SameRelation, "record"),
        (Some("relations_one_target_idx"), Side::Forward)
        | (Some("relations_one_source_idx"), Side::Inverse) => (Reason::AlreadyRelated, "type"),
        (Some("relations_one_target_idx" | "relations_one_source_idx"), _) => {
            (Reason::OtherAlreadyRelated, "record")
        }
        _ => return error.into(),
    };
    Error::conflict(reason).on(field)
}

/// One of those of this record, to change it: nobody else does until the end of the
/// transaction.
async fn to_change(tx: &mut TenantTx, here: &Here, id: Uuid) -> Result<Row> {
    tx.context().require(in_charge(&here.record)?.write)?;
    let row: Option<Row> = sqlx::query_as(
        "SELECT * FROM relations.relations
         WHERE id = $1 AND (source_id = $2 OR target_id = $2) FOR UPDATE",
    )
    .bind(id)
    .bind(here.id)
    .fetch_optional(tx.conn())
    .await?;
    let row = row.ok_or(Error::NotFound)?;
    let (object, other) = row.other(here.id);
    let there = known(tx, object).await?.ok_or(Error::NotFound)?;
    if one(tx, &there, other).await?.is_none() {
        return Err(Error::NotFound);
    }
    check_open(tx, [(&here.record, here.id), (&there, other)]).await?;
    Ok(row)
}

pub(crate) async fn tell(
    tx: &mut TenantTx,
    event: crm_kernel::events::EventType,
    row: &Row,
) -> Result<()> {
    let about = [
        (&*row.source_object, row.source_id),
        (&*row.target_object, row.target_id),
    ];
    events::record_about(tx, event, row.id, &about).await
}

/// Changes what is in the middle: only these fields of its record.
pub async fn edit(tx: &mut TenantTx, here: &Here, id: Uuid, values: &Values) -> Result<()> {
    let row = to_change(tx, here, id).await?;
    let (Some(object), Some(middle)) = (&row.middle_object, row.middle_id) else {
        return Err(Error::invalid(Reason::NothingInTheMiddle).on("middle"));
    };
    let record = known(tx, object).await?.ok_or(Error::NotFound)?;
    tx.context().require(in_charge(&record)?.write)?;
    let found = one(tx, &record, middle).await?.ok_or(Error::NotFound)?;
    if found.archived {
        return Err(Error::conflict(crm_schemas::Reason::ArchivedRecord));
    }
    let changed = records::change(tx, object, middle, values).await;
    changed.map_err(|error| error.within("middle"))?;
    // The history of both records tells it.
    sqlx::query("UPDATE relations.relations SET updated_at = now() WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    tell(tx, RELATION_UPDATED, &row).await
}

/// Both records stay. What was in the middle is archived.
pub async fn remove(tx: &mut TenantTx, here: &Here, id: Uuid) -> Result<()> {
    let row = to_change(tx, here, id).await?;
    if let (Some(object), Some(middle)) = (&row.middle_object, row.middle_id)
        && let Some(record) = known(tx, object).await?
    {
        let write = in_charge(&record)?.write;
        tx.context().require(record.archive.unwrap_or(write))?;
        records::set_archived(tx, object, middle, true).await?;
    }
    sqlx::query("DELETE FROM relations.relations WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    tell(tx, RELATION_DELETED, &row).await
}

/// The relations whose other record the person does not see: the history of this one says
/// nothing of them.
pub async fn hidden(tx: &mut TenantTx, id: Uuid) -> Result<Vec<Uuid>> {
    let rows: Vec<(Uuid, String, Uuid)> = sqlx::query_as(
        "SELECT DISTINCT row_id, data ->> 'target_object', (data ->> 'target_id')::uuid
         FROM relations.relations_history WHERE data ->> 'source_id' = $1
         UNION
         SELECT DISTINCT row_id, data ->> 'source_object', (data ->> 'source_id')::uuid
         FROM relations.relations_history WHERE data ->> 'target_id' = $1",
    )
    .bind(id.to_string())
    .fetch_all(tx.conn())
    .await?;
    let mut objects: BTreeMap<&str, Vec<Uuid>> = BTreeMap::new();
    for (_, object, other) in &rows {
        objects.entry(object).or_default().push(*other);
    }
    let mut seen = Vec::new();
    for (object, ids) in objects {
        if let Some(record) = known(tx, object).await? {
            let found = crm_schemas::records_seen(tx, &record, AskedRecords::Ids(&ids)).await?;
            seen.extend(found.into_iter().map(|one| one.id));
        }
    }
    let hidden = rows.iter().filter(|(_, _, other)| !seen.contains(other));
    Ok(hidden.map(|(relation, ..)| *relation).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::brought;

    #[test]
    fn a_type_has_a_key_each_way() {
        assert_eq!(key_of(&brought(), Side::Forward), "sales.brought_by");
        assert_eq!(
            key_of(&brought(), Side::Inverse),
            "sales.brought_by.inverse"
        );
    }

    #[test]
    fn a_name_is_never_too_long() {
        assert_eq!(short("é".repeat(300)).chars().count(), MAX_NAME);
        assert_eq!(short("Lyon".to_owned()), "Lyon");
    }
}

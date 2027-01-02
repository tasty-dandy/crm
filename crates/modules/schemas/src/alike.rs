//! Records that look like others, for a duplicate rule that does not ask for the same values:
//! « SARL Brasserie du Quai » and « Brasserie du Quai ». It can be wrong, so it refuses
//! nothing: people are told before they save, and programs once it is done. The database finds
//! them, with `schemas.alike`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use crm_kernel::culture::{Labels, Names};
use crm_kernel::duplicates::DuplicateRecord;
use crm_kernel::masks::Masks;
use crm_kernel::records::RecordType;
use crm_kernel::structure::FieldKind;
use crm_kernel::{Error, Result, TenantTx};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::AssertSqlSafe;
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::duplicates::{self, DuplicateRule, EXTENDED, Watch};
use crate::structure::{Properties, Storage};
use crate::{FieldType, Reason, Table, store, unseen};

/// Told at most, the nearest first.
const TOLD: usize = 5;
/// Looked at before those that the person does not see are left out.
const NEAREST: i64 = 200;
/// What someone saves at once is about a few records. Beyond, the first ones are enough.
const WRITTEN: i64 = 20;

/// A trial only looks at the last records: it is there to choose a level.
const TRIED: i64 = 20_000;
/// Above, the exact count says nothing more.
const COUNTED: usize = 1_000;
const SHOWN: usize = 20;
const LONGEST: Duration = Duration::from_secs(20);

pub const ALIKE: Names = Names::new(
    "Champs ressemblants",
    "Fields that are alike",
    "Campos parecidos",
    "Ähnliche Felder",
    "Campi simili",
);

/// How much two texts can differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "AlikeLevel")]
pub enum Level {
    /// By a letter.
    Strict,
    /// Also by a small word.
    Normal,
    /// Also by the order of the words, and by their plurals.
    Flexible,
}

/// How a field of a rule is compared, when it has not to be the same.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Alike {
    pub level: Level,
    /// Key of the list of the words that make no difference.
    #[serde(default)]
    pub ignored: Option<String>,
}

/// By field of the rule.
pub type AlikeFields = BTreeMap<String, Alike>;

/// The fields of a table that can be alike: its texts.
pub async fn texts(
    tx: &mut TenantTx,
    table: &Table,
    properties: &Properties,
) -> Result<HashSet<String>> {
    let structure = tx.structure().await?;
    let its = structure.tables.iter();
    let own = its
        .filter(|one| one.target == Some(table.target))
        .flat_map(|one| &one.fields)
        .filter(|field| field.kind == FieldKind::Text)
        .map(|field| field.key.to_owned());
    let root = properties.root(table);
    let added = root.map_or_else(Vec::new, |root| properties.fields_of(root.schema));
    let added = added
        .into_iter()
        .filter(|field| {
            field.field_type == FieldType::Text && Storage::of(field) == Storage::Column
        })
        .map(|field| format!("{EXTENDED}{}", field.key));
    Ok(own.chain(added).collect())
}

/// Refuses what a rule cannot do with these fields.
pub async fn check(
    tx: &mut TenantTx,
    rule: &DuplicateRule,
    table: &Table,
    properties: &Properties,
) -> Result<()> {
    if rule.alike.is_empty() {
        return Ok(());
    }
    let texts = texts(tx, table, properties).await?;
    for (field, alike) in &rule.alike {
        if !rule.fields.contains(field) || !texts.contains(field) {
            return Err(Error::invalid(Reason::NotComparable).on("fields"));
        }
        let Some(list) = &alike.ignored else { continue };
        // Nobody deletes it meanwhile.
        let known: Option<bool> =
            sqlx::query_scalar("SELECT tree FROM schemas.lists WHERE key = $1 FOR SHARE")
                .bind(list)
                .fetch_optional(tx.conn())
                .await?;
        if known.is_none() {
            return Err(Error::invalid(Reason::UnknownValue).on("fields"));
        }
    }
    Ok(())
}

/// Two records that look like each other.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct AlikePair {
    one: DuplicateRecord,
    other: DuplicateRecord,
}

/// What a rule finds among the records there are.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct AlikeToday {
    /// Only those that whoever asks sees.
    count: usize,
    /// There are more.
    more: bool,
    /// Only among the last ones, when there are too many records.
    among: Option<i64>,
    /// The nearest first.
    pairs: Vec<AlikePair>,
}

/// What a rule finds today, before it is saved.
pub async fn tried(tx: &mut TenantTx, watch: &Watch, records: i64) -> Result<AlikeToday> {
    tx.limit_time(LONGEST).await?;
    // What it guesses of these functions would have it prepare for far more rows.
    sqlx::query("SET LOCAL jit = off")
        .execute(tx.conn())
        .await?;
    let found: Vec<(Uuid, Uuid)> = sqlx::query_as(AssertSqlSafe(format!(
        "WITH looks AS MATERIALIZED (SELECT schemas.with_words($1) AS its),
         lately AS MATERIALIZED (SELECT * FROM ({}) r ORDER BY id DESC LIMIT {TRIED}),
         looked_at AS MATERIALIZED (
             SELECT r.id, r.owner, l.* FROM looks, lately r,
                 LATERAL schemas.looked_at(r.data, looks.its) l),
         keys AS MATERIALIZED (
             SELECT l.id, l.owner, k.* FROM looked_at l, LATERAL schemas.without_a_letter(
                 encode(l.same, 'hex'), l.wholes, l.cut) k WHERE l.rank = 1),
         pairs AS MATERIALIZED (
             SELECT DISTINCT one, other FROM (
                 SELECT a.id AS one, b.id AS other FROM keys a JOIN keys b USING (key)
                 WHERE a.owner < b.owner AND NOT (a.is_cut AND b.is_cut)
                 LIMIT 1000000) p)
         SELECT one, other FROM (
             SELECT a.owner AS one, b.owner AS other, sum(n.near) AS far
             FROM pairs p JOIN looked_at a ON a.id = p.one
                  JOIN looked_at b ON b.id = p.other AND b.rank = a.rank,
                  LATERAL (SELECT schemas.how_near(a.wholes, a.cut, b.wholes, b.cut) AS near) n
             WHERE n.near IS NOT NULL
             GROUP BY p.one, p.other, a.owner, b.owner HAVING count(*) = $2) f
         GROUP BY one, other ORDER BY min(far), one, other LIMIT $3",
        watch.rows()
    )))
    .bind(watch.looks())
    .bind(i64::try_from(watch.alike.len()).unwrap_or(i64::MAX))
    .bind(i64::try_from(COUNTED + 1).unwrap_or(i64::MAX))
    .fetch_all(tx.conn())
    .await?;
    let more = found.len() > COUNTED;
    let found = &found[..found.len().min(COUNTED)];
    let mut ids: Vec<_> = found
        .iter()
        .flat_map(|(one, other)| [*one, *other])
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let record = duplicates::record_of(tx, watch.object).await?;
    let seen = duplicates::records(tx, record.as_ref(), &ids).await?;
    let seen: HashMap<_, _> = seen.into_iter().map(|one| (one.id, one)).collect();
    let pairs = found.iter().filter_map(|(one, other)| {
        Some(AlikePair {
            one: seen.get(one)?.clone(),
            other: seen.get(other)?.clone(),
        })
    });
    let mut pairs: Vec<_> = pairs.collect();
    let count = pairs.len();
    pairs.truncate(SHOWN);
    Ok(AlikeToday {
        count,
        more,
        among: (records > TRIED).then_some(TRIED),
        pairs,
    })
}

/// A value of a record, for people to tell it from theirs.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(untagged)]
#[ts(export)]
pub enum SimilarValue {
    Text(String),
    Number(f64),
    Labels(Labels),
}

/// A record that looks like the one that is being saved.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct SimilarRecord {
    /// Name in the schemas of its object.
    pub target: String,
    pub id: Uuid,
    pub name: String,
    pub archived: bool,
    /// For each column told with them.
    pub values: Vec<Option<SimilarValue>>,
}

/// What looks like what was just saved.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct Similar {
    /// One of these records.
    pub object: Names,
    /// It is a new record, and not one that changes.
    pub new: bool,
    /// Names of the fields that the rules compare, besides the name of the record.
    pub columns: Vec<Labels>,
    pub records: Vec<SimilarRecord>,
}

/// What a rule finds near a row that was just written.
#[derive(sqlx::FromRow)]
struct Near {
    /// The record that was written.
    mine: Uuid,
    #[sqlx(flatten)]
    found: Likeness,
}

/// What a rule found near a record: ids only, for who keeps it to tell it later with
/// [`likenesses`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow)]
pub struct Likeness {
    pub rule: Uuid,
    /// The row that it compares: that of an e-mail, or the record itself.
    pub record: Uuid,
    /// The record that it belongs to.
    pub owner: Uuid,
}

/// A text of a record, as a rule compares it.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Look {
    pub rule: Uuid,
    pub record: Uuid,
    pub rank: i32,
    pub same: Vec<u8>,
    /// A text without any word is not there.
    pub wholes: Vec<Option<String>>,
    pub cut: Vec<Option<String>>,
    pub keys: Vec<Option<i64>>,
}

/// All that the rules compare in a record that was just written.
pub async fn looks_of(tx: &mut TenantTx, record: Uuid) -> Result<Vec<Look>> {
    Ok(sqlx::query_as(
        "SELECT rule, record, rank, same, wholes, cut, keys FROM schemas.alike
         WHERE owner = $1 AND (record = $1 OR written = now())
         ORDER BY rule, record, rank",
    )
    .bind(record)
    .fetch_all(tx.conn())
    .await?)
}

/// `of`: what was written, or nothing for all that the person wrote in this transaction.
async fn near(tx: &mut TenantTx, of: Option<Uuid>) -> Result<Vec<Near>> {
    // `now()` is when the transaction began. What a workflow writes meanwhile is not told to
    // the person: another one did it.
    let unseen = unseen::targets(tx).await?;
    Ok(sqlx::query_as(
        "SELECT a.owner AS mine, a.rule, n.record, n.owner
         FROM (SELECT owner, rule, record FROM schemas.alike
               WHERE written = now() AND rank = 1
                   AND rule NOT IN (SELECT id FROM schemas.duplicate_rules
                                    WHERE target = ANY ($4))
                   AND CASE WHEN $1::uuid IS NULL THEN writer = current_setting('app.actor', true)
                            ELSE owner = $1 END
               ORDER BY record LIMIT $2) a,
              LATERAL schemas.records_alike(a.rule, a.record) n
         -- What was merged is nothing by itself any more: the record that was kept is.
         WHERE NOT EXISTS (SELECT FROM kernel.merged m WHERE m.record_id = n.owner)
         ORDER BY n.far, n.owner LIMIT $3",
    )
    .bind(of)
    .bind(WRITTEN)
    .bind(NEAREST)
    .bind(&unseen)
    .fetch_all(tx.conn())
    .await?)
}

/// Those of these records that are archived. Names of tables come from the code, or were
/// checked.
async fn archived(tx: &mut TenantTx, object: &str, ids: &[Uuid]) -> Result<HashSet<Uuid>> {
    let query = format!("SELECT id FROM {object} WHERE id = ANY ($1) AND archived_at IS NOT NULL");
    let found: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(query))
        .bind(ids)
        .fetch_all(tx.conn())
        .await?;
    Ok(found.into_iter().collect())
}

/// The first records written in this transaction whose values are looked at for a rule like
/// these, in no order.
pub async fn written_alike(tx: &mut TenantTx) -> Result<HashSet<Uuid>> {
    let written: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT owner FROM schemas.alike
         WHERE written = now() AND rank = 1 ORDER BY owner LIMIT $1",
    )
    .bind(WRITTEN)
    .fetch_all(tx.conn())
    .await?;
    Ok(written.into_iter().collect())
}

/// The records that whoever asks sees and that look like this one, once it was written in this
/// transaction. For programs: the record is saved all the same.
pub async fn similar_of(
    tx: &mut TenantTx,
    record: &str,
    id: Uuid,
) -> Result<Vec<(DuplicateRecord, bool)>> {
    let near = near(tx, Some(id)).await?;
    if near.is_empty() {
        return Ok(Vec::new());
    }
    let all = tx.records().await?;
    let Some(record) = all.iter().find(|one| one.object.name == record) else {
        return Ok(Vec::new());
    };
    let seen = nearest(tx, record, near.iter().map(|one| &one.found)).await?;
    let ids: Vec<_> = seen.iter().map(|one| one.id).collect();
    let archived = archived(tx, record.object.table, &ids).await?;
    let seen = seen.into_iter();
    Ok(seen
        .map(|one| {
            let archived = archived.contains(&one.id);
            (one, archived)
        })
        .collect())
}

/// The same, for who asks a person later: see [`likenesses`].
pub async fn likenesses_of(tx: &mut TenantTx, record: &str, id: Uuid) -> Result<Vec<Likeness>> {
    let near = near(tx, Some(id)).await?;
    if near.is_empty() {
        return Ok(Vec::new());
    }
    let all = tx.records().await?;
    let Some(record) = all.iter().find(|one| one.object.name == record) else {
        return Ok(Vec::new());
    };
    let seen = nearest(tx, record, near.iter().map(|one| &one.found)).await?;
    let told: HashSet<Uuid> = seen.into_iter().map(|one| one.id).collect();
    let found = near.into_iter().map(|one| one.found);
    Ok(found.filter(|one| told.contains(&one.owner)).collect())
}

/// A record that a new one may be, for a rule.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, rename = "DuplicateCandidate")]
pub struct Candidate {
    pub id: Uuid,
    pub name: String,
    pub archived: bool,
    /// It is the same one. Otherwise it only looks like it.
    pub same: bool,
    /// Names of the fields of the rule.
    pub fields: Vec<Labels>,
}

/// Those of a record that was just made, by its type: the archived ones that are the same, then
/// those that look like it, the nearest first. Only those that whoever asks sees.
pub async fn candidates_of(tx: &mut TenantTx, record: &str, id: Uuid) -> Result<Vec<Candidate>> {
    let twins = duplicates::twins_of(tx, record, id).await?.into_iter();
    let twins = twins.map(|twin| Candidate {
        id: twin.id,
        name: twin.name,
        archived: true,
        same: true,
        fields: twin.fields,
    });
    let mut all: Vec<Candidate> = twins.collect();
    let similar = similar_of(tx, record, id).await?;
    if similar.is_empty() {
        return Ok(all);
    }
    let near = likenesses_of(tx, record, id).await?;
    let records = tx.records().await?;
    let kind = records.iter().find(|one| one.object.name == record);
    let kind = kind.ok_or(Error::NotFound)?;
    for (one, archived) in similar {
        if all.iter().any(|known| known.id == one.id) {
            continue;
        }
        let rule = near.iter().find(|near| near.owner == one.id);
        let rule = rule.map(|near| near.rule);
        let rule: Option<(String, Vec<String>)> =
            sqlx::query_as("SELECT target, fields FROM schemas.duplicate_rules WHERE id = $1")
                .bind(rule)
                .fetch_optional(tx.conn())
                .await?;
        let fields = match rule {
            Some((target, fields)) => duplicates::names_of(tx, kind, &target, &fields).await?,
            None => Vec::new(),
        };
        all.push(Candidate {
            id: one.id,
            name: one.name,
            archived,
            same: false,
            fields,
        });
    }
    Ok(all)
}

async fn nearest(
    tx: &mut TenantTx,
    record: &RecordType,
    near: impl Iterator<Item = &Likeness>,
) -> Result<Vec<DuplicateRecord>> {
    let mut known = HashSet::new();
    let ids = near.map(|one| one.owner);
    let ids: Vec<_> = ids.filter(|id| known.insert(*id)).collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut seen = duplicates::records(tx, Some(record), &ids).await?;
    seen.truncate(TOLD);
    Ok(seen)
}

/// What a person is asked before what they did is saved: whether it is not one of these.
pub async fn ask(tx: &mut TenantTx, tables: &'static [Table]) -> Result<()> {
    let near = near(tx, None).await?;
    // One object at a time: what is said is about one record.
    let Some(mine) = near.first().map(|one| one.mine) else {
        return Ok(());
    };
    let near = near.into_iter().filter(|one| one.mine == mine);
    let near: Vec<_> = near.map(|one| one.found).collect();
    let rules = rules_near(tx, tables, &near).await?;
    let Some(object) = rules.first().map(|(table, _)| table.object) else {
        return Ok(());
    };
    let Some(record) = duplicates::record_of(tx, object).await? else {
        return Ok(());
    };
    let new: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel.events WHERE entity_id = $1 AND kind = $2
                            AND operation_id = kernel.current_operation())",
    )
    .bind(mine)
    .bind(format!("{}.created", record.object.name))
    .fetch_one(tx.conn())
    .await?;
    match told(tx, &record, &rules, &near, new).await? {
        Some(similar) => Err(Error::conflict(Reason::SimilarRecords(Box::new(similar)))),
        None => Ok(()),
    }
}

/// What a new record of this object looked like, as these records are now. Nothing if whoever
/// asks sees none of them.
pub async fn likenesses(
    tx: &mut TenantTx,
    tables: &'static [Table],
    record: &RecordType,
    near: &[Likeness],
) -> Result<Option<Similar>> {
    let rules = rules_near(tx, tables, near).await?;
    told(tx, record, &rules, near, true).await
}

/// The rules that found these, with their tables. Those that are gone are left out.
async fn rules_near(
    tx: &mut TenantTx,
    tables: &'static [Table],
    near: &[Likeness],
) -> Result<Vec<(&'static Table, DuplicateRule)>> {
    let rules: Vec<Uuid> = near.iter().map(|one| one.rule).collect();
    let rules: Vec<DuplicateRule> = sqlx::query_as(
        "SELECT id, target, key, labels, fields, loose, alike FROM schemas.duplicate_rules
         WHERE id = ANY ($1) ORDER BY target, key",
    )
    .bind(rules)
    .fetch_all(tx.conn())
    .await?;
    let tables = crate::own::tables(tx, tables).await?;
    let rules = rules.into_iter().filter_map(|rule| {
        let mut tables = tables.iter();
        let table = tables.find(|table| table.target == rule.target)?;
        Some((*table, rule))
    });
    Ok(rules.collect())
}

async fn told(
    tx: &mut TenantTx,
    record: &RecordType,
    rules: &[(&'static Table, DuplicateRule)],
    near: &[Likeness],
    new: bool,
) -> Result<Option<Similar>> {
    let seen = nearest(tx, record, near.iter()).await?;
    if seen.is_empty() {
        return Ok(None);
    }
    let ids: Vec<_> = seen.iter().map(|one| one.id).collect();
    let archived = archived(tx, record.object.table, &ids).await?;
    let mut records: Vec<_> = seen
        .into_iter()
        .map(|one| SimilarRecord {
            archived: archived.contains(&one.id),
            target: one.target,
            id: one.id,
            name: one.name,
            values: Vec::new(),
        })
        .collect();
    let mut columns = Vec::new();
    let mut told = HashSet::new();
    for (table, rule) in rules {
        let rows = near.iter().filter(|one| one.rule == rule.id);
        let rows: HashMap<Uuid, Uuid> = rows.map(|one| (one.owner, one.record)).collect();
        let fields = rule.fields.iter();
        let fields: Vec<_> = fields
            .filter(|field| {
                !(table.owner.is_none() && record.object.title.contains(&field.as_str()))
            })
            .filter(|field| told.insert((rule.target.clone(), (*field).clone())))
            .cloned()
            .collect();
        for (labels, values) in values_of(tx, record, table, &fields, &rows).await? {
            columns.push(labels);
            for record in &mut records {
                let value = rows
                    .get(&record.id)
                    .and_then(|row| values.get(row).cloned());
                record.values.push(value);
            }
        }
    }
    Ok(Some(Similar {
        object: record.object.names,
        new,
        columns,
        records,
    }))
}

/// The values of some fields in some rows, for those that are easy to read: texts, numbers and
/// the values of lists.
async fn values_of(
    tx: &mut TenantTx,
    record: &RecordType,
    table: &'static Table,
    fields: &[String],
    rows: &HashMap<Uuid, Uuid>,
) -> Result<Vec<(Labels, HashMap<Uuid, SimilarValue>)>> {
    let properties = store::properties(tx).await?;
    let texts = texts(tx, table, &properties).await?;
    let definition = store::for_target(tx, table.target).await?;
    let ids: Vec<Uuid> = rows.values().copied().collect();
    let data: Vec<(Uuid, Jsonb<Map<String, Value>>)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT id, to_jsonb(t) FROM {} t WHERE id = ANY ($1)",
        table.name
    )))
    .bind(&ids)
    .fetch_all(tx.conn())
    .await?;
    let masks = Masks::of(tx).await?;
    let mut data: Vec<_> = data.into_iter().map(|(id, Jsonb(row))| (id, row)).collect();
    for (_, row) in &mut data {
        masks.hide(table.name, row);
    }
    let mut all = Vec::new();
    for field in fields {
        let key = field.strip_prefix(EXTENDED);
        let mut active = definition.iter().flat_map(|one| one.active_fields());
        let property = key.and_then(|key| active.find(|one| one.key == key));
        let kind = property.map(|one| one.field_type);
        let is_told =
            texts.contains(field) || matches!(kind, Some(FieldType::Number | FieldType::List));
        let Some(column) = duplicates::column(&properties, table, field).filter(|_| is_told) else {
            continue;
        };
        let name = duplicates::names_of(tx, record, table.target, std::slice::from_ref(field));
        let Some(labels) = name.await?.pop() else {
            continue;
        };
        let words: HashMap<String, Labels> = match property.and_then(|one| one.list.as_deref()) {
            Some(list) => {
                let values = crate::listed(tx, list).await?.into_iter();
                values.map(|one| (one.key, one.labels)).collect()
            }
            None => HashMap::new(),
        };
        let told = |value: &Value| match value {
            Value::String(text) => Some(match words.get(text) {
                Some(labels) => SimilarValue::Labels(labels.clone()),
                None => SimilarValue::Text(text.clone()),
            }),
            Value::Number(number) => number.as_f64().map(SimilarValue::Number),
            _ => None,
        };
        let values = data
            .iter()
            .filter_map(|(id, row)| Some((*id, told(row.get(&column)?)?)));
        all.push((labels, values.collect()));
    }
    Ok(all)
}

/// The rules that ignore the words of a list.
pub async fn ignoring(tx: &mut TenantTx, list: &str) -> Result<Vec<crm_kernel::uses::Usage>> {
    let rules: Vec<(Uuid, Jsonb<Labels>)> = sqlx::query_as(
        "SELECT id, labels FROM schemas.duplicate_rules
         WHERE EXISTS (SELECT FROM jsonb_each(alike) a WHERE a.value ->> 'ignored' = $1)
         ORDER BY id",
    )
    .bind(list)
    .fetch_all(tx.conn())
    .await?;
    let usage = |(id, Jsonb(labels))| crm_kernel::uses::Usage {
        object: duplicates::RULE,
        id,
        labels,
    };
    Ok(rules.into_iter().map(usage).collect())
}

/// What the database needs to compare a text.
pub fn look(column: &str, alike: &Alike) -> Value {
    json!({ "column": column, "level": alike.level, "ignored": alike.ignored })
}

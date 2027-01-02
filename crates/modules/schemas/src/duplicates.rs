//! What makes two records the same one: the fields that a rule of the tenant compares,
//! together. The database guarantees it, with `schemas.compared`: here is what leads to it,
//! and what is told to people.
//!
//! An archived record keeps nobody from making a new one: it is only told. A rule that has
//! fields that are only alike never does either: see [`crate::alike`].

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use crm_kernel::culture::{Labels, Names};
use crm_kernel::duplicates::{DuplicateGroup, DuplicateRecord, Duplicates};
use crm_kernel::masks::Masks;
use crm_kernel::merging;
use crm_kernel::records::RecordType;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{Error, Reason as Common, Result, SettingsState, TenantTx, actor_name, quoted};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::AssertSqlSafe;
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::alike::{self, Alike, AlikeFields};
use crate::lists::LISTS;
use crate::model::Field;
use crate::structure::{Holder, Properties, Storage};
use crate::{Reason, Table, copying, links, own, retention, store, unseen, wholes};

/// Full name of the table.
pub const RULES: &str = "schemas.duplicate_rules";

/// Kind of a rule among the settings that rely on others.
pub const RULE: &str = "duplicate_rule";

pub const FIELDS_TOGETHER: Names = Names::new(
    "Champs identiques ensemble",
    "Fields that are the same together",
    "Campos idénticos en conjunto",
    "Felder, die zusammen gleich sind",
    "Campi identici insieme",
);
pub const LOOSE: Names = Names::new(
    "Ignorer majuscules, accents et espaces",
    "Ignore capitals, accents and spaces",
    "Ignorar mayúsculas, acentos y espacios",
    "Großschreibung, Akzente und Leerzeichen ignorieren",
    "Ignora maiuscole, accenti e spazi",
);

/// Starts the name of a property, among the fields of a rule.
pub const EXTENDED: &str = "extended.";

/// At most, among those shown.
const GROUPS: i64 = 20;
const IN_GROUP: usize = 10;

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export, rename = "DuplicateRule")]
pub struct DuplicateRule {
    pub id: Uuid,
    /// Name in the schemas of the table that has the fields.
    pub target: String,
    pub key: String,
    #[sqlx(json)]
    pub labels: Labels,
    /// `registration_number`, or `extended.size` for a property.
    pub fields: Vec<String>,
    /// Capitals, accents and spaces make no difference.
    pub loose: bool,
    /// Those of its fields that are only alike. With any, the rule refuses nothing: it tells
    /// people.
    #[serde(default)]
    #[sqlx(json)]
    pub alike: AlikeFields,
}

impl DuplicateRule {
    /// Whether it tells which records are the same one. Otherwise they are only alike.
    pub fn is_sure(&self) -> bool {
        self.alike.is_empty()
    }
}

/// Those of a table, by its name in the schemas.
pub async fn rules_of(tx: &mut TenantTx, target: &str) -> Result<Vec<DuplicateRule>> {
    Ok(sqlx::query_as(
        "SELECT id, target, key, labels, fields, loose, alike FROM schemas.duplicate_rules
         WHERE target = $1 ORDER BY key",
    )
    .bind(target)
    .fetch_all(tx.conn())
    .await?)
}

/// Those that tell which records are the same one.
pub async fn sure_rules_of(tx: &mut TenantTx, target: &str) -> Result<Vec<DuplicateRule>> {
    let mut rules = rules_of(tx, target).await?;
    rules.retain(DuplicateRule::is_sure);
    Ok(rules)
}

/// The names in the schemas of the objects that have such a rule, on them or on a table linked
/// to them.
pub async fn compared_targets(tx: &mut TenantTx) -> Result<HashSet<String>> {
    let targets: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT split_part(target, '.', 1) FROM schemas.duplicate_rules
         WHERE alike = '{}' AND target NOT LIKE 'm\\_%'
         UNION SELECT target FROM schemas.duplicate_rules WHERE alike = '{}'",
    )
    .fetch_all(tx.conn())
    .await?;
    Ok(targets.into_iter().collect())
}

/// Those of some settings.
fn rules_in(state: &SettingsState) -> Vec<DuplicateRule> {
    let rows = state.get(RULES).into_iter().flatten();
    rows.filter_map(|row| DuplicateRule::deserialize(row).ok())
        .collect()
}

/// Their modules are those of their tables. Nothing for those of the program.
pub fn in_modules(state: &SettingsState) -> HashMap<String, String> {
    let rules = rules_in(state).into_iter();
    rules
        .filter_map(|rule| {
            let module = own::module_of(&rule.target)?.to_owned();
            Some((rule.id.to_string(), module))
        })
        .collect()
}

/// What a rule looks at in the database.
#[derive(Clone, PartialEq)]
pub struct Watch {
    id: Uuid,
    /// The table that has the fields, and its object.
    table: &'static str,
    pub object: &'static str,
    /// Its column that leads to the object, for a linked table.
    owner: Option<&'static str>,
    loose: bool,
    /// Those that have to be the same.
    columns: Vec<String>,
    /// Those that only have to be alike.
    pub alike: Vec<(String, Alike)>,
}

/// A property of this table that a rule can compare.
fn property<'a>(properties: &'a Properties, table: &Table, key: &str) -> Option<&'a Field> {
    let root = properties.root(table)?;
    let mut fields = properties.fields_of(root.schema).into_iter();
    fields.find(|field| field.key == key && Storage::of(field) == Storage::Column)
}

/// The column that has this field. None for one with several values, or a group.
pub fn column(properties: &Properties, table: &Table, field: &str) -> Option<String> {
    let Some(key) = field.strip_prefix(EXTENDED) else {
        let mut own = table.columns.iter();
        return own.find(|own| own.key == field).map(|own| own.key.into());
    };
    let found = property(properties, table, key)?;
    Holder::new(table, found.schema_id).column(found)
}

impl Watch {
    /// None if the table is not there, or has lost a field.
    pub fn of(
        rule: &DuplicateRule,
        tables: &[&'static Table],
        properties: &Properties,
    ) -> Option<Self> {
        let table = tables.iter().find(|table| table.target == rule.target)?;
        let (mut columns, mut alike) = (Vec::new(), Vec::new());
        for field in &rule.fields {
            let column = column(properties, table, field)?;
            match rule.alike.get(field) {
                Some(how) => alike.push((column, how.clone())),
                None => columns.push(column),
            }
        }
        Some(Self {
            id: rule.id,
            table: table.name,
            object: table.object,
            owner: table.owner.as_ref().map(|owner| owner.key),
            loose: rule.loose,
            columns,
            alike,
        })
    }

    fn array(&self) -> String {
        let columns: Vec<_> = self.columns.iter().map(|name| quoted(name)).collect();
        format!("ARRAY[{}]::text[]", columns.join(", "))
    }

    /// What the database needs to know of a rule that looks for what is alike.
    pub fn looks(&self) -> Value {
        let alike = self.alike.iter();
        let alike: Vec<_> = alike
            .map(|(column, how)| alike::look(column, how))
            .collect();
        json!({ "loose": self.loose, "owner": self.owner, "same": self.columns, "alike": alike })
    }

    pub fn start(&self) -> String {
        if !self.alike.is_empty() {
            let looks = quoted(&self.looks().to_string());
            let Self { id, table, .. } = self;
            return format!("SELECT schemas.look_for_alike('{id}', '{table}', {looks}::jsonb);");
        }
        let Self {
            id, table, loose, ..
        } = self;
        let object = self.owner.map_or("", |_| self.object);
        format!(
            "SELECT schemas.compare_rows('{id}', '{table}', '{object}', '{}', {loose}, VARIADIC {});",
            self.owner.unwrap_or_default(),
            self.array()
        )
    }

    pub fn stop(&self) -> String {
        Self::stopped(self.id)
    }

    /// The same for a rule that is no longer there.
    pub fn stopped(id: Uuid) -> String {
        format!("SELECT schemas.stop_comparing('{id}');")
    }

    /// The rows of the records that are not archived: `id`, `owner` and `data`.
    pub fn rows(&self) -> String {
        let Self { table, object, .. } = self;
        match self.owner {
            None => format!(
                "SELECT r.id, r.id AS owner, to_jsonb(r) AS data FROM {table} r
                 WHERE r.archived_at IS NULL"
            ),
            Some(owner) => format!(
                "SELECT r.id, o.id AS owner, to_jsonb(r) AS data FROM {table} r
                 JOIN {object} o ON o.id = r.{owner} WHERE o.archived_at IS NULL"
            ),
        }
    }

    /// How many records it looks at.
    pub async fn count(&self, tx: &mut TenantTx) -> Result<i64> {
        let query = format!("SELECT count(DISTINCT owner) FROM ({}) r", self.rows());
        Ok(sqlx::query_scalar(AssertSqlSafe(query))
            .fetch_one(tx.conn())
            .await?)
    }

    /// What is told of the values of a group: the masked ones are not.
    fn told(&self, masks: &Masks, values: Vec<Value>) -> Vec<Value> {
        let mut row: Map<_, _> = self.columns.iter().cloned().zip(values).collect();
        masks.hide(self.table, &mut row);
        let columns = self.columns.iter();
        columns.filter_map(|name| row.remove(name)).collect()
    }

    /// The records that are the same one twice, whether the rule is there yet or not.
    pub async fn found(&self, tx: &mut TenantTx) -> Result<Option<Duplicates>> {
        let (columns, loose) = (self.array(), self.loose);
        let groups: Vec<(i64, Jsonb<Vec<Value>>, Vec<Uuid>)> =
            sqlx::query_as(AssertSqlSafe(format!(
                "SELECT (sum(count(*)) OVER ())::bigint,
                    (array_agg((SELECT jsonb_agg(data -> name ORDER BY rank)
                                FROM unnest({columns}) WITH ORDINALITY c (name, rank))
                               ORDER BY id))[1],
                    array_agg(owner ORDER BY id)
                 FROM (SELECT id, owner, data,
                           schemas.compared_hash(data, {loose}, {columns}) AS hash
                       FROM ({}) r) h
                 WHERE hash IS NOT NULL GROUP BY hash HAVING count(*) > 1
                 ORDER BY min(id::text) LIMIT {GROUPS}",
                self.rows()
            )))
            .fetch_all(tx.conn())
            .await?;
        let Some((count, ..)) = groups.first() else {
            return Ok(None);
        };
        let count = *count;
        let record = record_of(tx, self.object).await?;
        let masks = Masks::of(tx).await?;
        let mut all = Vec::new();
        for (_, Jsonb(values), owners) in groups {
            let mut seen = HashSet::new();
            let owners: Vec<_> = owners.into_iter().filter(|one| seen.insert(*one)).collect();
            let shown = &owners[..owners.len().min(IN_GROUP)];
            let records = records(tx, record.as_ref(), shown).await?;
            all.push(DuplicateGroup {
                values: match records.is_empty() {
                    true => Vec::new(),
                    false if masks.unseen().contains(self.table) => Vec::new(),
                    false => self.told(&masks, values),
                },
                hidden: i64::try_from(owners.len() - records.len()).unwrap_or(i64::MAX),
                records,
            });
        }
        Ok(Some(Duplicates { count, groups: all }))
    }
}

/// The type of the records in this table.
pub async fn record_of(tx: &mut TenantTx, table: &str) -> Result<Option<RecordType>> {
    let all = tx.records().await?;
    Ok(all.iter().find(|one| one.object.table == table).cloned())
}

/// Those that whoever asks sees, in the same order.
pub async fn records(
    tx: &mut TenantTx,
    record: Option<&RecordType>,
    ids: &[Uuid],
) -> Result<Vec<DuplicateRecord>> {
    let Some((record, properties)) = record.and_then(|one| Some((one, one.object.properties?)))
    else {
        return Ok(Vec::new());
    };
    let mut names = links::names(tx, record, ids).await?;
    let ids = ids.iter();
    Ok(ids
        .filter_map(|id| {
            Some(DuplicateRecord {
                target: properties.target.to_owned(),
                id: *id,
                name: names.remove(id)?,
            })
        })
        .collect())
}

/// What the rules of some settings look at. What is put aside is not looked at.
fn watches(
    tables: &'static [Table],
    state: &SettingsState,
    there: &[&SettingsState],
) -> Vec<Watch> {
    let state = &wholes::present(state);
    let tables = own::tables_in(tables, there);
    let properties = Properties::of(state);
    let rules = rules_in(state).into_iter();
    rules
        .filter_map(|rule| Watch::of(&rule, &tables, &properties))
        .collect()
}

/// The statements that stop what is no longer compared, to do first, and those that start the
/// rest, once the tables are as they will be.
pub fn changes(
    tables: &'static [Table],
    before: &SettingsState,
    after: &SettingsState,
) -> (Vec<String>, Vec<String>) {
    let (old, new) = (
        watches(tables, before, &[before]),
        watches(tables, after, &[after]),
    );
    let gone = old.iter().filter(|watch| !new.contains(watch));
    let added = new.iter().filter(|watch| !old.contains(watch));
    (
        gone.map(Watch::stop).collect(),
        added.map(Watch::start).collect(),
    )
}

/// The duplicates among the records for the rules that such a change brings.
pub async fn between(
    tx: &mut TenantTx,
    tables: &'static [Table],
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<(Uuid, Duplicates)>> {
    let old = watches(tables, before, &[before]);
    let known: HashSet<_> = own::tables_in(tables, &[before])
        .into_iter()
        .map(|table| table.name)
        .collect();
    let mut found = Vec::new();
    for watch in watches(tables, after, &[after]) {
        // A table to come has no record. Neither has a column to come any value.
        // One that only looks for what is alike refuses nothing.
        if !watch.alike.is_empty() || old.contains(&watch) || !known.contains(watch.table) {
            continue;
        }
        if let Some(duplicates) = watch.found(tx).await? {
            found.push((watch.id, duplicates));
        }
    }
    Ok(found)
}

/// Refuses a rule without its table or one of its fields.
pub fn check(tables: &'static [Table], settings: &SettingsState) -> Result<()> {
    let tables = own::tables_in(tables, &[settings]);
    let properties = Properties::of(settings);
    for rule in rules_in(settings) {
        if Watch::of(&rule, &tables, &properties).is_none() {
            return Err(Error::conflict(Reason::RuleFieldMissing {
                rule: rule.labels,
            }));
        }
        // Those of the modules of the program are always there: their keys have a dot.
        let mut ignored = rule.alike.values().filter_map(|one| one.ignored.as_deref());
        let lists = || settings.get(LISTS).into_iter().flatten();
        if ignored.any(|key| !key.contains('.') && !lists().any(|list| list["key"] == *key)) {
            return Err(Error::conflict(Reason::RuleListMissing {
                rule: rule.labels,
            }));
        }
    }
    Ok(())
}

/// The rules that compare a field of a table.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    if setting.kind != "schema.field" {
        return Ok(Vec::new());
    }
    let rules: Vec<(Uuid, Jsonb<Labels>)> = sqlx::query_as(
        "SELECT id, labels FROM schemas.duplicate_rules
         WHERE target = $1 AND 'extended.' || $2 = ANY (fields) ORDER BY id",
    )
    .bind(setting.within)
    .bind(setting.key)
    .fetch_all(tx.conn())
    .await?;
    let usage = |(id, Jsonb(labels))| Usage {
        object: RULE,
        id,
        labels,
    };
    Ok(rules.into_iter().map(usage).collect())
}

/// Refuses to archive a field that a rule compares, or that a duration is counted from, or to
/// give it several values.
pub async fn check_free(tx: &mut TenantTx, field: &Field) -> Result<()> {
    let Some(target) = store::target_of(tx, field.schema_id).await? else {
        return Ok(());
    };
    let setting = Setting {
        kind: "schema.field",
        within: &target,
        key: &field.key,
    };
    let mut used_by = relying_on(tx, &setting).await?;
    used_by.extend(retention::relying_on(tx, &setting).await?);
    if used_by.is_empty() {
        return Ok(());
    }
    Err(Error::conflict(Common::SettingUsed { used_by }))
}

/// Names of these fields of a table of this object.
pub async fn names_of(
    tx: &mut TenantTx,
    record: &RecordType,
    target: &str,
    fields: &[String],
) -> Result<Vec<Labels>> {
    let is = |properties: &Option<crm_kernel::events::Properties>| {
        properties.is_some_and(|one| one.target == target)
    };
    let mut parts = record.object.parts.iter();
    let columns = match parts.find(|part| is(&part.properties)) {
        Some(part) => part.columns,
        None => record.object.fields,
    };
    let definition = store::for_target(tx, target).await?;
    let name = |field: &String| match field.strip_prefix(EXTENDED) {
        None => {
            let mut columns = columns.iter();
            columns
                .find(|one| one.key == field)
                .map(|one| one.names.into())
        }
        Some(key) => {
            let mut fields = definition.iter().flat_map(|all| all.active_fields());
            fields
                .find(|one| one.key == key)
                .map(|one| one.labels.clone())
        }
    };
    Ok(fields.iter().filter_map(name).collect())
}

/// Refuses what was just written in a record, or in one of its rows, if another record that
/// is not archived has the same values. `object` is the full name of its table, and `target`
/// that of the table whose form was filled in, if one was. Whoever wrote the same at the same
/// time was waited for.
pub async fn refuse(tx: &mut TenantTx, object: &str, target: Option<&str>, id: Uuid) -> Result<()> {
    let twice: Option<(Jsonb<Labels>, String, Vec<String>, Uuid)> = sqlx::query_as(
        "SELECT r.labels, r.target, r.fields, o.owner
         FROM schemas.compared c
         JOIN schemas.compared o ON o.rule = c.rule AND o.hash = c.hash AND o.record <> c.record
         JOIN schemas.duplicate_rules r ON r.id = c.rule
         WHERE $1 IN (c.record, c.owner) AND c.active AND o.active
         ORDER BY r.key LIMIT 1",
    )
    .bind(id)
    .fetch_optional(tx.conn())
    .await?;
    let Some((Jsonb(rule), of, fields, other)) = twice else {
        return Ok(());
    };
    let Some(record) = record_of(tx, object).await? else {
        return Err(Error::conflict(Common::ValueTaken));
    };
    let error = Error::conflict(Reason::Duplicate {
        rule,
        fields: names_of(tx, &record, &of, &fields).await?,
        record: records(tx, Some(&record), &[other]).await?.pop(),
    });
    Err(match fields.into_iter().next() {
        Some(first) if target == Some(of.as_str()) => error.on(first),
        _ => error,
    })
}

/// What a rule of an object finds for a record that is about to be written.
pub struct Same {
    /// Of all that the rule compares: two records that have it are the same one.
    pub hash: Vec<u8>,
    /// The records that already have it, with whether each one is active.
    pub records: Vec<(Uuid, bool)>,
    /// What has it in each of these records: itself, or one of its rows for a rule of a linked
    /// table. Empty for those that stand for others.
    pub rows: Vec<Uuid>,
    /// None has it: some that were merged did, and these stand for them. They keep their own
    /// values for the fields of the rule.
    pub merged: bool,
}

/// Looks for the records of this object that are the same one as these values, by the key of
/// each field as [`DuplicateRule::fields`] tells it. `None` if the rule cannot compare them:
/// one of its fields is empty. Each value is as the records have it once it is saved.
pub async fn same_as(
    tx: &mut TenantTx,
    rule: &DuplicateRule,
    values: &Map<String, Value>,
) -> Result<Option<Same>> {
    type Found = (Option<Vec<u8>>, Option<Uuid>, Option<Uuid>, Option<bool>);
    let rows: Vec<Found> = sqlx::query_as(
        "SELECT h.hash, c.owner, c.record, c.active
         FROM (SELECT schemas.compared_hash($1, $2, $3) AS hash) h
              LEFT JOIN schemas.compared c ON c.rule = $4 AND c.hash = h.hash
         ORDER BY c.owner, c.record",
    )
    .bind(Jsonb(values))
    .bind(rule.loose)
    .bind(&rule.fields)
    .bind(rule.id)
    .fetch_all(tx.conn())
    .await?;
    let Some(hash) = rows.first().and_then(|(hash, ..)| hash.clone()) else {
        return Ok(None);
    };
    let (mut records, mut theirs, mut stand) = (Vec::new(), Vec::new(), Vec::new());
    for (_, record, row, active) in rows {
        let (Some(record), Some(row), Some(active)) = (record, row, active) else {
            continue;
        };
        let standing = match active {
            true => None,
            false => merging::standing(tx, record).await?,
        };
        match standing {
            Some(one) if !stand.contains(&one) => stand.push(one),
            Some(_) => {}
            None => {
                records.push((record, active));
                theirs.push(row);
            }
        }
    }
    let merged = !stand.is_empty() && !records.iter().any(|(_, active)| *active);
    Ok(Some(Same {
        hash,
        records: if merged { stand } else { records },
        rows: if merged { Vec::new() } else { theirs },
        merged,
    }))
}

/// An archived record with the same values as another one.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "ArchivedTwin")]
pub struct Twin {
    /// Name in the schemas of its object.
    pub target: String,
    pub id: Uuid,
    pub name: String,
    pub archived_at: DateTime<Utc>,
    /// None if nobody did it, or no longer has a name.
    pub archived_by: Option<String>,
    /// Names of the fields that are the same.
    pub fields: Vec<Labels>,
}

/// The archived records that are the same one as this, the last one first. Nothing tells
/// those that whoever asks does not see.
pub async fn twins(tx: &mut TenantTx, object: &str, id: Uuid) -> Result<Vec<Twin>> {
    let found: Vec<(Uuid, String, Vec<String>)> = sqlx::query_as(
        "SELECT o.owner, r.target, r.fields
         FROM schemas.compared c
         JOIN schemas.compared o ON o.rule = c.rule AND o.hash = c.hash AND o.owner <> c.owner
         JOIN schemas.duplicate_rules r ON r.id = c.rule
         WHERE c.owner = $1 AND NOT o.active
             AND NOT EXISTS (SELECT FROM kernel.merged m WHERE m.record_id = o.owner)
         ORDER BY o.owner, r.key",
    )
    .bind(id)
    .fetch_all(tx.conn())
    .await?;
    if found.is_empty() {
        return Ok(Vec::new());
    }
    let Some(record) = record_of(tx, object).await? else {
        return Ok(Vec::new());
    };
    // What they may not know of is no reason to tell them anything.
    let unseen = unseen::targets(tx).await?;
    let found: Vec<_> = (found.into_iter())
        .filter(|(_, target, _)| !unseen.contains(target))
        .collect();
    let ids: Vec<_> = found.iter().map(|(id, ..)| *id).collect();
    let mut twins = Vec::new();
    for one in records(tx, Some(&record), &ids).await? {
        let same = found.iter().find(|(id, ..)| *id == one.id);
        let Some((_, target, fields)) = same else {
            continue;
        };
        // Names only come from the code, or were checked: see `Object::table`.
        let archived: Option<(DateTime<Utc>, Option<String>)> =
            sqlx::query_as(AssertSqlSafe(format!(
                "SELECT archived_at, (SELECT actor FROM kernel.events
                                      WHERE entity_id = $1 AND kind = $2
                                      ORDER BY id DESC LIMIT 1)
                 FROM {object} WHERE id = $1 AND archived_at IS NOT NULL"
            )))
            .bind(one.id)
            .bind(format!("{}.archived", record.object.name))
            .fetch_optional(tx.conn())
            .await?;
        // What was made up for a copy can be the same by chance.
        let Some((archived_at, actor)) = archived else {
            continue;
        };
        let archived_by = match actor {
            Some(actor) => actor_name(tx, &actor).await?,
            None => None,
        };
        twins.push(Twin {
            fields: names_of(tx, &record, target, fields).await?,
            target: one.target,
            id: one.id,
            name: one.name,
            archived_at,
            archived_by,
        });
    }
    twins.sort_by_key(|twin| std::cmp::Reverse(twin.archived_at));
    Ok(twins)
}

/// The same for a type of record, e.g. « account ».
pub async fn twins_of(tx: &mut TenantTx, record: &str, id: Uuid) -> Result<Vec<Twin>> {
    let all = tx.records().await?;
    let table = all.iter().find(|one| one.object.name == record);
    match table.map(|one| one.object.table) {
        Some(table) => twins(tx, table, id).await,
        None => Ok(Vec::new()),
    }
}

/// What someone chose when they make a record.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct Creating {
    /// Nothing is saved if an archived record is the same one: they are asked what to do.
    #[serde(default)]
    pub ask: bool,
    /// The rows of the linked tables of this one are copied.
    pub rows_of: Option<Uuid>,
}

/// To call once a record is made, before the end of the transaction. `object` is the full name
/// of its table, and `given` those of the linked tables whose rows came with the record.
pub async fn created(
    tx: &mut TenantTx,
    object: &str,
    id: Uuid,
    creating: Creating,
    given: &[&str],
) -> Result<()> {
    if let Some(from) = creating.rows_of {
        let record = record_of(tx, object).await?.ok_or(Error::NotFound)?;
        copying::copy_rows(tx, &record, (from, id), given).await?;
    }
    if creating.ask {
        let twins = twins(tx, object, id).await?;
        if !twins.is_empty() {
            return Err(Error::conflict(Reason::ArchivedTwins { twins }));
        }
    }
    Ok(())
}

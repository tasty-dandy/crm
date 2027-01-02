//! Answers what someone types: see [`find`].
//!
//! Each word is looked for in the values, and in the names of what the other values lead to.
//! A record that has them all is found, once. What whoever asks may not see never goes in the
//! query: neither the fields, nor the types of record, nor the records.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use crm_kernel::culture::Labels;
use crm_kernel::records::RecordType;
use crm_kernel::views::Kind;
use crm_kernel::{Result, TenantTx, seen};
use crm_schemas::{Sought, Table, can_see_whole, record_names, sought};
use crm_views::Words;
use serde::Serialize;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::codes::{Codes, family, is_called};
use crate::index::{self, Way, whole};
use crate::typed::{Typed, Word, around, plain};

/// How many records are told at once.
const MOST: i64 = 10;

/// Nobody waits more than that.
const LONGEST: Duration = Duration::from_secs(10);

/// What is asked.
#[derive(Debug)]
pub struct Asked<'a> {
    pub text: &'a str,
    /// Only the records of this type, if any of them is found.
    pub object: Option<&'a str>,
    /// How many of the first ones are already there.
    pub skip: i64,
    /// How many more are asked for: ten at most.
    pub take: i64,
}

/// What was found.
#[derive(Debug, Default, Serialize, TS)]
#[ts(export)]
pub struct Found {
    /// False if the company searches no field: nothing is ever found.
    pub is_set: bool,
    /// False while what was just chosen is being read: some records may be missing.
    pub complete: bool,
    /// How many there are of each type, the most first. Those without any are left out.
    pub types: Vec<FoundType>,
    /// The type that the results are of, if it is only one.
    pub object: Option<String>,
    /// How many of them there are in all.
    #[ts(type = "number")]
    pub total: i64,
    pub results: Vec<FoundRecord>,
}

/// A type of record that has results.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FoundType {
    pub object: String,
    pub name: String,
    #[ts(type = "number")]
    pub count: i64,
}

/// A record that was found.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct FoundRecord {
    pub object: String,
    /// Name of its type.
    pub of_type: String,
    pub id: Uuid,
    pub name: String,
    /// Where the words are, for those that its name does not have.
    pub spots: Vec<Spot>,
}

/// Where a word was found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Spot {
    /// The field, after the linked table that has it if there is one.
    pub label: String,
    pub kind: SpotKind,
    pub text: String,
}

/// How a value is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SpotKind {
    Text,
    Number,
    Date,
}

/// A parameter of the query.
enum Input {
    Texts(Vec<String>),
    /// Of the people whose records are seen.
    Owners(Option<Vec<Uuid>>),
}

/// What whoever asks can find.
struct Sight {
    /// The types of record that they see.
    records: Vec<RecordType>,
    fields: Vec<Sought>,
    codes: Codes,
}

impl Sight {
    async fn of(tx: &mut TenantTx, words: &Words, fields: Vec<Sought>) -> Result<Self> {
        let records = tx.records().await?;
        let records = records.iter().filter(|one| tx.allows(one.table.read));
        let records: Vec<RecordType> = records.cloned().collect();
        let is_known = |object: &str| records.iter().any(|one| one.object.name == object);
        let mut fields: Vec<Sought> = fields
            .into_iter()
            .filter(|one| is_known(one.object) && one.is_seen(tx))
            .collect();
        let masked = fields.iter().filter(|one| one.masked.is_some());
        let masked: Vec<Uuid> = masked.filter_map(|one| one.field).collect();
        let whole = can_see_whole(tx, &masked).await?;
        fields.retain(|one| {
            let is_told = one.masked.is_none() || one.field.is_some_and(|id| whole.contains(&id));
            let leads_there = match &one.kind {
                Kind::Record(to) => is_known(to),
                _ => true,
            };
            is_told && leads_there
        });
        let kinds = fields.iter().map(|one| (one.key.as_str(), &one.kind));
        let codes = Codes::read(tx, words, kinds).await?;
        Ok(Self {
            records,
            fields,
            codes,
        })
    }

    fn record(&self, object: &str) -> Option<&RecordType> {
        self.records.iter().find(|one| one.object.name == object)
    }

    /// Keys of the fields that are found this way.
    fn keys(&self, is: impl Fn(Way) -> bool) -> Vec<String> {
        let all = self.fields.iter().filter(|one| is(Way::of(one)));
        all.map(|one| one.key.clone()).collect()
    }
}

/// The query for the records that are found, with its parameters.
struct Query<'a> {
    sight: &'a Sight,
    inputs: Vec<Input>,
    /// By type of record: what keeps the rows of `n` that whoever asks sees.
    visible: HashMap<&'static str, String>,
}

/// What is found by nothing.
const NONE: &str = "SELECT NULL::uuid WHERE false";

impl<'a> Query<'a> {
    fn new(tx: &TenantTx, sight: &'a Sight) -> Self {
        let mut query = Self {
            sight,
            inputs: Vec::new(),
            visible: HashMap::new(),
        };
        for record in &sight.records {
            let name = record.object.name;
            let owners = record
                .in_charge
                .and_then(|assignment| Some((assignment.column, tx.owners_seen(assignment.read)?)));
            let mut condition = format!("n.object = '{name}'");
            if let Some((column, owners)) = owners {
                let rank = query.input(Input::Owners(Some(owners)));
                let table = record.object.table;
                // Names only come from the code, or are in [a-z0-9_].
                condition = format!(
                    "({condition} AND n.record_id IN (SELECT t.id FROM {table} t WHERE {}))",
                    seen(table, column, "t", rank)
                );
            }
            query.visible.insert(name, condition);
        }
        query
    }

    /// Number of the parameter that has this.
    fn input(&mut self, input: Input) -> usize {
        self.inputs.push(input);
        self.inputs.len()
    }

    fn texts(&mut self, texts: Vec<String>) -> usize {
        self.input(Input::Texts(texts))
    }

    /// What keeps the rows that have this part of a word.
    fn has(&mut self, row: &str, part: &str) -> String {
        let letters: Vec<char> = part.chars().collect();
        let size = letters.len().clamp(1, 3);
        let mut all = Vec::new();
        if size > 1 {
            let pieces = letters.windows(size).map(|piece| piece.iter().collect());
            let rank = self.texts(pieces.collect());
            all.push(format!("{row}.pieces @> ${rank}"));
        }
        if letters.len() != 2 && letters.len() != 3 {
            let escaped = part
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            let rank = self.texts(vec![format!("%{escaped}%")]);
            all.push(format!("{row}.plain LIKE (${rank}::text[])[1]"));
        }
        all.join(" AND ")
    }

    /// The records with this part of a word.
    fn part(&mut self, part: &str) -> String {
        let mut all = Vec::new();
        let sight = self.sight;
        let told = sight.keys(|way| matches!(way, Way::Plain(_)));
        if !told.is_empty() {
            let fields = self.texts(told);
            let has = self.has("e", part);
            all.push(format!(
                "SELECT e.record_id FROM search.entries e
                 WHERE e.source = ANY (${fields}) AND {has}"
            ));
        }
        let mut families: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut targets: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for one in sight.fields.iter().filter(|one| Way::of(one) == Way::Code) {
            if let Kind::Record(to) = &one.kind {
                targets.entry(to).or_default().push(one.key.clone());
            } else if let Some(family) = family(&one.kind, &one.key) {
                families.entry(family).or_default().push(one.key.clone());
            }
        }
        for (family, fields) in families {
            let codes = sight.codes.with(&family, part);
            if codes.is_empty() {
                continue;
            }
            let (fields, codes) = (self.texts(fields), self.texts(codes));
            all.push(format!(
                "SELECT e.record_id FROM search.entries e
                 WHERE e.source = ANY (${fields}) AND e.code = ANY (${codes})"
            ));
        }
        for (to, fields) in targets {
            let Some(visible) = self.visible.get(to).cloned() else {
                continue;
            };
            let fields = self.texts(fields);
            let has = self.has("n", part);
            all.push(format!(
                "SELECT e.record_id FROM search.entries e
                 WHERE e.source = ANY (${fields}) AND e.code IN (
                     SELECT n.record_id::text FROM search.names n WHERE {visible} AND {has})"
            ));
        }
        match all.is_empty() {
            true => NONE.to_owned(),
            false => all.join(" UNION ALL "),
        }
    }

    /// What keeps the rows of `n` with this word, one of the ways it may be written.
    fn word(&mut self, word: &Word) -> String {
        if let [parts] = word.ways.as_slice() {
            let parts = parts.iter().map(|part| self.part(part));
            let parts = parts.map(|found| format!("n.record_id IN ({found})"));
            return parts.collect::<Vec<_>>().join(" AND ");
        }
        let ways = word.ways.iter().map(|parts| {
            let parts = parts.iter().map(|part| format!("({})", self.part(part)));
            format!("({})", parts.collect::<Vec<_>>().join(" INTERSECT "))
        });
        let ways = ways.collect::<Vec<_>>().join(" UNION ALL ");
        format!("n.record_id IN ({ways})")
    }

    /// What keeps the rows of `n` that have all that was typed. Each word is looked for on its
    /// own: when many records have it, putting them together first takes twice as long.
    fn found(&mut self, typed: &Typed) -> String {
        let words = typed.words.iter().map(|word| self.word(word));
        let words = words.collect::<Vec<_>>().join(" AND ");
        let masked = self.sight.keys(|way| matches!(way, Way::Whole(_)));
        if masked.is_empty() {
            return words;
        }
        let (fields, code) = (self.texts(masked), self.texts(vec![whole(&typed.plain)]));
        format!(
            "n.record_id IN (
                 SELECT n.record_id FROM search.names n WHERE {words}
                 UNION ALL SELECT e.record_id FROM search.entries e
                 WHERE e.source = ANY (${fields}) AND e.code = ANY (${code}))"
        )
    }
}

/// A record of the page.
#[derive(Debug, serde::Deserialize)]
struct Hit {
    object: String,
    id: Uuid,
    name: String,
}

/// The records that have all that is typed, a page at a time: those whose name begins with it
/// first, then in the order of the names.
pub async fn find(
    tx: &mut TenantTx,
    tables: &'static [Table],
    words: &Words,
    asked: Asked<'_>,
) -> Result<Found> {
    let fields = sought(tx, tables).await?;
    let mut answer = Found {
        is_set: !fields.is_empty(),
        complete: fields.is_empty() || index::is_complete(tx).await?,
        ..Found::default()
    };
    let typed = Typed::read(asked.text);
    if typed.words.is_empty() || fields.is_empty() {
        return Ok(answer);
    }
    let sight = Sight::of(tx, words, fields).await?;
    if sight.fields.is_empty() {
        return Ok(answer);
    }
    tx.limit_time(LONGEST).await?;
    // Compiling such a query takes longer than running it. How many records have several pieces
    // of a word is badly guessed: one at a time, they would take seconds. When most of them are
    // found, several processes share the work.
    sqlx::query(
        "SELECT set_config('jit', 'off', true), set_config('work_mem', '32MB', true),
             set_config('enable_nestloop', 'off', true),
             set_config('parallel_tuple_cost', '0.01', true)",
    )
    .execute(tx.conn())
    .await?;
    let mut query = Query::new(tx, &sight);
    let found = query.found(&typed);
    let visible: Vec<&str> = query.visible.values().map(String::as_str).collect();
    let visible = visible.join(" OR ");
    let start = query.texts(vec![typed.plain.clone()]);
    let only = query.texts(asked.object.map(str::to_owned).into_iter().collect());
    let (skip, take) = (asked.skip.max(0), asked.take.clamp(0, MOST));
    let sql = format!(
        "WITH hits AS MATERIALIZED (
             SELECT n.object, n.record_id, n.name, n.plain FROM search.names n
             WHERE NOT n.archived AND ({visible}) AND {found}),
         types AS (SELECT object, count(*) AS count FROM hits GROUP BY object),
         asked AS (SELECT (SELECT object FROM types WHERE object = ANY (${only})) AS object),
         total AS (SELECT COALESCE(sum(count), 0)::bigint AS count FROM types, asked
                   WHERE asked.object IS NULL OR types.object = asked.object)
         SELECT (SELECT COALESCE(jsonb_object_agg(object, count), '{{}}') FROM types),
             (SELECT object FROM asked), (SELECT count FROM total),
             (SELECT COALESCE(jsonb_agg(jsonb_build_object(
                         'object', h.object, 'id', h.record_id, 'name', h.name)
                         ORDER BY h.rank, h.plain, h.record_id), '[]')
              FROM (SELECT h.*, CASE WHEN starts_with(' ' || h.plain, ' ' || (${start}::text[])[1])
                                     THEN 0
                                     WHEN strpos(h.plain, ' ' || (${start}::text[])[1]) > 0
                                     THEN 1 ELSE 2 END AS rank
                    FROM hits h, asked WHERE asked.object IS NULL OR h.object = asked.object
                    ORDER BY rank, h.plain, h.record_id
                    LIMIT {take} OFFSET {skip}) h)"
    );
    type Row = (
        Json<HashMap<String, i64>>,
        Option<String>,
        i64,
        Json<Vec<Hit>>,
    );
    let mut asking = sqlx::query_as::<_, Row>(AssertSqlSafe(sql));
    for input in query.inputs {
        asking = match input {
            Input::Texts(texts) => asking.bind(texts),
            Input::Owners(owners) => asking.bind(owners),
        };
    }
    let (Json(types), object, total, Json(hits)) = asking.fetch_one(tx.conn()).await?;
    answer.types = (types.into_iter())
        .filter_map(|(object, count)| {
            let names = sight.record(&object)?.table.names;
            let name = names.get(words.language).to_owned();
            Some(FoundType {
                object,
                name,
                count,
            })
        })
        .collect();
    answer
        .types
        .sort_by(|a, b| (b.count, &a.name).cmp(&(a.count, &b.name)));
    answer.object = object;
    answer.total = total;
    answer.results = told(tx, &sight, words, &typed, hits).await?;
    Ok(answer)
}

/// A value of a record of the page.
#[derive(sqlx::FromRow)]
struct Entry {
    record_id: Uuid,
    source: String,
    value: Option<String>,
    plain: Option<String>,
    code: Option<String>,
}

/// Tells where the words are in each record.
async fn told(
    tx: &mut TenantTx,
    sight: &Sight,
    words: &Words,
    typed: &Typed,
    hits: Vec<Hit>,
) -> Result<Vec<FoundRecord>> {
    let ids: Vec<Uuid> = hits.iter().map(|hit| hit.id).collect();
    let entries: Vec<Entry> = sqlx::query_as(
        "SELECT record_id, source, value, plain, code FROM search.entries
         WHERE record_id = ANY ($1) AND source = ANY ($2) ORDER BY id",
    )
    .bind(ids)
    .bind(sight.keys(|_| true))
    .fetch_all(tx.conn())
    .await?;
    let fields: HashMap<&str, &Sought> = (sight.fields.iter())
        .map(|one| (one.key.as_str(), one))
        .collect();
    // What the values of the links of these records are called.
    let mut linked: BTreeMap<&str, Vec<Uuid>> = BTreeMap::new();
    for entry in &entries {
        if let Some(Kind::Record(to)) = fields.get(&*entry.source).map(|one| &one.kind)
            && let Some(id) = entry.code.as_ref().and_then(|code| code.parse().ok())
        {
            linked.entry(to).or_default().push(id);
        }
    }
    let mut names: HashMap<Uuid, String> = HashMap::new();
    for (to, ids) in linked {
        if let Some(record) = sight.record(to) {
            names.extend(record_names(tx, record, &ids).await?);
        }
    }
    let whole = whole(&typed.plain);
    let results = hits.into_iter().map(|hit| {
        let mut spots: Vec<Spot> = Vec::new();
        let missing: Vec<&Word> = typed
            .words
            .iter()
            .filter(|word| !word.is_in(&plain(&hit.name)))
            .collect();
        let own: Vec<&Entry> = entries
            .iter()
            .filter(|one| one.record_id == hit.id)
            .collect();
        let mut add = |spot: Spot| {
            if !spots.contains(&spot) {
                spots.push(spot);
            }
        };
        for word in &missing {
            let found = own.iter().find_map(|entry| {
                let field = fields.get(&*entry.source)?;
                let (kind, text) = match Way::of(field) {
                    Way::Whole(_) => return None,
                    Way::Plain(kind) => {
                        if !word.is_in(entry.plain.as_ref()?) {
                            return None;
                        }
                        let value = entry.value.as_ref()?;
                        match kind {
                            "date" => (SpotKind::Date, value.clone()),
                            "number" => (SpotKind::Number, value.clone()),
                            _ => (SpotKind::Text, around(value, &missing)),
                        }
                    }
                    Way::Code => {
                        let code = entry.code.as_ref()?;
                        let name = match &field.kind {
                            Kind::Record(_) => names.get(&code.parse().ok()?).map(String::as_str),
                            kind => sight.codes.name(&family(kind, &field.key)?, code),
                        };
                        let name = name.filter(|name| is_called(name, word))?;
                        (SpotKind::Text, name.to_owned())
                    }
                };
                Some(Spot {
                    label: label(words, field),
                    kind,
                    text,
                })
            });
            found.into_iter().for_each(&mut add);
        }
        for entry in own.iter().filter(|one| one.code.as_ref() == Some(&whole)) {
            if let (Some(field), Some(value)) = (fields.get(&*entry.source), &entry.value) {
                add(Spot {
                    label: label(words, field),
                    kind: SpotKind::Text,
                    text: value.clone(),
                });
            }
        }
        let of_type = sight.record(&hit.object);
        let of_type = of_type.map(|one| one.object.names.get(words.language));
        FoundRecord {
            of_type: of_type.unwrap_or_default().to_owned(),
            object: hit.object,
            id: hit.id,
            name: hit.name,
            spots,
        }
    });
    Ok(results.collect())
}

/// « Addresses – City », or « Email ».
fn label(words: &Words, field: &Sought) -> String {
    let own = words.text(&field.labels);
    match field.part {
        Some(part) => format!("{} – {own}", words.text(&Labels::from(part))),
        None => own,
    }
}

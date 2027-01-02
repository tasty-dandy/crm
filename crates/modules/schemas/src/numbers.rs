//! Fields that the CRM fills in by itself with a number, that nobody gives nor changes.
//!
//! A counter gives the next one, and a script of the tenant writes it: `"T-" +
//! autonum("ticket_number")`. The record gets it when it is saved for the first time: see
//! [`crm_kernel::numbers`] for how, as no script runs while a transaction is open. A unique
//! index keeps two records from having the same one, whoever writes: a number that is taken is
//! skipped. A counter never goes back, and a number that was not used is lost.
//!
//! The records that have none, because they were there before or came with a module, get theirs
//! in the background, the oldest ones first: see [`go_on`].

use std::pin::Pin;

use crm_kernel::culture::Names;
use crm_kernel::duplicates::{DuplicateGroup, DuplicateRecord, Duplicates};
use crm_kernel::events::CalledOut;
use crm_kernel::numbers::{self, MAX_TRIES, Wanted};
use crm_kernel::{Adjusted, Context, Db, Error, Permission, Result, SettingsState, TenantTx};
use crm_scripts::{AUTONUM, Failure, Records, Unread};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::calculated::{Book, Place, changeable};
use crate::duplicates::{self, EXTENDED};
use crate::model::{Field, FieldFormat, FieldType, is_key};
use crate::structure::{Properties, stays};
use crate::{Definition, Reason, Table, one, own, specializations, store, values};

/// Where each counter is.
pub const COUNTERS: &str = "schemas.counters";

pub const NUMBERED: Names = Names::new(
    "Numéro automatique",
    "Automatic number",
    "Número automático",
    "Automatische Nummer",
    "Numero automatico",
);

pub const COUNTER: Names = Names::new("Compteur", "Counter", "Contador", "Zähler", "Contatore");
pub const RULE: Names = Names::new(
    "Règle du numéro",
    "Rule of the number",
    "Regla del número",
    "Regel der Nummer",
    "Regola del numero",
);
pub const DIGITS_NAMES: Names = Names::new(
    "Nombre de chiffres",
    "Number of digits",
    "Número de cifras",
    "Anzahl der Stellen",
    "Numero di cifre",
);
pub const START: Names = Names::new(
    "Commence à",
    "Starts at",
    "Empieza en",
    "Beginnt bei",
    "Comincia da",
);
pub const NEXT: Names = Names::new(
    "Prochain numéro",
    "Next number",
    "Próximo número",
    "Nächste Nummer",
    "Prossimo numero",
);

/// Digits of a number that says nothing: longer ones are written in full.
pub const DIGITS: i32 = 5;
const MAX_DIGITS: i32 = 18;
/// Far enough from the last one that the database can count.
const MAX_START: i64 = 1_000_000_000_000_000_000;
/// Nobody reads a longer one.
const MAX_LENGTH: usize = 200;
/// Records numbered at once in the background.
const CHUNK: i64 = 50;
/// Duplicates shown, and records in each.
const GROUPS: i64 = 20;
const IN_GROUP: usize = 10;

/// What a field is numbered with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Numbering {
    /// Key of its counter, for the rules. It never changes.
    pub counter: String,
    pub digits: i32,
    /// The first number. A counter that is behind goes there at once.
    #[ts(type = "number")]
    pub start: i64,
    /// In JSLT. It gives the number of a record, from `autonum` and from what the record says.
    pub rule: String,
}

/// What is asked for one. The rest is as it was, or as usual.
#[derive(Clone, Debug, Default, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct NumberingInput {
    /// Only for a new one: made from the keys of the object and of the field by default.
    #[ts(optional = nullable)]
    pub counter: Option<String>,
    #[ts(optional = nullable)]
    pub digits: Option<i32>,
    #[ts(optional = nullable, type = "number")]
    pub start: Option<i64>,
    #[ts(optional = nullable)]
    pub rule: Option<String>,
}

/// `T-` for `Ticket`, then the counter.
pub fn usual_rule(name: &str, counter: &str) -> String {
    let first = name.chars().find(char::is_ascii_alphabetic).unwrap_or('N');
    format!(
        "\"{}-\" + {AUTONUM}(\"{counter}\")",
        first.to_ascii_uppercase()
    )
}

/// `ticket_number`, for the field `number` of `m_support:ticket`. `target`: the table.
pub fn usual_counter(target: &str, field: &str, taken: &[String]) -> String {
    let object = target.rsplit([':', '.']).next().unwrap_or(target);
    let object = match object {
        "accounts" => "account",
        "contacts" => "contact",
        other => other,
    };
    let mut key: String = format!("{object}_{field}");
    key.truncate(56);
    let mut free = key.clone();
    let mut rank = 1;
    while taken.contains(&free) {
        rank += 1;
        free = format!("{key}_{rank}");
    }
    free
}

impl Field {
    pub fn is_numbered(&self) -> bool {
        self.numbering.is_some()
    }

    /// Nobody types its value: the CRM gives it.
    pub fn is_given(&self) -> bool {
        self.is_calculated() || self.is_numbered()
    }

    /// The index that keeps two records from having the same number.
    fn number_index(&self, table: &str) -> Option<String> {
        let (module, _) = table.split_once('.')?;
        Some(format!("{module}.{INDEX}{}", self.id.simple()))
    }
}

/// How the names of these indexes start.
const INDEX: &str = "number_";

/// Every counter there is, with the field that has it.
pub async fn counters(tx: &mut TenantTx) -> Result<Vec<Field>> {
    Ok(sqlx::query_as(
        "SELECT * FROM schemas.fields WHERE numbering IS NOT NULL
         ORDER BY numbering ->> 'counter'",
    )
    .fetch_all(tx.conn())
    .await?)
}

/// What a field that is numbered cannot be besides.
pub fn check_fits(
    field_type: FieldType,
    format: Option<FieldFormat>,
    asked: &[(bool, &str)],
) -> Result<()> {
    if field_type != FieldType::Text || format != Some(FieldFormat::SingleLine) {
        return Err(Error::invalid(Reason::RuleMismatch).on("numbering"));
    }
    match asked.iter().find(|(given, _)| *given) {
        Some((_, name)) => Err(Error::invalid(Reason::NotWithNumber).on(*name)),
        None => Ok(()),
    }
}

/// What a field is to be numbered with. `target`: its table. `name`: of a record, in the
/// language of reference.
pub async fn checked(
    tx: &mut TenantTx,
    (target, name): (&str, &str),
    (field, key): (Option<Uuid>, &str),
    before: Option<&Numbering>,
    input: NumberingInput,
) -> Result<Numbering> {
    let all = counters(tx).await?;
    let others = all.iter().filter(|one| Some(one.id) != field);
    let taken: Vec<String> = others
        .filter_map(|one| Some(one.numbering.as_ref()?.counter.clone()))
        .collect();
    let counter = match (before, input.counter.filter(|key| !key.is_empty())) {
        (Some(before), None) => before.counter.clone(),
        (Some(before), Some(asked)) if asked == before.counter => asked,
        (Some(_), Some(_)) => {
            return Err(Error::invalid(Reason::CounterFixed).on("numbering.counter"));
        }
        (None, Some(asked)) if !is_key(&asked) => {
            return Err(Error::invalid(Reason::KeyFormat).on("numbering.counter"));
        }
        (None, Some(asked)) => asked,
        (None, None) => usual_counter(target, key, &taken),
    };
    if taken.contains(&counter) {
        return Err(Error::conflict(Reason::KeyTaken { key: counter }).on("numbering.counter"));
    }
    let digits = input.digits.or(before.map(|one| one.digits));
    let digits = digits.unwrap_or(DIGITS);
    check_range(digits.into(), (1, MAX_DIGITS.into()), "numbering.digits")?;
    let start = input.start.or(before.map(|one| one.start)).unwrap_or(1);
    check_range(start, (0, MAX_START), "numbering.start")?;
    let rule = input.rule.or_else(|| before.map(|one| one.rule.clone()));
    let rule = rule.unwrap_or_else(|| usual_rule(name, &counter));
    if before.is_none_or(|before| before.rule != rule) {
        let known = taken.iter().chain([&counter]);
        check_rule(&rule, &known.map(String::as_str).collect::<Vec<_>>())?;
    }
    Ok(Numbering {
        counter,
        digits,
        start,
        rule,
    })
}

fn check_range(value: i64, (min, max): (i64, i64), name: &str) -> Result<()> {
    match (min..=max).contains(&value) {
        true => Ok(()),
        false => Err(Error::invalid(crm_kernel::Reason::OutOfRange { min, max }).on(name)),
    }
}

/// Refuses a rule that is badly written, or that names a counter that is not there.
fn check_rule(rule: &str, known: &[&str]) -> Result<()> {
    if rule.trim().is_empty() {
        return Err(Error::invalid(crm_kernel::Reason::Required).on("numbering.rule"));
    }
    let reads = numbers::reads(rule)?.map_err(|failure| wrong(failure).on("numbering.rule"))?;
    let unknown = reads.counters.into_iter();
    match unknown.into_iter().find(|key| !known.contains(&&**key)) {
        Some(counter) => {
            Err(Error::invalid(Reason::CounterUnknown { counter }).on("numbering.rule"))
        }
        None => Ok(()),
    }
}

/// Why a rule gives nothing, for whoever writes it.
fn wrong(failure: Failure) -> Error {
    let (at, detail) = match failure {
        Failure::Busy | Failure::Stopped => return Error::Unavailable,
        Failure::Invalid { at, detail } => (Some(at), Some(detail)),
        Failure::Script { at, detail } => (at, Some(detail)),
        Failure::Data { detail } => (None, Some(detail)),
        other => (None, Some(other.to_string())),
    };
    Error::invalid(Reason::NumberRuleWrong {
        line: at.map(|at| at.line),
        column: at.map(|at| at.column),
        detail,
    })
}

/// Refuses to take its counter away from a field while the rule of another one counts with it.
pub async fn check_free(tx: &mut TenantTx, field: &Field) -> Result<()> {
    let Some(own) = &field.numbering else {
        return Ok(());
    };
    for other in counters(tx).await? {
        let Some(numbering) = other.numbering.as_ref().filter(|_| other.id != field.id) else {
            continue;
        };
        if let Ok(reads) = numbers::reads(&numbering.rule)?
            && reads.counters.contains(&own.counter)
        {
            return Err(Error::conflict(Reason::CounterUsed {
                of: other.labels.clone(),
            })
            .on("numbering"));
        }
    }
    Ok(())
}

/// The statements that go first, before the columns move, then those that come last.
pub fn changes(table: &Table, before: &[Field], after: &[Field]) -> (Vec<String>, Vec<String>) {
    let (mut off, mut on) = (Vec::new(), Vec::new());
    let find = |all: &[Field], id| all.iter().find(|one| one.id == id).cloned();
    for was in before.iter().filter(|field| field.is_numbered()) {
        let still = find(after, was.id).is_some_and(|now| now.is_numbered() && stays(was, &now));
        if let Some(index) = was.number_index(table.name).filter(|_| !still) {
            off.push(format!("DROP INDEX IF EXISTS {index};"));
            off.push(format!(
                "DELETE FROM schemas.kept_numbers WHERE field_id = '{}';",
                was.id
            ));
        }
    }
    for now in after {
        let Some(numbering) = &now.numbering else {
            continue;
        };
        let was = find(before, now.id).filter(|was| stays(was, now));
        if was.is_some_and(|was| was.is_numbered()) {
            continue;
        }
        let (Some(index), Some(column)) = (now.number_index(table.name), &now.column_name) else {
            continue;
        };
        let (_, index) = index.split_once('.').unwrap_or_default();
        on.push(format!(
            "CREATE UNIQUE INDEX {index} ON {} (\"{column}\");",
            table.name
        ));
        // Those that are there have the first ones, whoever comes meanwhile.
        let Numbering { counter, start, .. } = numbering;
        on.push(format!(
            "WITH there AS (SELECT count(*) AS count FROM {} WHERE \"{column}\" IS NULL),
                 kept AS (
                     INSERT INTO schemas.counters AS c (key, next)
                     SELECT '{counter}', {start} + count FROM there
                     ON CONFLICT (key) DO UPDATE
                         SET next = greatest(c.next, {start}) + excluded.next - {start}
                     RETURNING next)
             INSERT INTO schemas.kept_numbers (field_id, next, until)
             SELECT '{}', kept.next - there.count, kept.next FROM kept, there
             ON CONFLICT (field_id) DO UPDATE
                 SET next = excluded.next, until = excluded.until;",
            table.name, now.id
        ));
    }
    if !on.is_empty() {
        on.insert(0, one::checked(table.name));
    }
    (off, on)
}

/// How many records have no value there.
pub async fn without(tx: &mut TenantTx, table: &str, field: &Field) -> Result<i64> {
    let Some(column) = &field.column_name else {
        return Ok(0);
    };
    let query = format!("SELECT count(*) FROM {table} WHERE \"{column}\" IS NULL");
    Ok(sqlx::query_scalar(AssertSqlSafe(query))
        .fetch_one(tx.conn())
        .await?)
}

/// The records that have the same value there. An archived one counts as any other.
pub async fn twice(tx: &mut TenantTx, table: &Table, field: &Field) -> Result<Option<Duplicates>> {
    let Some(column) = &field.column_name else {
        return Ok(None);
    };
    let owner = table.owner.as_ref().map_or("id", |owner| owner.key);
    let groups: Vec<(i64, String, Vec<Uuid>)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT (sum(count(*)) OVER ())::bigint, \"{column}\", array_agg({owner} ORDER BY id)
         FROM {} WHERE \"{column}\" IS NOT NULL GROUP BY 2 HAVING count(*) > 1
         ORDER BY 2 LIMIT {GROUPS}",
        table.name
    )))
    .fetch_all(tx.conn())
    .await?;
    let Some((count, ..)) = groups.first() else {
        return Ok(None);
    };
    let count = *count;
    let record = duplicates::record_of(tx, table.object).await?;
    let mut all = Vec::new();
    for (_, value, mut owners) in groups {
        owners.dedup();
        let shown = &owners[..owners.len().min(IN_GROUP)];
        let records = duplicates::records(tx, record.as_ref(), shown).await?;
        all.push(DuplicateGroup {
            values: match records.is_empty() {
                true => Vec::new(),
                false => vec![Value::String(value)],
            },
            hidden: i64::try_from(owners.len() - records.len()).unwrap_or(i64::MAX),
            records,
        });
    }
    Ok(Some(Duplicates { count, groups: all }))
}

/// The fields that start to be numbered between these settings, with their table, and whether
/// they were there.
fn started(
    tables: &'static [Table],
    before: &SettingsState,
    after: &SettingsState,
) -> Vec<(&'static Table, Field, bool)> {
    let (old, new) = (Properties::of(before), Properties::of(after));
    let known = own::tables_in(tables, &[before]);
    let mut all = Vec::new();
    for table in own::tables_in(tables, &[after]) {
        // A table to come has no record.
        let is_known = known.iter().any(|one| one.name == table.name);
        let Some(root) = new.root(table).filter(|_| is_known) else {
            continue;
        };
        for now in new.fields_of(root.schema) {
            let mut was = old.fields.iter();
            let was = was.find(|was| was.id == now.id && stays(was, now));
            if now.is_numbered() && !was.is_some_and(Field::is_numbered) {
                all.push((table, now.clone(), was.is_some()));
            }
        }
    }
    all
}

/// The records that such a change numbers, by the id of the field.
pub async fn between(
    tx: &mut TenantTx,
    tables: &'static [Table],
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<(Uuid, Adjusted)>> {
    let mut found = Vec::new();
    for (table, field, is_there) in started(tables, before, after) {
        let numbered = match is_there {
            true => without(tx, table.name, &field).await?,
            false => {
                let query = format!("SELECT count(*) FROM {}", table.name);
                let count = sqlx::query_scalar(AssertSqlSafe(query));
                count.fetch_one(tx.conn()).await?
            }
        };
        if numbered > 0 {
            let adjusted = Adjusted {
                numbered,
                ..Adjusted::default()
            };
            found.push((field.id, adjusted));
        }
    }
    Ok(found)
}

/// Those that keep it from being done: see [`twice`].
pub async fn refused_by(
    tx: &mut TenantTx,
    tables: &'static [Table],
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<(Uuid, Duplicates)>> {
    let mut found = Vec::new();
    for (table, field, is_there) in started(tables, before, after) {
        if is_there && let Some(twice) = twice(tx, table, &field).await? {
            found.push((field.id, twice));
        }
    }
    Ok(found)
}

fn numbered(definition: Option<&Definition>) -> Vec<(Field, String)> {
    let named = values::named(definition).filter(|(field, _)| field.is_numbered());
    named
        .map(|(field, name)| (field.clone(), name.to_owned()))
        .collect()
}

/// Before the values of a row are written: a number that it has never changes, and one that it
/// is given is free.
pub async fn check(
    tx: &mut TenantTx,
    table: &Table,
    row: Uuid,
    definition: Option<&Definition>,
    wanted: &Map<String, Value>,
    current: &Map<String, Value>,
) -> Result<()> {
    for (field, column) in numbered(definition) {
        let (new, had) = (wanted.get(&field.key), current.get(&field.key));
        if new == had {
            continue;
        }
        let at = format!("{EXTENDED}{}", field.key);
        let Some(number) = new.and_then(Value::as_str).filter(|_| had.is_none()) else {
            return Err(Error::conflict(Reason::NumberGiven).on(at));
        };
        let owner = table.owner.as_ref().map_or("id", |owner| owner.key);
        let other: Option<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT {owner} FROM {} WHERE \"{column}\" = $1 AND id <> $2",
            table.name
        )))
        .bind(number)
        .bind(row)
        .fetch_optional(tx.conn())
        .await?;
        if let Some(other) = other {
            let record = duplicates::record_of(tx, table.object).await?;
            let found = duplicates::records(tx, record.as_ref(), &[other]).await?;
            let taken = Reason::NumberTaken {
                number: number.to_owned(),
                record: found.into_iter().next(),
            };
            return Err(Error::conflict(taken).on(at));
        }
    }
    Ok(())
}

/// Once they are: a new row gets those that it lacks.
pub async fn give(
    tx: &mut TenantTx,
    table: &Table,
    row: Uuid,
    definition: Option<&Definition>,
    wanted: &Map<String, Value>,
) -> Result<()> {
    let mut lacking = numbered(definition);
    lacking.retain(|(field, _)| !wanted.contains_key(&field.key));
    if lacking.is_empty() || !tx.gives_numbers() || !is_new(tx, table.name, row).await? {
        return Ok(());
    }
    let book = Book::read(tx).await?;
    let place = book.place(table.target).ok_or(Error::NotFound)?;
    let data = data(tx, &book, place, row, false).await?;
    for (field, column) in lacking {
        let at = format!("{EXTENDED}{}", field.key);
        let found = numbers::take(field.id, &data);
        let found = found.map_err(|error| match error.reason() {
            Some(_) => error.on(at),
            None => error,
        })?;
        let Some((number, spot)) = found else {
            continue;
        };
        if !write(tx, table.name, &column, row, &number).await? {
            return Err(numbers::taken(spot));
        }
    }
    Ok(())
}

/// Whether nothing was known of this row before what is being done.
async fn is_new(tx: &mut TenantTx, table: &str, row: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT NOT EXISTS (SELECT FROM {table}_history h JOIN kernel.tracking t
             ON t.id = h.tracking_id
             WHERE h.row_id = $1 AND t.operation_id <> kernel.current_operation())"
    )))
    .bind(row)
    .fetch_one(tx.conn())
    .await?)
}

/// Returns false if another row has it: nothing can be done in this transaction any more.
async fn write(
    tx: &mut TenantTx,
    table: &str,
    column: &str,
    row: Uuid,
    number: &str,
) -> Result<bool> {
    let written = sqlx::query(AssertSqlSafe(format!(
        "UPDATE {table} SET \"{column}\" = $2 WHERE id = $1 AND \"{column}\" IS NULL"
    )))
    .bind(row)
    .bind(number)
    .execute(tx.conn())
    .await;
    match written {
        Ok(_) => Ok(true),
        Err(error) => match error.as_database_error().and_then(|one| one.constraint()) {
            Some(index) if index.starts_with(INDEX) => Ok(false),
            _ => Err(error.into()),
        },
    }
}

/// Conditions in SQL on the records of this table: one of their numbers has the first input.
/// Those of their specializations count, for who sees them. `id`: that of the record.
pub async fn found(tx: &mut TenantTx, table: &Table, id: &str) -> Result<Vec<String>> {
    let all = counters(tx).await?;
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let mut places = vec![("id", table)];
    let own = specializations::seen(tx, table).await?.into_iter();
    places.extend(own.map(|own| (specializations::column(own), &own.table)));
    let mut found = Vec::new();
    for (owner, table) in places {
        let Some(schema) = store::id_for_target(tx, table.target).await? else {
            continue;
        };
        let there = all.iter().filter(|field| field.schema_id == schema);
        for column in there.filter_map(|field| field.column_name.as_ref()) {
            found.push(format!(
                "{id} IN (SELECT {owner} FROM {} WHERE strpos(lower(\"{column}\"), lower($1)) > 0)",
                table.name
            ));
        }
    }
    Ok(found)
}

/// What a rule knows of a record: what it says, by key, with what the record that a row belongs
/// to says, and when it is. Nothing of what is masked. `is_old`: it is made already, and the
/// date is that day.
async fn data(
    tx: &mut TenantTx,
    book: &Book,
    place: &Place,
    row: Uuid,
    is_old: bool,
) -> Result<Value> {
    let zone = "(SELECT timezone FROM kernel.settings)";
    let at = match is_old {
        true => "COALESCE((to_jsonb(r) ->> 'created_at')::timestamptz, now())",
        false => "now()",
    };
    let on = place
        .owner
        .map(|(column, owner)| (format!("r.\"{column}\""), owner));
    let (owner, join) = match &on {
        Some((column, table)) => ("to_jsonb(o)", format!("JOIN {table} o ON o.id = {column}")),
        None => ("NULL::jsonb", String::new()),
    };
    let (own, owner, year, month): (Json<Value>, Option<Json<Value>>, i32, i32) =
        sqlx::query_as(AssertSqlSafe(format!(
            "SELECT to_jsonb(r), {owner},
                 extract(year FROM {at} AT TIME ZONE {zone})::int,
                 extract(month FROM {at} AT TIME ZONE {zone})::int
             FROM {} r {join} WHERE r.id = $1",
            place.table
        )))
        .bind(row)
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)?;
    let mut all = Map::new();
    let mut tell = |place: &Place, row: &Value| {
        for one in &place.operands {
            let is_told =
                one.measured.is_none() && one.field.as_ref().is_none_or(|one| !one.masked);
            let key = one.key.strip_prefix(EXTENDED).unwrap_or(&one.key);
            if let Some(value) = row.get(&one.column).filter(|_| is_told)
                && !all.contains_key(key)
            {
                all.insert(key.to_owned(), value.clone());
            }
        }
    };
    tell(place, &own.0);
    if let (Some(Json(owner)), Some((_, table))) = (&owner, &place.owner)
        && let Some(place) = book.places.iter().find(|one| one.table == *table)
    {
        tell(place, owner);
    }
    all.entry("year").or_insert_with(|| year.into());
    all.entry("month").or_insert_with(|| month.into());
    Ok(Value::Object(all))
}

/// A field that is numbered, and the table that has it.
#[derive(sqlx::FromRow)]
struct Of {
    target: String,
    #[sqlx(flatten)]
    field: Field,
}

const OF: &str = "SELECT f.*, s.target FROM schemas.fields f
    JOIN schemas.schemas s ON s.id = f.schema_id
    WHERE f.numbering IS NOT NULL AND f.column_name IS NOT NULL AND s.target IS NOT NULL
        AND f.archived_at IS NULL";

/// Gives the next number of each counter, in a transaction of its own: whoever waits for it
/// keeps nobody waiting, and nothing gives it back.
struct Drawing<'a> {
    db: &'a Db,
    ctx: &'a Context,
    /// The counter of the field, with the field when numbers were kept for its records.
    kept: Option<(&'a str, Uuid)>,
    /// Only tells it: see [`trial`]. With how a counter that is not saved counts.
    tried: Option<Option<&'a Numbering>>,
}

impl Records for Drawing<'_> {
    fn read<'a>(
        &'a self,
        wanted: &'a crm_scripts::Wanted,
    ) -> Pin<Box<dyn Future<Output = std::result::Result<Option<String>, Unread>> + Send + 'a>>
    {
        Box::pin(async move {
            let found = self.next(&wanted.key).await.map_err(|error| {
                tracing::error!(?error, counter = wanted.key, "no number could be taken");
                Unread
            })?;
            Ok(found.map(|number| Value::String(number).to_string()))
        })
    }
}

impl Drawing<'_> {
    async fn next(&self, counter: &str) -> Result<Option<String>> {
        let mut tx = self.db.begin(self.ctx, Permission::Member).await?;
        let own = self.tried.flatten().filter(|own| own.counter == counter);
        let (digits, start) = match own {
            Some(own) => (own.digits, own.start),
            None => {
                let all = counters(&mut tx).await?;
                let mut all = all.iter().filter_map(|field| field.numbering.as_ref());
                match all.find(|one| one.counter == counter) {
                    Some(one) => (one.digits, one.start),
                    None => return Ok(None),
                }
            }
        };
        if self.tried.is_some() {
            let next = next_of(&mut tx, counter, start).await?;
            return Ok(Some(written(next, digits)));
        }
        let mut number: Option<i64> = None;
        if let Some((_, field)) = self.kept.filter(|(key, _)| *key == counter) {
            number = sqlx::query_scalar(
                "UPDATE schemas.kept_numbers SET next = next + 1
                 WHERE field_id = $1 AND next < until RETURNING next - 1",
            )
            .bind(field)
            .fetch_optional(tx.conn())
            .await?;
        }
        let number = match number {
            Some(number) => number,
            None => {
                sqlx::query_scalar(
                    "INSERT INTO schemas.counters AS c (key, next) VALUES ($1, $2 + 1)
                     ON CONFLICT (key) DO UPDATE SET next = greatest(c.next, $2) + 1
                     RETURNING next - 1",
                )
                .bind(counter)
                .bind(start)
                .fetch_one(tx.conn())
                .await?
            }
        };
        tx.commit().await?;
        Ok(Some(written(number, digits)))
    }
}

/// The one that a counter gives next, without taking it.
pub async fn next_of(tx: &mut TenantTx, counter: &str, start: i64) -> Result<i64> {
    let next: Option<i64> = sqlx::query_scalar("SELECT next FROM schemas.counters WHERE key = $1")
        .bind(counter)
        .fetch_optional(tx.conn())
        .await?;
    Ok(next.unwrap_or(start).max(start))
}

/// The same for a field that has one.
pub async fn next_for(tx: &mut TenantTx, field: &Field) -> Result<i64> {
    let numbering = field.numbering.as_ref().ok_or(Error::NotFound)?;
    next_of(tx, &numbering.counter, numbering.start).await
}

/// With zeros in front. One that has more digits has them all.
fn written(number: i64, digits: i32) -> String {
    let width = usize::try_from(digits).unwrap_or(0);
    format!("{number:0width$}")
}

/// What a rule gives, as the number of a record.
fn number_in(given: &str) -> Option<String> {
    let number = match serde_json::from_str(given).ok()? {
        Value::String(text) => text.trim().to_owned(),
        Value::Number(number) => number.to_string(),
        _ => return None,
    };
    let fits = !number.is_empty() && number.chars().count() <= MAX_LENGTH;
    (fits && !number.contains(['\n', '\r'])).then_some(number)
}

/// See [`crm_kernel::Module::number`]. The records of a field that waits for its numbers take
/// those that were kept for them: see [`go_on`].
pub async fn number(db: &Db, ctx: &Context, wanted: &mut Wanted) -> Result<Option<String>> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let found: Option<Of> = sqlx::query_as(AssertSqlSafe(format!("{OF} AND f.id = $1")))
        .bind(wanted.field)
        .fetch_optional(tx.conn())
        .await?;
    let Some(of) = found else {
        return Ok(None);
    };
    let table = Book::read(&mut tx).await?;
    let table = table.place(&of.target).ok_or(Error::NotFound)?.table;
    drop(tx);
    let drawing = Drawing {
        db,
        ctx,
        kept: None,
        tried: None,
    };
    draw(&drawing, &of.field, table, wanted).await.map(Some)
}

/// The first number that nobody has.
async fn draw(
    drawing: &Drawing<'_>,
    field: &Field,
    table: &str,
    wanted: &mut Wanted,
) -> Result<String> {
    let (db, ctx) = (drawing.db, drawing.ctx);
    let (Some(numbering), Some(column)) = (&field.numbering, &field.column_name) else {
        return Err(Error::NotFound);
    };
    let data = wanted.data.to_string();
    let mut last: Option<String> = None;
    loop {
        if wanted.tries >= MAX_TRIES {
            return Err(Error::conflict(Reason::NumbersTaken {
                count: wanted.tries,
                last: last.unwrap_or_default(),
            }));
        }
        wanted.tries += 1;
        let scripts = db.scripts();
        let given = scripts.number(ctx.tenant_id(), &numbering.rule, &data, drawing);
        let failed = |detail| {
            Error::conflict(Reason::NumberRuleFailed {
                of: field.labels.clone(),
                detail,
            })
        };
        let given = given.await.map_err(|failure| match failure {
            Failure::Busy | Failure::Stopped => Error::Unavailable,
            Failure::Invalid { detail, .. }
            | Failure::Script { detail, .. }
            | Failure::Data { detail } => failed(Some(detail)),
            other => failed(Some(other.to_string())),
        })?;
        let number = number_in(&given).ok_or_else(|| failed(None))?;
        let mut tx = db.begin(ctx, Permission::Member).await?;
        let is_taken: bool = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT EXISTS (SELECT FROM {table} WHERE \"{column}\" = $1)"
        )))
        .bind(&number)
        .fetch_one(tx.conn())
        .await?;
        if !is_taken {
            return Ok(number);
        }
        // It gives the same one again and again.
        if last.as_ref() == Some(&number) {
            wanted.tries = MAX_TRIES;
        }
        last = Some(number);
    }
}

/// Gives their number to a few of the records that lack one, the oldest ones first.
pub async fn go_on(db: &Db, ctx: &Context) -> Result<CalledOut> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let all: Vec<Of> = sqlx::query_as(AssertSqlSafe(format!("{OF} ORDER BY f.id")))
        .fetch_all(tx.conn())
        .await?;
    if all.is_empty() || crm_kernel::events::is_paused(&mut tx).await? {
        return Ok(CalledOut::Nothing);
    }
    let book = Book::read(&mut tx).await?;
    for of in &all {
        let (Some(place), Some(column)) = (book.place(&of.target), &of.field.column_name) else {
            continue;
        };
        let ids: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT r.id FROM {} r WHERE r.\"{column}\" IS NULL AND {}
             ORDER BY to_jsonb(r) ->> 'created_at', r.id LIMIT {CHUNK}",
            place.table,
            changeable(place.owner, "r")
        )))
        .fetch_all(tx.conn())
        .await?;
        if ids.is_empty() {
            let gone = sqlx::query("DELETE FROM schemas.kept_numbers WHERE field_id = $1");
            let gone = gone.bind(of.field.id).execute(tx.conn()).await?;
            if gone.rows_affected() > 0 {
                tx.commit().await?;
                return Ok(CalledOut::One);
            }
            continue;
        }
        let mut rows = Vec::new();
        for id in ids {
            rows.push((id, data(&mut tx, &book, place, id, true).await?));
        }
        drop(tx);
        return catch_up(db, ctx, of, place.table, rows).await;
    }
    Ok(CalledOut::Nothing)
}

async fn catch_up(
    db: &Db,
    ctx: &Context,
    of: &Of,
    table: &str,
    rows: Vec<(Uuid, Value)>,
) -> Result<CalledOut> {
    let (Some(numbering), Some(column)) = (&of.field.numbering, &of.field.column_name) else {
        return Ok(CalledOut::Nothing);
    };
    let drawing = Drawing {
        db,
        ctx,
        kept: Some((&numbering.counter, of.field.id)),
        tried: None,
    };
    for (id, data) in rows {
        let mut wanted = Wanted {
            field: of.field.id,
            data,
            tries: 0,
        };
        loop {
            let number = match draw(&drawing, &of.field, table, &mut wanted).await {
                Ok(number) => number,
                // Its rule is to be corrected first: nothing is lost meanwhile.
                Err(error) if error.reason().is_some() => {
                    tracing::warn!(?error, field = %of.field.id, "a record has no number yet");
                    return Ok(CalledOut::Within(LATER));
                }
                Err(error) => return Err(error),
            };
            let mut tx = db.begin(ctx, Permission::Member).await?;
            // Nobody did it: it is neither told in the journal, nor in the history of someone.
            sqlx::query("SELECT set_config('app.actor', 'migration', true)")
                .execute(tx.conn())
                .await?;
            if write(&mut tx, table, column, id, &number).await? {
                tx.commit().await?;
                break;
            }
        }
    }
    Ok(CalledOut::One)
}

/// When its rule gives nothing for a record that lacks its number.
const LATER: std::time::Duration = std::time::Duration::from_secs(60);

/// A record with its number, for whoever writes a rule.
pub struct Trial {
    pub number: std::result::Result<String, Option<String>>,
    /// The one that it would be for. None if there is none yet.
    pub record: Option<DuplicateRecord>,
}

/// What a rule would give, without taking any number. `numbering` may not be saved.
pub async fn trial(
    db: &Db,
    ctx: &Context,
    target: &str,
    numbering: &Numbering,
    record: Option<Uuid>,
) -> Result<Trial> {
    let mut tx = db.begin(ctx, crate::WRITE).await?;
    let book = Book::read(&mut tx).await?;
    let place = book.place(target).ok_or(Error::NotFound)?;
    let object = place.owner.map_or(place.table, |(_, table)| table);
    let owner = place.owner.map_or("id", |(column, _)| column);
    let rows: Vec<(Uuid, Uuid)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT id, {owner} FROM {} WHERE $1::uuid IS NULL OR {owner} = $1
         ORDER BY id DESC LIMIT 50",
        place.table
    )))
    .bind(record)
    .fetch_all(tx.conn())
    .await?;
    let owners: Vec<Uuid> = rows.iter().map(|(_, owner)| *owner).collect();
    let of = duplicates::record_of(&mut tx, object).await?;
    let record = duplicates::records(&mut tx, of.as_ref(), &owners).await?;
    let record = record.into_iter().next();
    let row = record.as_ref().and_then(|record| {
        let mut rows = rows.iter();
        rows.find(|(_, owner)| *owner == record.id)
    });
    let data = match row {
        Some((row, _)) => data(&mut tx, &book, place, *row, false).await?,
        None => Value::Object(Map::new()),
    };
    drop(tx);
    let drawing = Drawing {
        db,
        ctx,
        kept: None,
        tried: Some(Some(numbering)),
    };
    let scripts = db.scripts();
    let data = data.to_string();
    let given = scripts.number(ctx.tenant_id(), &numbering.rule, &data, &drawing);
    let number = match given.await {
        Ok(given) => number_in(&given).ok_or(None),
        Err(Failure::Busy | Failure::Stopped) => return Err(Error::Unavailable),
        Err(failure @ Failure::Invalid { .. }) => return Err(wrong(failure)),
        Err(Failure::Script { detail, .. } | Failure::Data { detail }) => Err(Some(detail)),
        Err(other) => Err(Some(other.to_string())),
    };
    Ok(Trial { number, record })
}

/// A start that is lower than before does not take the counter back.
pub async fn keep_going(tx: &mut TenantTx, before: &Field, now: &Field) -> Result<()> {
    if !(before.is_numbered() && now.is_numbered()) {
        return Ok(());
    }
    let next = next_for(tx, before).await?;
    if next > next_for(tx, now).await? {
        advance(tx, now, next).await?;
    }
    Ok(())
}

/// Has a counter go on from there. It never goes back.
pub async fn advance(tx: &mut TenantTx, field: &Field, next: i64) -> Result<()> {
    let now = next_for(tx, field).await?;
    check_range(next, (now, MAX_START), "next")?;
    let numbering = field.numbering.as_ref().ok_or(Error::NotFound)?;
    sqlx::query(
        "INSERT INTO schemas.counters AS c (key, next) VALUES ($1, $2)
         ON CONFLICT (key) DO UPDATE SET next = greatest(c.next, excluded.next)",
    )
    .bind(&numbering.counter)
    .bind(next)
    .execute(tx.conn())
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_counter_is_named_after_its_object_and_its_field() {
        for (target, counter) in [
            ("m_support:ticket", "ticket_number"),
            ("accounts", "account_number"),
            ("m_support.vehicle", "vehicle_number"),
        ] {
            assert_eq!(usual_counter(target, "number", &[]), counter);
        }
        let taken = ["account_number".to_owned(), "account_number_2".to_owned()];
        assert_eq!(
            usual_counter("accounts", "number", &taken),
            "account_number_3"
        );
    }

    #[test]
    fn a_rule_is_ready_made() {
        assert_eq!(usual_rule("Ticket", "t_n"), r#""T-" + autonum("t_n")"#);
        assert_eq!(usual_rule("Élan", "t_n"), r#""L-" + autonum("t_n")"#);
        assert_eq!(usual_rule("123", "t_n"), r#""N-" + autonum("t_n")"#);
    }

    #[test]
    fn a_number_has_as_many_digits_as_it_needs() {
        assert_eq!(written(109, 5), "00109");
        assert_eq!(written(1_234_567, 5), "1234567");
    }

    #[test]
    fn what_a_rule_gives_is_a_number_or_nothing() {
        assert_eq!(number_in(r#"" T-1 ""#).as_deref(), Some("T-1"));
        assert_eq!(number_in("12").as_deref(), Some("12"));
        for given in ["null", r#""""#, r#"" ""#, "{}", r#""a\nb""#, "true"] {
            assert_eq!(number_in(given), None, "{given}");
        }
    }
}

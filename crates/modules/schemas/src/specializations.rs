//! What only some records of an object have: a table with one row at most for each of them,
//! that a guard gives to those that meet it. Its values are saved with the record, or
//! nothing is. Those of a record that no longer meets the guard stay as they are, and
//! nobody changes them until it does again. See [`linked::Kind`].
//!
//! The rows of a linked table, such as the addresses of an account, have theirs in the same
//! way: all that is said here of a record is then about one of these rows.

use std::collections::{HashMap, HashSet};

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use crm_kernel::conditions::{self, Asked, Condition};
use crm_kernel::culture::{Labels, Language};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::records::{RecordType, SPECIALIZATIONS, Values};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, history, uses};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::linked::{self, Kind, OWNER, OwnTable, ROW};
use crate::routes::Tables;
use crate::values::whole_rows;
use crate::{Definition, Reason, Table, WRITE, approvals, links, own};

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/specializations/{object}/active", post(active))
        .route("/specializations/{object}/concerned", get(concerned))
}

/// One of those of a record, with what the record has there.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Specialization {
    /// Among all that the object has.
    pub key: String,
    pub labels: Labels,
    /// Name in the schemas of its fields.
    pub table: String,
    /// The record meets its guard: its values can change.
    pub active: bool,
    /// Whoever asks may change them.
    pub can_write: bool,
    /// Keys of the fields that it requires, and that are still empty: whoever made the record
    /// could not fill them, or they are required since.
    pub missing: Vec<String>,
    /// Id of what the record has there, to ask for one of its masked values. None if it never
    /// had anything.
    pub row: Option<Uuid>,
    pub extended: Map<String, Value>,
}

/// What has them: the records of an object, or the rows of one of its linked tables.
#[derive(Clone, Copy)]
struct Holders {
    /// What their guards are about, and the table where they are.
    name: &'static str,
    table: &'static str,
    /// The column of a row that leads to its record, for those of a linked table.
    owner: Option<&'static str>,
    /// The table of the records.
    object: &'static str,
}

impl Holders {
    async fn of(tx: &mut TenantTx, table: &Table) -> Result<Self> {
        let owner = table.owner.as_ref().map(|owner| owner.key);
        let name = match owner {
            Some(_) => table.target,
            None => record_type(tx, table.name).await?.object.name,
        };
        Ok(Self {
            name,
            table: table.name,
            owner,
            object: table.object,
        })
    }
}

/// Those of an object or of a linked table, the oldest first.
pub(crate) async fn all(tx: &mut TenantTx, table: &Table) -> Result<Vec<&'static OwnTable>> {
    let linked = linked::find_all(tx).await?;
    let mut all = match &table.owner {
        Some(_) => linked::about_rows_of(&linked, table),
        None => linked::tell(&linked, &[table], Language::En),
    };
    all.retain(|own| {
        let about_rows = own.host.is_some();
        own.kind == Kind::Specialization && about_rows == table.owner.is_some()
    });
    Ok(all)
}

/// The same without those that whoever asks may know nothing of.
pub(crate) async fn seen(tx: &mut TenantTx, table: &Table) -> Result<Vec<&'static OwnTable>> {
    let mut all = all(tx, table).await?;
    all.retain(|own| own.is_seen(tx));
    Ok(all)
}

/// Whoever asks may not change it: it takes a right of its own, or that on the record.
fn is_kept_from(tx: &TenantTx, own: &OwnTable) -> bool {
    !tx.allows(own.write)
}

/// What it takes to change something of a record of this table, named as in the schemas, or of
/// one of its rows: this permission, or one that whoever asks has and that lets change a
/// specialization only.
pub async fn edit_needs(tx: &mut TenantTx, target: &str, needs: Permission) -> Result<Permission> {
    if tx.allows(needs) {
        return Ok(needs);
    }
    let all = linked::find_all(tx).await?.into_iter();
    let theirs = all.filter(|one| {
        one.own_rights && one.host.as_deref().unwrap_or(one.object.as_str()) == target
    });
    for one in theirs {
        let Some((read, write)) = one.table().map(|table| linked::rights_of(&table)) else {
            continue;
        };
        if tx.allows_named(&read) && tx.allows_named(&write) {
            return Ok(Permission::new(linked::lasting_name(write)));
        }
    }
    Ok(needs)
}

pub(crate) fn key(own: &OwnTable) -> &'static str {
    own.part.part.field
}

/// Its column that leads to what has it.
pub(crate) const fn column(own: &OwnTable) -> &'static str {
    match own.host {
        Some(_) => ROW,
        None => OWNER,
    }
}

async fn record_type(tx: &mut TenantTx, table: &str) -> Result<RecordType> {
    let records = tx.records().await?;
    let record = records.iter().find(|one| one.object.table == table);
    record.cloned().ok_or(Error::NotFound)
}

/// The guard of one of them, for the rows called `t`. None if it no longer means anything:
/// no record meets it.
async fn guard(
    tx: &mut TenantTx,
    object: &str,
    key: &str,
    parameter: usize,
    draft: Option<&Value>,
) -> Result<Option<Condition>> {
    let asked = Asked {
        key,
        object,
        row: "t",
        parameter,
        draft,
    };
    match conditions::find(tx, asked).await {
        Ok(condition) => Ok(Some(condition)),
        Err(error @ (Error::Database(_) | Error::Internal(_))) => Err(error),
        Err(_) => Ok(None),
    }
}

/// A record whose guards are looked at.
#[derive(Clone, Copy)]
enum Subject<'a> {
    Saved(Uuid),
    /// Its row in the history.
    Past(&'a Value),
    /// As the API has it, whether it is saved or not.
    Draft(&'a Value),
}

async fn is_active(
    tx: &mut TenantTx,
    of: Holders,
    own: &OwnTable,
    subject: Subject<'_>,
) -> Result<bool> {
    let Some(key) = own.guard else {
        return Ok(true);
    };
    let draft = match subject {
        Subject::Draft(draft) => Some(draft),
        _ => None,
    };
    let Some(guard) = guard(tx, of.name, key, 1, draft).await? else {
        return Ok(false);
    };
    let (table, sql) = (of.table, &guard.sql);
    // Names only come from the code, or were checked: see `Object::table`.
    let sql = match subject {
        Subject::Saved(_) => {
            format!("SELECT EXISTS (SELECT FROM {table} t WHERE ({sql}) AND t.id = $2)")
        }
        Subject::Past(_) => format!(
            "SELECT EXISTS (SELECT FROM jsonb_populate_record(NULL::{table}, $2) t WHERE {sql})"
        ),
        Subject::Draft(_) => format!("SELECT {sql}"),
    };
    let met = sqlx::query_scalar(AssertSqlSafe(sql)).bind(guard.input);
    let met = match subject {
        Subject::Saved(id) => met.bind(id),
        Subject::Past(row) => met.bind(row),
        Subject::Draft(_) => met,
    };
    Ok(met.fetch_one(tx.conn()).await?)
}

/// Those that have it, among these.
async fn active_among(
    tx: &mut TenantTx,
    of: Holders,
    own: &OwnTable,
    ids: &[Uuid],
) -> Result<HashSet<Uuid>> {
    let Some(key) = own.guard else {
        return Ok(ids.iter().copied().collect());
    };
    let Some(guard) = guard(tx, of.name, key, 1, None).await? else {
        return Ok(HashSet::new());
    };
    let found: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT t.id FROM {} t WHERE ({}) AND t.id = ANY ($2)",
        of.table, guard.sql
    )))
    .bind(guard.input)
    .bind(ids)
    .fetch_all(tx.conn())
    .await?;
    Ok(found.into_iter().collect())
}

/// The row of a record there, if it has one.
async fn row(tx: &mut TenantTx, own: &OwnTable, id: Uuid) -> Result<Option<Uuid>> {
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT id FROM {} WHERE {} = $1",
        own.table.name,
        column(own)
    )))
    .bind(id)
    .fetch_optional(tx.conn())
    .await?)
}

fn shown(
    tx: &TenantTx,
    own: &OwnTable,
    active: bool,
    (row, extended): (Option<Uuid>, Map<String, Value>),
) -> Specialization {
    Specialization {
        can_write: tx.allows(own.write),
        missing: Vec::new(),
        key: key(own).to_owned(),
        labels: own.part.part.names.into(),
        table: own.table.target.to_owned(),
        active,
        row,
        extended,
    }
}

/// Keys of the fields that one of them requires, and that are empty. What waits for someone
/// to accept it is on its way.
async fn missing(
    tx: &mut TenantTx,
    definition: Option<&Definition>,
    one: &Specialization,
) -> Result<Vec<String>> {
    let fields = definition.into_iter().flat_map(Definition::active_fields);
    let mut empty: Vec<_> = fields
        .filter(|field| field.required && !one.extended.contains_key(&field.key))
        .collect();
    if let Some(row) = one.row
        && empty.iter().any(|field| field.needs_approval)
    {
        let awaited = approvals::awaited(tx, row).await?;
        empty.retain(|field| !awaited.contains(&field.id));
    }
    Ok(empty.into_iter().map(|field| field.key.clone()).collect())
}

/// Those of a record, even if it has nothing there.
pub async fn read(tx: &mut TenantTx, table: &Table, id: Uuid) -> Result<Vec<Specialization>> {
    let mut all = read_all(tx, table, &[id]).await?;
    Ok(all.remove(&id).unwrap_or_default())
}

/// The same for several ones, by id.
pub async fn read_all(
    tx: &mut TenantTx,
    table: &Table,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, Vec<Specialization>>> {
    let mut found: HashMap<Uuid, Vec<Specialization>> = HashMap::new();
    if ids.is_empty() {
        return Ok(found);
    }
    let all = seen(tx, table).await?;
    if all.is_empty() {
        return Ok(found);
    }
    let of = Holders::of(tx, table).await?;
    for own in all {
        let active = active_among(tx, of, own, ids).await?;
        let definition = own.table.definition(tx).await?;
        let rows: Vec<(Uuid, Uuid)> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT {0}, id FROM {1} WHERE {0} = ANY ($1)",
            column(own),
            own.table.name
        )))
        .bind(ids)
        .fetch_all(tx.conn())
        .await?;
        let rows: HashMap<Uuid, Uuid> = rows.into_iter().collect();
        let ids_there: Vec<Uuid> = rows.values().copied().collect();
        let values = own.table.read_all(tx, &ids_there, definition.as_ref());
        let mut values = values.await?;
        for id in ids {
            let row = rows.get(id).copied();
            let its = row.and_then(|row| values.remove(&row)).unwrap_or_default();
            let mut one = shown(tx, own, active.contains(id), (row, its));
            if one.active {
                one.missing = missing(tx, definition.as_ref(), &one).await?;
            }
            found.entry(*id).or_default().push(one);
        }
    }
    Ok(found)
}

/// The same as they were at a past time, among those that there are today. What a guard
/// reads outside of the record is as it is today.
pub async fn read_at(
    tx: &mut TenantTx,
    object: &Table,
    id: Uuid,
    at: DateTime<Utc>,
) -> Result<Vec<Specialization>> {
    let all = seen(tx, object).await?;
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let of = Holders::of(tx, object).await?;
    // Whole: it is only compared.
    let then = history::whole_row_at(tx, object.name, id, at).await?;
    let then = then.ok_or(Error::NotFound)?;
    let mut found = Vec::new();
    for own in all {
        let rows: Vec<(There, _)> = own.table.rows_at(tx, id, at).await?;
        let its = rows.into_iter().next();
        let its = its.map(|(there, extended)| (Some(there.id), extended));
        let active = is_active(tx, of, own, Subject::Past(&then)).await?;
        found.push(shown(tx, own, active, its.unwrap_or_default()));
    }
    Ok(found)
}

/// A row that says what only some records, or some rows, have.
#[derive(Deserialize)]
struct There {
    id: Uuid,
    /// The one that has it, when it is a row.
    row_id: Option<Uuid>,
}

/// The same for the rows that a record had in a linked table, by id.
pub async fn read_rows_at(
    tx: &mut TenantTx,
    table: &Table,
    record: Uuid,
    at: DateTime<Utc>,
) -> Result<HashMap<Uuid, Vec<Specialization>>> {
    let mut found: HashMap<Uuid, Vec<Specialization>> = HashMap::new();
    let (all, Some(owner)) = (seen(tx, table).await?, &table.owner) else {
        return Ok(found);
    };
    if all.is_empty() {
        return Ok(found);
    }
    let of = Holders::of(tx, table).await?;
    // Whole: they are only compared.
    let then = history::whole_children_at(tx, table.name, owner.key, record, at).await?;
    let then: Vec<(Uuid, Value)> = (then.into_iter())
        .filter_map(|row| Some((row["id"].as_str()?.parse().ok()?, row)))
        .collect();
    for own in all {
        let rows: Vec<(There, _)> = own.table.rows_at(tx, record, at).await?;
        let rows = rows.into_iter();
        let rows =
            rows.filter_map(|(there, values)| Some((there.row_id?, (Some(there.id), values))));
        let mut rows: HashMap<Uuid, _> = rows.collect();
        for (id, row) in &then {
            let active = is_active(tx, of, own, Subject::Past(row)).await?;
            let one = shown(tx, own, active, rows.remove(id).unwrap_or_default());
            found.entry(*id).or_default().push(one);
        }
    }
    Ok(found)
}

/// These rows of a linked table, with the ones that say what only some of them have: to call
/// before they are removed, for [`approvals::rows_removed`](crate::approvals::rows_removed).
pub(crate) async fn with_theirs(
    tx: &mut TenantTx,
    table: &Table,
    ids: &[Uuid],
) -> Result<Vec<Uuid>> {
    let mut every = ids.to_vec();
    for own in linked::find_every(tx).await? {
        let Some(name) = own
            .table()
            .filter(|_| own.host.as_deref() == Some(table.target))
        else {
            continue;
        };
        let theirs: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT id FROM {name} WHERE {ROW} = ANY ($1)"
        )))
        .bind(ids)
        .fetch_all(tx.conn())
        .await?;
        every.extend(theirs);
    }
    Ok(every)
}

/// What a record has in one of them.
async fn now(
    tx: &mut TenantTx,
    own: &OwnTable,
    id: Option<Uuid>,
) -> Result<(Option<Definition>, Option<Uuid>, Map<String, Value>)> {
    let definition = own.table.definition(tx).await?;
    let row = match id {
        Some(id) => row(tx, own, id).await?,
        None => None,
    };
    let current = match row {
        Some(row) => own.table.read(tx, row, definition.as_ref()).await?,
        None => Map::new(),
    };
    Ok((definition, row, current))
}

/// What is now in those that these values change: see [`crm_kernel::records::input_over`].
pub async fn given(
    tx: &mut TenantTx,
    object: &Table,
    id: Uuid,
    values: &Values,
) -> Result<Map<String, Value>> {
    let Some(Value::Object(changed)) = values.get(SPECIALIZATIONS) else {
        return Ok(Map::new());
    };
    let mut found = Map::new();
    for own in seen(tx, object).await? {
        if changed.contains_key(key(own)) {
            let (.., current) = now(tx, own, Some(id)).await?;
            found.insert(key(own).to_owned(), Value::Object(current));
        }
    }
    Ok(found)
}

/// The empty row of a record there.
async fn make(tx: &mut TenantTx, of: Holders, own: &OwnTable, id: Uuid) -> Result<Uuid> {
    let row = Uuid::now_v7();
    let table = own.table.name;
    let new = match of.owner {
        None => format!("INSERT INTO {table} (id, {OWNER}) VALUES ($1, $2)"),
        Some(owner) => format!(
            "INSERT INTO {table} (id, {ROW}, {OWNER})
             SELECT $1, id, \"{owner}\" FROM {} WHERE id = $2",
            of.table
        ),
    };
    sqlx::query(AssertSqlSafe(new))
        .bind(row)
        .bind(id)
        .execute(tx.conn())
        .await?;
    Ok(row)
}

/// Gives to a row that was just copied what the first one had there, by key. What it requires
/// is not asked: the first one may not have it either.
pub(crate) async fn copied(
    tx: &mut TenantTx,
    table: &Table,
    id: Uuid,
    mut values: HashMap<String, Map<String, Value>>,
) -> Result<()> {
    if values.is_empty() {
        return Ok(());
    }
    let of = Holders::of(tx, table).await?;
    for own in all(tx, table).await? {
        let Some(values) = values.remove(key(own)) else {
            continue;
        };
        if !is_active(tx, of, own, Subject::Saved(id)).await? {
            continue;
        }
        let definition = own.table.definition(tx).await?;
        let (definition, none) = (definition.as_ref(), Map::new());
        let given = own.table.sorted(tx, None, definition, values, &none);
        let given = given.await?;
        let row = make(tx, of, own, id).await?;
        own.table.save(tx, row, definition, &given, &none).await?;
    }
    Ok(())
}

struct One {
    own: &'static OwnTable,
    definition: Option<Definition>,
    row: Option<Uuid>,
    current: Map<String, Value>,
    /// None if nobody said anything of it.
    given: Option<Map<String, Value>>,
    /// Whoever asks may not change it: it stays as it is, even if it lacks something.
    kept: bool,
}

impl One {
    /// Keys of the fields that someone wants to change, each with whether it waits for
    /// someone else.
    fn changes(&self) -> impl Iterator<Item = bool> {
        let given = self.given.iter();
        given.flat_map(|given| {
            let keys = given.keys().chain(self.current.keys());
            let changed = keys.filter(|key| given.get(*key) != self.current.get(*key));
            changed.map(|key| {
                let mut fields = self.definition.iter().flat_map(Definition::active_fields);
                fields.any(|field| field.key == *key && field.needs_approval)
            })
        })
    }
}

/// What someone wants a record to have there, to save with it.
pub struct Specializations {
    /// None when there is none at all.
    of: Option<Holders>,
    all: Vec<One>,
}

/// A value that says nothing.
fn is_nothing(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.trim().is_empty(),
        Value::Array(items) => items.is_empty(),
        Value::Object(fields) => fields.values().all(is_nothing),
        _ => false,
    }
}

impl Specializations {
    /// `given`: by key, the values of each one. Those that are not there stay as they are.
    /// `id` is none for a record to come.
    pub async fn of(
        tx: &mut TenantTx,
        object: &Table,
        id: Option<Uuid>,
        given: &Map<String, Value>,
    ) -> Result<Self> {
        let known = all(tx, object).await?;
        if let Some(unknown) = given
            .keys()
            .find(|one| !known.iter().any(|own| own.is_seen(tx) && key(own) == *one))
        {
            let refused = Error::invalid(Reason::UnknownProperty);
            return Err(refused.on(format!("{SPECIALIZATIONS}.{unknown}")));
        }
        let of = match known.is_empty() {
            true => None,
            false => Some(Holders::of(tx, object).await?),
        };
        let mut all = Vec::new();
        for own in known {
            let (definition, row, current) = now(tx, own, id).await?;
            let given = match given.get(key(own)) {
                None => None,
                Some(Value::Object(values)) => {
                    let mut values = values.clone();
                    values.retain(|_, value| !is_nothing(value));
                    Some(values)
                }
                Some(_) => {
                    let refused = Error::invalid(Reason::GroupExpected);
                    return Err(refused.on(format!("{SPECIALIZATIONS}.{}", key(own))));
                }
            };
            let one = One {
                own,
                definition,
                row,
                current,
                given,
                kept: is_kept_from(tx, own),
            };
            if one.kept && one.changes().next().is_some() {
                let refused = tx.context().require(own.write);
                refused.map_err(|error| error.on(format!("{SPECIALIZATIONS}.{}", key(own))))?;
            }
            all.push(one);
        }
        Ok(Self { of, all })
    }

    /// Saving them would change something at once.
    pub fn change(&self) -> bool {
        self.all.iter().any(|one| one.changes().any(|waits| !waits))
    }

    /// Refuses whoever lacks this permission, if something changes besides the specializations
    /// that have rights of their own. `others`: something else does. `needs`: none if it was
    /// checked already.
    pub fn check(&self, tx: &TenantTx, needs: Option<Permission>, others: bool) -> Result<()> {
        let mut all = self.all.iter();
        let follows = |one: &One| one.own.part.rights.is_none() && one.changes().next().is_some();
        match needs {
            Some(needs) if others || all.any(follows) => tx.context().require(needs),
            _ => Ok(()),
        }
    }

    /// The same once someone else accepts it.
    pub fn waits(&self) -> bool {
        self.all.iter().any(|one| one.changes().any(|waits| waits))
    }

    /// Keys of those that saving them would change.
    pub fn changed(&self) -> Vec<String> {
        let changed = self.all.iter().filter(|one| one.changes().next().is_some());
        changed.map(|one| key(one.own).to_owned()).collect()
    }

    /// To call once the record itself is written, before its event.
    pub async fn save(self, tx: &mut TenantTx, id: Uuid) -> Result<()> {
        let Some(of) = self.of else {
            return Ok(());
        };
        for one in self.all.into_iter().filter(|one| !one.kept) {
            let own = one.own;
            let at = format!("{SPECIALIZATIONS}.{}", key(own));
            if !is_active(tx, of, own, Subject::Saved(id)).await? {
                if one.changes().next().is_some() {
                    return Err(inactive(tx, of, own).await?.on(at));
                }
                continue;
            }
            // What it requires is asked each time the record changes, as for the object.
            let given = one.given.as_ref().unwrap_or(&one.current);
            let definition = one.definition.as_ref();
            let given = (own.table)
                .given(tx, one.row, definition, given, &one.current)
                .await
                .map_err(|error| inside(error, &at))?;
            if *given.now() == one.current && !given.waits() {
                continue;
            }
            let row = match one.row {
                Some(row) => row,
                None => make(tx, of, own, id).await?,
            };
            let saved = own.table.save(tx, row, definition, &given, &one.current);
            saved.await.map_err(|error| inside(error, &at))?;
        }
        Ok(())
    }
}

/// Refuses to change this row, that says what only some records have, if its record no longer
/// meets the guard. That of any other table is fine.
pub(crate) async fn check_active(
    tx: &mut TenantTx,
    tables: &[&Table],
    table: &Table,
    row: Uuid,
) -> Result<()> {
    let linked = linked::find_all(tx).await?.into_iter();
    let mut linked = linked.filter(|one| one.kind == Kind::Specialization);
    let Some(one) = linked.find(|one| one.table().as_deref() == Some(table.target)) else {
        return Ok(());
    };
    let (holder, about_rows) = (one.host.as_ref().unwrap_or(&one.object), one.host.is_some());
    let mut tables = tables.iter();
    let of = tables.find(|of| of.target == holder && of.owner.is_some() == about_rows);
    let of = of.ok_or(Error::NotFound)?;
    let all = all(tx, of).await?;
    let mut all = all.iter();
    if let Some(own) = all.find(|own| own.table.target == table.target) {
        let id = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT {} FROM {} WHERE id = $1",
            column(own),
            own.table.name
        )))
        .bind(row)
        .fetch_optional(tx.conn())
        .await?;
        let id = id.ok_or(Error::NotFound)?;
        let of = Holders::of(tx, of).await?;
        return match is_active(tx, of, own, Subject::Saved(id)).await? {
            true => Ok(()),
            false => Err(inactive(tx, of, own).await?),
        };
    }
    Ok(())
}

/// An error about `extended.size` of one of them, told for the whole record.
fn inside(error: Error, at: &str) -> Error {
    let field = error.field().and_then(|field| {
        let field = field.strip_prefix(crm_kernel::records::EXTENDED)?;
        Some(format!("{at}{field}"))
    });
    match field {
        Some(field) => error.on(field),
        None => error,
    }
}

async fn inactive(tx: &mut TenantTx, of: Holders, own: &OwnTable) -> Result<Error> {
    let guard = match own.guard {
        Some(key) => guard(tx, of.name, key, 1, None).await?,
        None => None,
    };
    Ok(Error::conflict(Reason::SpecializationInactive {
        specialization: own.part.part.names.into(),
        guard: guard.map(|guard| guard.labels),
    }))
}

/// What a record has in a specialization, whole: never told as it is.
pub struct Whole {
    pub key: &'static str,
    /// Full name of the table.
    pub table: &'static str,
    pub active: bool,
    /// Whoever asks sees it, and may change it.
    pub is_open: bool,
    pub values: Map<String, Value>,
}

/// All those that an object has, even those that whoever asks may not see.
pub async fn whole(tx: &mut TenantTx, object: &Table, id: Uuid) -> Result<Vec<Whole>> {
    let known = all(tx, object).await?;
    if known.is_empty() {
        return Ok(Vec::new());
    }
    let of = Holders::of(tx, object).await?;
    let mut found = Vec::new();
    for own in known {
        let definition = own.table.definition(tx).await?;
        let values = match row(tx, own, id).await? {
            Some(row) => {
                let rows = [row];
                let rows = whole_rows(tx, own.table.name, &rows, definition.as_ref());
                rows.await?.remove(&row).unwrap_or_default()
            }
            None => Map::new(),
        };
        found.push(Whole {
            key: key(own),
            table: own.table.target,
            active: is_active(tx, of, own, Subject::Saved(id)).await?,
            is_open: own.is_seen(tx) && !is_kept_from(tx, own),
            values,
        });
    }
    Ok(found)
}

/// Keys of those that a record would have if it were this one, as the API has it.
pub async fn active_in(
    tx: &mut TenantTx,
    object: &Table,
    draft: &Value,
) -> Result<Vec<&'static str>> {
    let of = Holders::of(tx, object).await?;
    let mut active = Vec::new();
    for own in all(tx, object).await? {
        if is_active(tx, of, own, Subject::Draft(draft)).await? {
            active.push(key(own));
        }
    }
    Ok(active)
}

/// Refuses a guard that is not about this object, or the rows of this linked table. It is not deleted until the end of the
/// transaction.
pub async fn check_guard(tx: &mut TenantTx, object: &Table, key: &str) -> Result<()> {
    uses::lock(tx).await?;
    let of = Holders::of(tx, object).await?;
    let asked = Asked {
        key,
        object: of.name,
        row: "t",
        parameter: 1,
        draft: None,
    };
    let found = conditions::find(tx, asked).await;
    found.map_err(|error| error.on("guard"))?;
    Ok(())
}

/// The object or the linked table with this name in the schemas.
async fn table(tx: &mut TenantTx, known: &'static [Table], name: &str) -> Result<&'static Table> {
    let mut tables = own::tables(tx, known).await?.into_iter();
    tables
        .find(|table| table.target == name)
        .ok_or(Error::NotFound)
}

/// What a row that is being typed has under this name, for the record that it belongs to.
const RECORD: &str = "record";

/// Refuses what is typed about a record that the person does not see.
async fn check_seen(tx: &mut TenantTx, of: Holders, typed: &Map<String, Value>) -> Result<()> {
    let id = |value: &Value| -> Result<Option<Uuid>> {
        let id = value.as_str().filter(|id| !id.is_empty());
        let id = id.map(|id| id.parse().map_err(|_| Error::NotFound));
        id.transpose()
    };
    let own = id(typed.get("id").unwrap_or(&Value::Null))?;
    let mut records = HashSet::new();
    match of.owner {
        None => records.extend(own),
        Some(owner) => {
            records.extend(id(typed.get(owner).unwrap_or(&Value::Null))?);
            records.extend(id(typed
                .get(RECORD)
                .map_or(&Value::Null, |record| &record["id"]))?);
            if let Some(row) = own {
                let record: Option<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
                    "SELECT \"{owner}\" FROM {} WHERE id = $1",
                    of.table
                )))
                .bind(row)
                .fetch_optional(tx.conn())
                .await?;
                records.insert(record.ok_or(Error::NotFound)?);
            }
        }
    }
    if records.is_empty() {
        return Ok(());
    }
    let record = record_type(tx, of.object).await?;
    let records: Vec<Uuid> = records.into_iter().collect();
    match links::names(tx, &record, &records).await?.len() == records.len() {
        true => Ok(()),
        false => Err(Error::NotFound),
    }
}

/// A record as someone is typing it.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "SpecializationsAsked")]
struct Typed {
    /// As the API has it, with its id if it is saved already. A row of a linked table also
    /// has the id of its record, or the record itself as `record` while it is being typed.
    #[ts(type = "Record<string, unknown>")]
    record: Map<String, Value>,
}

/// Keys of those that the record would have. Nothing is saved.
async fn active(
    State(db): State<Db>,
    Extension(known): Tables,
    ctx: Context,
    Path(name): Path<String>,
    Json(Typed { record: typed }): Json<Typed>,
) -> Result<Json<Vec<&'static str>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let table = table(&mut tx, known, &name).await?;
    ctx.require(table.read)?;
    let of = Holders::of(&mut tx, table).await?;
    let draft = Value::Object(typed);
    if let Value::Object(typed) = &draft {
        check_seen(&mut tx, of, typed).await?;
    }
    let mut active = Vec::new();
    for own in seen(&mut tx, table).await? {
        if is_active(&mut tx, of, own, Subject::Draft(&draft)).await? {
            active.push(key(own));
        }
    }
    Ok(Json(active))
}

#[derive(Deserialize)]
struct Change {
    /// The one that is there, if it is.
    key: Option<String>,
    /// The guard that it would have. None for none.
    guard: Option<String>,
}

/// How many records have a specialization, among those not archived.
#[derive(Serialize, TS)]
#[ts(export, rename = "SpecializationConcerned")]
struct Concerned {
    total: i64,
    /// With the guard that is asked about.
    concerned: i64,
    /// Those that have it now, and would no longer.
    leaving: i64,
    /// Those that have values there, archived or not.
    filled: i64,
}

async fn concerned(
    State(db): State<Db>,
    Extension(known): Tables,
    ctx: Context,
    Path(name): Path<String>,
    Query(change): Query<Change>,
) -> Result<Json<Concerned>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let object = table(&mut tx, known, &name).await?;
    let of = Holders::of(&mut tx, object).await?;
    let own = match &change.key {
        Some(wanted) => {
            let mut all = all(&mut tx, object).await?.into_iter();
            Some(all.find(|own| key(own) == wanted).ok_or(Error::NotFound)?)
        }
        None => None,
    };
    let none = || Condition {
        labels: Labels::default(),
        sql: "true".to_owned(),
        input: sqlx::types::Json(Value::Null),
        is_about_person: false,
        reads: Vec::new(),
        properties: Vec::new(),
    };
    let mut met = Vec::new();
    for (i, key) in [change.guard.as_deref(), own.and_then(|own| own.guard)]
        .into_iter()
        .enumerate()
    {
        met.push(match key {
            None => none(),
            Some(key) => {
                let found = guard(&mut tx, of.name, key, i + 1, None).await?;
                found.unwrap_or_else(|| Condition {
                    sql: "false".to_owned(),
                    ..none()
                })
            }
        });
    }
    let (after, now) = (&met[0], &met[1]);
    let leaving = match own {
        Some(_) => format!("({}) AND NOT ({})", now.sql, after.sql),
        None => "false".to_owned(),
    };
    let open = match of.owner {
        None => "t.archived_at IS NULL".to_owned(),
        Some(owner) => format!(
            "EXISTS (SELECT FROM {} o WHERE o.id = t.\"{owner}\" AND o.archived_at IS NULL)",
            of.object
        ),
    };
    let (total, concerned, leaving) = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT count(*), count(*) FILTER (WHERE {}), count(*) FILTER (WHERE {leaving})
         FROM {} t WHERE {open} AND ($1::jsonb, $2::jsonb) IS DISTINCT FROM NULL",
        after.sql, of.table
    )))
    .bind(&after.input)
    .bind(&now.input)
    .fetch_one(tx.conn())
    .await?;
    let filled = match own {
        Some(own) => {
            sqlx::query_scalar(AssertSqlSafe(format!(
                "SELECT count(*) FROM {}",
                own.table.name
            )))
            .fetch_one(tx.conn())
            .await?
        }
        None => 0,
    };
    Ok(Json(Concerned {
        total,
        concerned,
        leaving,
        filled,
    }))
}

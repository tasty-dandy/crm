//! What only some records of an object have: a table with one row at most for each of them,
//! that a guard gives to those that meet it. Its values are saved with the record, or
//! nothing is. Those of a record that no longer meets the guard stay as they are, and
//! nobody changes them until it does again. See [`linked::Kind`].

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

use crate::linked::{self, Kind, OWNER, OwnTable};
use crate::routes::Tables;
use crate::{Definition, Reason, Table, WRITE, links, own};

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
    pub extended: Map<String, Value>,
}

/// Those of an object, the oldest first.
async fn all(tx: &mut TenantTx, object: &Table) -> Result<Vec<&'static OwnTable>> {
    let linked = linked::find_all(tx).await?;
    let mut all = linked::tell(&linked, &[object], Language::En);
    all.retain(|own| own.kind == Kind::Specialization);
    Ok(all)
}

fn key(own: &OwnTable) -> &'static str {
    own.part.part.field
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
    record: &RecordType,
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
    let Some(guard) = guard(tx, record.object.name, key, 1, draft).await? else {
        return Ok(false);
    };
    let (table, sql) = (record.object.table, &guard.sql);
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

/// The row of a record there, if it has one.
async fn row(tx: &mut TenantTx, own: &OwnTable, id: Uuid) -> Result<Option<Uuid>> {
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT id FROM {} WHERE {OWNER} = $1",
        own.table.name
    )))
    .bind(id)
    .fetch_optional(tx.conn())
    .await?)
}

fn shown(own: &OwnTable, active: bool, extended: Map<String, Value>) -> Specialization {
    Specialization {
        key: key(own).to_owned(),
        labels: own.part.part.names.into(),
        table: own.table.target.to_owned(),
        active,
        extended,
    }
}

/// Those of a record, even if it has nothing there.
pub async fn read(tx: &mut TenantTx, object: &Table, id: Uuid) -> Result<Vec<Specialization>> {
    let all = all(tx, object).await?;
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let record = record_type(tx, object.name).await?;
    let mut found = Vec::new();
    for own in all {
        let (_, _, extended) = now(tx, own, Some(id)).await?;
        let active = is_active(tx, &record, own, Subject::Saved(id)).await?;
        found.push(shown(own, active, extended));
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
    let all = all(tx, object).await?;
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let record = record_type(tx, object.name).await?;
    // Whole: it is only compared.
    let then = history::whole_row_at(tx, object.name, id, at).await?;
    let then = then.ok_or(Error::NotFound)?;
    let mut found = Vec::new();
    for own in all {
        let rows: Vec<(Value, Map<String, Value>)> = own.table.rows_at(tx, id, at).await?;
        let extended = rows.into_iter().next().map(|(_, extended)| extended);
        let active = is_active(tx, &record, own, Subject::Past(&then)).await?;
        found.push(shown(own, active, extended.unwrap_or_default()));
    }
    Ok(found)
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
    for own in all(tx, object).await? {
        if changed.contains_key(key(own)) {
            let (.., current) = now(tx, own, Some(id)).await?;
            found.insert(key(own).to_owned(), Value::Object(current));
        }
    }
    Ok(found)
}

struct One {
    own: &'static OwnTable,
    definition: Option<Definition>,
    row: Option<Uuid>,
    current: Map<String, Value>,
    /// None if nobody said anything of it.
    given: Option<Map<String, Value>>,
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
    object: &'static str,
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
            .find(|one| !known.iter().any(|own| key(own) == *one))
        {
            let refused = Error::invalid(Reason::UnknownProperty);
            return Err(refused.on(format!("{SPECIALIZATIONS}.{unknown}")));
        }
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
            all.push(One {
                own,
                definition,
                row,
                current,
                given,
            });
        }
        Ok(Self {
            object: object.name,
            all,
        })
    }

    /// Saving them would change something at once.
    pub fn change(&self) -> bool {
        self.all.iter().any(|one| one.changes().any(|waits| !waits))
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
        if self.all.is_empty() {
            return Ok(());
        }
        let record = record_type(tx, self.object).await?;
        for one in self.all {
            let own = one.own;
            let at = format!("{SPECIALIZATIONS}.{}", key(own));
            if !is_active(tx, &record, own, Subject::Saved(id)).await? {
                if one.changes().next().is_some() {
                    return Err(inactive(tx, &record, own).await?.on(at));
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
                None => {
                    let row = Uuid::now_v7();
                    sqlx::query(AssertSqlSafe(format!(
                        "INSERT INTO {} (id, {OWNER}) VALUES ($1, $2)",
                        own.table.name
                    )))
                    .bind(row)
                    .bind(id)
                    .execute(tx.conn())
                    .await?;
                    row
                }
            };
            let saved = own.table.save(tx, row, definition, &given, &one.current);
            saved.await.map_err(|error| inside(error, &at))?;
        }
        Ok(())
    }
}

/// Refuses to change what a record has in one of them, if it no longer meets its guard. Any
/// other table is fine.
pub(crate) async fn check_active(
    tx: &mut TenantTx,
    object: &Table,
    table: &Table,
    id: Uuid,
) -> Result<()> {
    let all = all(tx, object).await?;
    let Some(own) = all.iter().find(|own| own.table.target == table.target) else {
        return Ok(());
    };
    let record = record_type(tx, object.name).await?;
    match is_active(tx, &record, own, Subject::Saved(id)).await? {
        true => Ok(()),
        false => Err(inactive(tx, &record, own).await?),
    }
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

async fn inactive(tx: &mut TenantTx, record: &RecordType, own: &OwnTable) -> Result<Error> {
    let guard = match own.guard {
        Some(key) => guard(tx, record.object.name, key, 1, None).await?,
        None => None,
    };
    Ok(Error::conflict(Reason::SpecializationInactive {
        specialization: own.part.part.names.into(),
        guard: guard.map(|guard| guard.labels),
    }))
}

/// Refuses a guard that is not about this object. It is not deleted until the end of the
/// transaction.
pub async fn check_guard(tx: &mut TenantTx, object: &Table, key: &str) -> Result<()> {
    uses::lock(tx).await?;
    let record = record_type(tx, object.name).await?;
    let asked = Asked {
        key,
        object: record.object.name,
        row: "t",
        parameter: 1,
        draft: None,
    };
    let found = conditions::find(tx, asked).await;
    found.map_err(|error| error.on("guard"))?;
    Ok(())
}

/// The object with this name in the schemas.
async fn object(tx: &mut TenantTx, known: &'static [Table], name: &str) -> Result<&'static Table> {
    let tables = own::tables(tx, known).await?;
    let mut objects = tables.into_iter().filter(|table| table.owner.is_none());
    objects
        .find(|table| table.target == name)
        .ok_or(Error::NotFound)
}

/// A record as someone is typing it.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "SpecializationsAsked")]
struct Typed {
    /// As the API has it, with its id if it is saved already.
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
    let object = object(&mut tx, known, &name).await?;
    let record = record_type(&mut tx, object.name).await?;
    ctx.require(record.table.read)?;
    if let Some(id) = typed.get("id").and_then(Value::as_str) {
        let id = id.parse().map_err(|_| Error::NotFound)?;
        if links::names(&mut tx, &record, &[id]).await?.is_empty() {
            return Err(Error::NotFound);
        }
    }
    let draft = Value::Object(typed);
    let mut active = Vec::new();
    for own in all(&mut tx, object).await? {
        if is_active(&mut tx, &record, own, Subject::Draft(&draft)).await? {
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
    let object = object(&mut tx, known, &name).await?;
    let record = record_type(&mut tx, object.name).await?;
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
    };
    let mut met = Vec::new();
    for (i, key) in [change.guard.as_deref(), own.and_then(|own| own.guard)]
        .into_iter()
        .enumerate()
    {
        met.push(match key {
            None => none(),
            Some(key) => {
                let found = guard(&mut tx, record.object.name, key, i + 1, None).await?;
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
    let (total, concerned, leaving) = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT count(*), count(*) FILTER (WHERE {}), count(*) FILTER (WHERE {leaving})
         FROM {} t WHERE archived_at IS NULL AND ($1::jsonb, $2::jsonb) IS DISTINCT FROM NULL",
        after.sql, record.object.table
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

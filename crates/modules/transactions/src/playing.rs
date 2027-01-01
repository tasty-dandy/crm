//! Plays a transaction on a message, all or nothing.
//!
//! No script runs inside a transaction of the database: it would keep what others wait
//! for. So it goes in two times:
//!
//! - [`plan`] has each script run in turn, and looks for what its key finds. The ids of the
//!   new records are chosen there: the next scripts can already read them.
//! - [`write`] does it all in a single transaction, after checking that each key still
//!   finds the same. If not, because someone made the record meanwhile, the plan is made
//!   again. Two that write in the same table do it one after the other.
//!
//! [`play`] gives the transaction back before it is saved: whoever asks saves it, or lets
//! it go to only see what it does.

use std::collections::BTreeSet;

use crm_kernel::events::{BoxFuture, IncomingError, Processing, Received, StepFailure};
use crm_kernel::records::{EXTENDED, Values};
use crm_kernel::{Db, Error, Reason as Common, Result, TenantTx};
use crm_linked::Place;
use crm_schemas::{Definition, Own, Reason as Schemas, Table};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::model::{Action, EVENT, Given, ID, Step, name_of, told};
use crate::store::{self, NAME};

/// The member in charge, that every record of an object has beside its name.
const IN_CHARGE: &str = "assigned_user_id";

/// How many times a plan is made again in a row, when what it found moves.
const TRIES: usize = 5;

/// Opens the transactions of the database that a play needs, one after the other.
pub trait Opens: Sync {
    fn open(&self) -> BoxFuture<'_, Result<TenantTx>>;
}

/// As the service that sent the message.
struct Coming<'a> {
    db: &'a Db,
    message: &'a Received,
}

impl Opens for Coming<'_> {
    fn open(&self) -> BoxFuture<'_, Result<TenantTx>> {
        Box::pin(self.message.begin(self.db))
    }
}

/// Why nothing was written.
#[derive(Debug)]
pub enum Stop {
    /// Trying again changes nothing.
    Failed(IncomingError),
    /// The CRM could not do it now.
    Later,
}

/// What a step does, decided before anything is written.
#[derive(Debug)]
pub struct Planned {
    pub step: Step,
    /// The record that has its rows, for a linked table.
    pub parent: Option<Uuid>,
    /// The script gave a list.
    listed: bool,
    pub rows: Vec<Row>,
}

#[derive(Debug)]
pub struct Row {
    pub id: Uuid,
    /// It is added. It was there otherwise.
    pub is_new: bool,
    /// What the script gave, by the key of the field.
    pub values: Map<String, Value>,
    key: Key,
}

/// The value of each field of a key, as the records have it.
type Key = Vec<(String, String)>;

/// Why a row, or a whole step, goes no further.
enum Halt {
    Failed(StepFailure),
    /// What was found is no longer the same.
    Moved,
    Later,
}

impl From<StepFailure> for Halt {
    fn from(failure: StepFailure) -> Self {
        Self::Failed(failure)
    }
}

impl From<Error> for Halt {
    fn from(error: Error) -> Self {
        let code = match &error {
            Error::NotFound => return Self::Moved,
            Error::Database(sqlx::Error::Database(error)) => error.code(),
            _ => None,
        };
        // A value that no column can have, or that a constraint refuses.
        if code.is_some_and(|code| code.starts_with("22") || code.starts_with("23")) {
            return Self::Failed(StepFailure::Unsaved);
        }
        let Some(refusal) = error.reason() else {
            tracing::error!(?error, "a transaction is put off");
            return Self::Later;
        };
        match refusal.get("reason").and_then(Value::as_str) {
            Some("record_changed") => Self::Moved,
            Some("records_locked" | "records_paused" | "settings_locked") => Self::Later,
            _ => {
                let field = error.field().map(|field| {
                    let own = field.strip_prefix(EXTENDED);
                    own.and_then(|field| field.strip_prefix('.'))
                        .unwrap_or(field)
                        .to_owned()
                });
                let refusal = refusal.clone();
                Self::Failed(StepFailure::Refused { field, refusal })
            }
        }
    }
}

impl From<sqlx::Error> for Halt {
    fn from(error: sqlx::Error) -> Self {
        Error::from(error).into()
    }
}

/// With the step and the row, both from 1.
struct Halted {
    step: usize,
    row: Option<usize>,
    why: Halt,
}

/// What a step writes in.
enum Target {
    Own(&'static Own),
    Linked(Place),
}

impl Target {
    async fn find(tx: &mut TenantTx, tables: &'static [Table], step: &Step) -> Result<Self> {
        let own = crm_schemas::own_objects(tx).await?;
        match own.into_iter().find(|own| own.table.target == step.table) {
            Some(own) => Ok(Self::Own(own)),
            None => Ok(Self::Linked(
                crm_linked::find(tx, tables, &step.table).await?,
            )),
        }
    }

    fn table(&self) -> &'static Table {
        match self {
            Self::Own(own) => &own.table,
            Self::Linked(place) => place.table,
        }
    }
}

/// What the message asked for, done and saved.
pub async fn receive(db: &Db, tables: &'static [Table], message: &Received) -> Result<Processing> {
    let mut tx = message.begin(db).await?;
    let Received {
        service,
        version,
        method,
        ..
    } = message;
    let Some(transaction) = store::of_method(&mut tx, *service, version, method).await? else {
        return Ok(Processing::Nothing);
    };
    drop(tx);
    let coming = Coming { db, message };
    let content = message.content.as_deref();
    let played = play(
        db,
        message.tenant,
        &coming,
        tables,
        &transaction.steps,
        content,
    );
    let mut tx = match played.await {
        Ok((tx, _)) => tx,
        Err(Stop::Failed(error)) => return Ok(Processing::Failed(error)),
        Err(Stop::Later) => return Ok(Processing::Later),
    };
    // Its steps may have changed meanwhile.
    if !store::is_same(&mut tx, &transaction).await? {
        return Ok(Processing::Later);
    }
    message.done(&mut tx).await?;
    tx.commit().await?;
    Ok(Processing::Done)
}

/// Does these steps on a message, in a transaction that whoever asks saves or not. Without
/// `content`, the message is too big once written out.
pub async fn play(
    db: &Db,
    tenant: Uuid,
    opens: &dyn Opens,
    tables: &'static [Table],
    steps: &[Step],
    content: Option<&str>,
) -> std::result::Result<(TenantTx, Vec<Planned>), Stop> {
    for _ in 0..TRIES {
        let done = async {
            let planned = plan(db, tenant, opens, tables, steps, content).await?;
            let opened = opens.open().await;
            let mut tx = opened.map_err(|error| at(0, None, error))?;
            write(&mut tx, tables, &planned).await?;
            Ok((tx, planned))
        };
        let Halted { step, row, why } = match done.await {
            Ok(done) => return Ok(done),
            Err(halted) => halted,
        };
        match why {
            Halt::Moved => {}
            Halt::Later => return Err(Stop::Later),
            Halt::Failed(failure) => {
                // `step` is from 1.
                let its = steps.get(step - 1).or(steps.first());
                let table = its.map(|step| step.table.clone()).unwrap_or_default();
                let error = IncomingError::Step {
                    step,
                    table,
                    row,
                    failure: Box::new(failure),
                };
                return Err(Stop::Failed(error));
            }
        }
    }
    tracing::warn!(%tenant, "what a transaction finds never stays the same");
    Err(Stop::Later)
}

/// `step` and `row` are from 0.
fn at(step: usize, row: Option<usize>, why: impl Into<Halt>) -> Halted {
    Halted {
        step: step + 1,
        row: row.map(|row| row + 1),
        why: why.into(),
    }
}

/// A record that the steps before made or found, as it will be.
struct Touched {
    table: &'static str,
    parent: Option<Uuid>,
    id: Uuid,
    step: usize,
    values: Map<String, Value>,
}

async fn plan(
    db: &Db,
    tenant: Uuid,
    opens: &dyn Opens,
    tables: &'static [Table],
    steps: &[Step],
    content: Option<&str>,
) -> std::result::Result<Vec<Planned>, Halted> {
    let content = content.ok_or_else(|| at(0, None, StepFailure::TooHeavy))?;
    // As texts: the numbers of the message stay as they were written.
    let mut input = format!("{{\"{EVENT}\":{content}");
    let mut planned: Vec<Planned> = Vec::new();
    let mut touched: Vec<Touched> = Vec::new();
    for (rank, step) in steps.iter().enumerate() {
        let data = format!("{input}}}");
        let given = match db.scripts().run(tenant, &step.script, &data).await {
            Ok(result) => Given::read(&result).map_err(|failure| at(rank, None, failure))?,
            Err(failure) => {
                let why = told(&failure).map_or(Halt::Later, Halt::Failed);
                return Err(at(rank, None, why));
            }
        };
        let opened = opens.open().await;
        let mut tx = opened.map_err(|error| at(rank, None, error))?;
        let target = Target::find(&mut tx, tables, step).await;
        let target = target.map_err(|error| at(rank, None, error))?;
        let parent = match &target {
            Target::Linked(place) if !given.rows.is_empty() => {
                let object = place.table.object;
                Some(parent_of(&planned, object).map_err(|failure| at(rank, None, failure))?)
            }
            _ => None,
        };
        let definition = target.table().definition(&mut tx).await;
        let definition = definition.map_err(|error| at(rank, None, error))?;
        let mut finder = Finder {
            tx,
            target,
            definition,
            step,
            rank,
            parent,
        };
        let mut rows = Vec::new();
        for (row, values) in given.rows.into_iter().enumerate() {
            let found = finder.find(values, &mut touched).await;
            let row = given.listed.then_some(row);
            rows.push(found.map_err(|why| at(rank, row, why))?);
        }
        let one = Planned {
            step: step.clone(),
            parent: parent.map(|(id, _)| id),
            listed: given.listed,
            rows,
        };
        input.push_str(&format!(",\"{}\":{}", name_of(rank), one.told()));
        planned.push(one);
    }
    Ok(planned)
}

/// The record of the last step before on this object, and whether that step adds it.
fn parent_of(planned: &[Planned], object: &str) -> std::result::Result<(Uuid, bool), StepFailure> {
    let mut before = planned.iter().rev();
    let step = before.find(|one| one.step.table == object);
    match step.map_or(&[][..], |step| &step.rows) {
        [] => Err(StepFailure::NoParent),
        [row] => Ok((row.id, row.is_new)),
        _ => Err(StepFailure::SeveralParents),
    }
}

impl Planned {
    /// What the next scripts read of it: what its own gave, with the id of each record.
    fn told(&self) -> Value {
        let rows = self.rows.iter().map(|row| {
            let mut values = row.values.clone();
            values.insert(ID.to_owned(), row.id.to_string().into());
            Value::Object(values)
        });
        match self.listed {
            true => rows.collect(),
            false => rows.into_iter().next().unwrap_or(Value::Null),
        }
    }
}

/// Tells which record each row of a step is.
struct Finder<'a> {
    tx: TenantTx,
    target: Target,
    definition: Option<Definition>,
    step: &'a Step,
    rank: usize,
    parent: Option<(Uuid, bool)>,
}

impl Finder<'_> {
    async fn find(
        &mut self,
        values: Map<String, Value>,
        touched: &mut Vec<Touched>,
    ) -> std::result::Result<Row, Halt> {
        let table = self.target.table();
        if let Target::Own(_) = self.target {
            check_own(&values)?;
        }
        let key = match self.step.action {
            Action::Add => Key::new(),
            _ => self.key(&values)?,
        };
        let id = match self.step.action {
            Action::Add => None,
            action => {
                let found = self.found(&key, touched).await?;
                if found.is_none() && action == Action::Modify {
                    return Err(StepFailure::Missing.into());
                }
                found
            }
        };
        let mut whole = match id {
            Some(id) => self.current(id, touched).await?,
            None => Map::new(),
        };
        whole.extend(values.clone());
        let is_named = !matches!(whole.get(NAME), None | Some(Value::Null));
        if !is_named && matches!(self.target, Target::Own(_)) {
            return Err(refused(NAME, Common::Required));
        }
        let row = Row {
            id: id.unwrap_or_else(Uuid::now_v7),
            is_new: id.is_none(),
            values,
            key,
        };
        touched.retain(|one| one.id != row.id);
        touched.push(Touched {
            table: table.target,
            parent: self.parent.map(|(id, _)| id),
            id: row.id,
            step: self.rank,
            values: whole,
        });
        Ok(row)
    }

    fn key(&self, values: &Map<String, Value>) -> std::result::Result<Key, Halt> {
        let of = |field: &String| {
            let value = values.get(field).unwrap_or(&Value::Null);
            let value = key_value(self.definition.as_ref(), field, value)?;
            let field = field.clone();
            match value {
                Some(value) => Ok((field, value)),
                None => Err(StepFailure::KeyEmpty { field }.into()),
            }
        };
        self.step.key.iter().map(of).collect()
    }

    /// The record with this key, if there is one: in the database, or as the steps before
    /// leave it.
    async fn found(
        &mut self,
        key: &Key,
        touched: &[Touched],
    ) -> std::result::Result<Option<Uuid>, Halt> {
        let table = self.target.table();
        let parent = self.parent.map(|(id, _)| id);
        let others = touched.iter();
        let others = others.filter(|one| one.table == table.target && one.parent == parent);
        let others: Vec<_> = others.collect();
        let mut found = match self.parent {
            // It has nothing yet.
            Some((_, true)) => Vec::new(),
            _ => {
                let most = 2 + i64::try_from(others.len()).unwrap_or(i64::MAX - 2);
                let definition = self.definition.as_ref();
                let found = table.with_values(&mut self.tx, definition, parent, key, most);
                found.await?
            }
        };
        found.retain(|id| !others.iter().any(|one| one.id == *id));
        for one in others {
            let mut fields = key.iter();
            let has = |(field, wanted): &(String, String)| {
                let value = one.values.get(field).unwrap_or(&Value::Null);
                let value = key_value(self.definition.as_ref(), field, value);
                value.is_ok_and(|value| value.as_ref() == Some(wanted))
            };
            if fields.all(has) {
                if one.step == self.rank {
                    return Err(StepFailure::KeyRepeated.into());
                }
                found.push(one.id);
            }
        }
        match found[..] {
            [] => Ok(None),
            [id] => Ok(Some(id)),
            _ => Err(StepFailure::Several.into()),
        }
    }

    /// All the values of a record that is there.
    async fn current(
        &mut self,
        id: Uuid,
        touched: &[Touched],
    ) -> std::result::Result<Map<String, Value>, Halt> {
        if let Some(one) = touched.iter().find(|one| one.id == id) {
            return Ok(one.values.clone());
        }
        let definition = self.definition.as_ref();
        let mut values = self
            .target
            .table()
            .read(&mut self.tx, id, definition)
            .await?;
        if let Target::Own(own) = self.target {
            let record = crm_records::get(&mut self.tx, own, id).await?;
            if record.archived_at.is_some() {
                return Err(archived(own, id).into());
            }
            values.insert(NAME.to_owned(), record.name.into());
        }
        Ok(values)
    }
}

fn archived(own: &'static Own, id: Uuid) -> StepFailure {
    let object = own.object.object.name.to_owned();
    StepFailure::Archived { object, id }
}

fn refused(field: &str, reason: impl serde::Serialize) -> Halt {
    Error::invalid(reason).on(field).into()
}

/// What every record of an object has is of the right type. The rest is checked when it
/// is written.
fn check_own(values: &Map<String, Value>) -> std::result::Result<(), Halt> {
    match values.get(NAME) {
        None | Some(Value::String(_)) => {}
        Some(Value::Null) => return Err(refused(NAME, Common::Required)),
        Some(_) => return Err(refused(NAME, Schemas::TextExpected)),
    }
    match values.get(IN_CHARGE) {
        None | Some(Value::Null) => Ok(()),
        Some(Value::String(id)) if Uuid::parse_str(id).is_ok() => Ok(()),
        Some(_) => Err(refused(IN_CHARGE, Schemas::UnknownRecord)),
    }
}

/// A value of a key as the records have it: the same one is always written the same way.
fn key_value(
    definition: Option<&Definition>,
    field: &str,
    value: &Value,
) -> std::result::Result<Option<String>, Halt> {
    if field == NAME {
        return match value {
            Value::Null => Ok(None),
            Value::String(name) => Ok(Some(name.trim().to_owned()).filter(|name| !name.is_empty())),
            _ => Err(refused(NAME, Schemas::TextExpected)),
        };
    }
    match definition {
        Some(definition) => Ok(definition.key_value(field, value)?),
        None => Err(refused(field, Schemas::UnknownProperty)),
    }
}

/// Writes all that was planned, or tells why not: the transaction is then to be let go.
async fn write(
    tx: &mut TenantTx,
    tables: &'static [Table],
    planned: &[Planned],
) -> std::result::Result<(), Halted> {
    // Always in the same order: two of them never wait for each other.
    let names: BTreeSet<&str> = planned.iter().map(|one| one.step.table.as_str()).collect();
    for name in names {
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('transactions:' || $1, 0))")
            .bind(name)
            .execute(tx.conn())
            .await
            .map_err(|error| at(0, None, error))?;
    }
    for (rank, one) in planned.iter().enumerate() {
        if one.rows.is_empty() {
            continue;
        }
        let whole = |error| at(rank, None, Halt::from(error));
        let target = Target::find(tx, tables, &one.step).await.map_err(whole)?;
        let definition = target.table().definition(tx).await.map_err(whole)?;
        if let (Target::Linked(place), Some(parent)) = (&target, one.parent) {
            crm_linked::check_open(tx, place, parent)
                .await
                .map_err(whole)?;
        }
        let mut changed = false;
        for (row, values) in one.rows.iter().enumerate() {
            let row = one.listed.then_some(row);
            let written = write_row(tx, &target, definition.as_ref(), one.parent, values);
            changed |= written.await.map_err(|why| at(rank, row, why))?;
        }
        if let (Target::Linked(place), Some(parent), true) = (&target, one.parent, changed) {
            // A record that is made here comes with its rows: its creation tells it all.
            let mut made = planned[..rank].iter().flat_map(|before| &before.rows);
            if !made.any(|row| row.id == parent && row.is_new) {
                crm_linked::tell(tx, place, parent).await.map_err(whole)?;
            }
        }
        // What the database only checks at the end is told with this step.
        for command in [
            "SET CONSTRAINTS ALL IMMEDIATE",
            "SET CONSTRAINTS ALL DEFERRED",
        ] {
            let run = sqlx::query(command).execute(tx.conn()).await;
            run.map_err(|error| at(rank, None, error))?;
        }
    }
    Ok(())
}

/// Returns whether anything changed.
async fn write_row(
    tx: &mut TenantTx,
    target: &Target,
    definition: Option<&Definition>,
    parent: Option<Uuid>,
    row: &Row,
) -> std::result::Result<bool, Halt> {
    if !row.key.is_empty() {
        let found = target
            .table()
            .with_values(tx, definition, parent, &row.key, 2);
        let planned = (!row.is_new).then_some(row.id);
        if found.await? != Vec::from_iter(planned) {
            return Err(Halt::Moved);
        }
    }
    match target {
        Target::Own(own) => {
            let values = own_values(&row.values);
            if row.is_new {
                crm_records::add_values(tx, own, row.id, &values).await?;
                return Ok(true);
            }
            if crm_records::get(tx, own, row.id)
                .await?
                .archived_at
                .is_some()
            {
                return Err(archived(own, row.id).into());
            }
            crm_records::change_values(tx, own, row.id, &values).await?;
            Ok(true)
        }
        Target::Linked(place) => {
            let parent = parent.ok_or(StepFailure::NoParent)?;
            let at = (parent, row.id);
            if row.is_new {
                crm_linked::put(tx, place, at, &row.values).await?;
                return Ok(true);
            }
            Ok(crm_linked::change(tx, place, at, &row.values).await?)
        }
    }
}

/// The name and the member in charge are beside the properties, as the screens send them.
fn own_values(values: &Map<String, Value>) -> Values {
    let is_own = |key: &str| key == NAME || key == IN_CHARGE;
    let of = |own: bool| {
        let values = values.iter().filter(move |(key, _)| is_own(key) == own);
        values.map(|(key, value)| (key.clone(), value.clone()))
    };
    let mut all: Values = of(true).collect();
    all.insert(EXTENDED.to_owned(), Value::Object(of(false).collect()));
    all
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn object(value: Value) -> Map<String, Value> {
        serde_json::from_value(value).unwrap()
    }

    fn planned(table: &str, listed: bool, rows: &[(Uuid, Value)]) -> Planned {
        let row = |(id, values): &(Uuid, Value)| Row {
            id: *id,
            is_new: true,
            values: object(values.clone()),
            key: Key::new(),
        };
        Planned {
            step: Step {
                table: table.to_owned(),
                action: Action::Add,
                key: Vec::new(),
                script: "{}".to_owned(),
            },
            parent: None,
            listed,
            rows: rows.iter().map(row).collect(),
        }
    }

    #[test]
    fn the_next_steps_read_the_id_of_each_record() {
        let (one, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let order = planned("m_sales.order", false, &[(one, json!({ "number": "C-1" }))]);
        assert_eq!(order.told(), json!({ "number": "C-1", "id": one }));
        assert_eq!(planned("m_sales.order", false, &[]).told(), Value::Null);
        assert_eq!(planned("m_sales.order", true, &[]).told(), json!([]));
        let rows = [(one, json!({})), (other, json!({ "id": "mine" }))];
        let all = planned("m_sales.order", true, &rows).told();
        assert_eq!(all, json!([{ "id": one }, { "id": other }]));
    }

    #[test]
    fn the_rows_go_to_the_record_of_the_last_step_on_their_object() {
        let id = Uuid::from_u128;
        let one = |id| [(id, json!({}))];
        let mut steps = vec![planned("m_sales.order", false, &one(id(1)))];
        steps.push(planned("m_sales.delivery", false, &one(id(2))));
        assert_eq!(parent_of(&steps, "m_sales.order"), Ok((id(1), true)));
        steps.push(planned("m_sales.order", false, &one(id(3))));
        assert_eq!(parent_of(&steps, "m_sales.order"), Ok((id(3), true)));
        steps.push(planned("m_sales.order", false, &[]));
        let lost = parent_of(&steps, "m_sales.order");
        assert_eq!(lost, Err(StepFailure::NoParent));
        let two = [(id(4), json!({})), (id(5), json!({}))];
        steps.push(planned("m_sales.order", true, &two));
        let lost = parent_of(&steps, "m_sales.order");
        assert_eq!(lost, Err(StepFailure::SeveralParents));
    }

    #[test]
    fn what_is_refused_is_told_and_what_moves_is_tried_again() {
        let failed = |error: Error| match Halt::from(error) {
            Halt::Failed(failure) => json!(failure),
            Halt::Moved => json!("moved"),
            Halt::Later => json!("later"),
        };
        assert_eq!(
            failed(Error::invalid(Schemas::NumberExpected).on("extended.quantity")),
            json!({ "why": "refused", "field": "quantity",
                    "refusal": { "reason": "number_expected" } })
        );
        assert_eq!(failed(Error::conflict(Common::RecordChanged)), "moved");
        assert_eq!(failed(Error::conflict(Common::RecordsLocked)), "later");
        assert_eq!(failed(Error::Unavailable), "later");
    }

    #[test]
    fn the_fields_of_a_record_go_where_the_screens_put_them() {
        let values = object(json!({ "name": "C-1", "number": "C-1", "assigned_user_id": null }));
        assert_eq!(
            Value::Object(own_values(&values)),
            json!({ "name": "C-1", "assigned_user_id": null, "extended": { "number": "C-1" } })
        );
    }
}

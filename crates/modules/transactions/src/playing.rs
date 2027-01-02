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
//! A step that deletes changes what the next ones find: both know it.
//!
//! What an import reads in a file is already worked out: [`put`] writes it the same way,
//! without any script.
//!
//! [`play`] gives the transaction back before it is saved: whoever asks saves it, or lets
//! it go to only see what it does.

use std::collections::BTreeSet;

use crm_kernel::events::{
    BoxFuture, IncomingError, Processing, Received, StepFailure, StepSimilar, StepWarnings,
};
use crm_kernel::merging;
use crm_kernel::records::{EXTENDED, SPECIALIZATIONS, Values};
use crm_kernel::{Db, Error, Reason as Common, Result, TenantTx};
use crm_linked::Place;
use crm_schemas::{Definition, Heirs, Own, Reason as Schemas, Table};
use crm_scripts::Failure;
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::base::{Along, Base};
use crate::model::{Action, EVENT, Given, ID, Missing, Step, name_of, object_of, told, warn};
use crate::same::{ByRule, Same, is_comparable, same_as};
use crate::store::{self, NAME};

/// The member in charge, that every record of an object has beside its name.
pub const IN_CHARGE: &str = "assigned_user_id";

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
    Failed {
        error: IncomingError,
        /// What the steps before would do.
        before: Vec<Planned>,
        warnings: Box<StepWarnings>,
    },
    /// The CRM could not do it now.
    Later,
}

/// All the steps, done and not saved yet.
pub struct Played {
    pub tx: TenantTx,
    pub planned: Vec<Planned>,
    pub warnings: StepWarnings,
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
    /// The other rows of that record, to be removed. `None` when nobody looks for them.
    pub missing: Option<Vec<Uuid>>,
}

#[derive(Debug)]
pub struct Row {
    /// None for one to delete that is not there.
    pub id: Option<Uuid>,
    pub does: Does,
    /// What the script gave, by the key of the field.
    pub values: Map<String, Value>,
    key: Key,
    /// Those of its fields that the record keeps as they are: they are what told the message
    /// which record it is about, and only one that was merged into it had them.
    stays: Vec<String>,
}

impl Row {
    /// What its record gets.
    fn written(&self) -> Map<String, Value> {
        let mut values = self.values.clone();
        values.retain(|key, _| !self.stays.contains(key));
        values
    }
}

/// What a row does to its record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Add,
    Change,
    /// Archives a record, or removes a row of a linked table.
    Delete,
    /// There is nothing left to delete.
    Nothing,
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
            Some("records_paused" | "settings_locked") => Self::Later,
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
pub enum Target {
    Own(&'static Own),
    Linked(Place),
    /// An account, a contact, or a row of one.
    Base(Base),
}

impl Target {
    pub async fn find(tx: &mut TenantTx, tables: &'static [Table], step: &Step) -> Result<Self> {
        if let Some(base) = Base::of(&step.table) {
            return Ok(Self::Base(base));
        }
        let own = crm_schemas::own_objects(tx).await?;
        match own.into_iter().find(|own| own.table.target == step.table) {
            Some(own) => Ok(Self::Own(own)),
            None => Ok(Self::Linked(
                crm_linked::find(tx, tables, &step.table).await?,
            )),
        }
    }

    pub fn table(&self) -> &'static Table {
        match self {
            Self::Own(own) => &own.table,
            Self::Linked(place) => place.table,
            Self::Base(base) => base.table(),
        }
    }

    /// The name, in the steps, of the object whose records have these rows. `None` for the
    /// records themselves.
    pub fn rows_of(&self) -> Option<&'static str> {
        match self {
            Self::Own(_) => None,
            Self::Linked(place) => Some(record_table(place.table.object)),
            Self::Base(base) => base.parent().map(|parent| parent.table().target),
        }
    }

    /// Whether its records are found by the duplicate rules: the step has no key.
    fn by_rules(&self, step: &Step) -> bool {
        self.rows_of().is_none() && step.key.is_empty() && step.action != Action::Add
    }

    /// Why a step does nothing with an archived record.
    fn archived(&self, id: Uuid) -> StepFailure {
        match self {
            Self::Own(own) => archived(own, id),
            Self::Linked(place) => StepFailure::Archived {
                object: object_of(record_table(place.table.object)),
                id,
            },
            Self::Base(base) => base.archived(id),
        }
    }

    /// The ids of the rows of a record, the oldest first.
    async fn rows(&self, tx: &mut TenantTx, parent: Uuid) -> Result<Vec<Uuid>> {
        match self {
            Self::Own(_) => Ok(Vec::new()),
            Self::Linked(place) => crm_linked::ids(tx, place, parent).await,
            Self::Base(base) => base.rows(tx, parent).await,
        }
    }
}

/// How a step names the table of some records, by its name in the database.
pub fn record_table(name: &'static str) -> &'static str {
    let mut all = Base::ALL.iter().map(|base| base.table());
    let table = all.find(|table| table.name == name);
    table.map_or(name, |table| table.target)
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
    let Played {
        mut tx, warnings, ..
    } = match played.await {
        Ok(played) => played,
        Err(Stop::Failed {
            error, warnings, ..
        }) => return Ok(Processing::Failed(error, *warnings)),
        Err(Stop::Later) => return Ok(Processing::Later),
    };
    // Its steps may have changed meanwhile.
    if !store::is_same(&mut tx, &transaction).await? {
        return Ok(Processing::Later);
    }
    message.done(&mut tx, warnings).await?;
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
) -> std::result::Result<Played, Stop> {
    for _ in 0..TRIES {
        let mut planned = Vec::new();
        let mut warnings = StepWarnings::default();
        let done = async {
            let told = (&mut planned, &mut warnings);
            plan(db, tenant, opens, tables, steps, content, told).await?;
            let opened = opens.open().await;
            let mut tx = opened.map_err(|error| at(0, None, error))?;
            write(&mut tx, tables, &planned).await?;
            let similar = similar(&mut tx, tables, &planned).await;
            warnings.similar = similar.map_err(|error| at(0, None, error))?;
            Ok(tx)
        };
        let Halted { step, row, why } = match done.await {
            Ok(tx) => {
                return Ok(Played {
                    tx,
                    planned,
                    warnings,
                });
            }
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
                planned.truncate(step - 1);
                let before = planned;
                return Err(Stop::Failed {
                    error,
                    before,
                    warnings: Box::new(warnings),
                });
            }
        }
    }
    tracing::warn!(%tenant, "what a transaction finds never stays the same");
    Err(Stop::Later)
}

/// Writes again what was planned before a step that failed, as much of it as can be, and
/// tells how many of these steps it is. To be let go: a message does all of it or nothing.
pub async fn replay(
    opens: &dyn Opens,
    tables: &'static [Table],
    planned: &[Planned],
) -> Result<(TenantTx, usize)> {
    let mut count = planned.len();
    loop {
        let mut tx = opens.open().await?;
        let Err(Halted { step, why, .. }) = write(&mut tx, tables, &planned[..count]).await else {
            return Ok((tx, count));
        };
        match why {
            // One of them fails too: the message did not even get there.
            Halt::Failed(_) if count > 0 => count = count.min(step) - 1,
            _ => return Err(Error::Unavailable),
        }
    }
}

/// `step` and `row` are from 0.
fn at(step: usize, row: Option<usize>, why: impl Into<Halt>) -> Halted {
    Halted {
        step: step + 1,
        row: row.map(|row| row + 1),
        why: why.into(),
    }
}

/// A record that the steps before made, found or deleted, as it will be.
struct Touched {
    table: &'static str,
    parent: Option<Uuid>,
    id: Uuid,
    step: usize,
    values: Map<String, Value>,
    /// By the duplicate rules, when they are what finds it.
    same: Vec<Same>,
    /// As in its [`Row`]s.
    stays: Vec<String>,
    is: Is,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Is {
    There,
    Archived,
    Gone,
}

async fn plan(
    db: &Db,
    tenant: Uuid,
    opens: &dyn Opens,
    tables: &'static [Table],
    steps: &[Step],
    content: Option<&str>,
    (planned, warnings): (&mut Vec<Planned>, &mut StepWarnings),
) -> std::result::Result<(), Halted> {
    let content = content.ok_or_else(|| at(0, None, StepFailure::TooHeavy))?;
    // As texts: the numbers of the message stay as they were written.
    let mut input = format!("{{\"{EVENT}\":{content}");
    let mut touched: Vec<Touched> = Vec::new();
    for (rank, step) in steps.iter().enumerate() {
        let data = format!("{input}}}");
        let (given, warned) = db.scripts().rows(tenant, &step.script, &data).await;
        warn(warnings, rank, &step.table, warned);
        let given = match given {
            Ok(result) => Given::read(&result).map_err(|failure| at(rank, None, failure))?,
            Err(failure) => {
                let why = told(&failure).map_or(Halt::Later, Halt::Failed);
                // A check can say which row it is about.
                let row = match &failure {
                    Failure::Refused(written) => written.row.map(|row| row - 1),
                    _ => None,
                };
                return Err(at(rank, row, why));
            }
        };
        // Apart too. Before its record is found: they are what tells which one it is.
        let beside = match &given.rows[..] {
            [values] if step.key.is_empty() && step.action != Action::Add => {
                let told = Value::Object(provisional(values.clone()));
                let input = format!("{input},\"{}\":{told}", name_of(rank));
                coming_rows(db, tenant, opens, tables, (steps, rank), input).await
            }
            _ => Ok(Vec::new()),
        };
        let beside = beside.map_err(|why| at(rank, None, why))?;
        // Apart: no transaction waits for it.
        let looks = match step.missing == Missing::Delete && !given.is_nothing() {
            true => has_lists(db, tenant, step, &data, given.rows.is_empty()).await,
            false => Ok(false),
        };
        let looks = looks.map_err(|why| at(rank, None, why))?;
        let opened = opens.open().await;
        let mut tx = opened.map_err(|error| at(rank, None, error))?;
        let target = Target::find(&mut tx, tables, step).await;
        let target = target.map_err(|error| at(rank, None, error))?;
        let parent = match target.rows_of() {
            // An empty list says something of its record too.
            Some(object) if !given.rows.is_empty() || looks => {
                let parent = parent_of(planned, object, &touched);
                Some(parent.map_err(|failure| at(rank, None, failure))?)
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
            beside,
        };
        let mut rows = Vec::new();
        for (row, values) in given.rows.into_iter().enumerate() {
            let found = finder.find(values, &mut touched).await;
            let row = given.listed.then_some(row);
            rows.push(found.map_err(|why| at(rank, row, why))?);
        }
        let missing = match looks {
            true => Some(finder.missing(&mut touched).await),
            false => None,
        };
        let missing = missing.transpose().map_err(|why| at(rank, None, why))?;
        let one = Planned {
            step: step.clone(),
            parent: parent.map(|(id, _)| id),
            listed: given.listed,
            rows,
            missing,
        };
        input.push_str(&format!(",\"{}\":{}", name_of(rank), one.told()));
        planned.push(one);
    }
    Ok(())
}

/// The steps after this one that give rows to its record: those before another one on the same
/// object.
fn steps_of(steps: &[Step], rank: usize) -> impl Iterator<Item = (usize, &Step)> {
    let object = &steps[rank].table;
    let after = steps.iter().enumerate().skip(rank + 1);
    after.take_while(move |(_, one)| one.table != *object || one.action == Action::Delete)
}

/// What a script gave, with an id that no record has: that of its own is not known yet.
fn provisional(mut values: Map<String, Value>) -> Map<String, Value> {
    values.insert(ID.to_owned(), Uuid::now_v7().to_string().into());
    values
}

/// The rows that the next steps will give to the record of this one, when a duplicate rule
/// compares them: it is found by them too, before it is written. Their scripts have their
/// turn later, with what there really is by then: what one says wrong is told there, and
/// [`write`] looks again with the rows that it writes.
async fn coming_rows(
    db: &Db,
    tenant: Uuid,
    opens: &dyn Opens,
    tables: &'static [Table],
    (steps, rank): (&[Step], usize),
    mut input: String,
) -> std::result::Result<Vec<Beside>, Halt> {
    let mut tx = opens.open().await?;
    if !Target::find(&mut tx, tables, &steps[rank])
        .await?
        .by_rules(&steps[rank])
    {
        return Ok(Vec::new());
    }
    let mut compared = Vec::new();
    for (at, step) in steps_of(steps, rank) {
        if let Some(table) = compared_rows(&mut tx, tables, &steps[rank], step).await? {
            compared.push((at, table));
        }
    }
    drop(tx);
    let Some((last, _)) = compared.last() else {
        return Ok(Vec::new());
    };
    let mut rows = Vec::new();
    for (at, step) in steps.iter().enumerate().take(last + 1).skip(rank + 1) {
        let data = format!("{input}}}");
        let given = match db.scripts().rows(tenant, &step.script, &data).await.0 {
            Ok(result) => match Given::read(&result) {
                Ok(given) => given,
                Err(_) => break,
            },
            // Nobody knows what it would have said.
            Err(failure) if told(&failure).is_none() => return Err(Halt::Later),
            Err(_) => break,
        };
        if let Some((_, table)) = compared.iter().find(|(one, _)| *one == at) {
            let mut tx = opens.open().await?;
            for values in &given.rows {
                if is_comparable(&mut tx, table, values).await? {
                    let values = values.clone();
                    rows.push(Beside { table, values });
                }
            }
        }
        let all = given.rows.into_iter().map(provisional).map(Value::Object);
        let told = match given.listed {
            true => all.collect(),
            false => all.into_iter().next().unwrap_or(Value::Null),
        };
        input.push_str(&format!(",\"{}\":{told}", name_of(at)));
    }
    Ok(rows)
}

/// The table where a step writes, if it gives rows to the records of another one and an exact
/// duplicate rule compares them.
async fn compared_rows(
    tx: &mut TenantTx,
    tables: &'static [Table],
    of: &Step,
    step: &Step,
) -> Result<Option<&'static Table>> {
    if step.action == Action::Delete {
        return Ok(None);
    }
    let target = Target::find(tx, tables, step).await?;
    if target.rows_of() != Some(of.table.as_str()) {
        return Ok(None);
    }
    let table = target.table();
    let rules = crm_schemas::duplicate_rules_of(tx, table.target).await?;
    Ok((!rules.is_empty()).then_some(table))
}

/// Whether the rules can tell the record of a step that has no key: those of its own table, or
/// those of the rows that the next steps give to it.
pub async fn has_rules(
    tx: &mut TenantTx,
    tables: &'static [Table],
    (steps, rank): (&[Step], usize),
) -> Result<bool> {
    let step = &steps[rank];
    let target = Target::find(tx, tables, step).await?;
    if !target.by_rules(step) {
        return Ok(false);
    }
    let rules = crm_schemas::duplicate_rules_of(tx, target.table().target).await?;
    if !rules.is_empty() {
        return Ok(true);
    }
    for (_, after) in steps_of(steps, rank) {
        // One that is not there is told with its own step.
        match compared_rows(tx, tables, step, after).await {
            Ok(Some(_)) => return Ok(true),
            Ok(None) | Err(Error::NotFound) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(false)
}

/// Whether the lists that a script goes through are in what it reads: a row that it does
/// not give is then really missing. The engine gives an empty list for an absent one.
async fn has_lists(
    db: &Db,
    tenant: Uuid,
    step: &Step,
    data: &str,
    empty: bool,
) -> std::result::Result<bool, Halt> {
    let reads = db.scripts().reads(tenant, &step.script).await;
    let reads = reads.map_err(|failure| told(&failure).map_or(Halt::Later, Halt::Failed))?;
    let data = serde_json::from_str(data).map_err(|_| StepFailure::Data)?;
    Ok(reads.rows.are_told(&data, empty))
}

/// The record of the last step before on this object, and whether that step adds it. One
/// that deletes gives its record to nobody.
fn parent_of(
    planned: &[Planned],
    object: &str,
    touched: &[Touched],
) -> std::result::Result<(Uuid, bool), StepFailure> {
    let mut before = planned.iter().rev();
    let step = before.find(|one| one.step.table == object && one.step.action != Action::Delete);
    let (id, is_new) = match step.map_or(&[][..], |step| &step.rows) {
        [] => return Err(StepFailure::NoParent),
        [row] => (row.id.ok_or(StepFailure::NoParent)?, row.does == Does::Add),
        _ => return Err(StepFailure::SeveralParents),
    };
    match touched
        .iter()
        .any(|one| one.id == id && one.is == Is::Archived)
    {
        // By another step meanwhile.
        true => Err(StepFailure::Archived {
            object: object_of(object),
            id,
        }),
        false => Ok((id, is_new)),
    }
}

impl Planned {
    /// What the next scripts read of it: what its own gave, with the id of each record.
    fn told(&self) -> Value {
        let rows = self.rows.iter().map(|row| {
            let mut values = row.values.clone();
            values.insert(ID.to_owned(), row.id.map(|id| id.to_string()).into());
            Value::Object(values)
        });
        match self.listed {
            true => rows.collect(),
            false => rows.into_iter().next().unwrap_or(Value::Null),
        }
    }
}

/// A row that a later step gives to the record.
struct Beside {
    table: &'static Table,
    values: Map<String, Value>,
}

/// Tells which record each row of a step is.
struct Finder<'a> {
    tx: TenantTx,
    target: Target,
    definition: Option<Definition>,
    step: &'a Step,
    rank: usize,
    parent: Option<(Uuid, bool)>,
    /// What the duplicate rules compare besides its own values.
    beside: Vec<Beside>,
}

impl Finder<'_> {
    async fn find(
        &mut self,
        values: Map<String, Value>,
        touched: &mut Vec<Touched>,
    ) -> std::result::Result<Row, Halt> {
        if self.step.action == Action::Delete {
            return self.deleted(values, touched).await;
        }
        match self.target {
            Target::Own(_) => check_own(&values)?,
            Target::Base(base) => base.check(&values)?,
            Target::Linked(_) => {}
        }
        let key = match self.step.action {
            Action::Add => Key::new(),
            _ => self.key(&values)?,
        };
        let mut stays = Vec::new();
        let id = match self.step.action {
            Action::Add => None,
            action => {
                let found = match self.target.by_rules(self.step) {
                    true => self.same(&values, touched).await?,
                    false => self.found(&key, touched).await?,
                };
                if let Some(id) = found {
                    stays = self.kept_out(id, &key, &values, touched).await?;
                }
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
        match self.target {
            Target::Own(_) if !is_named => return Err(refused(NAME, Common::Required)),
            Target::Base(base) => {
                if let Some(field) = base.lacks(&whole) {
                    return Err(refused(field, Common::Required));
                }
            }
            _ => {}
        }
        let does = if id.is_some() {
            Does::Change
        } else {
            Does::Add
        };
        let id = id.unwrap_or_else(Uuid::now_v7);
        self.touch(touched, id, whole, Is::There, &stays).await?;
        Ok(Row {
            id: Some(id),
            does,
            values,
            key,
            stays,
        })
    }

    /// The next steps find the record as this one leaves it.
    async fn touch(
        &mut self,
        touched: &mut Vec<Touched>,
        id: Uuid,
        values: Map<String, Value>,
        is: Is,
        stays: &[String],
    ) -> std::result::Result<(), Halt> {
        let same = match same_as(&mut self.tx, &[(self.target.table(), &values)]).await {
            Ok(found) => found.into_iter().map(|one| one.same).collect(),
            // A former value that is no longer as it has to be.
            Err(error) if error.reason().is_some() => Vec::new(),
            Err(error) => return Err(error.into()),
        };
        touched.retain(|one| one.id != id);
        touched.push(Touched {
            table: self.target.table().target,
            parent: self.parent.map(|(id, _)| id),
            id,
            step: self.rank,
            values,
            same,
            stays: stays.to_vec(),
            is,
        });
        Ok(())
    }

    /// The fields that told which record this is, if it does not have them itself: one that was
    /// merged into it did. It keeps its own.
    async fn kept_out(
        &mut self,
        id: Uuid,
        key: &Key,
        values: &Map<String, Value>,
        touched: &[Touched],
    ) -> std::result::Result<Vec<String>, Halt> {
        if let Some(one) = touched.iter().find(|one| one.id == id) {
            return Ok(one.stays.clone());
        }
        if self.target.by_rules(self.step) {
            let found = self.of_rules(values).await?;
            return Ok(stays_of(&found));
        }
        // Nothing else leads to a record that does not have the key.
        if merging::merged_into(&mut self.tx, id).await?.is_empty() {
            return Ok(Vec::new());
        }
        let now = self.current(id, touched).await?;
        for (field, wanted) in key {
            if self.key_value(field, &now)?.as_ref() != Some(wanted) {
                return Ok(key.iter().map(|(field, _)| field.clone()).collect());
            }
        }
        Ok(Vec::new())
    }

    /// What is not there, or archived already, is no error: it is as the message says.
    async fn deleted(
        &mut self,
        values: Map<String, Value>,
        touched: &mut Vec<Touched>,
    ) -> std::result::Result<Row, Halt> {
        let key = self.key(&values)?;
        let id = match self.target.by_rules(self.step) {
            true => match self.same(&values, touched).await {
                Err(Halt::Failed(StepFailure::Archived { .. })) => None,
                found => found?,
            },
            false => self.found(&key, touched).await?,
        };
        // The one that was merged is archived already, and the one that stands for it stays.
        let stays = match id {
            Some(id) if !touched.iter().any(|one| one.id == id) => {
                match self.kept_out(id, &key, &values, touched).await {
                    Err(Halt::Failed(StepFailure::Archived { .. })) => Vec::new(),
                    stays => stays?,
                }
            }
            _ => Vec::new(),
        };
        let id = id.filter(|_| stays.is_empty());
        let mut does = Does::Nothing;
        if let Some(id) = id {
            let is = match self.target.rows_of() {
                None => Is::Archived,
                Some(_) => Is::Gone,
            };
            match self.current(id, touched).await {
                Ok(whole) => {
                    self.touch(touched, id, whole, is, &[]).await?;
                    does = Does::Delete;
                }
                Err(Halt::Failed(StepFailure::Archived { .. })) => {}
                Err(why) => return Err(why),
            }
        }
        Ok(Row {
            id,
            does,
            values,
            key,
            stays,
        })
    }

    /// The rows of the record that neither this step nor those before gave. Those of the
    /// other records are never looked at.
    async fn missing(
        &mut self,
        touched: &mut Vec<Touched>,
    ) -> std::result::Result<Vec<Uuid>, Halt> {
        // A new one had none.
        let Some((parent, false)) = self.parent else {
            return Ok(Vec::new());
        };
        let mut missing = self.target.rows(&mut self.tx, parent).await?;
        missing.retain(|id| !touched.iter().any(|one| one.id == *id));
        for id in &missing {
            self.touch(touched, *id, Map::new(), Is::Gone, &[]).await?;
        }
        Ok(missing)
    }

    fn key(&self, values: &Map<String, Value>) -> std::result::Result<Key, Halt> {
        let of = |field: &String| {
            let value = self.key_value(field, values)?;
            let field = field.clone();
            match value {
                Some(value) => Ok((field, value)),
                None => Err(StepFailure::KeyEmpty { field }.into()),
            }
        };
        self.step.key.iter().map(of).collect()
    }

    fn key_value(
        &self,
        field: &str,
        values: &Map<String, Value>,
    ) -> std::result::Result<Option<String>, Halt> {
        if let Target::Base(base) = self.target
            && base.is_own(field)
        {
            let kept = base.kept(values)?;
            let value = kept.get(field).and_then(Value::as_str);
            return Ok(value.map(str::to_owned));
        }
        let value = values.get(field).unwrap_or(&Value::Null);
        key_value(self.definition.as_ref(), field, value)
    }

    /// What the duplicate rules find for these values, and for the rows that go with them.
    async fn of_rules(&mut self, values: &Map<String, Value>) -> Result<Vec<ByRule>> {
        let theirs = self.beside.iter().map(|row| (row.table, &row.values));
        let own = (self.target.table(), values);
        let looked: Vec<_> = std::iter::once(own).chain(theirs).collect();
        same_as(&mut self.tx, &looked).await
    }

    /// The record that the duplicate rules say is the same one as these values, if there is
    /// one: in the database, or as the steps before leave it. Never an archived one.
    async fn same(
        &mut self,
        values: &Map<String, Value>,
        touched: &[Touched],
    ) -> std::result::Result<Option<Uuid>, Halt> {
        let of_rules = self.of_rules(values).await?;
        let own = self.target.table().target;
        let is_of = |id: Uuid| {
            let mut others = touched.iter().filter(|one| one.table == own);
            others.find(|one| one.id == id)
        };
        let (mut found, mut archived) = (BTreeSet::new(), BTreeSet::new());
        // One that has these values is the right one, whatever those that were merged had.
        let has = of_rules.iter().any(ByRule::is_direct);
        for one in of_rules {
            let passed = has && one.merged.is_some();
            let rows = one.rows.iter().map(Some).chain(std::iter::repeat(None));
            for ((id, active), row) in one.records.iter().zip(rows) {
                // As the steps before leave it: see below.
                let is_touched = |row: &Uuid| touched.iter().any(|other| other.id == *row);
                if passed || row.is_some_and(is_touched) {
                    continue;
                }
                match is_of(*id) {
                    Some(_) if one.target == own => false,
                    Some(one) if one.is != Is::There => archived.insert(*id),
                    _ if *active => found.insert(*id),
                    _ => archived.insert(*id),
                };
            }
            let same = touched
                .iter()
                .filter(|other| other.same.contains(&one.same));
            for other in same {
                // A row that is gone says nothing of its record.
                let record = match (one.target == own, other.parent, other.is) {
                    (true, ..) => other,
                    (false, Some(parent), Is::There) => match is_of(parent) {
                        Some(record) => record,
                        None => continue,
                    },
                    _ => continue,
                };
                match record.is {
                    Is::There if record.step == self.rank && self.step.action != Action::Delete => {
                        return Err(StepFailure::KeyRepeated.into());
                    }
                    Is::There => found.insert(record.id),
                    _ => archived.insert(record.id),
                };
            }
        }
        match (found.len(), found.pop_first(), archived.pop_first()) {
            (0, _, Some(id)) => Err(self.target.archived(id).into()),
            (0 | 1, found, _) => Ok(found),
            _ => Err(StepFailure::Several.into()),
        }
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
        for one in others.into_iter().filter(|one| one.is != Is::Gone) {
            let mut fields = key.iter();
            let has = |(field, wanted): &(String, String)| {
                let value = self.key_value(field, &one.values);
                value.is_ok_and(|value| value.as_ref() == Some(wanted))
            };
            if fields.all(has) {
                if one.step == self.rank && self.step.action != Action::Delete {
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
            return match (one.is, &self.target) {
                (Is::Archived, Target::Own(own)) => Err(archived(own, id).into()),
                (Is::Archived, Target::Base(base)) => Err(base.archived(id).into()),
                _ => Ok(one.values.clone()),
            };
        }
        let definition = self.definition.as_ref();
        if let Target::Base(base) = self.target {
            let mut there = base.read(&mut self.tx, definition, &[id]).await?;
            return match there.remove(&id) {
                None => Err(Halt::Moved),
                Some(state) if state.archived => Err(base.archived(id).into()),
                Some(state) => Ok(state.values),
            };
        }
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

/// The fields that only records that were merged have. None as soon as a rule finds a record
/// by what it has itself.
fn stays_of(found: &[ByRule]) -> Vec<String> {
    let mut found = found.iter().filter(|one| !one.records.is_empty());
    let all: Option<Vec<_>> = found.clone().map(|one| one.merged.as_ref()).collect();
    match all.filter(|_| found.next().is_some()) {
        Some(all) => all.into_iter().flatten().cloned().collect(),
        None => Vec::new(),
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
    let names = planned.iter().map(|one| one.step.table.as_str());
    let names = names.map(|name| Base::of(name).map_or(name, |base| base.table().name));
    let names: BTreeSet<&str> = names.collect();
    for name in names {
        take_turn(tx, name)
            .await
            .map_err(|error| at(0, None, error))?;
    }
    for (rank, one) in planned.iter().enumerate() {
        if one.rows.is_empty() && one.missing.is_none() {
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
        if let (Some(parent), Some(missing)) = (one.parent, &one.missing) {
            let removed = remove_missing(tx, &target, parent, &planned[..=rank], missing);
            changed |= removed.await.map_err(|why| at(rank, None, why))?;
        }
        for (row, values) in one.rows.iter().enumerate() {
            let row = one.listed.then_some(row);
            if target.by_rules(&one.step) {
                let beside = rows_given(tx, tables, planned, rank, values.id).await;
                let beside = beside.map_err(whole)?;
                let same = check_same(tx, target.table(), values, &beside).await;
                same.map_err(|why| at(rank, row, why))?;
            }
            let written = write_row(tx, &target, definition.as_ref(), one.parent, values);
            changed |= written.await.map_err(|why| at(rank, row, why))?;
        }
        if let (Target::Linked(place), Some(parent), true) = (&target, one.parent, changed) {
            // A record that is made here comes with its rows: its creation tells it all.
            let mut made = planned[..rank].iter().flat_map(|before| &before.rows);
            if !made.any(|row| row.id == Some(parent) && row.does == Does::Add) {
                crm_linked::tell(tx, place, parent).await.map_err(whole)?;
            }
        }
        // What the database only checks at the end is told with this step.
        check_now(tx).await.map_err(|error| at(rank, None, error))?;
    }
    Ok(())
}

/// The records that look like those that were written, once for each.
async fn similar(
    tx: &mut TenantTx,
    tables: &'static [Table],
    planned: &[Planned],
) -> Result<Vec<StepSimilar>> {
    let mut written = crm_schemas::written_alike(tx).await?;
    let mut all = Vec::new();
    for (rank, one) in planned.iter().enumerate() {
        if written.is_empty() {
            break;
        }
        let target = Target::find(tx, tables, &one.step).await?;
        for (row, values) in one.rows.iter().enumerate() {
            let (table, id) = match &target {
                Target::Own(own) => (own.table.target, values.id),
                Target::Linked(place) => (place.table.object, one.parent),
                Target::Base(base) if base.parent().is_some() => (base.table().target, one.parent),
                Target::Base(base) => (base.table().target, values.id),
            };
            let Some(id) = id.filter(|id| written.remove(id)) else {
                continue;
            };
            let object = object_of(table);
            let similar = crm_schemas::similar_of(tx, &object, id).await?;
            if !similar.is_empty() {
                all.push(StepSimilar {
                    step: rank + 1,
                    table: one.step.table.clone(),
                    row: one.listed.then_some(row + 1),
                    object,
                    records: similar.into_iter().map(|(one, _)| one.id).collect(),
                });
            }
        }
    }
    Ok(all)
}

/// Removes the rows that the record has and that its message does not give, if they are
/// still the ones that were planned. Returns whether there was any.
async fn remove_missing(
    tx: &mut TenantTx,
    target: &Target,
    parent: Uuid,
    planned: &[Planned],
    missing: &[Uuid],
) -> std::result::Result<bool, Halt> {
    let given = planned.iter().flat_map(|one| &one.rows);
    let given: BTreeSet<Uuid> = given.filter_map(|row| row.id).collect();
    let mut now = target.rows(tx, parent).await?;
    now.retain(|id| !given.contains(id));
    if now != missing {
        return Err(Halt::Moved);
    }
    if missing.is_empty() {
        return Ok(false);
    }
    match target {
        Target::Linked(place) => {
            crm_linked::take_out(tx, place, (parent, missing), &Heirs::Oldest).await?;
        }
        Target::Base(base) => {
            for id in missing {
                base.remove(tx, (parent, *id)).await?;
            }
        }
        Target::Own(_) => {}
    }
    Ok(true)
}

/// The rows that the next steps are about to give to this record, for the rules that compare
/// them.
async fn rows_given<'a>(
    tx: &mut TenantTx,
    tables: &'static [Table],
    planned: &'a [Planned],
    rank: usize,
    record: Option<Uuid>,
) -> Result<Vec<(&'static Table, &'a Map<String, Value>)>> {
    let mut all = Vec::new();
    for one in &planned[rank + 1..] {
        if record.is_none() || one.parent != record {
            continue;
        }
        if let Some(table) = compared_rows(tx, tables, &planned[rank].step, &one.step).await? {
            for Row { values, .. } in &one.rows {
                if is_comparable(tx, table, values).await? {
                    all.push((table, values));
                }
            }
        }
    }
    Ok(all)
}

/// Whether the duplicate rules still find the record that was planned, and no other.
async fn check_same(
    tx: &mut TenantTx,
    table: &'static Table,
    row: &Row,
    beside: &[(&'static Table, &Map<String, Value>)],
) -> std::result::Result<(), Halt> {
    if row.does == Does::Nothing && !row.stays.is_empty() {
        return Ok(());
    }
    let own = std::iter::once((table, &row.values));
    let looked: Vec<_> = own.chain(beside.iter().copied()).collect();
    let found = same_as(tx, &looked).await?;
    let has = found.iter().any(ByRule::is_direct);
    let found = found.into_iter();
    let found = found.filter(|one| !has || one.merged.is_none());
    let found = found.flat_map(|one| one.records);
    let found: BTreeSet<Uuid> = found
        .filter_map(|(id, active)| active.then_some(id))
        .collect();
    let planned = row.id.filter(|_| row.does != Does::Add);
    match found == BTreeSet::from_iter(planned) {
        true => Ok(()),
        false => Err(Halt::Moved),
    }
}

/// Returns whether anything changed.
async fn write_row(
    tx: &mut TenantTx,
    target: &Target,
    definition: Option<&Definition>,
    parent: Option<Uuid>,
    row: &Row,
) -> std::result::Result<bool, Halt> {
    // Nothing is done with one that was merged.
    if row.does == Does::Nothing && !row.stays.is_empty() {
        return Ok(false);
    }
    if !row.key.is_empty() {
        let found = target
            .table()
            .with_values(tx, definition, parent, &row.key, 2);
        let planned = row.id.filter(|_| row.does != Does::Add);
        if found.await? != Vec::from_iter(planned) {
            return Err(Halt::Moved);
        }
    }
    let Some(id) = row.id else {
        return Ok(false);
    };
    match target {
        Target::Own(own) => {
            let is_archived = match row.does {
                Does::Add => false,
                _ => crm_records::get(tx, own, id).await?.archived_at.is_some(),
            };
            match row.does {
                Does::Add => {
                    crm_records::add_values(tx, own, id, &own_values(&row.values)).await?;
                }
                Does::Change if is_archived => return Err(archived(own, id).into()),
                Does::Change => {
                    crm_records::change_values(tx, own, id, &own_values(&row.written())).await?;
                }
                // Someone restored it meanwhile.
                Does::Nothing if !is_archived => return Err(Halt::Moved),
                Does::Nothing => {}
                Does::Delete => {
                    crm_records::set_archived(tx, own, id, true).await?;
                }
            }
            Ok(true)
        }
        Target::Linked(place) => {
            let parent = parent.ok_or(StepFailure::NoParent)?;
            let at = (parent, id);
            match row.does {
                Does::Add => {
                    crm_linked::put(tx, place, at, &row.values).await?;
                    Ok(true)
                }
                Does::Change => Ok(crm_linked::change(tx, place, at, &row.values).await?),
                Does::Delete => {
                    crm_linked::take_out(tx, place, (parent, &[id]), &Heirs::Oldest).await?;
                    Ok(true)
                }
                Does::Nothing => Ok(false),
            }
        }
        Target::Base(base) => {
            write_base(tx, *base, (parent, id), row).await?;
            // Nobody else tells it: each of its functions does.
            Ok(true)
        }
    }
}

/// The same for an account, a contact, or a row of one.
async fn write_base(
    tx: &mut TenantTx,
    base: Base,
    (parent, id): (Option<Uuid>, Uuid),
    row: &Row,
) -> std::result::Result<(), Halt> {
    if base.parent().is_some() {
        let parent = parent.ok_or(StepFailure::NoParent)?;
        match row.does {
            Does::Add => base.add(tx, (parent, id), &row.values).await?,
            Does::Change => drop(base.change(tx, (parent, id), &row.values).await?),
            Does::Delete => base.remove(tx, (parent, id)).await?,
            Does::Nothing => return Ok(()),
        }
        let object = base.table().object;
        crm_schemas::refuse_duplicates(tx, object, None, parent).await?;
        return Ok(());
    }
    let is_archived = match row.does {
        Does::Add => false,
        _ => {
            let there = base.read(tx, None, &[id]).await?;
            there.get(&id).ok_or(Error::NotFound)?.archived
        }
    };
    match row.does {
        Does::Add => base.create(tx, id, &row.values, Vec::new()).await?,
        Does::Change if is_archived => return Err(base.archived(id).into()),
        Does::Change => base.update(tx, id, &row.written()).await?,
        // Someone restored it meanwhile.
        Does::Nothing if !is_archived => return Err(Halt::Moved),
        Does::Nothing => return Ok(()),
        Does::Delete => return Ok(base.archive(tx, id).await?),
    }
    // Told better than what the database would say.
    Ok(crm_schemas::refuse_duplicates(tx, base.table().name, None, id).await?)
}

/// Why a record worked out without a script was not written: see [`put`].
#[derive(Debug)]
pub enum Unwritten {
    /// Writing it again changes nothing.
    Failed(StepFailure),
    /// What was found is no longer the same: it is to be looked for again.
    Moved,
    /// The CRM could not do it now.
    Later,
}

impl From<Halt> for Unwritten {
    fn from(halt: Halt) -> Self {
        match halt {
            Halt::Failed(failure) => Self::Failed(failure),
            Halt::Moved => Self::Moved,
            Halt::Later => Self::Later,
        }
    }
}

impl From<Error> for Unwritten {
    fn from(error: Error) -> Self {
        Halt::from(error).into()
    }
}

/// Whoever writes in this table of the tenant with what it finds there comes after this
/// transaction: messages and files never make the same record twice.
pub async fn take_turn(tx: &mut TenantTx, table: &str) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('transactions:' || $1, 0))")
        .bind(table)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Writes a record of an object whose values are already worked out, as a step does with what
/// its script gives: the same checks, the same events and the same history. `id`: the one
/// that is changed, or none to add one. `values` has the name and the person in charge beside
/// the properties. Nothing is left in the transaction to fail later, which is to be let go, or
/// taken back to a savepoint, when it is not written.
pub async fn put(
    tx: &mut TenantTx,
    own: &'static Own,
    id: Option<Uuid>,
    values: Map<String, Value>,
) -> std::result::Result<Uuid, Unwritten> {
    check_own(&values)?;
    let does = match id {
        Some(_) => Does::Change,
        None => Does::Add,
    };
    let id = id.unwrap_or_else(Uuid::now_v7);
    let row = Row {
        id: Some(id),
        does,
        values,
        key: Key::new(),
        stays: Vec::new(),
    };
    write_row(tx, &Target::Own(own), None, None, &row).await?;
    // Told better than what the database would say.
    crm_schemas::refuse_duplicates(tx, own.table.name, None, id).await?;
    check_now(tx).await.map_err(Halt::from)?;
    Ok(id)
}

/// The same for an account or a contact, with the rows that go with it: those of `along` that
/// have an id are changed, and the others added. A new one is made with them all, so that the
/// rules of the tenant see it whole.
pub async fn put_base(
    tx: &mut TenantTx,
    base: Base,
    id: Option<Uuid>,
    values: &Map<String, Value>,
    along: Vec<Along>,
) -> std::result::Result<Uuid, Unwritten> {
    let id = match id {
        None => {
            let id = Uuid::now_v7();
            base.create(tx, id, values, along).await?;
            id
        }
        Some(id) => {
            let there = base.read(tx, None, &[id]).await?;
            match there.get(&id) {
                None => return Err(Unwritten::Moved),
                Some(state) if state.archived => {
                    return Err(Unwritten::Failed(base.archived(id)));
                }
                Some(_) => {}
            }
            base.update(tx, id, values).await?;
            for one in along {
                one.write(tx, id).await?;
            }
            id
        }
    };
    crm_schemas::refuse_duplicates(tx, base.table().name, None, id).await?;
    check_now(tx).await.map_err(Halt::from)?;
    Ok(id)
}

/// Has the database check at once what it only does at the end.
pub(crate) async fn check_now(tx: &mut TenantTx) -> sqlx::Result<()> {
    for command in [
        "SET CONSTRAINTS ALL IMMEDIATE",
        "SET CONSTRAINTS ALL DEFERRED",
    ] {
        sqlx::query(command).execute(tx.conn()).await?;
    }
    Ok(())
}

/// The name, the member in charge and the specializations are beside the properties, as the
/// screens send them.
fn own_values(values: &Map<String, Value>) -> Values {
    let is_own = |key: &str| [NAME, IN_CHARGE, SPECIALIZATIONS].contains(&key);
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
            id: Some(*id),
            does: Does::Add,
            values: object(values.clone()),
            key: Key::new(),
            stays: Vec::new(),
        };
        Planned {
            step: Step {
                table: table.to_owned(),
                action: Action::Add,
                key: Vec::new(),
                script: "{}".to_owned(),
                missing: Missing::Keep,
                copied: false,
            },
            parent: None,
            listed,
            rows: rows.iter().map(row).collect(),
            missing: None,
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
        assert_eq!(parent_of(&steps, "m_sales.order", &[]), Ok((id(1), true)));
        steps.push(planned("m_sales.order", false, &one(id(3))));
        assert_eq!(parent_of(&steps, "m_sales.order", &[]), Ok((id(3), true)));
        steps.push(planned("m_sales.order", false, &[]));
        let lost = parent_of(&steps, "m_sales.order", &[]);
        assert_eq!(lost, Err(StepFailure::NoParent));
        // One that deletes gives its record to nobody.
        let mut deletes = planned("m_sales.order", false, &one(id(5)));
        deletes.step.action = Action::Delete;
        let mut with = vec![planned("m_sales.order", false, &one(id(1)))];
        with.push(deletes);
        assert_eq!(parent_of(&with, "m_sales.order", &[]), Ok((id(1), true)));
        // Nor does one that was archived since.
        let touched = Touched {
            table: "m_sales.order",
            parent: None,
            id: id(1),
            step: 1,
            values: Map::new(),
            same: Vec::new(),
            stays: Vec::new(),
            is: Is::Archived,
        };
        let lost = parent_of(&with, "m_sales.order", &[touched]);
        let object = "m_sales:order".to_owned();
        assert_eq!(lost, Err(StepFailure::Archived { object, id: id(1) }));
        let two = [(id(4), json!({})), (id(5), json!({}))];
        steps.push(planned("m_sales.order", true, &two));
        let lost = parent_of(&steps, "m_sales.order", &[]);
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
        assert_eq!(failed(Error::conflict(Common::RecordsPaused)), "later");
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

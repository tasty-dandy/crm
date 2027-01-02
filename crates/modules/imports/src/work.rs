//! Goes on with the files that were sent, by small parts: each one is saved with what it did,
//! so that nothing is done twice after a stop.
//!
//! What a message of another program does with a script, a row does with its cells: the record
//! is written by the same [`crm_transactions::put`], as the person who sent the file.

use std::time::{Duration, Instant};

use crm_kernel::events::{self, CalledOut, StepFailure};
use crm_kernel::people::Person;
use crm_kernel::{Context, Db, Error, IN_CHARGE, Permission, Result, TenantTx, auth};
use crm_schemas::Table;
use crm_transactions::{Along, Base, Unwritten};
use sqlx::types::Json;
use uuid::Uuid;

use crate::RUN;
use crate::beside::{self, Change, Chosen, Row};
use crate::cell::Cell;
use crate::model::{NAME, Object, OnExisting, Settings, Written};
use crate::plan::{Plan, Values};
use crate::preview::{self, Tried};
use crate::problem::{FORGET, Problem, Record, Wrong};

/// Rows of a part, and how long it takes at most, more or less: others wait for its records.
const PART: i64 = 50;
const LONGEST_PART: Duration = Duration::from_millis(800);
/// How long a statement waits for the others.
const LONGEST: Duration = Duration::from_secs(20);
/// Before it is tried again, when the CRM could not.
const LATER: Duration = Duration::from_secs(5);
/// What is kept is looked at this often at least.
const LOOK: Duration = Duration::from_secs(3600);
/// How many times a record is looked for again, when what was found moves.
const TRIES: usize = 3;

#[derive(sqlx::FromRow)]
struct Due {
    id: Uuid,
    object: String,
    trial: bool,
    state: String,
    headers: Vec<String>,
    settings: Json<Settings>,
    actor: String,
    connection: Option<Uuid>,
    cause: Option<Uuid>,
    undone_by: Option<String>,
    undone_with: Option<Uuid>,
    undone_cause: Option<Uuid>,
    retrying: bool,
    retried_by: Option<String>,
    retried_with: Option<Uuid>,
    retried_anyway: bool,
}

const DUE: &str = "SELECT r.id, i.object, r.trial, r.state, r.headers, r.settings, r.actor,
        r.connection, r.cause, r.undone_by, r.undone_with, r.undone_cause, r.retrying,
        r.retried_by, r.retried_with, r.retried_anyway
    FROM imports.runs r JOIN imports.imports i ON i.id = r.import_id
    WHERE (r.state IN ('running', 'undoing') OR r.retrying)";

/// The run that a row belongs to, and how it is tried.
pub struct Pass {
    pub run: Uuid,
    pub trial: bool,
    /// When it was refused before.
    pub again: Option<Again>,
}

pub struct Again {
    /// The event that the records of the run follow.
    pub cause: Uuid,
    /// Whatever changed since the file.
    pub anyway: bool,
}

/// Why a part was not saved.
pub enum Halt {
    /// It will never go on.
    Stopped(Error),
    Later,
    Failed(Error),
}

impl From<Error> for Halt {
    fn from(error: Error) -> Self {
        match Unwritten::from(error) {
            Unwritten::Failed(StepFailure::Refused { refusal, .. }) => {
                Self::Stopped(Error::conflict(refusal))
            }
            _ => Self::Later,
        }
    }
}

/// For whoever waits for the answer.
impl From<Halt> for Error {
    fn from(halt: Halt) -> Self {
        match halt {
            Halt::Stopped(error) | Halt::Failed(error) => error,
            Halt::Later => Self::Unavailable,
        }
    }
}

impl From<sqlx::Error> for Halt {
    fn from(error: sqlx::Error) -> Self {
        Self::Failed(error.into())
    }
}

type Part<T> = std::result::Result<T, Halt>;

pub async fn go_on(db: &Db, tables: &'static [Table], ctx: &Context) -> Result<CalledOut> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let query = format!("{DUE} ORDER BY r.worked_at, r.id LIMIT 1 FOR UPDATE OF r SKIP LOCKED");
    let due: Option<Due> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .fetch_optional(tx.conn())
        .await?;
    let Some(due) = due else {
        let next = forget(&mut tx).await?;
        // Saving has everyone look again at once: with nothing to save, it would never end.
        if matches!(next, CalledOut::One) {
            tx.commit().await?;
        }
        return Ok(next);
    };
    // Its turn is given back before it is taken again, which letting go only does later.
    tx.commit().await?;
    match part(db, tables, ctx.tenant_id(), &due).await {
        Ok(()) => Ok(CalledOut::One),
        Err(Halt::Stopped(why)) => {
            stop(db, ctx, &due, &why).await?;
            Ok(CalledOut::One)
        }
        Err(Halt::Later) => {
            // The others have their turn meanwhile.
            let mut tx = db.begin(ctx, Permission::Member).await?;
            sqlx::query("UPDATE imports.runs SET worked_at = now() WHERE id = $1")
                .bind(due.id)
                .execute(tx.conn())
                .await?;
            tx.commit().await?;
            Ok(CalledOut::Within(LATER))
        }
        Err(Halt::Failed(error)) => Err(error),
    }
}

/// Takes away what the rows held once its date has passed, or sooner when the tenant keeps what
/// it receives for less time. Gives when to look again.
async fn forget(tx: &mut TenantTx) -> Result<CalledOut> {
    let past: Vec<(Uuid, bool)> = sqlx::query_as(
        "SELECT id, trial FROM imports.runs
         WHERE LEAST(keep_until, at + make_interval(days => $1)) <= now()
             AND keep_until IS NOT NULL AND state NOT IN ('running', 'undoing') AND NOT retrying
         FOR UPDATE SKIP LOCKED LIMIT 20",
    )
    .bind(crm_webhooks::usual_days(tx).await?)
    .fetch_all(tx.conn())
    .await?;
    for (id, trial) in &past {
        if *trial {
            sqlx::query("DELETE FROM imports.runs WHERE id = $1")
                .bind(id)
                .execute(tx.conn())
                .await?;
            continue;
        }
        let query = format!(
            "UPDATE imports.rows SET cells = NULL, problems = {FORGET}
             WHERE run_id = $1 AND (cells IS NOT NULL OR problems IS NOT NULL)"
        );
        sqlx::query(sqlx::AssertSqlSafe(query))
            .bind(id)
            .execute(tx.conn())
            .await?;
        sqlx::query("UPDATE imports.runs SET keep_until = NULL WHERE id = $1")
            .bind(id)
            .execute(tx.conn())
            .await?;
    }
    let kept: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM imports.runs WHERE keep_until IS NOT NULL)")
            .fetch_one(tx.conn())
            .await?;
    Ok(match (past.is_empty(), kept) {
        (false, _) => CalledOut::One,
        (true, true) => CalledOut::Within(LOOK),
        (true, false) => CalledOut::Nothing,
    })
}

/// Empties the rows that speak of someone, and those of their record. Their names are not enough to say so: others have
/// the same.
pub async fn forget_person(tx: &mut TenantTx, person: &Person) -> Result<()> {
    let query = format!(
        r"UPDATE imports.rows r SET cells = NULL, problems = {FORGET}, before = NULL,
             after = NULL, parts = NULL,
             state = CASE state WHEN 'retrying' THEN 'refused' ELSE state END
         FROM (SELECT run_id, number,
                      concat_ws(' ', cells, before, after, parts) AS text FROM imports.rows) t
         WHERE t.run_id = r.run_id AND t.number = r.number AND r.state <> 'waiting'
             AND (r.record_id = $3
                 OR EXISTS (SELECT FROM unnest($1::text[]) e WHERE strpos(lower(t.text), e) > 0)
                 -- Reading each value is long: only where there may be something.
                 OR EXISTS (SELECT FROM unnest($2::text[]) p
                            WHERE strpos(regexp_replace(t.text, '\D', '', 'g'), p) > 0)
                    AND kernel.speaks_of(jsonb_build_array(r.cells, r.before, r.after, r.parts),
                                         $1, $2))"
    );
    sqlx::query(sqlx::AssertSqlSafe(query))
        .bind(&person.emails)
        .bind(&person.phones)
        .bind(person.id)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// What was written stays, and can be undone.
async fn stop(db: &Db, ctx: &Context, due: &Due, why: &Error) -> Result<()> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let query = match due.retrying {
        true => {
            "UPDATE imports.runs SET retry_stopped = $2, retrying = false
             WHERE id = $1 AND retrying"
        }
        false => {
            "UPDATE imports.runs SET stopped = $2, ended_at = COALESCE(ended_at, now()),
                 state = CASE state WHEN 'undoing' THEN 'done' ELSE 'stopped' END
             WHERE id = $1 AND state IN ('running', 'undoing')"
        }
    };
    sqlx::query(query)
        .bind(due.id)
        .bind(Json(why.told()))
        .execute(tx.conn())
        .await?;
    sqlx::query(
        "UPDATE imports.rows SET state = 'refused' WHERE run_id = $1 AND state = 'retrying'",
    )
    .bind(due.id)
    .execute(tx.conn())
    .await?;
    sqlx::query("DELETE FROM imports.keys WHERE run_id = $1")
        .bind(due.id)
        .execute(tx.conn())
        .await?;
    tx.commit().await
}

async fn part(db: &Db, tables: &'static [Table], tenant: Uuid, due: &Due) -> Part<()> {
    let undoing = due.state == "undoing";
    let (actor, connection, cause) = match undoing {
        // Whoever tries again is not always who sent the file.
        _ if due.retrying => (due.retried_by.as_ref(), due.retried_with, due.cause),
        false => (Some(&due.actor), due.connection, due.cause),
        true => (due.undone_by.as_ref(), due.undone_with, due.undone_cause),
    };
    let actor = actor.map_or("", String::as_str);
    let who = match auth::come_back_as(db, tenant, actor, connection).await {
        Ok(who) => who,
        Err(error @ Error::Forbidden(_)) => return Err(Halt::Stopped(error)),
        Err(Error::Unauthorized) => {
            return Err(Halt::Stopped(Error::forbidden(crate::Reason::SenderGone)));
        }
        Err(Error::Unavailable) => return Err(Halt::Later),
        Err(error) => return Err(Halt::Failed(error)),
    };
    let mut tx = match db.begin(&who, RUN).await {
        Ok(tx) => tx,
        Err(error @ Error::Forbidden(_)) => return Err(Halt::Stopped(error)),
        Err(error) => return Err(Halt::Failed(error)),
    };
    tx.limit_time(LONGEST).await?;
    // Another program goes on with it, or someone took it back.
    let query = format!(
        "{DUE} AND r.id = $1 AND r.state = $2 AND r.retrying = $3 FOR UPDATE OF r SKIP LOCKED"
    );
    let still: Option<Due> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(due.id)
        .bind(&due.state)
        .bind(due.retrying)
        .fetch_optional(tx.conn())
        .await?;
    // As it is now: a trial can start again with other settings meanwhile.
    let Some(due) = &still else {
        return Err(Halt::Later);
    };
    if let Some(cause) = cause {
        events::follow(&mut tx, cause).await?;
    }
    match undoing {
        false => write(&mut tx, tables, due).await?,
        true => undo(&mut tx, tables, due).await?,
    }
    tx.commit().await?;
    Ok(())
}

async fn savepoint(tx: &mut TenantTx) -> sqlx::Result<()> {
    sqlx::query("SAVEPOINT import_row")
        .execute(tx.conn())
        .await?;
    Ok(())
}

async fn take_back(tx: &mut TenantTx) -> sqlx::Result<()> {
    sqlx::query("ROLLBACK TO SAVEPOINT import_row")
        .execute(tx.conn())
        .await?;
    Ok(())
}

async fn keep(tx: &mut TenantTx) -> sqlx::Result<()> {
    sqlx::query("RELEASE SAVEPOINT import_row")
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// What became of a row.
pub enum Outcome {
    Created(Uuid),
    /// With what its fields had, and what was done to what goes with it.
    Updated(Uuid, Values, Vec<Change>),
    Unchanged(Uuid),
    Refused(Vec<Problem>),
}

impl Outcome {
    pub fn state(&self) -> &'static str {
        match self {
            Self::Created(_) => "created",
            Self::Updated(..) => "updated",
            Self::Unchanged(_) => "unchanged",
            Self::Refused(_) => "refused",
        }
    }

    pub fn record(&self) -> Option<Uuid> {
        match self {
            Self::Created(id) | Self::Updated(id, ..) | Self::Unchanged(id) => Some(*id),
            Self::Refused(_) => None,
        }
    }
}

/// How many rows were made, changed, left as they were, and refused.
#[derive(Default)]
struct Counts([i32; 4]);

impl Counts {
    fn add(&mut self, outcome: &Outcome) {
        let rank = match outcome {
            Outcome::Created(_) => 0,
            Outcome::Updated(..) => 1,
            Outcome::Unchanged(_) => 2,
            Outcome::Refused(_) => 3,
        };
        self.0[rank] += 1;
    }
}

async fn write(tx: &mut TenantTx, tables: &'static [Table], due: &Due) -> Part<()> {
    let mut plan = Plan::of(tx, tables, &due.object, &due.settings, &due.headers).await?;
    let pass = Pass {
        run: due.id,
        trial: due.trial,
        again: due.retrying.then(|| Again {
            cause: due.cause.unwrap_or_default(),
            anyway: due.retried_anyway,
        }),
    };
    let rows: Vec<(i32, Json<Vec<Cell>>)> = sqlx::query_as(
        "SELECT number, cells FROM imports.rows
         WHERE run_id = $1 AND state = $2 ORDER BY number LIMIT $3",
    )
    .bind(due.id)
    .bind(if due.retrying { "retrying" } else { "waiting" })
    .bind(PART)
    .fetch_all(tx.conn())
    .await?;
    if !due.trial {
        crm_transactions::take_turn(tx, plan.object.table().name).await?;
    }
    let start = Instant::now();
    let mut counts = Counts::default();
    for (number, Json(cells)) in rows {
        if start.elapsed() > LONGEST_PART {
            break;
        }
        let mut tried = None;
        let outcome = row(tx, &mut plan, &pass, number, &cells, &mut tried).await?;
        counts.add(&outcome);
        save(tx, &pass, number, outcome).await?;
        if let Some(tried) = tried {
            preview::save(tx, due.id, number, tried).await?;
        }
    }
    let over = match due.retrying {
        true => retried(tx, due.id, counts).await?,
        false => written(tx, due.id, counts).await?,
    };
    if over {
        sqlx::query("DELETE FROM imports.keys WHERE run_id = $1")
            .bind(due.id)
            .execute(tx.conn())
            .await?;
    }
    Ok(())
}

async fn save(tx: &mut TenantTx, pass: &Pass, number: i32, outcome: Outcome) -> sqlx::Result<()> {
    let state = outcome.state();
    let record = outcome.record();
    let (record, before, problems) = match outcome {
        // It was taken back.
        Outcome::Created(_) if pass.trial => (None, None, None),
        Outcome::Updated(_, before, parts) if !pass.trial => {
            let parts = (!parts.is_empty()).then_some(Json(parts));
            (record, Some((Json(before), parts)), None)
        }
        Outcome::Refused(problems) => (None, None, Some(Json(problems))),
        _ => (record, None, None),
    };
    let (before, parts) = before.unzip();
    sqlx::query(
        "UPDATE imports.rows SET state = $3, record_id = $4, before = $5, problems = $6,
             cells = CASE WHEN $7 OR $3 = 'refused' THEN cells END,
             settled_at = CASE WHEN $8 AND $3 <> 'refused' THEN clock_timestamp() END,
             parts = $9
         WHERE run_id = $1 AND number = $2",
    )
    .bind(pass.run)
    .bind(number)
    .bind(state)
    .bind(record)
    .bind(before)
    .bind(problems)
    .bind(pass.trial)
    .bind(pass.again.is_some())
    .bind(parts.flatten())
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Whether it was the last part of the file.
async fn written(tx: &mut TenantTx, run: Uuid, counts: Counts) -> sqlx::Result<bool> {
    let Counts([created, updated, unchanged, refused]) = counts;
    let over: bool = sqlx::query_scalar(
        "UPDATE imports.runs SET worked_at = clock_timestamp(), created = created + $2,
             updated = updated + $3, unchanged = unchanged + $4, refused = refused + $5
         WHERE id = $1 RETURNING created + updated + unchanged + refused = total",
    )
    .bind(run)
    .bind(created)
    .bind(updated)
    .bind(unchanged)
    .bind(refused)
    .fetch_one(tx.conn())
    .await?;
    if over {
        sqlx::query("UPDATE imports.runs SET state = 'done', ended_at = now() WHERE id = $1")
            .bind(run)
            .execute(tx.conn())
            .await?;
    }
    Ok(over)
}

/// The rows that enter are not refused any more.
async fn enter(tx: &mut TenantTx, run: Uuid, counts: &Counts) -> sqlx::Result<()> {
    let Counts([created, updated, unchanged, _]) = counts;
    sqlx::query(
        "UPDATE imports.runs SET created = created + $2, updated = updated + $3,
             unchanged = unchanged + $4, refused = refused - $2 - $3 - $4
         WHERE id = $1",
    )
    .bind(run)
    .bind(created)
    .bind(updated)
    .bind(unchanged)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Whether none is left to try again.
async fn retried(tx: &mut TenantTx, run: Uuid, counts: Counts) -> sqlx::Result<bool> {
    enter(tx, run, &counts).await?;
    let Counts([created, updated, unchanged, refused]) = counts;
    sqlx::query_scalar(
        "UPDATE imports.runs SET worked_at = clock_timestamp(),
             retried_entered = retried_entered + $2, retried_refused = retried_refused + $3,
             retrying = EXISTS (SELECT FROM imports.rows WHERE run_id = $1 AND state = 'retrying')
         WHERE id = $1 RETURNING NOT retrying",
    )
    .bind(run)
    .bind(created + updated + unchanged)
    .bind(refused)
    .fetch_one(tx.conn())
    .await
}

/// Tries a refused row again at once, with what someone corrected in it.
pub async fn settle(
    tx: &mut TenantTx,
    plan: &mut Plan,
    pass: &Pass,
    number: i32,
    cells: &[Cell],
) -> Result<Outcome> {
    Ok(settled(tx, plan, pass, number, cells).await?)
}

async fn settled(
    tx: &mut TenantTx,
    plan: &mut Plan,
    pass: &Pass,
    number: i32,
    cells: &[Cell],
) -> Part<Outcome> {
    tx.limit_time(LONGEST).await?;
    if let Some(again) = &pass.again {
        events::follow(tx, again.cause).await?;
    }
    crm_transactions::take_turn(tx, plan.object.table().name).await?;
    let outcome = row(tx, plan, pass, number, cells, &mut None).await?;
    sqlx::query("DELETE FROM imports.keys WHERE run_id = $1")
        .bind(pass.run)
        .execute(tx.conn())
        .await?;
    sqlx::query("UPDATE imports.rows SET cells = $3 WHERE run_id = $1 AND number = $2")
        .bind(pass.run)
        .bind(number)
        .bind(Json(cells))
        .execute(tx.conn())
        .await?;
    let mut counts = Counts::default();
    counts.add(&outcome);
    enter(tx, pass.run, &counts).await?;
    let told = match &outcome {
        Outcome::Created(id) => Outcome::Created(*id),
        Outcome::Updated(id, ..) => Outcome::Updated(*id, Values::new(), Vec::new()),
        Outcome::Unchanged(id) => Outcome::Unchanged(*id),
        Outcome::Refused(problems) => Outcome::Refused(problems.clone()),
    };
    save(tx, pass, number, outcome).await?;
    Ok(told)
}

/// The other row of the same file that already wrote this record.
async fn written_by(
    tx: &mut TenantTx,
    run: Uuid,
    number: i32,
    record: Uuid,
) -> sqlx::Result<Option<i32>> {
    sqlx::query_scalar(
        "SELECT number FROM imports.rows
         WHERE run_id = $1 AND record_id = $2 AND number <> $3
             AND state IN ('created', 'updated', 'unchanged')
         ORDER BY number LIMIT 1",
    )
    .bind(run)
    .bind(record)
    .bind(number)
    .fetch_optional(tx.conn())
    .await
}

/// `tried`: what the record would have, for a trial.
async fn row(
    tx: &mut TenantTx,
    plan: &mut Plan,
    pass: &Pass,
    number: i32,
    cells: &[Cell],
    tried: &mut Option<Tried>,
) -> Part<Outcome> {
    let (values, mut problems) = plan.read(tx, cells).await?;
    let identities = plan.identities(tx, &values).await?;
    let mut first = None;
    for (identity, _) in &identities {
        let (rule, hash) = (identity.rule, &identity.hash);
        sqlx::query(
            "INSERT INTO imports.keys (run_id, rule, hash, number) VALUES ($1, $2, $3, $4)
             ON CONFLICT DO NOTHING",
        )
        .bind(pass.run)
        .bind(rule)
        .bind(hash)
        .bind(number)
        .execute(tx.conn())
        .await?;
        let same: i32 = sqlx::query_scalar(
            "SELECT number FROM imports.keys WHERE run_id = $1 AND rule = $2 AND hash = $3",
        )
        .bind(pass.run)
        .bind(rule)
        .bind(hash)
        .fetch_one(tx.conn())
        .await?;
        if same != number {
            first = Some(first.map_or(same, |before: i32| before.min(same)));
        }
    }
    if let Some(number) = first {
        problems.push(Problem::new(None, Wrong::SameRow { number }));
        return Ok(Outcome::Refused(problems));
    }
    for _ in 0..TRIES {
        let existing = match plan.existing(tx, &identities).await? {
            Ok(existing) => existing,
            Err(problem) => {
                problems.push(problem);
                return Ok(Outcome::Refused(problems));
            }
        };
        if let (Some(id), Some(_)) = (existing, &pass.again)
            && let Some(number) = written_by(tx, pass.run, number, id).await?
        {
            problems.push(Problem::new(None, Wrong::SameRow { number }));
            return Ok(Outcome::Refused(problems));
        }
        // Read first: what comes next is a change since the trial.
        let last_event = match existing.filter(|_| pass.trial) {
            Some(id) => preview::last_event(tx, id).await?,
            None => None,
        };
        if let (Some(id), OnExisting::Keep) = (existing, plan.on_existing) {
            if pass.trial && problems.is_empty() {
                let now = seen(read(tx, &plan.object, id).await)?;
                *tried = now.map(|now| {
                    let now = plan.told(now, None);
                    let one = Tried::of(&plan.object, Some(&now), now.clone(), Values::new());
                    one.since(last_event)
                });
            }
            return Ok(match problems.is_empty() {
                true => Outcome::Unchanged(id),
                false => Outcome::Refused(problems),
            });
        }
        let before = match existing {
            Some(id) => match read(tx, &plan.object, id).await {
                Ok(before) => Some(before),
                Err(Error::NotFound) => {
                    problems.push(Problem::new(None, Wrong::HiddenRecord));
                    return Ok(Outcome::Refused(problems));
                }
                Err(error) => return Err(error.into()),
            },
            None => None,
        };
        // A cell that could not be read was told already.
        let told: Vec<_> = problems.iter().map(|one| one.column.clone()).collect();
        let current = before.as_ref().map(|before| &before.values);
        let mut others = plan.check(&values, current)?;
        others.extend(plan.check_people(tx, &values, current).await?);
        problems.extend(others.into_iter().filter(|one| !told.contains(&one.column)));
        if !problems.is_empty() {
            return Ok(Outcome::Refused(problems));
        }
        if let (
            Some(id),
            Some(Again {
                cause,
                anyway: false,
            }),
        ) = (existing, &pass.again)
            && events::changed_after(tx, id, *cause).await?
        {
            let name = before
                .as_ref()
                .and_then(|before| plan.object.title(&before.values));
            let record = name.map(|name| Record { id, name });
            let changed = Wrong::ChangedSinceFile { record };
            return Ok(Outcome::Refused(vec![Problem::new(None, changed)]));
        }
        let rows = before.as_ref().map_or(&[][..], |before| &before.rows);
        let written = match plan.written(&values, current, rows) {
            Ok(written) => written,
            Err(problem) => return Ok(Outcome::Refused(vec![problem])),
        };
        savepoint(tx).await?;
        let (mut given, along) = (written.values, written.along);
        if existing.is_some() {
            plan.stays(&identities)
                .for_each(|field| drop(given.remove(field)));
        }
        let put = put(tx, &plan.object, existing, given, along).await;
        let outcome = match put {
            Ok(id) => match before {
                None => {
                    if pass.trial {
                        let after = seen(read(tx, &plan.object, id).await)?;
                        let waits = proposed(tx, &plan.object, id).await?;
                        *tried = after.map(|after| {
                            let after = plan.told(after, Some(Chosen::default()));
                            Tried::of(&plan.object, None, after, waits)
                        });
                    }
                    Outcome::Created(id)
                }
                Some(before) => {
                    let after = read(tx, &plan.object, id).await?;
                    let changed = changed(&before.values, &after.values);
                    let parts = beside::changes(&before.rows, &after.rows);
                    if pass.trial {
                        let waits = proposed(tx, &plan.object, id).await?;
                        let chosen = beside::chosen(&written.found, &before.rows, &after.rows);
                        let before = plan.told(before, Some(chosen));
                        let after = plan.told(after, Some(chosen));
                        let one = Tried::of(&plan.object, Some(&before), after, waits);
                        *tried = Some(one.since(last_event));
                    }
                    // What someone else has to accept is not in the record yet.
                    let same = changed.is_empty() && parts.is_empty();
                    match same && !crm_schemas::just_asked(tx, id).await? {
                        true => Outcome::Unchanged(id),
                        false => Outcome::Updated(id, changed, parts),
                    }
                }
            },
            Err(Unwritten::Failed(failure)) => {
                let problem = Problem::refused(failure, |field| plan.column_of(field));
                Outcome::Refused(vec![problem])
            }
            Err(Unwritten::Moved) => {
                take_back(tx).await?;
                continue;
            }
            Err(Unwritten::Later) => return Err(Halt::Later),
        };
        match pass.trial || matches!(outcome, Outcome::Refused(_)) {
            true => take_back(tx).await?,
            false => keep(tx).await?,
        }
        return Ok(outcome);
    }
    Err(Halt::Later)
}

/// What was just asked for a record, and that someone else has to accept. By key, null to
/// empty the field.
async fn proposed(tx: &mut TenantTx, object: &Object, id: Uuid) -> Result<Values> {
    let mut fields = object
        .definition
        .iter()
        .flat_map(crm_schemas::Definition::active_fields);
    match fields.any(|field| field.needs_approval) {
        true => crm_schemas::just_proposed(tx, id).await,
        false => Ok(Values::new()),
    }
}

/// `None` for a record that the person does not see.
fn seen(read: Result<Whole>) -> Result<Option<Whole>> {
    match read {
        Ok(values) => Ok(Some(values)),
        Err(Error::NotFound) => Ok(None),
        Err(error) => Err(error),
    }
}

/// A record as it is, with what goes with it.
pub struct Whole {
    pub values: Values,
    pub rows: Vec<Row>,
}

/// Writes a record with what goes with it.
async fn put(
    tx: &mut TenantTx,
    object: &Object,
    id: Option<Uuid>,
    values: Values,
    along: Vec<Along>,
) -> std::result::Result<Uuid, Unwritten> {
    match object.written {
        Written::Own(own) => crm_transactions::put(tx, own, id, values).await,
        Written::Base(base) => crm_transactions::put_base(tx, base, id, &values, along).await,
    }
}

/// What a record has, its name and who is in charge beside its fields. Masked values are whole.
async fn read(tx: &mut TenantTx, object: &Object, id: Uuid) -> Result<Whole> {
    let definition = object.definition.as_ref();
    let (mut values, rows) = match object.written {
        Written::Own(own) => {
            let record = crm_records::get(tx, own, id).await?;
            let mut values = own.table.read(tx, id, definition).await?;
            values.insert(NAME.to_owned(), record.name.into());
            if let Some(member) = record.assigned_user_id {
                values.insert(IN_CHARGE.key.to_owned(), member.to_string().into());
            }
            (values, Vec::new())
        }
        Written::Base(base) => {
            // Refused to whoever does not see it.
            match base {
                Base::Account => drop(crm_accounts::get(tx, id).await?),
                _ => drop(crm_contacts::get(tx, id).await?),
            }
            let mut there = base.read(tx, definition, &[id]).await?;
            let state = there.remove(&id).ok_or(Error::NotFound)?;
            (state.values, beside::read(tx, base, id).await?)
        }
    };
    let mut fields = definition
        .into_iter()
        .flat_map(crm_schemas::Definition::active_fields);
    if let Some(kind) = object.record()
        && fields.any(|field| field.masked)
    {
        // Whole, to compare them and to give them back. Nobody reads them from here.
        let (_, whole) = crm_schemas::values_with_masked(tx, kind, id).await?;
        values.extend(whole.into_iter().map(|(key, (_, value))| (key, value)));
    }
    Ok(Whole { values, rows })
}

/// What the fields that are not the same had before: `null` for those that were empty.
pub fn changed(before: &Values, after: &Values) -> Values {
    let keys = before.keys().chain(after.keys());
    let keys = keys.filter(|key| before.get(*key) != after.get(*key));
    keys.map(|key| (key.clone(), before.get(key).cloned().unwrap_or_default()))
        .collect()
}

/// Its number, its record, whether it made it, what its fields had, and what it did to what
/// goes with it.
type ToUndo = (
    i32,
    Uuid,
    bool,
    Option<Json<Values>>,
    Option<Json<Vec<Change>>>,
);

/// The next ones to undo: those that were settled after the file, then the last rows first. What
/// they led to goes before what they needed.
async fn to_undo(tx: &mut TenantTx, run: Uuid) -> sqlx::Result<Vec<ToUndo>> {
    for order in [
        "AND settled_at IS NOT NULL ORDER BY settled_at DESC",
        "AND settled_at IS NULL ORDER BY number DESC",
    ] {
        let query = format!(
            "SELECT number, record_id, state = 'created', before, parts FROM imports.rows
             WHERE run_id = $1 AND state IN ('created', 'updated') AND undone IS NULL
                 AND record_id IS NOT NULL {order} LIMIT $2"
        );
        let rows: Vec<_> = sqlx::query_as(sqlx::AssertSqlSafe(query))
            .bind(run)
            .bind(PART)
            .fetch_all(tx.conn())
            .await?;
        if !rows.is_empty() {
            return Ok(rows);
        }
    }
    Ok(Vec::new())
}

async fn undo(tx: &mut TenantTx, tables: &'static [Table], due: &Due) -> Part<()> {
    let object = Object::of(tx, tables, &due.object).await?;
    tx.context().require(object.write())?;
    let rows = to_undo(tx, due.id).await?;
    let all: Vec<Uuid> = rows.iter().map(|(_, id, ..)| *id).collect();
    let root = due.cause.unwrap_or_default();
    let apart = events::changed_apart(tx, &all, root).await?;
    crm_transactions::take_turn(tx, object.table().name).await?;
    let mut counts = [0; 3];
    let over = rows.is_empty();
    for (number, id, created, before, parts) in rows {
        let (id, created) = (&id, &created);
        savepoint(tx).await?;
        let done = match before {
            _ if apart.contains(id) => Err(Problem::new(None, Wrong::ChangedSince)),
            _ if *created => {
                tx.context().require(object.archive())?;
                let done = match object.written {
                    Written::Own(own) => {
                        let done = crm_records::set_archived(tx, own, *id, true).await;
                        done.map(|_| ())
                    }
                    Written::Base(base) => base.archive(tx, *id).await,
                };
                told(done.map_err(Unwritten::from))?
            }
            Some(Json(before)) => {
                crm_schemas::cancel_asked_by(tx, *id, root).await?;
                let parts = parts.map(|Json(parts)| parts).unwrap_or_default();
                // What it added goes first: what was there takes its place back.
                match beside::undo(tx, *id, parts).await {
                    Ok(along) => {
                        let put = put(tx, &object, Some(*id), before, along).await;
                        told(put.map(|_| ()))?
                    }
                    Err(error) => told(Err(Unwritten::from(error)))?,
                }
            }
            // What it had is no longer known.
            None => Err(Problem::new(None, Wrong::ChangedSince)),
        };
        match done {
            Ok(()) => keep(tx).await?,
            Err(_) => take_back(tx).await?,
        }
        let (rank, undone) = match (&done, created) {
            (Ok(()), true) => (0, "archived"),
            (Ok(()), false) => (1, "restored"),
            (Err(_), _) => (2, "kept"),
        };
        counts[rank] += 1;
        sqlx::query(
            "UPDATE imports.rows SET undone = $3, left_as = $4, before = NULL,
                 parts = NULL
             WHERE run_id = $1 AND number = $2",
        )
        .bind(due.id)
        .bind(number)
        .bind(undone)
        .bind(done.err().map(Json))
        .execute(tx.conn())
        .await?;
    }
    let [archived, restored, kept] = counts;
    if over {
        // Nobody settles them any more.
        sqlx::query(
            "UPDATE imports.rows SET state = 'abandoned', abandoned_by = $2, settled_at = now()
             WHERE run_id = $1 AND state = 'refused'",
        )
        .bind(due.id)
        .bind(&due.undone_by)
        .execute(tx.conn())
        .await?;
    }
    sqlx::query(
        "UPDATE imports.runs SET worked_at = clock_timestamp(), archived = archived + $2,
             restored = restored + $3, kept = kept + $4,
             state = CASE WHEN $5 THEN 'undone' ELSE state END,
             abandoned = CASE WHEN $5 THEN abandoned + refused ELSE abandoned END,
             refused = CASE WHEN $5 THEN 0 ELSE refused END,
             undone_at = CASE WHEN $5 THEN now() END
         WHERE id = $1",
    )
    .bind(due.id)
    .bind(archived)
    .bind(restored)
    .bind(kept)
    .bind(over)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// What became of a record to undo, or why it is left.
fn told(done: std::result::Result<(), Unwritten>) -> Part<std::result::Result<(), Problem>> {
    match done {
        Ok(()) => Ok(Ok(())),
        Err(Unwritten::Failed(failure)) => Ok(Err(Problem::refused(failure, |field| {
            Some(field.to_owned())
        }))),
        // Whoever undoes it does not see it.
        Err(Unwritten::Moved) => Ok(Err(Problem::new(None, Wrong::HiddenRecord))),
        Err(Unwritten::Later) => Err(Halt::Later),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};

    use super::*;

    #[test]
    fn only_what_changed_is_put_back() {
        let object =
            |value: Value| -> Map<String, Value> { serde_json::from_value(value).unwrap() };
        let before = object(json!({ "name": "Chaise", "price": 10, "color": "red" }));
        let after = object(json!({ "name": "Chaise", "price": 12, "size": "M" }));
        let expected = object(json!({ "price": 10, "color": "red", "size": null }));
        assert_eq!(changed(&before, &after), expected);
    }
}

//! Goes on with the files that were sent, by small parts: each one is saved with what it did,
//! so that nothing is done twice after a stop.
//!
//! What a message of another program does with a script, a row does with its cells: the record
//! is written by the same [`crm_transactions::put`], as the person who sent the file.

use std::time::{Duration, Instant};

use crm_kernel::events::{self, CalledOut, StepFailure};
use crm_kernel::people::Person;
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, auth};
use crm_schemas::Table;
use crm_transactions::Unwritten;
use sqlx::types::Json;
use uuid::Uuid;

use crate::RUN;
use crate::cell::Cell;
use crate::model::{NAME, Object, OnExisting, Settings};
use crate::plan::{Plan, Values};
use crate::problem::{FORGET, Problem, Wrong};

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
}

const DUE: &str = "SELECT r.id, i.object, r.trial, r.state, r.headers, r.settings, r.actor,
        r.connection, r.cause, r.undone_by, r.undone_with, r.undone_cause
    FROM imports.runs r JOIN imports.imports i ON i.id = r.import_id
    WHERE r.state IN ('running', 'undoing')";

/// Why a part was not saved.
enum Halt {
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
        tx.commit().await?;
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

/// Takes away what the rows held once its date has passed. Gives when to look again.
async fn forget(tx: &mut TenantTx) -> Result<CalledOut> {
    let past: Vec<(Uuid, bool)> = sqlx::query_as(
        "SELECT id, trial FROM imports.runs
         WHERE keep_until <= now() AND state NOT IN ('running', 'undoing')
         FOR UPDATE SKIP LOCKED LIMIT 20",
    )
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

/// Empties the rows that speak of someone. Their names are not enough to say so: others have
/// the same.
pub async fn forget_person(tx: &mut TenantTx, person: &Person) -> Result<()> {
    let query = format!(
        "UPDATE imports.rows r SET cells = NULL, problems = {FORGET}, before = NULL
         WHERE EXISTS (SELECT FROM unnest($1::text[]) e
                       WHERE strpos(lower(r.cells::text), e) > 0
                           OR strpos(lower(r.before::text), e) > 0)
             AND r.state <> 'waiting'"
    );
    sqlx::query(sqlx::AssertSqlSafe(query))
        .bind(&person.emails)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// What was written stays, and can be undone.
async fn stop(db: &Db, ctx: &Context, due: &Due, why: &Error) -> Result<()> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    sqlx::query(
        "UPDATE imports.runs SET stopped = $2, ended_at = COALESCE(ended_at, now()),
             state = CASE state WHEN 'undoing' THEN 'done' ELSE 'stopped' END
         WHERE id = $1 AND state IN ('running', 'undoing')",
    )
    .bind(due.id)
    .bind(Json(why.told()))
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
    let query = format!("{DUE} AND r.id = $1 AND r.state = $2 FOR UPDATE OF r SKIP LOCKED");
    let still: Option<Due> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(due.id)
        .bind(&due.state)
        .fetch_optional(tx.conn())
        .await?;
    if still.is_none() {
        return Err(Halt::Later);
    }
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
enum Outcome {
    Created(Uuid),
    /// With what its fields had.
    Updated(Uuid, Values),
    Unchanged(Uuid),
    Refused(Vec<Problem>),
}

async fn write(tx: &mut TenantTx, tables: &'static [Table], due: &Due) -> Part<()> {
    let mut plan = Plan::of(tx, tables, &due.object, &due.settings, &due.headers).await?;
    let rows: Vec<(i32, Json<Vec<Cell>>)> = sqlx::query_as(
        "SELECT number, cells FROM imports.rows
         WHERE run_id = $1 AND state = 'waiting' ORDER BY number LIMIT $2",
    )
    .bind(due.id)
    .bind(PART)
    .fetch_all(tx.conn())
    .await?;
    if !due.trial {
        crm_transactions::take_turn(tx, plan.object.own.table.name).await?;
    }
    let start = Instant::now();
    let mut counts = [0; 4];
    for (number, Json(cells)) in rows {
        if start.elapsed() > LONGEST_PART {
            break;
        }
        let outcome = row(tx, &mut plan, due, number, &cells).await?;
        let (rank, state) = match &outcome {
            Outcome::Created(_) => (0, "created"),
            Outcome::Updated(..) => (1, "updated"),
            Outcome::Unchanged(_) => (2, "unchanged"),
            Outcome::Refused(_) => (3, "refused"),
        };
        counts[rank] += 1;
        let (record, before, problems) = match outcome {
            // It was taken back.
            Outcome::Created(_) if due.trial => (None, None, None),
            Outcome::Updated(id, _) if due.trial => (Some(id), None, None),
            Outcome::Created(id) | Outcome::Unchanged(id) => (Some(id), None, None),
            Outcome::Updated(id, before) => (Some(id), Some(Json(before)), None),
            Outcome::Refused(problems) => (None, None, Some(Json(problems))),
        };
        sqlx::query(
            "UPDATE imports.rows SET state = $3, record_id = $4, before = $5, problems = $6,
                 cells = CASE WHEN $7 OR $3 = 'refused' THEN cells END
             WHERE run_id = $1 AND number = $2",
        )
        .bind(due.id)
        .bind(number)
        .bind(state)
        .bind(record)
        .bind(before)
        .bind(problems)
        .bind(due.trial)
        .execute(tx.conn())
        .await?;
    }
    let [created, updated, unchanged, refused] = counts;
    let over: bool = sqlx::query_scalar(
        "UPDATE imports.runs SET worked_at = clock_timestamp(), created = created + $2,
             updated = updated + $3, unchanged = unchanged + $4, refused = refused + $5
         WHERE id = $1 RETURNING created + updated + unchanged + refused = total",
    )
    .bind(due.id)
    .bind(created)
    .bind(updated)
    .bind(unchanged)
    .bind(refused)
    .fetch_one(tx.conn())
    .await?;
    if over {
        sqlx::query("UPDATE imports.runs SET state = 'done', ended_at = now() WHERE id = $1")
            .bind(due.id)
            .execute(tx.conn())
            .await?;
        sqlx::query("DELETE FROM imports.keys WHERE run_id = $1")
            .bind(due.id)
            .execute(tx.conn())
            .await?;
    }
    Ok(())
}

async fn row(
    tx: &mut TenantTx,
    plan: &mut Plan,
    due: &Due,
    number: i32,
    cells: &[Cell],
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
        .bind(due.id)
        .bind(rule)
        .bind(hash)
        .bind(number)
        .execute(tx.conn())
        .await?;
        let same: i32 = sqlx::query_scalar(
            "SELECT number FROM imports.keys WHERE run_id = $1 AND rule = $2 AND hash = $3",
        )
        .bind(due.id)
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
        if let (Some(id), OnExisting::Keep) = (existing, plan.on_existing) {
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
        let others = plan.check(&values, before.as_ref())?;
        problems.extend(others.into_iter().filter(|one| !told.contains(&one.column)));
        if !problems.is_empty() {
            return Ok(Outcome::Refused(problems));
        }
        savepoint(tx).await?;
        let given = match existing {
            Some(_) => values.clone(),
            None => plan.new_record(values.clone()),
        };
        let put = crm_transactions::put(tx, plan.object.own, existing, given).await;
        let outcome = match put {
            Ok(id) => match before {
                None => Outcome::Created(id),
                Some(before) => {
                    let after = read(tx, &plan.object, id).await?;
                    let changed = changed(&before, &after);
                    match changed.is_empty() {
                        true => Outcome::Unchanged(id),
                        false => Outcome::Updated(id, changed),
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
        match due.trial || matches!(outcome, Outcome::Refused(_)) {
            true => take_back(tx).await?,
            false => keep(tx).await?,
        }
        return Ok(outcome);
    }
    Err(Halt::Later)
}

/// What a record has, its name beside its fields.
async fn read(tx: &mut TenantTx, object: &Object, id: Uuid) -> Result<Values> {
    let record = crm_records::get(tx, object.own, id).await?;
    let table = &object.own.table;
    let mut values = table.read(tx, id, object.definition.as_ref()).await?;
    values.insert(NAME.to_owned(), record.name.into());
    Ok(values)
}

/// What the fields that are not the same had before: `null` for those that were empty.
fn changed(before: &Values, after: &Values) -> Values {
    let keys = before.keys().chain(after.keys());
    let keys = keys.filter(|key| before.get(*key) != after.get(*key));
    keys.map(|key| (key.clone(), before.get(key).cloned().unwrap_or_default()))
        .collect()
}

/// The last rows first: what they led to goes before what they needed.
async fn undo(tx: &mut TenantTx, tables: &'static [Table], due: &Due) -> Part<()> {
    let object = Object::of(tx, tables, &due.object).await?;
    let [_, write, archive] = object.own.object.permissions;
    tx.context().require(write)?;
    let rows: Vec<(i32, Uuid, bool, Option<Json<Values>>)> = sqlx::query_as(
        "SELECT number, record_id, state = 'created', before FROM imports.rows
         WHERE run_id = $1 AND state IN ('created', 'updated') AND undone IS NULL
             AND record_id IS NOT NULL
         ORDER BY number DESC LIMIT $2",
    )
    .bind(due.id)
    .bind(PART)
    .fetch_all(tx.conn())
    .await?;
    let all: Vec<Uuid> = rows.iter().map(|(_, id, ..)| *id).collect();
    let root = due.cause.unwrap_or_default();
    let apart = events::changed_apart(tx, &all, root).await?;
    crm_transactions::take_turn(tx, object.own.table.name).await?;
    let mut counts = [0; 3];
    for (number, id, created, before) in &rows {
        savepoint(tx).await?;
        let done = match before {
            _ if apart.contains(id) => Err(Problem::new(None, Wrong::ChangedSince)),
            _ if *created => {
                tx.context().require(archive)?;
                let done = crm_records::set_archived(tx, object.own, *id, true).await;
                told(done.map(|_| ()).map_err(Unwritten::from))?
            }
            Some(Json(before)) => {
                let put = crm_transactions::put(tx, object.own, Some(*id), before.clone());
                told(put.await.map(|_| ()))?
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
            "UPDATE imports.rows SET undone = $3, left_as = $4, before = NULL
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
    let over = (rows.len() as i64) < PART;
    sqlx::query(
        "UPDATE imports.runs SET worked_at = clock_timestamp(), archived = archived + $2,
             restored = restored + $3, kept = kept + $4,
             state = CASE WHEN $5 THEN 'undone' ELSE state END,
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

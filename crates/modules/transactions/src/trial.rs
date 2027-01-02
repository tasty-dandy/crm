//! What a transaction would do with a message, before anyone saves it. It goes the same way
//! as a real one, from the checks of its contract to the database, and is then undone: no
//! record, no event, no line of the journal, and nothing that reacts to them.
//!
//! - It writes as the service does, with every right: what the database already had is only
//!   shown to those who see it on the screens.
//! - The records are locked while the settings are being changed. Only a trial writes then,
//!   in a transaction that cannot be saved: see [`Db::begin_trial`].

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crm_kernel::events::{BoxFuture, IncomingError, StepWarnings};
use crm_kernel::{Context, Db, Error, IN_CHARGE, Permission, Result, TenantTx, uses};
use crm_schemas::{CREATE_MODULES, Table};
use crm_webhooks::{Rehearsal, Rehearsed};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use ts_rs::TS;
use uuid::Uuid;

use crate::base::{Base, State};
use crate::model::Step;
use crate::playing::{self, Opens, Planned, Played, Stop, Target};
use crate::{Reason, store};

/// Rows that are shown. There can be many more, and nobody reads them all.
const MAX_SHOWN: usize = 200;
/// At once in a program: the scripts of the messages that really come have turns left.
const AT_ONCE: usize = 2;
/// Longest time that someone waits for their turn.
const PATIENCE: Duration = Duration::from_secs(10);

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "TransactionTrialInput")]
pub struct TrialInput {
    pub service_id: Uuid,
    pub contract_version: String,
    pub method: String,
    pub steps: Vec<Step>,
    /// As the service would send it, in JSON.
    pub message: String,
}

/// What came of it.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "TransactionTrial")]
pub struct Trial {
    /// Why the message would be in error: nothing of it would be saved. The rows are then
    /// what the steps before would have done.
    pub error: Option<IncomingError>,
    /// In the order of the steps.
    pub rows: Vec<TrialRow>,
    /// Others that are not shown.
    pub more: usize,
    /// What the scripts warn about, whatever the rest gives.
    pub warnings: StepWarnings,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "TransactionTrialRow")]
pub struct TrialRow {
    /// The first step that writes it. The first one is 1.
    pub step: usize,
    /// Name in the schemas.
    pub table: String,
    pub effect: Effect,
    /// The record is there, and whoever tries cannot see it: only what the message gives
    /// is told.
    pub hidden: bool,
    /// By the key of the field, with those that every record has.
    pub before: Option<Map<String, Value>>,
    pub after: Option<Map<String, Value>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "TransactionTrialEffect")]
pub enum Effect {
    Added,
    Changed,
    /// It is found, and already as the message says.
    Unchanged,
    /// Put aside: it can be restored.
    Archived,
    /// For good.
    Removed,
}

/// Who tries now. One at a time for a tenant, whatever the number of people.
pub struct Turns {
    all: Arc<Semaphore>,
    tenants: Mutex<HashMap<Uuid, Arc<Semaphore>>>,
}

impl Default for Turns {
    fn default() -> Self {
        Self {
            all: Arc::new(Semaphore::new(AT_ONCE)),
            tenants: Mutex::default(),
        }
    }
}

impl Turns {
    /// Held until the trial is over, or its asker gone.
    pub async fn take(&self, tenant: Uuid) -> Result<[OwnedSemaphorePermit; 2]> {
        let own = {
            let mut tenants = self.tenants.lock().expect("never poisoned");
            let one = tenants.entry(tenant);
            one.or_insert_with(|| Arc::new(Semaphore::new(1))).clone()
        };
        let both = async {
            let own = own.acquire_owned().await.expect("never closed");
            let all = self
                .all
                .clone()
                .acquire_owned()
                .await
                .expect("never closed");
            [own, all]
        };
        let both = tokio::time::timeout(PATIENCE, both).await;
        both.map_err(|_| Error::Unavailable)
    }
}

/// The sender of the service, in transactions that are never saved.
struct Trying<'a> {
    db: &'a Db,
    ctx: &'a Context,
    sender: &'a str,
}

impl Opens for Trying<'_> {
    fn open(&self) -> BoxFuture<'_, Result<TenantTx>> {
        let Self { db, ctx, sender } = self;
        Box::pin(db.begin_trial(ctx, CREATE_MODULES, sender))
    }
}

/// `ctx`: whoever tries, who can change the module. The scripts of the steps were checked.
pub async fn play(
    db: &Db,
    ctx: &Context,
    tables: &'static [Table],
    module: &str,
    input: TrialInput,
) -> Result<Trial> {
    let TrialInput {
        service_id,
        contract_version,
        method,
        steps,
        message,
    } = input;
    let (tenant, steps, rehearsal) = {
        let mut tx = crm_schemas::begin_module(db, ctx).await?;
        uses::lock(&mut tx).await?;
        crm_schemas::check_module(&mut tx, module).await?;
        store::check_method(&mut tx, service_id, &contract_version, &method).await?;
        let steps = store::checked(&mut tx, tables, module, steps).await?;
        let rehearsal = Rehearsal::of(&mut tx, service_id, &contract_version).await?;
        (tx.tenant_id(), steps, rehearsal)
    };
    let failed = |error, warnings| Trial {
        error: Some(error),
        rows: Vec::new(),
        more: 0,
        warnings,
    };
    let refused = |reason| Error::invalid(reason).on("message");
    let content = match rehearsal.check(db, ctx, &method, message).await? {
        Rehearsed::Ready(content) => content,
        Rehearsed::Failed(error) => return Ok(failed(error, StepWarnings::default())),
        Rehearsed::Unreadable => return Err(refused(Reason::TransactionMessage)),
        Rehearsed::Other(method) => {
            return Err(refused(Reason::TransactionMessageOther { method }));
        }
    };
    let opens = Trying {
        db,
        ctx,
        sender: rehearsal.sender(),
    };
    let content = content.as_deref();
    let played = playing::play(db, tenant, &opens, tables, &steps, content).await;
    let (mut tx, mut planned, error, warnings) = match played {
        Ok(Played {
            tx,
            planned,
            warnings,
        }) => (tx, planned, None, warnings),
        Err(Stop::Later) => return Err(Error::Unavailable),
        Err(Stop::Failed {
            error,
            before,
            warnings,
        }) => {
            if before.is_empty() {
                return Ok(failed(error, *warnings));
            }
            let (tx, count) = playing::replay(&opens, tables, &before).await?;
            let mut before = before;
            before.truncate(count);
            (tx, before, Some(error), *warnings)
        }
    };
    let mut all = touched(&planned);
    let more = all.len().saturating_sub(MAX_SHOWN);
    all.truncate(MAX_SHOWN);
    // One of each table: the steps on the same one find the same.
    let mut names = BTreeSet::new();
    planned.retain(|one| names.insert(one.step.table.clone()));
    let mut targets = Vec::with_capacity(planned.len());
    for one in &planned {
        targets.push(Target::find(&mut tx, tables, &one.step).await?);
    }
    let after = read(&mut tx, &targets, &all).await?;
    // As soon as it is read: what it locked is free.
    drop(tx);
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let before = read(&mut tx, &targets, &all).await?;
    let seen = seen(&mut tx, &targets, &all).await?;
    let mut rows: Vec<TrialRow> = (all.into_iter().zip(before).zip(after).zip(seen))
        .filter_map(|(((one, before), after), is_seen)| told(one, before, after, is_seen))
        .collect();
    rows.sort_by_key(|row| (row.step, row.effect == Effect::Removed));
    Ok(Trial {
        error,
        rows,
        more,
        warnings,
    })
}

/// A record that the steps are about, or a row of one.
struct Touched {
    step: usize,
    table: String,
    parent: Option<Uuid>,
    id: Uuid,
    /// What the scripts gave for it.
    given: BTreeSet<String>,
}

/// Each one once, in order.
fn touched(planned: &[Planned]) -> Vec<Touched> {
    let mut all: Vec<Touched> = Vec::new();
    let mut known: HashMap<Uuid, usize> = HashMap::new();
    for (rank, one) in planned.iter().enumerate() {
        let rows = one.rows.iter();
        let rows = rows.filter_map(|row| Some((row.id?, Some(&row.values))));
        let missing = one.missing.iter().flatten().map(|id| (*id, None));
        for (id, values) in rows.chain(missing) {
            let at = *known.entry(id).or_insert_with(|| {
                all.push(Touched {
                    step: rank + 1,
                    table: one.step.table.clone(),
                    parent: one.parent,
                    id,
                    given: BTreeSet::new(),
                });
                all.len() - 1
            });
            let given = values.into_iter().flat_map(|values| values.keys().cloned());
            all[at].given.extend(given);
        }
    }
    all
}

/// Those of each target, in the order of `all`.
async fn read(
    tx: &mut TenantTx,
    targets: &[Target],
    all: &[Touched],
) -> Result<Vec<Option<State>>> {
    let mut found: HashMap<Uuid, State> = HashMap::new();
    for target in targets {
        let table = target.table();
        let ids = ids(all, table);
        let definition = table.definition(tx).await?;
        if let Target::Base(base) = target {
            found.extend(base.read(tx, definition.as_ref(), &ids).await?);
            continue;
        }
        let mut values = table.read_all(tx, &ids, definition.as_ref()).await?;
        let mut add = |id, archived, own: Vec<(&str, Value)>| {
            let mut all = Map::new();
            all.extend(own.into_iter().map(|(key, value)| (key.to_owned(), value)));
            all.extend(values.remove(&id).unwrap_or_default());
            let state = State {
                archived,
                values: all,
            };
            found.insert(id, state);
        };
        // The names of the tables are those of the structure, never what someone typed.
        match target {
            Target::Own(_) => {
                let rows: Vec<(Uuid, String, Option<Uuid>, bool)> =
                    sqlx::query_as(AssertSqlSafe(format!(
                        "SELECT id, name, assigned_user_id, archived_at IS NOT NULL
                         FROM {} WHERE id = ANY ($1)",
                        table.name
                    )))
                    .bind(&ids)
                    .fetch_all(tx.conn())
                    .await?;
                for (id, name, in_charge, archived) in rows {
                    let mut own = vec![(store::NAME, name.into())];
                    let in_charge = in_charge.map(|id| id.to_string().into());
                    own.extend(in_charge.map(|id| (playing::IN_CHARGE, id)));
                    add(id, archived, own);
                }
            }
            Target::Linked(_) => {
                let sql = format!("SELECT id FROM {} WHERE id = ANY ($1)", table.name);
                let rows: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(sql))
                    .bind(&ids)
                    .fetch_all(tx.conn())
                    .await?;
                rows.into_iter().for_each(|id| add(id, false, Vec::new()));
            }
            // Read above.
            Target::Base(_) => {}
        }
    }
    Ok(all.iter().map(|one| found.remove(&one.id)).collect())
}

fn ids(all: &[Touched], table: &Table) -> Vec<Uuid> {
    let its = all.iter().filter(|one| one.table == table.target);
    its.map(|one| one.id).collect()
}

/// Whether whoever tries sees each of these, in the order of `all`: as on the screens, a
/// row goes with its record. One that is not there yet hides nothing.
async fn seen(tx: &mut TenantTx, targets: &[Target], all: &[Touched]) -> Result<Vec<bool>> {
    let mut hidden: BTreeSet<Uuid> = BTreeSet::new();
    for target in targets {
        let table = target.table();
        let of = |one: &Touched| match target.rows_of() {
            None => Some(one.id),
            Some(_) => one.parent,
        };
        let its = all.iter().filter(|one| one.table == table.target);
        let records: Vec<Uuid> = its.filter_map(of).collect();
        let allowed = tx.allows(table.read);
        let owners = tx.owners_seen(table.read);
        let there: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT id FROM {} WHERE id = ANY ($1)
                 AND NOT ($2 AND {})",
            table.object,
            crm_kernel::seen(table.object, IN_CHARGE.key, "", 3)
        )))
        .bind(records)
        .bind(allowed)
        .bind(owners)
        .fetch_all(tx.conn())
        .await?;
        hidden.extend(there);
        if let Target::Base(Base::Link) = target {
            // It is seen by those who see both ends.
            let links = Base::Link.read(tx, None, &ids(all, table)).await?;
            let account = |state: &State| state.values.get("account_id")?.as_str()?.parse().ok();
            let links = links.into_iter();
            let links = links.filter_map(|(id, state)| Some((id, account(&state)?)));
            let links: Vec<(Uuid, Uuid)> = links.collect();
            let accounts: Vec<Uuid> = links.iter().map(|(_, account)| *account).collect();
            let known = match tx.allows(crm_accounts::READ) {
                true => crm_accounts::names(tx, &accounts).await?,
                false => HashMap::new(),
            };
            let links = links.into_iter();
            let unseen = links.filter(|(_, account)| !known.contains_key(account));
            hidden.extend(unseen.map(|(id, _)| id));
        }
    }
    let sees = |one: &Touched| {
        let record = one.parent.unwrap_or(one.id);
        !hidden.contains(&record) && !hidden.contains(&one.id)
    };
    Ok(all.iter().map(sees).collect())
}

/// `None` for what was not there and is not there either.
fn told(
    one: Touched,
    before: Option<State>,
    after: Option<State>,
    is_seen: bool,
) -> Option<TrialRow> {
    let effect = match (&before, &after) {
        (None, None) => return None,
        (None, Some(_)) => Effect::Added,
        (Some(_), None) => Effect::Removed,
        (Some(before), Some(after)) if after.archived && !before.archived => Effect::Archived,
        (Some(before), Some(after)) if before.values == after.values => Effect::Unchanged,
        _ => Effect::Changed,
    };
    let given = one.given;
    let shown = |state: State| {
        let mut values = state.values;
        if !is_seen {
            values.retain(|key, _| given.contains(key));
        }
        values
    };
    Some(TrialRow {
        step: one.step,
        table: one.table,
        effect,
        hidden: !is_seen,
        before: before.filter(|_| is_seen).map(|state| state.values),
        after: after.map(shown),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn state(archived: bool, values: Value) -> Option<State> {
        let Value::Object(values) = values else {
            panic!("{values}")
        };
        Some(State { archived, values })
    }

    fn one(given: &[&str]) -> Touched {
        Touched {
            step: 1,
            table: "m_sales.order".to_owned(),
            parent: None,
            id: Uuid::nil(),
            given: given.iter().map(|key| (*key).to_owned()).collect(),
        }
    }

    #[test]
    fn what_a_row_became_is_told() {
        let there = || state(false, json!({ "number": "C-1" }));
        let effect = |before, after| told(one(&[]), before, after, true).map(|row| row.effect);
        assert_eq!(effect(None, None), None);
        assert_eq!(effect(None, there()), Some(Effect::Added));
        assert_eq!(effect(there(), None), Some(Effect::Removed));
        assert_eq!(effect(there(), there()), Some(Effect::Unchanged));
        let other = state(false, json!({ "number": "C-2" }));
        assert_eq!(effect(there(), other), Some(Effect::Changed));
        let aside = state(true, json!({ "number": "C-1" }));
        assert_eq!(effect(there(), aside), Some(Effect::Archived));
    }

    #[test]
    fn what_someone_does_not_see_is_not_told() {
        let before = state(false, json!({ "number": "C-1", "note": "Secret" }));
        let after = state(false, json!({ "number": "C-2", "note": "Secret" }));
        let row = told(one(&["number"]), before, after, false).unwrap();
        assert!(row.hidden && row.before.is_none());
        assert_eq!(json!(row.after), json!({ "number": "C-2" }));
    }
}
